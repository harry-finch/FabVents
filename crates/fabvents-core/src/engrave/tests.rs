use super::*;
use crate::export::{dxf, svg, Drawing};
use crate::geom::point_in_polygon;
use crate::pipeline::{feature_region, Pipeline};
use crate::project::{
    Curve, EngraveLayer, EngraveMask, Feature, FeatureShape, Generator, Project, Waves,
};

fn waves(spacing: f64, amplitude: f64, angle: f64) -> Generator {
    Generator::Waves(Waves {
        spacing,
        amplitude,
        wavelength: 8.0,
        phase: 0.0,
        angle,
        distortion: None,
    })
}

fn layer(id: u32, g: Generator, mask: EngraveMask) -> EngraveLayer {
    EngraveLayer {
        id,
        generator: g,
        mask,
        ..EngraveLayer::default()
    }
}

/// Plaque d'exemple (grille hexagonale perforée) avec un calque de vagues.
fn example(g: Generator, mask: EngraveMask) -> Project {
    let mut p = Project::example();
    p.engraving.layers.push(layer(1, g, mask));
    p
}

#[test]
fn straight_waves_are_one_spacing_apart() {
    let mut p = example(waves(1.0, 0.0, 0.0), EngraveMask::Zone);
    p.engraving.tolerance = 0.005;
    let mut pl = Pipeline::new();
    let f = pl.compute(&p);
    assert!(!f.has_errors(), "{:?}", f.issues);
    let strokes = &f.engraving.strokes;
    assert!(strokes.len() > 100);
    let c = p.plate.perforable();
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for q in c.iter().flatten() {
        lo = lo.min(q.y);
        hi = hi.max(q.y);
    }
    let center = (lo + hi) / 2.0;
    let mut ys: Vec<f64> = Vec::new();
    for s in strokes {
        // Traits droits : un segment, horizontal.
        assert_eq!(s.points.len(), 2, "{:?}", s.points);
        let y = s.points[0].y;
        assert!((s.points[1].y - y).abs() < 1e-9);
        // À k mm du centre de la boîte du masque, au micron.
        let k = (y - center).round();
        assert!((y - center - k).abs() <= 0.001, "{y}");
        ys.push(y);
    }
    ys.sort_by(f64::total_cmp);
    ys.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    for w in ys.windows(2) {
        assert!((w[1] - w[0] - 1.0).abs() <= 0.001, "{w:?}");
    }
}

#[test]
fn rotated_straight_waves_keep_their_spacing() {
    let mut p = example(waves(1.5, 0.0, 30.0), EngraveMask::Zone);
    p.plate.zone = crate::project::Zone::Plate;
    let mut pl = Pipeline::new();
    let f = pl.compute(&p);
    let n = crate::geom::Vec2::from_angle(120f64.to_radians());
    let mut offs: Vec<f64> = f
        .engraving
        .strokes
        .iter()
        .map(|s| {
            let a = s.points[0].dot(n);
            assert!((s.points[s.points.len() - 1].dot(n) - a).abs() < 1e-6);
            a
        })
        .collect();
    offs.sort_by(f64::total_cmp);
    offs.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    assert!(offs.len() > 50);
    for w in offs.windows(2) {
        assert!((w[1] - w[0] - 1.5).abs() <= 0.001, "{w:?}");
    }
}

/// Distance signée d'un point au contour d'une perforation (négative
/// dedans), sur un polygone très fin.
fn signed_distance(p: Vec2, poly: &[Vec2]) -> f64 {
    let n = poly.len();
    let d = (0..n)
        .map(|i| crate::geom::dist_point_segment(p, poly[i], poly[(i + 1) % n]))
        .fold(f64::INFINITY, f64::min);
    if point_in_polygon(p, poly) {
        -d
    } else {
        d
    }
}

fn perforated_with_features(mask: EngraveMask, guard: f64) -> Project {
    let mut p = example(waves(0.7, 0.6, 20.0), mask);
    p.engraving.layers[0].guard = guard;
    p.features = vec![
        Feature {
            id: 1,
            shape: FeatureShape::Circle {
                center: Vec2::new(20.0, 20.0),
                diameter: 4.0,
            },
            cut: true,
            clearance: 2.0,
        },
        Feature {
            id: 2,
            shape: FeatureShape::Rectangle {
                center: Vec2::new(150.0, 40.0),
                width: 30.0,
                height: 14.0,
                corner: 3.0,
            },
            cut: false,
            clearance: 1.0,
        },
    ];
    p
}

/// Chaque sommet et chaque milieu de segment de trait reste à la garde des
/// perforations, des trous de fixation et des zones réservées.
fn assert_clear(p: &Project, guard: f64) {
    let mut pl = Pipeline::new();
    let f = pl.compute(p);
    assert!(!f.has_errors(), "{:?}", f.issues);
    assert!(!f.engraving.strokes.is_empty());
    let mut obstacles: Vec<Vec<Vec2>> = Drawing::new(p, &f)
        .inner_contours()
        .iter()
        .map(|c| c.tessellated(0.0002))
        .collect();
    for feat in p.features.iter().filter(|f| !f.cut) {
        obstacles.push(feature_region(feat).contour().tessellated(0.0002));
    }
    assert!(obstacles.len() > 100);
    let boxes: Vec<(Vec2, Vec2)> = obstacles
        .iter()
        .map(|o| {
            let mut lo = o[0];
            let mut hi = o[0];
            for q in o {
                lo = Vec2::new(lo.x.min(q.x), lo.y.min(q.y));
                hi = Vec2::new(hi.x.max(q.x), hi.y.max(q.y));
            }
            (lo, hi)
        })
        .collect();
    let mut checked = 0;
    for s in &f.engraving.strokes {
        let mut probes: Vec<Vec2> = s.points.clone();
        probes.extend(s.points.windows(2).map(|w| w[0].lerp(w[1], 0.5)));
        for q in probes {
            for (o, (lo, hi)) in obstacles.iter().zip(&boxes) {
                if q.x < lo.x - guard - 0.01
                    || q.x > hi.x + guard + 0.01
                    || q.y < lo.y - guard - 0.01
                    || q.y > hi.y + guard + 0.01
                {
                    continue;
                }
                let d = signed_distance(q, o);
                // Tolérance : simplification (0,005 mm) sur les milieux.
                assert!(d >= guard - 0.0051, "{q:?} à {d} d'un obstacle");
                checked += 1;
            }
            // Dans la plaque réduite de la marge.
            assert!(p.plate.sdf(q) <= -p.plate.margin + 1e-3, "{q:?}");
            match &p.engraving.layers[0].mask {
                EngraveMask::Dial {
                    center,
                    outer,
                    inner,
                } => {
                    let r = q.distance(*center);
                    assert!(r <= outer + 1e-6 && r >= inner - 1e-6, "{r}");
                }
                EngraveMask::Curve(c) => {
                    let poly = crate::curve::flatten(c, 0.002);
                    assert!(signed_distance(q, &poly) >= -1e-6 || point_in_polygon(q, &poly));
                }
                EngraveMask::Zone => {}
            }
        }
    }
    assert!(checked > 100);
}

#[test]
fn strokes_keep_the_guard_on_a_perforated_plate() {
    assert_clear(&perforated_with_features(EngraveMask::Zone, 0.5), 0.5);
}

#[test]
fn strokes_stay_in_a_dial_and_keep_the_guard() {
    let mask = EngraveMask::Dial {
        center: Vec2::new(120.0, 70.0),
        outer: 60.0,
        inner: 12.0,
    };
    assert_clear(&perforated_with_features(mask, 1.2), 1.2);
}

#[test]
fn strokes_stay_in_a_drawn_curve_without_guard() {
    let mask = EngraveMask::Curve(Curve {
        points: vec![
            Vec2::new(10.0, 10.0),
            Vec2::new(190.0, 30.0),
            Vec2::new(120.0, 140.0),
            Vec2::new(30.0, 120.0),
        ],
        closed: true,
        fillets: Vec::new(),
    });
    assert_clear(&perforated_with_features(mask, 0.0), 0.0);
}

#[test]
fn optimised_order_halves_the_travel() {
    let p = example(waves(1.0, 0.5, 0.0), EngraveMask::Zone);
    let mut pl = Pipeline::new();
    let f = pl.compute(&p);
    let ordered = f.engraving.strokes.clone();
    let metrics = f.engraving.metrics;
    // Ordre de génération : lignes de bas en haut, chacune de gauche à
    // droite, morceaux dans l'ordre.
    let lines = layer_strokes(
        &p.engraving.layers[0],
        &p.plate,
        &region::obstacles(
            &Obstacles {
                cuts: &Drawing::new(&p, &f).inner_contours(),
                reserved: &[],
            },
            0.5,
        ),
        p.engraving.tolerance,
        None,
    )
    .lines;
    let generated: Vec<Stroke> = lines
        .into_iter()
        .map(|l| Stroke {
            points: l.points,
            closed: l.closed,
            layer: 0,
        })
        .collect();
    assert_eq!(generated.len(), ordered.len());
    let raw = order::travel(&generated, START);
    let opt = order::travel(&ordered, START);
    assert!((opt - metrics.travel).abs() < 1e-9);
    assert!(opt <= 0.5 * raw, "{opt} contre {raw}");
    // Même longueur gravée, au sens près.
    let l1: f64 = generated.iter().map(Stroke::length).sum();
    assert!((l1 - metrics.length).abs() < 1e-6);
}

#[test]
fn estimated_time_is_length_plus_travel_over_feed() {
    let mut p = example(waves(2.0, 1.0, 10.0), EngraveMask::Zone);
    p.engraving.feed = 1500.0;
    let mut pl = Pipeline::new();
    let m = pl.compute(&p).engraving.metrics;
    assert!(m.strokes > 0 && m.length > 0.0 && m.travel > 0.0);
    let expected = (m.length + m.travel) / 1500.0 * 60.0;
    assert!((m.time - expected).abs() < 0.05, "{} {expected}", m.time);
    assert_eq!(m.layers, 1);
    // Changer l'avance ne recalcule rien d'autre que le temps.
    p.engraving.feed = 3000.0;
    let t = pl.compute(&p).engraving.metrics.time;
    assert!(!pl.engraved_run);
    assert!((t - expected / 2.0).abs() < 0.05);
}

#[test]
fn engraving_changes_do_not_recompute_the_perforations() {
    let mut p = example(waves(1.0, 0.5, 0.0), EngraveMask::Zone);
    let mut pl = Pipeline::new();
    let fp = pl.compute(&p).fingerprint();
    assert!(pl.engraved_run);
    p.engraving.layers[0].generator = waves(1.2, 0.5, 15.0);
    let f = pl.compute(&p);
    assert_eq!(f.fingerprint(), fp);
    assert_eq!(pl.last_runs, [false; 5]);
    assert!(pl.engraved_run);
    // Épaisseur d'outil, visibilité : ni découpe ni génération.
    p.engraving.layers[0].tool = 0.3;
    pl.compute(&p);
    assert!(!pl.engraved_run);
    p.engraving.layers[0].visible = false;
    let f = pl.compute(&p);
    assert!(f.engraving.strokes.is_empty());
    assert!(!pl.engraved_run);
    // Un calque dupliqué réutilise le calcul de l'original.
    p.engraving.layers[0].visible = true;
    let mut copy = p.engraving.layers[0].clone();
    copy.id = 2;
    p.engraving.layers.push(copy);
    let f = pl.compute(&p);
    let n = f.engraving.strokes.len();
    let second = f.engraving.strokes.iter().filter(|s| s.layer == 1).count();
    assert_eq!(f.engraving.metrics.layers, 2);
    assert!(!pl.engraved_run);
    assert!(n > 0 && second == n / 2);
}

#[test]
fn geometry_is_deterministic() {
    let p = perforated_with_features(EngraveMask::Zone, 0.4);
    let a = fingerprint(&Pipeline::new().compute(&p).engraving.strokes);
    let b = fingerprint(&Pipeline::new().compute(&p).engraving.strokes);
    assert_eq!(a, b);
}

#[test]
fn out_of_range_values_are_errors_of_the_layer_only() {
    let mut p = example(waves(0.0, -1.0, 0.0), EngraveMask::Zone);
    p.engraving.layers.push(layer(
        7,
        waves(1.0, 0.0, 0.0),
        EngraveMask::Dial {
            center: Vec2::new(100.0, 75.0),
            outer: 10.0,
            inner: 20.0,
        },
    ));
    p.engraving.feed = 0.0;
    let mut pl = Pipeline::new();
    let f = pl.compute(&p);
    let codes: Vec<(&str, Option<&str>)> = f
        .issues
        .iter()
        .filter(|i| i.severity == crate::issue::Severity::Error)
        .map(|i| (i.code, i.field.as_deref()))
        .collect();
    assert!(codes.contains(&("value.must_be_positive", Some("engraving.1.spacing"))));
    assert!(codes.contains(&("value.must_be_non_negative", Some("engraving.1.amplitude"))));
    assert!(codes.contains(&("engraving.dial_inverted", Some("engraving.7.mask.inner"))));
    assert!(codes.contains(&("value.must_be_positive", Some("engraving.feed"))));
    // Les perforations sont calculées quand même ; aucun trait.
    assert!(!f.holes.is_empty());
    assert!(f.engraving.strokes.is_empty());
}

#[test]
fn too_dense_a_layer_is_an_error() {
    let mut p = example(waves(0.001, 1.0, 0.0), EngraveMask::Zone);
    p.engraving.layers[0].generator = Generator::Waves(Waves {
        spacing: 0.001,
        amplitude: 1.0,
        wavelength: 0.5,
        phase: 0.0,
        angle: 0.0,
        distortion: None,
    });
    let mut pl = Pipeline::new();
    let f = pl.compute(&p);
    let i = f
        .issues
        .iter()
        .find(|i| i.code == "engraving.too_dense")
        .expect("trop dense");
    assert_eq!(i.field.as_deref(), Some("engraving.1.spacing"));
    assert!(i.count.unwrap() > MAX_POINTS);
}

#[test]
fn a_mask_outside_the_plate_says_so() {
    let p = example(
        waves(1.0, 0.0, 0.0),
        EngraveMask::Dial {
            center: Vec2::new(-100.0, -100.0),
            outer: 10.0,
            inner: 0.0,
        },
    );
    let mut pl = Pipeline::new();
    let f = pl.compute(&p);
    assert!(f.engraving.strokes.is_empty());
    let i = f
        .issues
        .iter()
        .find(|i| i.code == "engraving.layer_empty")
        .unwrap();
    assert_eq!(i.field.as_deref(), Some("engraving.1"));
}

#[test]
fn closed_polylines_simplify_and_stay_closed() {
    let circle: Vec<Vec2> = (0..2000)
        .map(|k| Vec2::from_angle(std::f64::consts::TAU * k as f64 / 2000.0) * 10.0)
        .collect();
    let s = simplify(
        &Polyline {
            points: circle,
            closed: true,
        },
        0.005,
    );
    assert!(s.closed);
    assert!(
        s.points.len() > 20 && s.points.len() < 200,
        "{}",
        s.points.len()
    );
    // Chaque sommet gardé reste sur le cercle.
    assert!(s.points.iter().all(|p| (p.length() - 10.0).abs() < 1e-9));
}

#[test]
fn dxf_writes_engraving_before_the_cuts() {
    let p = example(waves(1.0, 0.5, 0.0), EngraveMask::Zone);
    let mut pl = Pipeline::new();
    let f = pl.compute(&p);
    let out = dxf::dxf(&Drawing::new(&p, &f));
    // Paires (code, valeur) des entités, dans l'ordre.
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len() % 2, 0);
    let pairs: Vec<(u16, &str)> = lines
        .chunks(2)
        .map(|c| (c[0].trim().parse().unwrap(), c[1]))
        .collect();
    let start = pairs
        .iter()
        .position(|p| *p == (2, "ENTITIES"))
        .expect("section des entités");
    let mut layers: Vec<&str> = Vec::new();
    for w in pairs[start..].windows(2) {
        if w[0].0 == 0 && matches!(w[0].1, "POLYLINE" | "CIRCLE") {
            assert_eq!(w[1].0, 8);
            layers.push(w[1].1);
        }
    }
    let engraved = layers.iter().filter(|l| **l == "ENGRAVE").count();
    assert_eq!(engraved, f.engraving.strokes.len());
    let last_engrave = layers.iter().rposition(|l| *l == "ENGRAVE").unwrap();
    let first_cut = layers.iter().position(|l| l.starts_with("CUT_")).unwrap();
    assert!(last_engrave < first_cut);
    assert_eq!(layers.last(), Some(&"CUT_OUTER"));
    // Table des calques : ENGRAVE en couleur 7.
    assert!(out.contains("  2\nENGRAVE\n 70\n0\n 62\n7\n"));
    // Gravure seule : aucun calque de découpe.
    let only = dxf::dxf_engraving(&Drawing::new(&p, &f));
    assert!(!only.contains("CUT_"));
    assert_eq!(
        only.matches("\nPOLYLINE\n").count(),
        f.engraving.strokes.len()
    );
    // Sans gravure : fichier inchangé (deux calques).
    let plain = Project::example();
    let fp = pl.compute(&plain);
    let out = dxf::dxf(&Drawing::new(&plain, &fp));
    assert!(!out.contains("ENGRAVE"));
    assert!(out.contains("  2\nLAYER\n 70\n2\n"));
}

#[test]
fn svg_places_the_engrave_group_before_the_cuts() {
    let mut p = example(waves(1.0, 0.5, 0.0), EngraveMask::Zone);
    p.engraving.layers[0].tool = 0.25;
    let mut pl = Pipeline::new();
    let f = pl.compute(&p);
    let out = svg::svg(&Drawing::new(&p, &f));
    let g = out.find(r#"<g id="engrave""#).unwrap();
    assert!(g < out.find(r#"<g id="cut-outer""#).unwrap());
    assert!(g < out.find(r#"<g id="cut-inner""#).unwrap());
    assert!(out.contains(r##"stroke="#000000""##));
    assert!(out.contains(r#"<g stroke-width="0.25">"#));
    let group = &out[g..out[g..].find("\n  </g>").unwrap() + g];
    assert_eq!(group.matches("<path").count(), f.engraving.strokes.len());
    let only = svg::svg_engraving(&Drawing::new(&p, &f));
    assert!(only.contains(r#"<g id="engrave""#) && !only.contains("cut-"));
    // Le projet reste embarqué.
    assert_eq!(crate::export::project_from_svg(&only).unwrap().unwrap(), p);
}

#[test]
fn projects_without_engraving_are_written_unchanged() {
    // Projet de la v1.3 (format 6), sans gravure : relu et réécrit à
    // l'identique, sans champ `engraving`.
    let v6 = r#"{"format":"fabvents.project","version":6,"name":"","plate":{"outline":"rectangle","width":200.0,"height":150.0,"corner_radius":6.0,"thickness":3.0,"margin":6.0},"layout":{"mode":"grid","pattern":"hexagonal","pitch_x":8.0,"pitch_y":8.0,"angle":0.0,"offset_x":0.0,"offset_y":0.0,"row_twist":0.0,"col_twist":0.0},"shape":{"kind":{"type":"circle"},"size":5.0,"rotation":0.0},"edge":"whole","fabrication":{"min_size":0.5,"min_bridge":1.0},"controllers":[{"id":1,"geometry":{"type":"point","at":{"x":100.0,"y":75.0}},"size":{"reach":70.0,"target":7.0,"hard_edge":false}}]}"#;
    let p = Project::from_json(v6).unwrap();
    assert_eq!(p.engraving, crate::project::Engraving::default());
    assert_eq!(p.to_json(), v6);
    let mut pl = Pipeline::new();
    let f = pl.compute(&p);
    assert!(f.engraving.strokes.is_empty());
    assert_eq!(f.engraving.metrics.strokes, 0);
    assert_eq!(
        f.fingerprint(),
        pl.compute(&Project::example()).fingerprint()
    );
}

#[test]
fn engraving_roundtrips_in_the_project() {
    let mut p = perforated_with_features(
        EngraveMask::Dial {
            center: Vec2::new(100.0, 75.0),
            outer: 50.0,
            inner: 5.0,
        },
        0.3,
    );
    p.engraving.layers[0].visible = false;
    p.engraving.layers.push(layer(
        2,
        waves(2.0, 1.0, 45.0),
        EngraveMask::Curve(Curve {
            points: vec![
                Vec2::new(10.0, 10.0),
                Vec2::new(50.0, 10.0),
                Vec2::new(30.0, 40.0),
            ],
            closed: true,
            fillets: Vec::new(),
        }),
    ));
    let json = p.to_json();
    assert!(json.contains(r#""engraving":{"layers":[{"id":1,"generator":{"type":"waves""#));
    assert!(json.contains(r#""mask":{"type":"dial""#));
    assert!(json.contains(r#""visible":false"#));
    assert_eq!(Project::from_json(&json).unwrap(), p);
    // Champs absents : valeurs par défaut.
    let short = r#"{"format":"fabvents.project","version":6,"engraving":{"layers":[{"id":3}]}}"#;
    let q = Project::from_json(short).unwrap();
    let l = &q.engraving.layers[0];
    assert!(l.visible && l.guard == 0.5 && l.tool == 0.1);
    assert_eq!(l.mask, EngraveMask::Zone);
    assert_eq!(q.engraving.feed, 1000.0);
    assert_eq!(q.engraving.tolerance, 0.005);
    assert_eq!(q.next_engrave_layer_id(), 4);
}

// ---------------------------------------------------------------------------
// Générateurs guillochés et préréglages (R-034)

use crate::issue::Severity;
use crate::project::{Rosette, Spirograph, Trochoid};

/// Cadran de 40 mm (20 mm de rayon) au centre de la plaque par défaut.
fn dial_40() -> EngraveMask {
    EngraveMask::Dial {
        center: Vec2::new(100.0, 75.0),
        outer: 20.0,
        inner: 0.0,
    }
}

/// Plaque par défaut (200 × 150 mm, grille perforée) avec un calque.
fn plate_with(g: Generator, mask: EngraveMask) -> Project {
    let mut p = Project::default();
    p.engraving.layers.push(layer(1, g, mask));
    p
}

fn errors(f: &crate::pipeline::Frame) -> Vec<String> {
    f.issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| format!("{} {:?}", i.code, i.field))
        .collect()
}

#[test]
fn every_preset_engraves_a_dial_and_a_plate() {
    assert!(presets::PRESETS.len() >= 15);
    let mut ids: Vec<&str> = presets::PRESETS.iter().map(|p| p.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), presets::PRESETS.len(), "identifiants uniques");
    // Un fil par préréglage (les plaques entières sont longues sans
    // optimisation).
    std::thread::scope(|scope| {
        for preset in &presets::PRESETS {
            scope.spawn(move || {
                for mask in [dial_40(), EngraveMask::Zone] {
                    let mut p = plate_with(Generator::default(), mask.clone());
                    let g = preset.generator(&p.engraving.layers[0], &p.plate);
                    p.engraving.layers[0].generator = g;
                    let mut pl_f = Pipeline::new();
                    let f = pl_f.compute(&p);
                    assert!(
                        errors(&f).is_empty(),
                        "{} {mask:?} : {:?}",
                        preset.id,
                        errors(&f)
                    );
                    // Traits voisins distincts à l'outil par défaut (0,1 mm).
                    assert!(
                        f.issues
                            .iter()
                            .all(|i| i.code != "engraving.strokes_too_close"),
                        "{} {mask:?}",
                        preset.id
                    );
                    assert!(
                        f.engraving.strokes.len() >= 3,
                        "{} {mask:?} : {} traits",
                        preset.id,
                        f.engraving.strokes.len()
                    );
                    if let EngraveMask::Dial { center, outer, .. } = mask {
                        for s in &f.engraving.strokes {
                            for q in &s.points {
                                assert!(q.distance(center) <= outer + 1e-6, "{}", preset.id);
                            }
                        }
                    }
                }
            });
        }
    });
}

#[test]
fn presets_follow_the_mask() {
    let small = plate_with(Generator::default(), dial_40());
    let large = plate_with(Generator::default(), EngraveMask::Zone);
    let annulus = plate_with(
        Generator::default(),
        EngraveMask::Dial {
            center: Vec2::new(100.0, 75.0),
            outer: 30.0,
            inner: 12.0,
        },
    );
    let p = presets::find("hour_rosette").unwrap();
    let g = |pr: &Project| match p.generator(&pr.engraving.layers[0], &pr.plate) {
        Generator::Rosette(r) => r,
        g => panic!("{g:?}"),
    };
    let (a, b, c) = (g(&small), g(&large), g(&annulus));
    assert!(b.spacing > a.spacing, "écart plus grand sur la plaque");
    assert!(
        c.radius > 12.0 && c.radius < 13.0,
        "départ au bord intérieur : {}",
        c.radius
    );
    let s = presets::find("spirograph_10_3").unwrap();
    match s.generator(&small.engraving.layers[0], &small.plate) {
        Generator::Spirograph(sp) => assert!(sp.radius > 19.0 && sp.radius <= 20.0),
        g => panic!("{g:?}"),
    }
    // Chaque générateur a un réglage de départ.
    for kind in crate::project::GENERATORS {
        let g = presets::for_kind(kind, &small.engraving.layers[0], &small.plate).unwrap();
        assert_eq!(g.kind(), kind);
    }
    assert!(presets::for_kind("rien", &small.engraving.layers[0], &small.plate).is_none());
}

#[test]
fn random_draws_are_reproducible_and_plausible() {
    let base = plate_with(Generator::default(), dial_40());
    let l = &base.engraving.layers[0];
    let mut kinds = std::collections::HashSet::new();
    for seed in 0..40u64 {
        let g = presets::random(seed, l, &base.plate);
        assert_eq!(g, presets::random(seed, l, &base.plate));
        kinds.insert(g.kind());
        let mut p = base.clone();
        p.engraving.layers[0].generator = g.clone();
        let mut pl_f = Pipeline::new();
        let f = pl_f.compute(&p);
        assert!(
            errors(&f).is_empty(),
            "graine {seed} {g:?} : {:?}",
            errors(&f)
        );
        if seed < 3 {
            let mut pl_again = Pipeline::new();
            let again = pl_again.compute(&p);
            assert_eq!(
                fingerprint(&f.engraving.strokes),
                fingerprint(&again.engraving.strokes)
            );
        }
    }
    assert!(kinds.len() >= 7, "{kinds:?}");
    assert_ne!(
        presets::random(1, l, &base.plate),
        presets::random(2, l, &base.plate)
    );
}

#[test]
fn rosette_circles_are_one_spacing_apart_around_the_chosen_center() {
    let g = Generator::Rosette(Rosette {
        lobes: 12,
        radius: 2.0,
        spacing: 0.8,
        amplitude: 0.0,
        harmonic: 0.0,
        ..Rosette::default()
    });
    let mut p = plate_with(g, dial_40());
    let c = Vec2::new(103.0, 72.5);
    p.engraving.layers[0].center = Some(c);
    let mut pl_f = Pipeline::new();
    let f = pl_f.compute(&p);
    assert!(errors(&f).is_empty());
    let mut radii = Vec::new();
    for s in &f.engraving.strokes {
        // Sommets des cercles au micron ; les bouts d'un trait coupé
        // (bord du cadran, perforations) sont des points de coupe, sur une
        // corde.
        let n = s.points.len();
        let inner = if s.closed { 0..n } else { 1..n - 1 };
        for q in &s.points[inner] {
            let r = q.distance(c);
            let k = ((r - 2.0) / 0.8).round();
            assert!((r - 2.0 - 0.8 * k).abs() <= 0.001, "{r}");
            radii.push(k);
        }
    }
    radii.sort_by(f64::total_cmp);
    radii.dedup();
    assert!(radii.len() > 20);
}

#[test]
fn strokes_closer_than_the_tool_are_reported() {
    let g = Generator::Rosette(Rosette {
        lobes: 12,
        radius: 1.0,
        spacing: 0.08,
        amplitude: 0.0,
        harmonic: 0.0,
        ..Rosette::default()
    });
    let mask = EngraveMask::Dial {
        center: Vec2::new(30.0, 30.0),
        outer: 4.0,
        inner: 0.0,
    };
    let mut p = example(g, mask);
    p.engraving.layers[0].tool = 0.1;
    let mut pl = Pipeline::new();
    let f = pl.compute(&p);
    let w = f
        .issues
        .iter()
        .find(|i| i.code == "engraving.strokes_too_close")
        .expect("avertissement");
    assert_eq!(w.severity, Severity::Warning);
    assert_eq!(w.field.as_deref(), Some("engraving.1.spacing"));
    let d = w.value.unwrap();
    assert!(d > 0.07 && d < 0.081, "{d}");
    let n = f.engraving.strokes.len();
    // Outil plus fin : plus d'avertissement, aucun trait recalculé.
    p.engraving.layers[0].tool = 0.05;
    let f = pl.compute(&p);
    assert_eq!(f.engraving.strokes.len(), n);
    assert!(f
        .issues
        .iter()
        .all(|i| i.code != "engraving.strokes_too_close"));
    assert!(!pl.engraved_run);
    // Des traits qui se croisent (grain d'orge : ondes opposées d'un même
    // rayon) ne comptent pas ; les voisins restent à d − 2A = 0,2 mm.
    let mut q = example(
        Generator::Barleycorn(crate::project::Barleycorn {
            lobes: 12,
            radius: 3.0,
            spacing: 1.0,
            amplitude: 0.4,
            phase: 0.0,
        }),
        EngraveMask::Dial {
            center: Vec2::new(30.0, 30.0),
            outer: 6.0,
            inner: 0.0,
        },
    );
    q.engraving.layers[0].tool = 0.1;
    let mut pl_f = Pipeline::new();
    let f = pl_f.compute(&q);
    assert!(
        f.issues
            .iter()
            .all(|i| i.code != "engraving.strokes_too_close"),
        "{:?}",
        f.issues
    );
}

#[test]
fn generator_values_out_of_range_are_errors() {
    let mut p = example(
        Generator::Moire(crate::project::Moire {
            symmetry: 5,
            ..Default::default()
        }),
        dial_40(),
    );
    p.engraving.layers.push(layer(
        2,
        Generator::Spirograph(Spirograph {
            kind: Trochoid::Hypo,
            p: 3,
            q: 5,
            copies: 0,
            ..Spirograph::default()
        }),
        dial_40(),
    ));
    p.engraving.layers.push(layer(
        3,
        Generator::Rosette(Rosette {
            damping: 1.5,
            lobes: 0,
            ..Rosette::default()
        }),
        dial_40(),
    ));
    p.engraving.layers.push(layer(
        4,
        Generator::Spirals(crate::project::Spirals {
            kind: crate::project::SpiralKind::Logarithmic,
            growth: 1.0,
            radius: 0.0,
            ..Default::default()
        }),
        dial_40(),
    ));
    let mut pl_f = Pipeline::new();
    let f = pl_f.compute(&p);
    let codes: Vec<(&str, Option<&str>)> = f
        .issues
        .iter()
        .filter(|i| i.severity == Severity::Error)
        .map(|i| (i.code, i.field.as_deref()))
        .collect();
    for want in [
        ("value.out_of_range", "engraving.1.symmetry"),
        ("engraving.wheel_too_large", "engraving.2.q"),
        ("value.must_be_positive", "engraving.2.copies"),
        ("value.out_of_range", "engraving.3.damping"),
        ("value.must_be_positive", "engraving.3.lobes"),
        ("value.out_of_range", "engraving.4.growth"),
        ("value.must_be_positive", "engraving.4.radius"),
    ] {
        assert!(
            codes.contains(&(want.0, Some(want.1))),
            "{want:?} {codes:?}"
        );
    }
    assert!(f.engraving.strokes.is_empty());
}

#[test]
fn every_generator_roundtrips_in_the_project() {
    let base = plate_with(Generator::default(), dial_40());
    let mut p = base.clone();
    p.engraving.layers.clear();
    for (i, kind) in crate::project::GENERATORS.iter().enumerate() {
        let g = presets::for_kind(kind, &base.engraving.layers[0], &base.plate).unwrap();
        let mut l = layer(i as u32 + 1, g, dial_40());
        if i == 2 {
            l.center = Some(Vec2::new(90.0, 70.0));
        }
        p.engraving.layers.push(l);
    }
    let json = p.to_json();
    assert!(
        json.contains(r#""type":"spirograph""#) && json.contains(r#""center":{"x":90.0,"y":70.0}"#)
    );
    assert_eq!(Project::from_json(&json).unwrap(), p);
    // Sans centre choisi, le champ n'est pas écrit (projets R-033 inchangés).
    assert_eq!(json.matches(r#""center":{"x":90"#).count(), 1);
    let mut pl_f = Pipeline::new();
    let f = pl_f.compute(&p);
    assert!(errors(&f).is_empty(), "{:?}", errors(&f));
}

/// Relevé des préréglages (traits, points, avertissements, durée) :
/// `cargo test -p fabvents-core --release preset_survey -- --ignored --nocapture`.
#[test]
#[ignore]
fn preset_survey() {
    for preset in &presets::PRESETS {
        for mask in [dial_40(), EngraveMask::Zone] {
            let mut p = plate_with(Generator::default(), mask.clone());
            let g = preset.generator(&p.engraving.layers[0], &p.plate);
            p.engraving.layers[0].generator = g.clone();
            let t = std::time::Instant::now();
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            let pts: usize = f.engraving.strokes.iter().map(|s| s.points.len()).sum();
            let warn: Vec<String> = f
                .issues
                .iter()
                .filter(|i| i.code.starts_with("engraving"))
                .map(|i| format!("{} {:?}", i.code, i.value))
                .collect();
            println!(
                "{:22} {:5} traits {:7} pts {:6.0} ms {:?}",
                preset.id,
                f.engraving.strokes.len(),
                pts,
                t.elapsed().as_secs_f64() * 1e3,
                warn
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Non-régression de la gravure (R-035) : empreintes figées des préréglages
// sur un cadran et de quelques calques sur la plaque d'exemple, calculées
// avant la modulation par les contrôleurs. Un calque qui ne suit aucun
// contrôleur doit garder exactement ces traits.

fn frozen_cases() -> Vec<(String, Project)> {
    let mut out = Vec::new();
    for preset in &presets::PRESETS {
        let mut p = plate_with(Generator::default(), dial_40());
        p.engraving.layers[0].generator = preset.generator(&p.engraving.layers[0], &p.plate);
        // Truchet : bord fermé retiré (R-052) ; sans lui, les traits de R-051
        // au micron (un calque d'avant n'a pas le champ).
        if let Generator::Truchet(t) = &mut p.engraving.layers[0].generator {
            t.closed_edge = false;
        }
        // Contrôleur de l'exemple : il ne doit rien changer à la gravure.
        p.controllers = Project::example().controllers;
        out.push((preset.id.to_string(), p));
    }
    out.push((
        "example_waves".into(),
        example(waves(1.2, 0.4, 20.0), EngraveMask::Zone),
    ));
    out.push((
        "example_straight".into(),
        example(waves(1.0, 0.0, 0.0), EngraveMask::Zone),
    ));
    out
}

#[test]
#[ignore]
fn print_frozen_fingerprints() {
    for (id, p) in frozen_cases() {
        let f = Pipeline::new().compute(&p).engraving.strokes.clone();
        println!("        (\"{id}\", \"{}\"),", fingerprint(&f));
    }
}

#[test]
fn unmodulated_engraving_is_unchanged_since_r034() {
    let want: &[(&str, &str)] = &[
        ("barleycorn_medallion", "0b12ea23a1b3a0de"),
        ("minute_ring", "9b3279a95fc4a5f6"),
        ("hour_rosette", "2dfc1f869c5f38c8"),
        ("damped_rosette", "bf2960eb82bc03ca"),
        ("sunburst", "a57bf13c1112b0af"),
        ("twisted_sun", "f4a088eb74ddb379"),
        ("wavy_sun", "313eddb8de9b2111"),
        ("golden_spiral", "f5b0fb2f3c1c3152"),
        ("sunflower", "de005d2b279406e2"),
        ("archimedes", "30fe4587155fab27"),
        ("wavy_spiral", "7930a9b39d55f641"),
        ("spirograph_10_3", "457dfc737c64f826"),
        ("spirograph_crown", "6701e8f78ae87128"),
        ("clous_de_paris", "349f2fe0e39dcc71"),
        ("tapestry", "7bcb7574e64a06cd"),
        ("diamonds", "f609a6e1a57a229a"),
        ("moire_2", "40063dca0cc2d615"),
        ("moire_3", "266f06389d8b552b"),
        ("moire_4", "be032417e82b9a7e"),
        ("compass_rose", "9752e23a7e7f0fdf"),
        // R-050, R-051 : préréglages ajoutés (figés à leur livraison).
        ("contour_lines", "aab3594365471bfe"),
        ("fabric", "0488b3750e801f51"),
        ("dunes", "e00120af4f34789c"),
        ("truchet_maze", "f0ffe29ba0b8c589"),
        ("regular_meanders", "4b6b0c6a91ca06c2"),
        ("mirror_truchet", "fb6daea191091c4c"),
        ("example_waves", "0109f409407a741b"),
        ("example_straight", "a1ee1da51648efb8"),
    ];
    let cases = frozen_cases();
    assert_eq!(cases.len(), want.len());
    std::thread::scope(|scope| {
        for ((id, p), (wid, fp)) in cases.iter().zip(want) {
            scope.spawn(move || {
                assert_eq!(id, wid);
                let mut pl = Pipeline::new();
                let f = pl.compute(p);
                assert_eq!(fingerprint(&f.engraving.strokes), *fp, "{id}");
            });
        }
    });
}

// ---------------------------------------------------------------------------
// Gravure modulée par les contrôleurs (R-035)

mod modulated {
    use super::*;
    use crate::field::Field;
    use crate::project::{
        Barleycorn, Controller, Follow, Geometry, Hobnail, Influence, Raster, Sunburst,
    };

    fn follow(size: bool, spacing: bool, angle: bool, morph: bool) -> Follow {
        Follow {
            size,
            spacing,
            angle,
            morph,
        }
    }

    fn point(id: u32, at: Vec2) -> Controller {
        Controller::new(id, Geometry::Point { at })
    }

    fn noise(id: u32, seed: u64) -> Controller {
        Controller::new(
            id,
            Geometry::Noise {
                scale: 12.0,
                octaves: 2,
                seed,
                offset: Vec2::ZERO,
            },
        )
    }

    /// Image `w` × 1 px : dégradé du noir (gauche) au blanc (droite).
    fn gradient(id: u32, at: Vec2, width: f64, height: f64) -> Controller {
        let w = 64u32;
        let px: Vec<u8> = (0..w).map(|i| (i * 255 / (w - 1)) as u8).collect();
        Controller::new(
            id,
            Geometry::Image {
                at,
                width,
                height,
                raster: Raster {
                    width: w,
                    height: 1,
                    luma: crate::raster::base64_encode(&px),
                },
            },
        )
    }

    fn compute(p: &Project) -> (Vec<Stroke>, Vec<crate::issue::Issue>) {
        let mut pl = Pipeline::new();
        let f = pl.compute(p);
        (f.engraving.strokes.clone(), f.issues.clone())
    }

    /// Paires de traits qui se croisent ou se touchent (traits finaux).
    fn crossings_of(strokes: &[Stroke]) -> Vec<(u32, u32)> {
        let lines: Vec<Polyline> = strokes
            .iter()
            .map(|s| Polyline {
                points: s.points.clone(),
                closed: s.closed,
            })
            .collect();
        near::crossings(&lines, 0.0, &|_| true)
    }

    #[test]
    fn a_point_drives_the_amplitude_of_straight_waves() {
        // Vagues d'amplitude de base nulle, écart 5 mm (aucune borne), λ = 8 :
        // la ligne 0 passe par le centre du masque ; crête à x = 2 mm.
        let c = Vec2::new(100.0, 75.0);
        let mut p = plate_with(waves(5.0, 0.0, 0.0), EngraveMask::Zone);
        p.plate.zone = crate::project::Zone::Plate;
        p.engraving.layers[0].follow = follow(true, false, false, false);
        let crest = c + Vec2::new(2.0, 0.0);
        p.controllers = vec![Controller {
            size: Some(Influence::new(30.0, 2.0)),
            ..point(1, crest)
        }];
        // Champ : 2 mm sous le point, base au-delà de 30 mm.
        {
            let field = Field::new(&p.controllers);
            let ctl = modulate::Controls::of(&p.engraving.layers[0], &field);
            use generate::Modulation;
            assert_eq!(ctl.amplitude(0.0, crest), 2.0);
            assert_eq!(ctl.amplitude(0.0, crest + Vec2::new(30.0, 0.0)), 0.0);
            assert_eq!(ctl.amplitude(0.0, crest + Vec2::new(0.0, 45.0)), 0.0);
        }
        let (strokes, issues) = compute(&p);
        assert!(
            issues.iter().all(|i| !i.code.starts_with("engraving.")),
            "{issues:?}"
        );
        // Ligne 0 : sommet le plus proche de la crête, à 2 mm (à la flèche
        // près).
        let line0: Vec<&Stroke> = strokes
            .iter()
            .filter(|s| s.points.iter().any(|q| q.distance(crest) < 3.0))
            .collect();
        assert_eq!(line0.len(), 1);
        let top = line0[0]
            .points
            .iter()
            .filter(|q| (q.x - crest.x).abs() < 0.3)
            .map(|q| q.y - c.y)
            .fold(0.0, f64::max);
        assert!((top - 2.0).abs() < 0.01, "{top}");
        // Au-delà de 30 mm du point : traits droits (amplitude 0).
        for s in &strokes {
            for q in &s.points {
                if q.distance(crest) > 30.0 + 2.5 {
                    let k = ((q.y - c.y) / 5.0).round();
                    assert!((q.y - c.y - 5.0 * k).abs() < 1e-9, "{q:?}");
                }
            }
        }
    }

    #[test]
    fn a_black_to_white_gradient_decreases_the_amplitude_monotonically() {
        let c = Vec2::new(100.0, 75.0);
        let mut p = plate_with(waves(1.0, 0.0, 0.0), EngraveMask::Zone);
        p.plate.zone = crate::project::Zone::Plate;
        p.engraving.layers[0].follow = follow(true, false, false, false);
        p.controllers = vec![Controller {
            size: Some(Influence::new(1.0, 0.4)),
            ..gradient(1, Vec2::new(20.0, 20.0), 160.0, 110.0)
        }];
        let (strokes, issues) = compute(&p);
        assert!(
            issues.iter().all(|i| !i.code.starts_with("engraving.")),
            "{issues:?}"
        );
        // Ligne 0 (y = centre) : amplitude des crêtes successives, de
        // gauche à droite dans l'image.
        let mut pts: Vec<Vec2> = strokes
            .iter()
            .filter(|s| s.points.iter().all(|q| (q.y - c.y).abs() < 0.45))
            .flat_map(|s| s.points.clone())
            .filter(|q| q.x > 25.0 && q.x < 175.0)
            .collect();
        pts.sort_by(|a, b| a.x.total_cmp(&b.x));
        // Une crête par longueur d'onde (8 mm).
        let mut crests: Vec<f64> = Vec::new();
        let mut x0 = 26.0;
        while x0 + 8.0 < 175.0 {
            let a = pts
                .iter()
                .filter(|q| q.x >= x0 && q.x < x0 + 8.0)
                .map(|q| (q.y - c.y).abs())
                .fold(0.0, f64::max);
            crests.push(a);
            x0 += 8.0;
        }
        assert!(crests.len() > 15);
        for w in crests.windows(2) {
            assert!(w[1] <= w[0] + 0.006, "{crests:?}");
        }
        assert!(
            crests[0] > 0.3 && *crests.last().unwrap() < 0.05,
            "{crests:?}"
        );
    }

    /// Calque très modulé : écart piloté de 0,5 à 3 mm, amplitude et phase
    /// pilotées par le même bruit.
    fn noisy(g: Generator, seed: u64) -> Project {
        let mut p = plate_with(g, dial_40());
        p.engraving.layers[0].follow = follow(true, true, true, false);
        p.controllers = vec![Controller {
            size: Some(Influence::new(1.0, 1.4)),
            spacing: Some(Influence::new(1.0, 3.0)),
            angle: Some(Influence::new(1.0, 180.0)),
            ..noise(1, seed)
        }];
        p
    }

    #[test]
    fn modulated_spacing_never_crosses_neighbouring_strokes() {
        let mut bounded = 0;
        for seed in 0..20u64 {
            let mut p = noisy(waves(0.5, 0.3, 15.0), seed);
            // Lignes voisines déphasées de 120° : sans borne, elles se
            // croiseraient partout où l'amplitude dépasse le quart de l'écart.
            if let Generator::Waves(w) = &mut p.engraving.layers[0].generator {
                w.phase = 120.0;
            }
            let (strokes, issues) = compute(&p);
            assert!(errors_of(&issues).is_empty(), "{seed} {issues:?}");
            assert!(strokes.len() > 20);
            assert_eq!(crossings_of(&strokes), vec![], "graine {seed}");
            if issues
                .iter()
                .any(|i| i.code == "engraving.amplitude_bounded")
            {
                bounded += 1;
            }
        }
        // L'amplitude de 1,4 mm dépasse la moitié de l'écart : bornée.
        assert!(bounded >= 15, "{bounded}");
    }

    #[test]
    fn modulated_rings_never_cross_either() {
        for seed in 0..6u64 {
            let g = Generator::Rosette(Rosette {
                lobes: 18,
                radius: 1.0,
                spacing: 0.5,
                amplitude: 0.3,
                phase: 7.0,
                ..Rosette::default()
            });
            let (strokes, issues) = compute(&noisy(g, seed));
            assert!(errors_of(&issues).is_empty(), "{seed} {issues:?}");
            assert!(strokes.len() > 5);
            assert_eq!(crossings_of(&strokes), vec![], "graine {seed}");
        }
        // Grain d'orge : les deux familles se croisent par construction,
        // chacune reste ordonnée.
        let g = Generator::Barleycorn(Barleycorn {
            spacing: 0.6,
            amplitude: 0.25,
            ..Barleycorn::default()
        });
        let p = noisy(g, 3);
        let (strokes, _) = compute(&p);
        let field = Field::new(&p.controllers);
        let base = region::mask(&p.engraving.layers[0].mask, &p.plate);
        let frame = generate::GenFrame::of(&base, &p.engraving.layers[0].mask, None).unwrap();
        let ctl = modulate::Controls::of(&p.engraving.layers[0], &field);
        let fam =
            modulate::families(&p.engraving.layers[0].generator, &frame, 0.005, 0.1, &ctl).unwrap();
        let half = fam.lines.len() / 2;
        for part in [&fam.lines[..half], &fam.lines[half..]] {
            assert!(near::crossings(part, 0.0, &|_| true).is_empty());
        }
        assert!(!strokes.is_empty());
    }

    #[test]
    fn bounded_amplitude_is_reported_with_its_count() {
        // Lignes voisines déphasées de 90° : une amplitude de 2 mm pour un
        // écart de 1 mm les ferait se croiser.
        let mut p = plate_with(
            Generator::Waves(Waves {
                phase: 90.0,
                ..match waves(1.0, 0.0, 0.0) {
                    Generator::Waves(w) => w,
                    _ => unreachable!(),
                }
            }),
            dial_40(),
        );
        p.engraving.layers[0].follow = follow(true, false, false, false);
        p.controllers = vec![Controller {
            size: Some(Influence::new(10.0, 2.0)),
            ..point(1, Vec2::new(100.0, 75.0))
        }];
        let (strokes, issues) = compute(&p);
        let w = issues
            .iter()
            .find(|i| i.code == "engraving.amplitude_bounded")
            .expect("borne signalée");
        assert_eq!(w.severity, Severity::Warning);
        assert_eq!(w.field.as_deref(), Some("engraving.1.follow"));
        assert!(w.count.unwrap() > 10);
        assert_eq!(crossings_of(&strokes), vec![]);
    }

    #[test]
    fn without_controllers_the_geometry_is_unchanged() {
        for g in [
            waves(1.0, 0.5, 10.0),
            Generator::Rosette(Rosette::default()),
            Generator::Sunburst(Sunburst::default()),
            Generator::Hobnail(Hobnail::default()),
        ] {
            let plain = plate_with(g.clone(), dial_40());
            let mut followed = plain.clone();
            followed.engraving.layers[0].follow = follow(true, true, true, true);
            followed.engraving.layers[0].blend = Some(g.clone());
            let want = fingerprint(&compute(&plain).0);
            assert_eq!(fingerprint(&compute(&followed).0), want, "{}", g.kind());
            // Contrôleurs d'autres canaux que ceux suivis (ils changent les
            // perforations, donc les traits qui les évitent) : sans effet sur
            // la modulation.
            let mut plain = plain.clone();
            plain.controllers = Project::example().controllers;
            followed.engraving.layers[0].follow = follow(false, true, false, false);
            followed.controllers = Project::example().controllers;
            assert_eq!(
                fingerprint(&compute(&followed).0),
                fingerprint(&compute(&plain).0),
                "{}",
                g.kind()
            );
        }
    }

    #[test]
    fn morphing_blends_two_wave_families() {
        // Dans le cercle rempli (cible 1), l'ondulation du second
        // générateur ; loin du cercle, celle du calque.
        let c = Vec2::new(100.0, 75.0);
        let mut p = plate_with(waves(2.0, 0.0, 0.0), EngraveMask::Zone);
        p.plate.zone = crate::project::Zone::Plate;
        p.engraving.layers[0].follow = follow(false, false, false, true);
        p.engraving.layers[0].blend = Some(Generator::Waves(Waves {
            spacing: 9.0,
            amplitude: 0.6,
            wavelength: 5.0,
            phase: 0.0,
            angle: 70.0,
            distortion: None,
        }));
        p.controllers = vec![Controller {
            fill: true,
            morph: Some(Influence {
                hard_edge: true,
                ..Influence::new(0.5, 1.0)
            }),
            ..Controller::new(
                1,
                Geometry::Circle {
                    center: c,
                    radius: 20.0,
                },
            )
        }];
        let (strokes, issues) = compute(&p);
        assert!(errors_of(&issues).is_empty(), "{issues:?}");
        // Le canal Forme sert à la gravure : pas d'avertissement de forme
        // cible manquante.
        assert!(issues
            .iter()
            .all(|i| i.code != "shape.morph_without_target"));
        let mut inside = 0;
        for s in &strokes {
            for q in &s.points {
                let k = ((q.y - c.y) / 2.0).round();
                let u = q.y - c.y - 2.0 * k;
                if q.distance(c) < 18.0 {
                    // y = k·d + 0,6·sin(360·x / 5) (angle et écart du calque).
                    let want = 0.6 * crate::trig::cos_sin_deg(360.0 * (q.x - c.x) / 5.0).1;
                    assert!((u - want).abs() < 0.01, "{q:?} {u} {want}");
                    inside += 1;
                } else if q.distance(c) > 22.0 {
                    assert!(u.abs() < 1e-9, "{q:?}");
                }
            }
        }
        assert!(inside > 50);
    }

    #[test]
    fn blend_errors_and_ignored_channels_are_reported() {
        let mut p = plate_with(waves(1.0, 0.3, 0.0), dial_40());
        p.engraving.layers[0].follow = follow(false, false, false, true);
        let f = Pipeline::new().compute(&p).issues.clone();
        assert!(f.iter().any(|i| i.code == "engraving.blend_missing"
            && i.field.as_deref() == Some("engraving.1.blend")));
        p.engraving.layers[0].blend = Some(Generator::Rosette(Rosette::default()));
        let f = Pipeline::new().compute(&p).issues.clone();
        assert!(f.iter().any(|i| i.code == "engraving.blend_incompatible"));
        p.engraving.layers[0].blend = Some(waves(1.0, -0.3, 0.0));
        let f = Pipeline::new().compute(&p).issues.clone();
        assert!(f.iter().any(|i| i.code == "value.must_be_non_negative"
            && i.field.as_deref() == Some("engraving.1.blend.amplitude")));
        // Morphing non suivi : le second générateur n'est pas contrôlé.
        p.engraving.layers[0].follow.morph = false;
        assert!(errors(&Pipeline::new().compute(&p)).is_empty());
        // Soleil : pas d'écart, pas de mélange.
        let mut s = plate_with(Generator::Sunburst(Sunburst::default()), dial_40());
        s.engraving.layers[0].follow = follow(false, true, false, true);
        let f = Pipeline::new().compute(&s).issues.clone();
        let ignored: Vec<_> = f
            .iter()
            .filter(|i| i.code == "engraving.follow_ignored")
            .map(|i| i.field.clone().unwrap())
            .collect();
        assert_eq!(
            ignored,
            ["engraving.1.follow.spacing", "engraving.1.follow.morph"]
        );
        // Écart piloté qui s'annule (cible symétrique) : erreur du calque.
        let mut q = plate_with(waves(1.0, 0.3, 0.0), dial_40());
        q.engraving.layers[0].follow = follow(false, true, false, false);
        q.controllers = vec![Controller {
            spacing: Some(Influence {
                symmetric: true,
                ..Influence::new(10.0, 3.0)
            }),
            ..point(1, Vec2::new(100.0, 75.0))
        }];
        let f = Pipeline::new().compute(&q).issues.clone();
        assert!(f.iter().any(|i| i.code == "engraving.spacing_not_positive"
            && i.field.as_deref() == Some("engraving.1.follow.spacing")));
    }

    #[test]
    fn sunburst_spirals_and_spirograph_follow_size_and_angle() {
        for g in [
            Generator::Sunburst(Sunburst {
                amplitude: 0.0,
                ..Sunburst::default()
            }),
            Generator::Spirals(crate::project::Spirals::default()),
            Generator::Spirograph(Spirograph::default()),
        ] {
            let plain = plate_with(g.clone(), dial_40());
            let mut p = plain.clone();
            p.engraving.layers[0].follow = follow(true, false, true, false);
            p.controllers = vec![Controller {
                size: Some(Influence::new(15.0, 0.4)),
                angle: Some(Influence::new(15.0, 90.0)),
                ..point(1, Vec2::new(105.0, 75.0))
            }];
            let (strokes, issues) = compute(&p);
            assert!(errors_of(&issues).is_empty(), "{} {issues:?}", g.kind());
            assert_ne!(
                fingerprint(&strokes),
                fingerprint(&compute(&plain).0),
                "{}",
                g.kind()
            );
        }
    }

    #[test]
    fn a_following_layer_recomputes_when_a_controller_moves() {
        let mut p = plate_with(waves(1.0, 0.0, 0.0), dial_40());
        p.engraving.layers[0].follow = follow(true, false, false, false);
        p.controllers = vec![Controller {
            size: Some(Influence::new(10.0, 0.3)),
            ..point(1, Vec2::new(100.0, 75.0))
        }];
        let mut pl = Pipeline::new();
        let a = fingerprint(&pl.compute(&p).engraving.strokes);
        let mut q = p.clone();
        q.controllers[0].geometry = Geometry::Point {
            at: Vec2::new(104.0, 75.0),
        };
        let b = fingerprint(&pl.compute(&q).engraving.strokes);
        assert!(pl.engraved_run);
        assert_ne!(a, b);
        // Même projet : cache.
        pl.compute(&q);
        assert!(!pl.engraved_run);
    }

    #[test]
    fn follow_and_blend_roundtrip_and_are_omitted_by_default() {
        let p = plate_with(waves(1.0, 0.3, 0.0), dial_40());
        let json = p.to_json();
        assert!(
            !json.contains("follow") && !json.contains("blend"),
            "{json}"
        );
        let mut q = p.clone();
        q.engraving.layers[0].follow = follow(true, false, true, false);
        q.engraving.layers[0].blend = Some(Generator::Hobnail(Hobnail::default()));
        let json = q.to_json();
        assert!(
            json.contains(r#""follow":{"size":true,"angle":true}"#),
            "{json}"
        );
        assert_eq!(Project::from_json(&json).unwrap(), q);
    }

    #[test]
    fn portrait_preset_sets_tight_waves_on_the_image() {
        let mut p = plate_with(waves(1.0, 0.3, 0.0), EngraveMask::Zone);
        p.plate.zone = crate::project::Zone::Plate;
        p.controllers = vec![
            Controller {
                size: Some(Influence::new(20.0, 3.0)),
                ..point(1, Vec2::new(10.0, 10.0))
            },
            gradient(2, Vec2::new(40.0, 25.0), 120.0, 100.0),
        ];
        assert_eq!(presets::portrait_image(&p, None), Some(2));
        assert_eq!(presets::portrait_image(&p, Some(1)), None);
        assert_eq!(
            presets::portrait(&mut p.clone(), 9, 2),
            Err("engraving.unknown_layer")
        );
        assert_eq!(
            presets::portrait(&mut p.clone(), 1, 1),
            Err("engraving.portrait_without_image")
        );
        presets::portrait(&mut p, 1, 2).unwrap();
        let l = &p.engraving.layers[0];
        assert!(l.follow == follow(true, false, false, false));
        let Generator::Waves(w) = &l.generator else {
            panic!()
        };
        assert_eq!((w.spacing, w.amplitude, w.wavelength), (1.0, 0.0, 2.5));
        let inf = p.controllers[1].size.as_ref().unwrap();
        assert_eq!(
            (inf.target, inf.contrast),
            (0.42, presets::PORTRAIT_CONTRAST)
        );
        let (strokes, issues) = compute(&p);
        assert!(errors_of(&issues).is_empty(), "{issues:?}");
        assert!(
            issues
                .iter()
                .all(|i| i.code != "engraving.amplitude_bounded"),
            "{issues:?}"
        );
        assert_eq!(crossings_of(&strokes), vec![]);
    }

    fn errors_of(issues: &[crate::issue::Issue]) -> Vec<String> {
        issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .map(|i| format!("{} {:?}", i.code, i.field))
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Plaque sans perforation (R-038)

mod no_perforation {
    use super::*;
    use crate::project::{Grid, Layout, Zone};

    /// Plaque par défaut perforée à gauche (zone rectangulaire), un cadran
    /// guilloché à droite hors des perforations, un trou de fixation.
    fn dial_plate() -> Project {
        let mut p = Project::default();
        p.plate.zone = Zone::Rectangle {
            center: Vec2::new(55.0, 75.0),
            width: 90.0,
            height: 130.0,
            corner: 0.0,
        };
        p.features = vec![Feature {
            id: 1,
            shape: FeatureShape::Circle {
                center: Vec2::new(190.0, 140.0),
                diameter: 4.0,
            },
            cut: true,
            clearance: 2.0,
        }];
        let mask = EngraveMask::Dial {
            center: Vec2::new(150.0, 75.0),
            outer: 35.0,
            inner: 8.0,
        };
        let mut l = layer(1, Generator::default(), mask);
        let preset = presets::PRESETS
            .iter()
            .find(|x| x.id == "hour_rosette")
            .unwrap();
        l.generator = preset.generator(&l, &p.plate);
        p.engraving.layers.push(l);
        p
    }

    fn entity_layers(dxf: &str) -> Vec<String> {
        let lines: Vec<&str> = dxf.lines().collect();
        let pairs: Vec<(u16, &str)> = lines
            .chunks(2)
            .map(|c| (c[0].trim().parse().unwrap(), c[1]))
            .collect();
        let start = pairs.iter().position(|p| *p == (2, "ENTITIES")).unwrap();
        pairs[start..]
            .windows(2)
            .filter(|w| w[0].0 == 0 && matches!(w[0].1, "POLYLINE" | "CIRCLE" | "LWPOLYLINE"))
            .map(|w| w[1].1.to_string())
            .collect()
    }

    #[test]
    fn engraving_is_kept_and_holes_come_back_unchanged() {
        let p = dial_plate();
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(f.issues.is_empty(), "{:?}", f.issues);
        let holes = f.holes.len();
        assert!(holes > 100);
        let holes_fp = f.fingerprint();
        let engraved_fp = fingerprint(&f.engraving.strokes);
        assert!(f.engraving.strokes.len() > 20);

        let off = Project {
            perforate: false,
            ..p.clone()
        };
        let f = pl.compute(&off);
        assert_eq!(f.holes.len(), 0);
        assert!(f.cuts.is_empty() && f.cut_contours.is_empty());
        assert_eq!(f.stats, crate::pipeline::Stats::default());
        assert_eq!(f.metrics.open_ratio, 0.0);
        assert!(f.metrics.open_area.is_sign_positive(), "pas de −0 affiché");
        // Aucun message : ni « aucune perforation », ni autre.
        assert!(f.issues.is_empty(), "{:?}", f.issues);
        // Gravure identique, au micron.
        assert_eq!(fingerprint(&f.engraving.strokes), engraved_fp);

        // Réglages de perforation hors domaine : ni contrôlés ni calculés.
        let mut broken = off.clone();
        broken.layout = Layout::Grid(Grid {
            pitch_x: 0.0,
            ..Grid::default()
        });
        broken.shape.size = -1.0;
        let f = pl.compute(&broken);
        assert!(f.issues.is_empty(), "{:?}", f.issues);
        assert_eq!(fingerprint(&f.engraving.strokes), engraved_fp);

        // Recocher : la même géométrie, même pipeline et pipeline neuf.
        let f = pl.compute(&p);
        assert_eq!((f.holes.len(), f.fingerprint()), (holes, holes_fp.clone()));
        let mut fresh = Pipeline::new();
        assert_eq!(fresh.compute(&p).fingerprint(), holes_fp);
    }

    #[test]
    fn exports_keep_the_outline_the_mounting_holes_and_the_engraving() {
        let p = Project {
            perforate: false,
            ..dial_plate()
        };
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let n = f.engraving.strokes.len();
        assert!(n > 20);
        let out = dxf::dxf(&Drawing::new(&p, &f));
        let layers = entity_layers(&out);
        assert_eq!(layers.iter().filter(|l| *l == "ENGRAVE").count(), n);
        assert_eq!(layers.iter().filter(|l| *l == "CUT_OUTER").count(), 1);
        // Seul le trou de fixation sur CUT_INNER.
        assert_eq!(layers.iter().filter(|l| *l == "CUT_INNER").count(), 1);
        // SVG : gravure, contour, un seul contour intérieur.
        let s = svg::svg(&Drawing::new(&p, &f));
        assert!(s.contains(r#"<g id="engrave""#) && s.contains(r#"<g id="cut-outer""#));
        assert_eq!(Drawing::new(&p, &f).inner_contours().len(), 1);
        // Gravure seule : inchangée.
        let only = dxf::dxf_engraving(&Drawing::new(&p, &f));
        assert!(!only.contains("CUT_"));
        // STEP : une plaque pleine, percée du seul trou de fixation.
        let step = crate::export::step::step_file(&p, &f, "2026-12-01T00:00:00").unwrap();
        assert_eq!(step.matches("MANIFOLD_SOLID_BREP").count(), 1);
        // Le projet embarqué garde le réglage.
        let back = crate::export::project_from_svg(&s).unwrap().unwrap();
        assert!(!back.perforate);
    }

    #[test]
    fn the_field_is_written_only_when_perforations_are_off() {
        let p = dial_plate();
        assert!(!p.to_json().contains("perforate"));
        let off = Project {
            perforate: false,
            ..p
        };
        let json = off.to_json();
        assert!(json.contains(r#""perforate":false"#), "{json}");
        let back = Project::from_json(&json).unwrap();
        assert_eq!(back, off);
    }

    #[test]
    fn the_solver_is_refused() {
        let p = Project {
            perforate: false,
            ..Project::example()
        };
        assert_eq!(
            crate::solve::solve_open_ratio(&p, 30.0, crate::solve::SolveParam::Size).err(),
            Some("solve.no_perforation")
        );
    }

    #[test]
    fn the_zone_mask_is_unchanged() {
        // Masque « Zone utile » : plaque moins la marge ∩ zone perforée,
        // avec ou sans perforations (seuls les traits autour des trous
        // changent).
        let mut p = dial_plate();
        p.engraving.layers[0].mask = EngraveMask::Zone;
        p.engraving.layers[0].generator = waves(1.0, 0.0, 0.0);
        p.perforate = false;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(f.issues.is_empty(), "{:?}", f.issues);
        let area = p.plate.perforable();
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for q in f.engraving.strokes.iter().flat_map(|s| &s.points) {
            lo = lo.min(q.x);
            hi = hi.max(q.x);
            assert!(area.iter().any(|c| point_in_polygon(*q, c) || {
                let n = c.len();
                (0..n).any(|i| crate::geom::dist_point_segment(*q, c[i], c[(i + 1) % n]) < 1e-6)
            }));
        }
        // Traits pleins d'un bord à l'autre de la zone (10 à 100 mm).
        assert!(
            (lo - 10.0).abs() < 0.01 && (hi - 100.0).abs() < 0.01,
            "{lo} {hi}"
        );
    }
}

// ---------------------------------------------------------------------------
// Vagues distordues (R-050) et Truchet gravé (R-051)

mod distorted_and_truchet {
    use super::*;
    use crate::field::Field;
    use crate::project::{
        Controller, Distortion, EngraveTruchet, Follow, Geometry, Influence, Raster,
        TruchetSymmetry, TruchetTile,
    };

    /// Plaque de `w` × `h` mm sans perforation, un calque sur la zone utile.
    fn bare(w: f64, h: f64, g: Generator) -> Project {
        let mut p = plate_with(g, EngraveMask::Zone);
        p.plate.width = w;
        p.plate.height = h;
        p.perforate = false;
        p
    }

    fn compute(p: &Project) -> crate::pipeline::Frame<'static> {
        // Pipeline propre à chaque appel (le cadre emprunte la pipeline).
        let pl = Box::leak(Box::new(Pipeline::new()));
        pl.compute(p)
    }

    fn errors_of(issues: &[crate::issue::Issue]) -> Vec<String> {
        issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .map(|i| format!("{} {:?}", i.code, i.field))
            .collect()
    }

    fn crossings_of(strokes: &[Stroke]) -> Vec<(u32, u32)> {
        let lines: Vec<Polyline> = strokes
            .iter()
            .map(|s| Polyline {
                points: s.points.clone(),
                closed: s.closed,
            })
            .collect();
        near::crossings(&lines, 0.0, &|_| true)
    }

    fn distorted(spacing: f64, amplitude: f64, phase: f64, d: Distortion) -> Generator {
        Generator::Waves(Waves {
            spacing,
            amplitude,
            wavelength: 6.0,
            phase,
            angle: 15.0,
            distortion: Some(d),
        })
    }

    #[test]
    fn zero_intensity_is_the_plain_waves_to_the_micron() {
        // Empreinte figée de `example_waves` (R-034).
        let mut g = waves(1.2, 0.4, 20.0);
        if let Generator::Waves(w) = &mut g {
            w.distortion = Some(Distortion {
                intensity: 0.0,
                ..Distortion::default()
            });
        }
        let p = example(g, EngraveMask::Zone);
        assert_eq!(
            fingerprint(&compute(&p).engraving.strokes),
            "0109f409407a741b"
        );
        // Absente : rien n'est écrit dans le fichier.
        let plain = example(waves(1.2, 0.4, 20.0), EngraveMask::Zone);
        assert!(!plain.to_json().contains("distortion"));
        let json = p.to_json();
        assert!(json.contains("\"distortion\""));
        assert_eq!(Project::from_json(&json).unwrap(), p);
    }

    #[test]
    fn strong_distortion_never_crosses_neighbouring_lines_on_twenty_seeds() {
        let mut bounded = 0;
        for seed in 0..20u64 {
            // Écart 1 mm, déplacement jusqu'à 12 mm sur des ondulations de
            // 20 mm, quatre octaves, plus une sinusoïde déphasée de 90° d'une
            // ligne à l'autre : sans mise en ordre, les lignes se
            // croiseraient partout.
            let g = distorted(
                1.0,
                0.8,
                90.0,
                Distortion {
                    intensity: 12.0,
                    scale: 20.0,
                    octaves: 4,
                    seed,
                },
            );
            let p = bare(70.0, 50.0, g);
            let f = compute(&p);
            assert!(errors_of(&f.issues).is_empty(), "{seed} {:?}", f.issues);
            assert!(f.engraving.strokes.len() > 30);
            assert_eq!(crossings_of(&f.engraving.strokes), vec![], "graine {seed}");
            assert!(
                f.issues
                    .iter()
                    .all(|i| i.code != "engraving.strokes_too_close"),
                "graine {seed} : {:?}",
                f.issues
            );
            if let Some(w) = f
                .issues
                .iter()
                .find(|i| i.code == "engraving.amplitude_bounded")
            {
                assert_eq!(w.severity, Severity::Info);
                assert_eq!(w.field.as_deref(), Some("engraving.1.distortion.intensity"));
                assert!(w.count.unwrap() > 0);
                bounded += 1;
            }
        }
        assert_eq!(bounded, 20);
    }

    #[test]
    fn neighbouring_lines_keep_the_tool_apart_in_every_column() {
        // Directement sur les familles : dans chaque colonne, deux lignes
        // voisines restent à l'outil (0,3 mm) au moins.
        let g = distorted(
            0.8,
            0.0,
            0.0,
            Distortion {
                intensity: 10.0,
                scale: 15.0,
                octaves: 3,
                seed: 4,
            },
        );
        let p = bare(60.0, 40.0, g.clone());
        let base = region::mask(&EngraveMask::Zone, &p.plate);
        let frame = generate::GenFrame::of(&base, &EngraveMask::Zone, None).unwrap();
        let fam = modulate::families(&g, &frame, 0.005, 0.3, &modulate::Controls::none()).unwrap();
        assert!(fam.bounded > 0);
        let (c, s) = crate::trig::cos_sin_deg(15.0);
        let local = |q: Vec2| {
            let d = q - frame.center;
            Vec2::new(d.x * c + d.y * s, -d.x * s + d.y * c)
        };
        for w in fam.lines.windows(2) {
            for (a, b) in w[0].points.iter().zip(&w[1].points) {
                let (a, b) = (local(*a), local(*b));
                assert!((a.x - b.x).abs() < 1e-9);
                assert!(b.y - a.y >= 0.3 - 1e-9, "{}", b.y - a.y);
            }
        }
    }

    #[test]
    fn same_seed_same_lines_other_seed_other_lines() {
        let d = |seed| Distortion {
            intensity: 6.0,
            scale: 25.0,
            octaves: 2,
            seed,
        };
        let a = fingerprint(
            &compute(&bare(80.0, 60.0, distorted(1.2, 0.3, 0.0, d(7))))
                .engraving
                .strokes,
        );
        let b = fingerprint(
            &compute(&bare(80.0, 60.0, distorted(1.2, 0.3, 0.0, d(7))))
                .engraving
                .strokes,
        );
        let c = fingerprint(
            &compute(&bare(80.0, 60.0, distorted(1.2, 0.3, 0.0, d(8))))
                .engraving
                .strokes,
        );
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn distortion_presets_engrave_a_bare_plate_cleanly() {
        for id in ["contour_lines", "fabric", "dunes"] {
            let mut p = bare(200.0, 150.0, Generator::default());
            p.engraving.layers[0].generator = presets::find(id)
                .unwrap()
                .generator(&p.engraving.layers[0], &p.plate);
            let Generator::Waves(w) = &p.engraving.layers[0].generator else {
                panic!("{id}")
            };
            assert!(w.distortion.as_ref().unwrap().intensity > 0.0);
            let f = compute(&p);
            assert!(errors_of(&f.issues).is_empty(), "{id} {:?}", f.issues);
            assert!(
                f.issues
                    .iter()
                    .all(|i| i.code != "engraving.strokes_too_close"),
                "{id}"
            );
            assert_eq!(crossings_of(&f.engraving.strokes), vec![], "{id}");
            assert!(f.engraving.strokes.len() > 50, "{id}");
        }
    }

    #[test]
    fn distortion_adds_to_controllers_and_feeds_path_holes() {
        // R-035 : amplitude pilotée par un bruit, plus la distorsion.
        let mut p = bare(
            70.0,
            50.0,
            distorted(
                1.0,
                0.2,
                30.0,
                Distortion {
                    intensity: 5.0,
                    scale: 18.0,
                    octaves: 2,
                    seed: 2,
                },
            ),
        );
        p.engraving.layers[0].follow = Follow {
            size: true,
            ..Follow::default()
        };
        p.controllers = vec![Controller {
            size: Some(Influence::new(1.0, 1.5)),
            ..Controller::new(
                1,
                Geometry::Noise {
                    scale: 12.0,
                    octaves: 2,
                    seed: 3,
                    offset: Vec2::ZERO,
                },
            )
        }];
        let f = compute(&p);
        assert!(errors_of(&f.issues).is_empty(), "{:?}", f.issues);
        assert_eq!(crossings_of(&f.engraving.strokes), vec![]);
        // R-036 : un Chemin qui suit ce calque reçoit ses courbes.
        let src = crate::project::PathSource::Layer { layer: 1 };
        let curves =
            source::curves(&p.engraving.layers[0], &src, &p.plate, &p.controllers).unwrap();
        assert!(curves.len() > 20);
    }

    #[test]
    fn line_count_follows_the_mask() {
        // Zone utile 100 × 60 mm (marge 0), lignes horizontales tous les
        // 2 mm autour du centre : de −30 à 30 mm, 31 lignes.
        let mut p = bare(100.0, 60.0, waves(2.0, 0.5, 0.0));
        p.plate.margin = 0.0;
        assert_eq!(line_count(&p.engraving.layers[0], &p.plate), Some(31));
        // Verticales : de −50 à 50 mm, 51 lignes.
        p.engraving.layers[0].generator = waves(2.0, 0.5, 90.0);
        assert_eq!(line_count(&p.engraving.layers[0], &p.plate), Some(51));
        // Cadran de 20,5 mm de rayon : de −20 à 20 mm, 21 lignes.
        p.engraving.layers[0].mask = EngraveMask::Dial {
            center: Vec2::new(50.0, 30.0),
            outer: 20.5,
            inner: 0.0,
        };
        assert_eq!(line_count(&p.engraving.layers[0], &p.plate), Some(21));
        p.engraving.layers[0].generator = Generator::Truchet(EngraveTruchet::default());
        assert_eq!(line_count(&p.engraving.layers[0], &p.plate), None);
    }

    #[test]
    fn out_of_range_distortion_and_truchet_values_are_errors() {
        let check = |g: Generator, want: &[&str]| {
            let p = bare(60.0, 40.0, g);
            let f = compute(&p);
            let mut got: Vec<String> = f
                .issues
                .iter()
                .filter(|i| i.severity == Severity::Error)
                .map(|i| i.field.clone().unwrap_or_default())
                .collect();
            got.sort();
            assert_eq!(got, want);
        };
        check(
            distorted(
                1.0,
                0.0,
                0.0,
                Distortion {
                    intensity: -1.0,
                    scale: 0.0,
                    octaves: 5,
                    seed: 1,
                },
            ),
            &[
                "engraving.1.distortion.intensity",
                "engraving.1.distortion.octaves",
                "engraving.1.distortion.scale",
            ],
        );
        check(
            Generator::Truchet(EngraveTruchet {
                side: 0.0,
                proportion: 1.5,
                ..EngraveTruchet::default()
            }),
            &["engraving.1.proportion", "engraving.1.side"],
        );
    }

    // --- Truchet gravé (R-051)

    fn truchet(side: f64, proportion: f64, seed: u64) -> Generator {
        Generator::Truchet(EngraveTruchet {
            tile: TruchetTile::Arcs,
            side,
            proportion,
            seed,
            ..EngraveTruchet::default()
        })
    }

    #[test]
    fn truchet_engraves_continuous_strokes_and_is_deterministic() {
        let p = bare(100.0, 80.0, truchet(6.0, 0.5, 3));
        let f = compute(&p);
        assert!(f.issues.is_empty(), "{:?}", f.issues);
        let fp = fingerprint(&f.engraving.strokes);
        assert_eq!(fingerprint(&compute(&p).engraving.strokes), fp);
        assert!(f.engraving.strokes.iter().any(|s| s.closed));
        // Une autre graine, un autre labyrinthe.
        let q = bare(100.0, 80.0, truchet(6.0, 0.5, 4));
        assert_ne!(fingerprint(&compute(&q).engraving.strokes), fp);
        // Rien ne se croise ; aucun trait sous l'outil.
        assert_eq!(crossings_of(&f.engraving.strokes), vec![]);
        // Le format retrouve le générateur.
        let back = Project::from_json(&p.to_json()).unwrap();
        assert_eq!(back, p);
        assert!(!p.to_json().contains("symmetry"));
    }

    #[test]
    fn chaining_halves_the_travel_of_isolated_arcs() {
        let p = bare(200.0, 150.0, truchet(7.5, 0.5, 1));
        let f = compute(&p);
        let chained = f.engraving.metrics.travel;
        // Arcs isolés, dans l'ordre des tuiles (un trait par quart de
        // cercle), découpés et simplifiés comme les traits chaînés.
        let Generator::Truchet(t) = &p.engraving.layers[0].generator else {
            unreachable!()
        };
        let base = region::mask(&EngraveMask::Zone, &p.plate);
        let frame = generate::GenFrame::of(&base, &EngraveMask::Zone, None).unwrap();
        let l = truchet::Lattice::of(t, &frame).unwrap();
        let orient = truchet::orientations(t, &l, &generate::Unmodulated);
        let mut clipper = clip::Clipper::new(&base);
        let pieces: Vec<Stroke> = truchet::isolated(t, &l, &orient, 0.005)
            .iter()
            .flat_map(|a| clipper.clip(a))
            .map(|a| Stroke {
                points: simplify(&a, 0.005).points,
                closed: false,
                layer: 0,
            })
            .collect();
        let alone = order::travel(&pieces, START);
        let lifts = pieces.len();
        assert!(
            chained <= 0.5 * alone,
            "chaînés {chained:.0} mm, isolés {alone:.0} mm"
        );
        // Et bien moins de levées d'outil.
        assert!(
            f.engraving.metrics.strokes * 4 < lifts,
            "{} {lifts}",
            f.engraving.metrics.strokes
        );
    }

    #[test]
    fn the_morphing_channel_draws_a_two_tone_image_tile_by_tile() {
        // Image 2 × 1 px sur toute la plaque : noire à gauche (Forme 1 :
        // orientation B), blanche à droite (A).
        let mut p = bare(60.0, 40.0, truchet(5.0, 0.5, 9));
        p.plate.margin = 0.0;
        p.engraving.layers[0].follow = Follow {
            morph: true,
            ..Follow::default()
        };
        p.controllers = vec![Controller {
            morph: Some(Influence::new(1.0, 1.0)),
            ..Controller::new(
                1,
                Geometry::Image {
                    at: Vec2::ZERO,
                    width: 60.0,
                    height: 40.0,
                    raster: Raster {
                        width: 2,
                        height: 1,
                        luma: crate::raster::base64_encode(&[0, 255]),
                    },
                },
            )
        }];
        let f = compute(&p);
        assert!(errors_of(&f.issues).is_empty(), "{:?}", f.issues);
        assert!(f.issues.iter().all(|i| i.code != "engraving.blend_missing"));
        let Generator::Truchet(t) = &p.engraving.layers[0].generator else {
            unreachable!()
        };
        let field = Field::new(&p.controllers);
        let ctl = modulate::Controls::of(&p.engraving.layers[0], &field);
        let base = region::mask(&EngraveMask::Zone, &p.plate);
        let frame = generate::GenFrame::of(&base, &EngraveMask::Zone, None).unwrap();
        let l = truchet::Lattice::of(t, &frame).unwrap();
        let orient = truchet::orientations(t, &l, &ctl);
        let mut seen = [0, 0];
        for jj in 0..l.ny {
            for ii in 0..l.nx {
                let c = l.tile_center(l.i0 + ii as i32, l.j0 + jj as i32);
                if c.x < 0.0 || c.x > 60.0 || c.y < 0.0 || c.y > 40.0 || (c.x - 30.0).abs() < 2.6 {
                    continue;
                }
                let want = c.x < 30.0;
                assert_eq!(orient[jj * l.nx + ii], want, "tuile {ii} {jj} en {c:?}");
                seen[usize::from(want)] += 1;
            }
        }
        assert!(seen[0] > 10 && seen[1] > 10, "{seen:?}");
        // Le canal Taille n'est pas suivi : avertissement.
        let mut q = p.clone();
        q.engraving.layers[0].follow.size = true;
        let f = compute(&q);
        assert!(f
            .issues
            .iter()
            .any(|i| i.code == "engraving.follow_ignored"));
    }

    #[test]
    fn mirror_truchet_is_symmetric_on_the_plate() {
        let mut p = bare(
            80.0,
            60.0,
            Generator::Truchet(EngraveTruchet {
                side: 5.0,
                symmetry: TruchetSymmetry::Vertical,
                ..EngraveTruchet::default()
            }),
        );
        p.plate.margin = 0.0;
        let f = compute(&p);
        // Chaque point a son reflet autour de x = 40 mm (à 1 µm près).
        let pts: Vec<Vec2> = f
            .engraving
            .strokes
            .iter()
            .flat_map(|s| s.points.clone())
            .collect();
        let key = |q: Vec2| ((q.x * 1e3).round() as i64, (q.y * 1e3).round() as i64);
        let set: std::collections::HashSet<(i64, i64)> = pts.iter().map(|q| key(*q)).collect();
        let mut missing = 0;
        for q in &pts {
            let m = key(Vec2::new(80.0 - q.x, q.y));
            if !(-1..=1).any(|dx| (-1..=1).any(|dy| set.contains(&(m.0 + dx, m.1 + dy)))) {
                missing += 1;
            }
        }
        // Les points simplifiés ne tombent pas forcément en miroir ; les
        // nœuds (milieux des côtés) si.
        assert!(missing < pts.len() / 2, "{missing} / {}", pts.len());
    }

    #[test]
    fn truchet_arcs_are_exact_in_dxf_and_svg() {
        let p = bare(60.0, 40.0, truchet(6.0, 0.5, 2));
        let f = compute(&p);
        let d = Drawing::new(&p, &f);
        let out = dxf::dxf(&d);
        let ents = &out[out.find("ENTITIES").unwrap()..];
        let engrave_part = &ents[..ents.find("CUT_INNER\n").unwrap_or(ents.len())];
        let bulges = engrave_part.matches("\n 42\n").count();
        assert!(bulges > 30, "{bulges}");
        // Chaque arc retrouvé est un quart de cercle de 3 mm de rayon au
        // plus : bulge ≤ tan(100° / 4).
        for s in &f.engraving.strokes {
            for v in d.stroke_arcs(s).unwrap() {
                assert!(v.bulge.abs() <= 0.47, "{}", v.bulge);
            }
        }
        let s = svg::svg(&d);
        let g = &s[s.find("id=\"engrave\"").unwrap()..];
        let g = &g[..g.find("</g>\n  </g>").unwrap_or(g.len())];
        assert!(g.matches('A').count() > 30);
        assert!(g.contains("A3 3 0 0 "), "rayon de 3 mm");
        // Raccords en S compris : presque aucun segment droit (bords du
        // masque seulement).
        let (arcs, lines) = (g.matches('A').count(), g.matches('L').count());
        assert!(lines * 20 < arcs, "{lines} segments, {arcs} arcs");
        // Vagues : polylignes droites, comme avant.
        let w = bare(60.0, 40.0, waves(1.0, 0.3, 0.0));
        let fw = compute(&w);
        let dw = Drawing::new(&w, &fw);
        assert!(dw.stroke_arcs(&fw.engraving.strokes[0]).is_none());
    }

    // --- Truchet gravé : bord fermé (R-052)

    fn closed(side: f64, seed: u64, symmetry: TruchetSymmetry) -> EngraveTruchet {
        EngraveTruchet {
            side,
            seed,
            symmetry,
            closed_edge: true,
            ..EngraveTruchet::default()
        }
    }

    /// Distance d'un point au masque (0 dedans).
    fn outside(base: &[Vec<Vec2>], inside: &clip::Clipper, p: Vec2) -> f64 {
        if inside.contains(p) {
            return 0.0;
        }
        base.iter()
            .flat_map(|c| (0..c.len()).map(move |i| (c[i], c[(i + 1) % c.len()])))
            .map(|(a, b)| crate::geom::dist_point_segment(p, a, b))
            .fold(f64::INFINITY, f64::min)
    }

    /// Tous les traits fermés, et dans le masque (à 1 µm près).
    fn assert_closed_in_mask(p: &Project, what: &str) -> usize {
        let f = compute(p);
        assert!(errors_of(&f.issues).is_empty(), "{what} {:?}", f.issues);
        let strokes = &f.engraving.strokes;
        assert!(!strokes.is_empty(), "{what}");
        let open = strokes.iter().filter(|s| !s.closed).count();
        assert_eq!(open, 0, "{what} : {open} traits ouverts");
        let base = region::mask(&p.engraving.layers[0].mask, &p.plate);
        let inside = clip::Clipper::new(&base);
        for s in strokes {
            for q in &s.points {
                let d = outside(&base, &inside, *q);
                assert!(d <= 1e-6, "{what} : {q:?} à {d} mm hors du masque");
            }
        }
        strokes.len()
    }

    #[test]
    fn closed_edge_closes_every_curve_on_a_rectangle() {
        let syms = [
            TruchetSymmetry::None,
            TruchetSymmetry::Horizontal,
            TruchetSymmetry::Vertical,
            TruchetSymmetry::Both,
        ];
        std::thread::scope(|scope| {
            for sym in syms {
                scope.spawn(move || {
                    for seed in 1..=20 {
                        let mut t = closed(5.0, seed, sym);
                        t.angle = if seed % 5 == 0 { 30.0 } else { 0.0 };
                        let p = bare(90.0, 70.0, Generator::Truchet(t));
                        assert_closed_in_mask(&p, &format!("{sym:?} {seed}"));
                    }
                });
            }
        });
    }

    #[test]
    fn closed_edge_on_a_dial_and_a_drawn_curve_stays_in_the_mask() {
        let masks = [
            EngraveMask::Dial {
                center: Vec2::new(60.0, 45.0),
                outer: 38.0,
                inner: 0.0,
            },
            EngraveMask::Dial {
                center: Vec2::new(60.0, 45.0),
                outer: 40.0,
                inner: 12.0,
            },
            EngraveMask::Curve(crate::project::Curve {
                points: vec![
                    Vec2::new(10.0, 10.0),
                    Vec2::new(110.0, 15.0),
                    Vec2::new(70.0, 45.0),
                    Vec2::new(105.0, 80.0),
                    Vec2::new(15.0, 75.0),
                    Vec2::new(45.0, 45.0),
                ],
                closed: true,
                fillets: Vec::new(),
            }),
        ];
        for (k, mask) in masks.into_iter().enumerate() {
            for seed in 1..=6 {
                let mut t = closed(4.0, seed, TruchetSymmetry::None);
                t.angle = 15.0 * seed as f64;
                t.fit_mask = seed % 2 == 0;
                let mut p = bare(120.0, 90.0, Generator::Truchet(t));
                p.engraving.layers[0].mask = mask.clone();
                assert_closed_in_mask(&p, &format!("masque {k}, graine {seed}"));
            }
        }
    }

    #[test]
    fn closing_arcs_join_the_tile_arcs_and_export_as_exact_arcs() {
        let p = bare(
            60.0,
            45.0,
            Generator::Truchet(closed(6.0, 2, TruchetSymmetry::None)),
        );
        let f = compute(&p);
        // Continuité : aucun saut plus long qu'une corde d'arc (les
        // fermetures partent des nœuds mêmes des arcs de tuiles).
        let h = 3.0;
        for s in &f.engraving.strokes {
            assert!(s.closed);
            let n = s.points.len();
            for k in 0..n {
                let (a, b) = (s.points[k], s.points[(k + 1) % n]);
                assert!(a.distance(b) <= h * 1.6, "saut de {}", a.distance(b));
            }
        }
        // Chaque point (tuiles et fermetures) est sur un cercle de 3 mm
        // autour d'un sommet du réseau (origine au centre de la zone).
        let base = region::mask(&EngraveMask::Zone, &p.plate);
        let frame = generate::GenFrame::of(&base, &EngraveMask::Zone, None).unwrap();
        let o = frame.center;
        for q in f.engraving.strokes.iter().flat_map(|s| &s.points) {
            let d = *q - o;
            let near = (0..4)
                .map(|k| {
                    let c = Vec2::new(
                        ((d.x / 6.0).floor() + (k % 2) as f64) * 6.0,
                        ((d.y / 6.0).floor() + (k / 2) as f64) * 6.0,
                    );
                    (d.distance(c) - h).abs()
                })
                .fold(f64::INFINITY, f64::min);
            assert!(near < 1e-6, "{near}");
        }
        // Les raccords : chaque milieu de côté traversé l'est par un seul
        // trait, à 0,001 mm près (extrémités communes).
        let d = Drawing::new(&p, &f);
        let mut straight = 0;
        let mut arcs = 0;
        for s in &f.engraving.strokes {
            for v in d.stroke_arcs(s).unwrap() {
                if v.bulge == 0.0 {
                    straight += 1;
                } else {
                    arcs += 1;
                    assert!(v.bulge.abs() <= 0.47, "{}", v.bulge);
                }
            }
        }
        // Fermetures comprises, des arcs exacts (DXF : bulge).
        assert!(
            arcs > 50 && straight * 50 < arcs,
            "{arcs} arcs, {straight} segments"
        );
        let out = dxf::dxf(&d);
        let ents = &out[out.find("ENTITIES").unwrap()..];
        assert!(ents.matches("\n 42\n").count() >= arcs);
        let svg = svg::svg(&d);
        assert!(svg.contains("A3 3 0 0 "));
    }

    #[test]
    fn closing_points_meet_the_tile_arcs_to_the_micron() {
        // Bord fermé et réseau coupé (R-051) partagent les nœuds des tuiles
        // gardées : chaque nœud d'un trait fermé au bord du réseau gardé
        // est un point du trait, et deux traits ne se touchent jamais.
        let p = bare(
            50.0,
            40.0,
            Generator::Truchet(closed(5.0, 4, TruchetSymmetry::None)),
        );
        let f = compute(&p);
        assert_eq!(crossings_of(&f.engraving.strokes), vec![]);
        let pts: Vec<Vec2> = f
            .engraving
            .strokes
            .iter()
            .flat_map(|s| s.points.clone())
            .collect();
        // Milieux de côtés du réseau (origine au centre de la zone) : chacun
        // atteint par un trait l'est à 0,001 mm près, et une seule fois.
        let base = region::mask(&EngraveMask::Zone, &p.plate);
        let frame = generate::GenFrame::of(&base, &EngraveMask::Zone, None).unwrap();
        let o = frame.center;
        let mut seen = 0;
        for i in -6..6 {
            for j in -6..6 {
                for m in [
                    Vec2::new((i as f64 + 0.5) * 5.0, j as f64 * 5.0),
                    Vec2::new(i as f64 * 5.0, (j as f64 + 0.5) * 5.0),
                ] {
                    let q = o + m;
                    let hits = pts.iter().filter(|p| p.distance(q) <= 0.001).count();
                    assert!(hits <= 1, "{q:?}");
                    seen += hits;
                }
            }
        }
        // (la simplification retire une partie des nœuds)
        assert!(seen > 10, "{seen}");
    }

    #[test]
    fn fit_to_mask_uses_whole_tiles_and_reports_the_side_used() {
        // Zone de 88 × 68 mm (plaque 100 × 80, marge 6) ; consigne 6 mm :
        // 88 / 6 − 1 ≈ 13,7 → 14 tuiles, côté 88 / 15.
        let mut t = closed(6.0, 3, TruchetSymmetry::None);
        t.fit_mask = true;
        let p = bare(100.0, 80.0, Generator::Truchet(t));
        let fit = truchet_fit(&p.engraving.layers[0], &p.plate).unwrap();
        let s = 88.0 / 15.0;
        assert_eq!((fit.columns, fit.rows), (14, 10));
        assert!((fit.side - s).abs() < 1e-9, "{}", fit.side);
        let f = compute(&p);
        // Côté réel = celui des arcs (export) et des traits : chaque point
        // à s / 2 d'un sommet du réseau centré.
        let d = Drawing::new(&p, &f);
        assert!((d.truchet_radii[0].unwrap() - s / 2.0).abs() < 1e-12);
        let (mut lo, mut hi) = (Vec2::new(1e9, 1e9), Vec2::new(-1e9, -1e9));
        for q in f.engraving.strokes.iter().flat_map(|s| &s.points) {
            lo = Vec2::new(lo.x.min(q.x), lo.y.min(q.y));
            hi = Vec2::new(hi.x.max(q.x), hi.y.max(q.y));
            let dq = *q - Vec2::new(50.0, 40.0);
            let near = (0..4)
                .map(|k| {
                    let c = Vec2::new(
                        ((dq.x / s).floor() + (k % 2) as f64) * s,
                        ((dq.y / s).floor() + (k / 2) as f64) * s,
                    );
                    (dq.distance(c) - s / 2.0).abs()
                })
                .fold(f64::INFINITY, f64::min);
            assert!(near < 1e-6, "{near}");
        }
        // 14 tuiles entières et une demi-tuile de chaque côté : toute la
        // largeur ; en hauteur, 10 tuiles centrées.
        assert!(
            (lo.x - 6.0).abs() < 1e-6 && (hi.x - 94.0).abs() < 1e-6,
            "{lo:?} {hi:?}"
        );
        assert!((hi.y - lo.y - 11.0 * s).abs() < 1e-6, "{lo:?} {hi:?}");
        assert!(((lo.y + hi.y) / 2.0 - 40.0).abs() < 1e-6);
        // Sans ajustement : rien à signaler.
        let mut q = p.clone();
        if let Generator::Truchet(t) = &mut q.engraving.layers[0].generator {
            t.fit_mask = false;
        }
        assert!(truchet_fit(&q.engraving.layers[0], &q.plate).is_none());
        // Miroir gauche-droite : nombre pair de colonnes (88 / 6,5 − 1 ≈
        // 12,5 → 12), motif symétrique autour de x = 50.
        let mut t = closed(6.5, 3, TruchetSymmetry::Vertical);
        t.fit_mask = true;
        let p = bare(100.0, 80.0, Generator::Truchet(t));
        let fit = truchet_fit(&p.engraving.layers[0], &p.plate).unwrap();
        assert_eq!(fit.columns, 12);
        let f = compute(&p);
        let key = |q: Vec2| ((q.x * 1e3).round() as i64, (q.y * 1e3).round() as i64);
        let pts: Vec<Vec2> = f
            .engraving
            .strokes
            .iter()
            .flat_map(|s| s.points.clone())
            .collect();
        let set: std::collections::HashSet<(i64, i64)> = pts.iter().map(|q| key(*q)).collect();
        let missing = pts
            .iter()
            .filter(|q| {
                let m = key(Vec2::new(100.0 - q.x, q.y));
                !(-1..=1).any(|dx| (-1..=1).any(|dy| set.contains(&(m.0 + dx, m.1 + dy))))
            })
            .count();
        assert!(missing < pts.len() / 2, "{missing} / {}", pts.len());
    }

    #[test]
    fn closed_edge_is_written_only_when_set_and_old_layers_keep_their_strokes() {
        // Calque d'avant R-052 : ni bord fermé, ni ajustement ; traits de
        // R-051 (les empreintes des préréglages sans bord fermé sont figées
        // dans `unmodulated_engraving_is_unchanged_since_r034`).
        let p = bare(60.0, 40.0, truchet(6.0, 0.5, 2));
        let json = p.to_json();
        assert!(!json.contains("closed_edge") && !json.contains("fit_mask"));
        let back = Project::from_json(&json).unwrap();
        let Generator::Truchet(t) = &back.engraving.layers[0].generator else {
            unreachable!()
        };
        assert!(!t.closed_edge && !t.fit_mask);
        assert!(compute(&p).engraving.strokes.iter().any(|s| !s.closed));
        // Écrit quand il est coché ; un nouveau calque Truchet (préréglage
        // de départ) l'a.
        let mut t = closed(6.0, 2, TruchetSymmetry::None);
        t.fit_mask = true;
        let q = bare(60.0, 40.0, Generator::Truchet(t));
        let json = q.to_json();
        assert!(json.contains("\"closed_edge\": true") || json.contains("\"closed_edge\":true"));
        assert!(json.contains("fit_mask"));
        assert_eq!(Project::from_json(&json).unwrap(), q);
        let layer = &q.engraving.layers[0];
        for g in [
            presets::for_kind("truchet", layer, &q.plate).unwrap(),
            presets::find("mirror_truchet")
                .unwrap()
                .generator(layer, &q.plate),
        ] {
            let Generator::Truchet(t) = g else {
                unreachable!()
            };
            assert!(t.closed_edge);
        }
    }

    #[test]
    fn closed_edge_strokes_are_frozen_and_follow_the_morphing_channel() {
        // Même graine → même géométrie (empreintes figées, à comparer en
        // WebAssembly : `fabvents info`).
        let frozen: Vec<(Project, &str)> = vec![
            (
                bare(
                    90.0,
                    70.0,
                    Generator::Truchet(closed(5.0, 7, TruchetSymmetry::Both)),
                ),
                "dde49744aa10596f",
            ),
            (
                {
                    let mut t = closed(4.0, 3, TruchetSymmetry::None);
                    t.fit_mask = true;
                    t.tile = TruchetTile::Diagonals;
                    bare(90.0, 70.0, Generator::Truchet(t))
                },
                "52156eb5e70ae6fb",
            ),
        ];
        for (p, fp) in &frozen {
            assert_eq!(fingerprint(&compute(p).engraving.strokes), *fp);
        }
        // Canal Morphing suivi (image en deux tons) : toujours fermé.
        let mut p = bare(
            60.0,
            40.0,
            Generator::Truchet(closed(5.0, 9, TruchetSymmetry::None)),
        );
        p.plate.margin = 2.0;
        p.engraving.layers[0].follow = Follow {
            morph: true,
            ..Follow::default()
        };
        p.controllers = vec![Controller {
            morph: Some(Influence::new(1.0, 1.0)),
            ..Controller::new(
                1,
                Geometry::Image {
                    at: Vec2::ZERO,
                    width: 60.0,
                    height: 40.0,
                    raster: Raster {
                        width: 2,
                        height: 1,
                        luma: crate::raster::base64_encode(&[0, 255]),
                    },
                },
            )
        }];
        assert_closed_in_mask(&p, "morphing");
        let mut q = p.clone();
        q.controllers.clear();
        q.engraving.layers[0].follow = Follow::default();
        assert_ne!(
            fingerprint(&compute(&p).engraving.strokes),
            fingerprint(&compute(&q).engraving.strokes)
        );
    }

    #[test]
    fn closed_edge_still_stops_around_perforations() {
        // Plaque perforée : le bord du masque ne coupe rien, les
        // perforations (et leur garde) si.
        let mut p = plate_with(
            Generator::Truchet(closed(8.0, 1, TruchetSymmetry::None)),
            EngraveMask::Zone,
        );
        p.engraving.layers[0].guard = 0.5;
        let f = compute(&p);
        assert!(f.engraving.strokes.iter().any(|s| !s.closed));
        assert!(!f.has_errors());
        // Diagonales à bord fermé : dans le masque.
        let mut t = closed(6.0, 2, TruchetSymmetry::None);
        t.tile = TruchetTile::Diagonals;
        let q = bare(80.0, 60.0, Generator::Truchet(t.clone()));
        let fq = compute(&q);
        let base = region::mask(&EngraveMask::Zone, &q.plate);
        let inside = clip::Clipper::new(&base);
        for pt in fq.engraving.strokes.iter().flat_map(|s| &s.points) {
            assert!(outside(&base, &inside, *pt) <= 1e-6);
        }
        // Moins d'extrémités libres que le réseau coupé.
        t.closed_edge = false;
        let r = bare(80.0, 60.0, Generator::Truchet(t));
        let ends =
            |f: &crate::pipeline::Frame| f.engraving.strokes.iter().filter(|s| !s.closed).count();
        assert!(
            ends(&fq) < ends(&compute(&r)),
            "{} {}",
            ends(&fq),
            ends(&compute(&r))
        );
    }
}
