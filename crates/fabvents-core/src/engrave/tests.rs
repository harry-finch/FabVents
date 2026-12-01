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
