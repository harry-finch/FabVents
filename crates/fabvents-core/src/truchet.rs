//! Tuiles de Truchet (R-023, ADR-0017) : réseau de tuiles carrées, chacune
//! porte deux fentes en quart de cercle (centrées sur deux coins opposés) ou
//! une fente diagonale, dans l'une de ses deux orientations.
//!
//! Orientation A : arcs centrés sur les coins bas gauche et haut droit,
//! diagonale de haut gauche à bas droit ; orientation B : la tuile tournée
//! d'un quart de tour. Chaque fente (âme en arc ou en segment, bouts ronds)
//! s'arrête de sorte que sa matière reste à `pont / 2` des bords de sa
//! tuile : deux fentes de tuiles voisines sont séparées d'au moins le pont,
//! aucune boucle ne se ferme, il n'y a pas d'îlot.
//!
//! Le moteur reste déterministe : l'orientation tirée au hasard dépend de la
//! graine et des indices entiers de la tuile, pas de sa position calculée.

use crate::geom::{Vec2, DEG};
use crate::issue::{Issue, Severity};
use crate::layout::{Seed, Seeds, MAX_CANDIDATES};
use crate::project::{Plate, Truchet, TruchetTile};
use crate::rng::mix;
use crate::shape::{HoleGeometry, CORE_SAMPLING};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI};

/// Sel du tirage des orientations.
const SALT: u64 = 0x7255_C4E7_0A1E_0023;

/// Une fente d'une tuile et son point de référence (milieu de son axe),
/// qui décide de son sort au bord en mode « centre ».
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub geom: HoleGeometry,
    pub anchor: Vec2,
}

/// Nombre de fentes d'une tuile.
pub fn pieces_per_tile(t: &Truchet) -> usize {
    match t.tile {
        TruchetTile::Arcs => 2,
        TruchetTile::Diagonals => 1,
    }
}

/// Plus petit côté de tuile qui laisse une fente de largeur `width` et un
/// pont `bridge` : `(largeur + pont) · √2` pour les arcs (l'arc doit garder
/// un balayage), `largeur + pont` pour la diagonale.
pub fn min_side(tile: TruchetTile, width: f64, bridge: f64) -> f64 {
    match tile {
        TruchetTile::Arcs => (width + bridge) * std::f64::consts::SQRT_2,
        TruchetTile::Diagonals => width + bridge,
    }
}

/// Largeur de fente au-delà de laquelle une tuile n'a plus de place
/// (largeur + pont = côté / √2 pour les arcs, côté pour la diagonale).
pub fn max_width(t: &Truchet) -> f64 {
    match t.tile {
        TruchetTile::Arcs => t.side * FRAC_1_SQRT_2 - t.bridge,
        TruchetTile::Diagonals => t.side - t.bridge,
    }
}

/// Tuiles du réseau qui peuvent toucher l'emprise de la plaque : un germe
/// par tuile (son centre, l'angle du réseau), et ses indices entiers. Une
/// tuile est centrée sur le centre de la plaque (plus le décalage).
pub fn tiles(t: &Truchet, plate: &Plate) -> Result<Seeds, Issue> {
    let s = t.side;
    let half_diag = s * FRAC_1_SQRT_2;
    let off = Vec2::new(t.offset_x, t.offset_y);
    let o = plate.center() + off;
    let ext = plate.extent();
    let reach = 0.5 * ext.length() + off.length() + half_diag;
    let n = (reach / s).ceil() + 1.0;
    let candidates = (2.0 * n + 1.0) * (2.0 * n + 1.0);
    if candidates.is_nan() || candidates > MAX_CANDIDATES as f64 {
        return Err(Issue::new("layout.too_many_holes", Severity::Error)
            .field("layout.side")
            .count(candidates.min(1e12) as usize));
    }
    let n = n as i64;
    let rot = t.angle * DEG;
    let mut out = Seeds::default();
    for j in -n..=n {
        for i in -n..=n {
            let pos = o + Vec2::new(i as f64 * s, j as f64 * s).rotated(rot);
            if pos.x < -half_diag
                || pos.y < -half_diag
                || pos.x > ext.x + half_diag
                || pos.y > ext.y + half_diag
            {
                continue;
            }
            out.seeds.push(Seed {
                pos,
                angle: t.angle,
                shape: None,
            });
            out.tiles.push([i as i32, j as i32]);
        }
    }
    Ok(out)
}

/// Orientation B tirée au hasard pour la tuile d'indices `ij` : vraie avec
/// la probabilité `proportion` (jamais à 0, toujours à 1).
pub fn random_b(t: &Truchet, ij: [i32; 2]) -> bool {
    draw_b(t.seed, t.proportion, ij)
}

/// Tirage de l'orientation B de la tuile d'indices `ij` : vrai avec la
/// probabilité `proportion` (jamais à 0, toujours à 1). Ne dépend que de la
/// graine et des indices entiers (perforation R-023, gravure R-051).
pub fn draw_b(seed: u64, proportion: f64, ij: [i32; 2]) -> bool {
    let h = mix(mix(seed ^ SALT)
        ^ (ij[0] as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (ij[1] as i64 as u64).rotate_left(32));
    let u = (h >> 11) as f64 / (1u64 << 53) as f64;
    u < proportion
}

/// Fentes de la tuile centrée en `c`, dans l'orientation B si `b`, de
/// largeur `width`. Vide si la fente et le pont ne laissent pas de place
/// (largeur locale trop grande pour la tuile).
pub fn pieces(t: &Truchet, c: Vec2, b: bool, width: f64) -> Vec<Piece> {
    let (s, half) = (t.side, width / 2.0);
    if !(s > 0.0 && half > 0.0) || s <= min_side(t.tile, width, t.bridge) * (1.0 + 1e-9) {
        return Vec::new();
    }
    let rot = t.angle * DEG;
    let h = s / 2.0;
    let bound = |g: &mut HoleGeometry| {
        g.bound = g.core.iter().map(|v| v.distance(c)).fold(0.0, f64::max) + CORE_SAMPLING + half;
    };
    match t.tile {
        TruchetTile::Arcs => {
            // Point de l'axe à (pont + largeur) / 2 du bord : angle θ0 depuis
            // le bord, rayon h ; le bout rond s'arrête à pont / 2 du bord.
            let theta0 = ((t.bridge + width) / s).asin();
            let sweep = FRAC_PI_2 - 2.0 * theta0;
            // Coin de l'arc et direction du bord où il commence.
            let corners: [(f64, f64, f64); 2] = if b {
                [(h, -h, FRAC_PI_2), (-h, h, 3.0 * FRAC_PI_2)]
            } else {
                [(-h, -h, 0.0), (h, h, PI)]
            };
            corners
                .iter()
                .map(|&(x, y, a0)| {
                    let corner = c + Vec2::new(x, y).rotated(rot);
                    let start = a0 + rot + theta0;
                    let mut geom = HoleGeometry::arc(corner, h, start, sweep, half);
                    bound(&mut geom);
                    Piece {
                        anchor: corner + Vec2::from_angle(start + sweep / 2.0) * h,
                        geom,
                    }
                })
                .collect()
        }
        TruchetTile::Diagonals => {
            // Bout de l'axe à (pont + largeur) / 2 de chacun des deux bords.
            let e = h - (t.bridge + width) / 2.0;
            let (p, q) = if b {
                (Vec2::new(-e, -e), Vec2::new(e, e))
            } else {
                (Vec2::new(-e, e), Vec2::new(e, -e))
            };
            let (p, q) = (c + p.rotated(rot), c + q.rotated(rot));
            let mut geom = HoleGeometry {
                core: vec![p, q],
                round: half,
                bound: 0.0,
                area: p.distance(q) * width + PI * half * half,
                curved: None,
            };
            bound(&mut geom);
            vec![Piece {
                anchor: (p + q) * 0.5,
                geom,
            }]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn truchet(tile: TruchetTile) -> Truchet {
        Truchet {
            tile,
            ..Truchet::default()
        }
    }

    #[test]
    fn arcs_stop_half_a_bridge_from_the_tile_edges() {
        for tile in [TruchetTile::Arcs, TruchetTile::Diagonals] {
            for b in [false, true] {
                let t = truchet(tile);
                let c = Vec2::new(3.0, -2.0);
                let ps = pieces(&t, c, b, t.width);
                assert_eq!(ps.len(), pieces_per_tile(&t));
                let h = t.side / 2.0;
                for p in &ps {
                    // Distance de la matière au bord le plus proche de la tuile.
                    let near = p
                        .geom
                        .core
                        .iter()
                        .map(|v| {
                            let d = *v - c;
                            (h - d.x.abs()).min(h - d.y.abs())
                        })
                        .fold(f64::INFINITY, f64::min)
                        - p.geom.round;
                    assert!((near - t.bridge / 2.0).abs() < 1e-6, "{tile:?} {b} {near}");
                    assert!(p.geom.contour().area() > 0.0);
                    assert!((p.geom.contour().area() - p.geom.area).abs() < 1e-6);
                    assert!(p.geom.core.iter().all(|v| v.distance(c) <= p.geom.bound));
                }
            }
        }
    }

    #[test]
    fn too_wide_a_slot_leaves_no_piece() {
        let t = truchet(TruchetTile::Arcs);
        let w = t.side * FRAC_1_SQRT_2 - t.bridge + 0.01;
        assert!(pieces(&t, Vec2::ZERO, false, w).is_empty());
        let t = truchet(TruchetTile::Diagonals);
        assert!(pieces(&t, Vec2::ZERO, false, t.side - t.bridge).is_empty());
        assert_eq!(
            pieces(&t, Vec2::ZERO, false, t.side - t.bridge - 0.1).len(),
            1
        );
    }

    #[test]
    fn random_orientation_follows_the_proportion() {
        let mut t = Truchet::default();
        let count = |t: &Truchet| {
            (0..40)
                .flat_map(|i| (0..40).map(move |j| [i, j]))
                .filter(|&ij| random_b(t, ij))
                .count()
        };
        t.proportion = 0.0;
        assert_eq!(count(&t), 0);
        t.proportion = 1.0;
        assert_eq!(count(&t), 1600);
        t.proportion = 0.25;
        let n = count(&t);
        assert!((320..480).contains(&n), "{n}");
    }
}

/// Critères d'acceptation de R-023, sur le calcul complet.
#[cfg(test)]
mod pipeline_tests {
    use super::*;
    use crate::export::Drawing;
    use crate::geom::bulge_arc;
    use crate::issue::Severity;
    use crate::pipeline::{Hole, Pipeline};
    use crate::project::{
        Controller, EdgeMode, Geometry, Influence, Layout, Outline, Project, Raster,
    };

    fn project(t: Truchet) -> Project {
        let mut p = Project {
            layout: Layout::Truchet(t),
            ..Project::default()
        };
        p.plate.width = 120.0;
        p.plate.height = 90.0;
        p.plate.corner_radius = 0.0;
        p.plate.margin = 4.0;
        p.edge = EdgeMode::Center;
        p
    }

    fn errors(p: &Project) -> Vec<&'static str> {
        Pipeline::new()
            .compute(p)
            .issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .map(|i| i.code)
            .collect()
    }

    /// Orientation B d'une fente, lue sur sa géométrie (réseau non tourné) :
    /// arc centré sur un coin bas droit ou haut gauche, diagonale montante.
    fn is_b(h: &Hole) -> bool {
        let d = match &h.geom.curved {
            Some(path) => bulge_arc(path[0].p, path[1].p, path[0].bulge).0 - h.center,
            None => h.geom.core[1] - h.geom.core[0],
        };
        let b = d.x * d.y > 0.0;
        if h.geom.curved.is_some() {
            !b
        } else {
            b
        }
    }

    /// Plus petit écart entre deux fentes de tuiles différentes.
    fn gap_between_tiles(holes: &[Hole]) -> f64 {
        let mut min = f64::INFINITY;
        for (i, a) in holes.iter().enumerate() {
            for b in &holes[i + 1..] {
                if a.center == b.center
                    || a.center.distance(b.center) > a.geom.bound + b.geom.bound + min
                {
                    continue;
                }
                let g = a.geom.core_distance(&b.geom) - a.geom.round - b.geom.round;
                min = min.min(g);
            }
        }
        min
    }

    #[test]
    fn no_island_whatever_the_seed_and_proportion() {
        for seed in 1..=20u64 {
            for tile in [TruchetTile::Arcs, TruchetTile::Diagonals] {
                let mut p = project(Truchet {
                    tile,
                    seed,
                    proportion: (seed as f64 * 0.37) % 1.0,
                    ..Truchet::default()
                });
                for edge in [EdgeMode::Center, EdgeMode::Clip] {
                    p.edge = edge;
                    let mut pl = Pipeline::new();
                    let f = pl.compute(&p);
                    assert!(!f.has_errors(), "{:?}", f.issues);
                    assert!(f.holes.len() > 50);
                    assert_eq!(f.metrics.islands, 0, "graine {seed} {tile:?} {edge:?}");
                    assert_eq!(f.metrics.overlaps, 0, "graine {seed} {tile:?} {edge:?}");
                    assert!(f.issues.iter().all(|i| i.code != "holes.islands"));
                }
            }
        }
        // Plaque ronde coupée au bord : toujours aucun îlot.
        let mut p = project(Truchet::default());
        p.plate.outline = Outline::Circle;
        p.edge = EdgeMode::Clip;
        let f = Pipeline::new().compute(&p).metrics;
        assert_eq!(f.islands, 0);
    }

    #[test]
    fn neighbouring_tiles_keep_the_bridge() {
        for tile in [TruchetTile::Arcs, TruchetTile::Diagonals] {
            for bridge in [0.6, 1.5, 2.5] {
                for angle in [0.0, 17.0] {
                    let p = project(Truchet {
                        tile,
                        bridge,
                        angle,
                        seed: 4,
                        ..Truchet::default()
                    });
                    let mut pl = Pipeline::new();
                    let f = pl.compute(&p);
                    let g = gap_between_tiles(f.holes);
                    assert!(g >= bridge - 1e-6, "{tile:?} {bridge} : {g}");
                    // L'écart est atteint (deux bouts face à face).
                    assert!(g <= bridge + 1e-3, "{tile:?} {bridge} : {g}");
                }
            }
        }
    }

    #[test]
    fn proportion_zero_and_one_give_a_single_orientation() {
        for tile in [TruchetTile::Arcs, TruchetTile::Diagonals] {
            for (proportion, b) in [(0.0, false), (1.0, true)] {
                let p = project(Truchet {
                    tile,
                    proportion,
                    ..Truchet::default()
                });
                let mut pl = Pipeline::new();
                let f = pl.compute(&p);
                assert!(f.holes.len() > 50);
                assert!(
                    f.holes.iter().all(|h| is_b(h) == b),
                    "{tile:?} {proportion}"
                );
            }
            // Au milieu : les deux orientations.
            let p = project(Truchet {
                tile,
                ..Truchet::default()
            });
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            let n = f.holes.iter().filter(|h| is_b(h)).count();
            assert!(n > 10 && n < f.holes.len() - 10, "{n}");
        }
    }

    fn base64(bytes: &[u8]) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for c in bytes.chunks(3) {
            let n = (c[0] as u32) << 16
                | (*c.get(1).unwrap_or(&0) as u32) << 8
                | *c.get(2).unwrap_or(&0) as u32;
            for k in 0..4 {
                if k <= c.len() {
                    out.push(A[(n >> (18 - 6 * k) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    #[test]
    fn a_two_tone_image_draws_in_the_maze() {
        // Plaque de 80 mm, tuiles de 10 mm centrées sur les pixels d'une
        // image 8 × 8 en deux tons : une tuile par pixel.
        let dark: Vec<Vec<bool>> = (0..8)
            .map(|r| (0..8).map(|c| (r * 3 + c * 5 + r * c) % 7 < 3).collect())
            .collect();
        let luma: Vec<u8> = dark
            .iter()
            .flatten()
            .map(|&d| if d { 0 } else { 255 })
            .collect();
        for tile in [TruchetTile::Arcs, TruchetTile::Diagonals] {
            let mut p = project(Truchet {
                tile,
                side: 10.0,
                width: 1.5,
                bridge: 1.2,
                offset_x: 5.0,
                offset_y: 5.0,
                ..Truchet::default()
            });
            p.plate.width = 80.0;
            p.plate.height = 80.0;
            p.plate.margin = 0.0;
            p.controllers.push(Controller {
                morph: Some(Influence::new(1.0, 1.0)),
                ..Controller::new(
                    1,
                    Geometry::Image {
                        at: Vec2::ZERO,
                        width: 80.0,
                        height: 80.0,
                        raster: Raster {
                            width: 8,
                            height: 8,
                            luma: base64(&luma),
                        },
                    },
                )
            });
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(!f.has_errors(), "{:?}", f.issues);
            assert!(f
                .issues
                .iter()
                .all(|i| i.code != "shape.morph_without_target"));
            assert_eq!(f.holes.len(), 64 * pieces_per_tile(&p.layout_truchet()));
            for h in f.holes {
                let c = ((h.center.x - 5.0) / 10.0).round() as usize;
                let r = ((75.0 - h.center.y) / 10.0).round() as usize;
                assert_eq!(is_b(h), dark[r][c], "{tile:?} pixel {c}, {r}");
            }
            // Sans le contrôleur : tirage de la graine, l'image n'agit plus.
            p.controllers.clear();
            let f = pl.compute(&p);
            assert!(f.holes.iter().any(|h| {
                let c = ((h.center.x - 5.0) / 10.0).round() as usize;
                let r = ((75.0 - h.center.y) / 10.0).round() as usize;
                is_b(h) != dark[r][c]
            }));
        }
    }

    impl Project {
        fn layout_truchet(&self) -> Truchet {
            match &self.layout {
                Layout::Truchet(t) => t.clone(),
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn dxf_of_the_arcs_is_made_of_arcs_only() {
        let p = project(Truchet {
            seed: 9,
            ..Truchet::default()
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let n = f.holes.len();
        let dxf = crate::export::dxf::dxf(&Drawing::new(&p, &f));
        assert_eq!(dxf.matches("\nCIRCLE\n").count(), 0);
        // Une polyligne par fente et le contour de la plaque.
        assert_eq!(dxf.matches("\nPOLYLINE\n").count(), n + 1);
        // Fentes : 4 sommets, chacun portant un arc (bulge non nul).
        let entities = dxf.split("\nENTITIES\n").nth(1).unwrap();
        let mut polys = 0;
        for poly in entities
            .split("\nPOLYLINE\n")
            .skip(1)
            .filter(|e| e.starts_with("  8\nCUT_INNER\n"))
        {
            let body = poly.split("\nSEQEND\n").next().unwrap();
            let vertices = body.matches("\nVERTEX\n").count();
            let bulges = body.matches("\n 42\n").count();
            assert_eq!((vertices, bulges), (4, 4), "{body}");
            polys += 1;
        }
        assert_eq!(polys, n);
        // SVG : arcs exacts aussi.
        let svg = crate::export::svg::svg(&Drawing::new(&p, &f));
        let arcs_only = svg
            .lines()
            .filter(|l| l.contains("<path d=\"") && !l.contains('L'))
            .filter(|l| l.matches('A').count() == 4)
            .count();
        assert_eq!(arcs_only, n);
    }

    #[test]
    fn checks_of_the_project() {
        let mut p = project(Truchet::default());
        assert!(errors(&p).is_empty());
        // Pont plus étroit que la nervure mini : avertissement.
        p.fabrication.min_bridge = 2.0;
        let f = Pipeline::new().compute(&p).issues;
        assert!(f.iter().any(|i| i.code == "layout.bridge_thin"
            && i.severity == Severity::Warning
            && i.field.as_deref() == Some("layout.bridge")
            && i.value == Some(2.0)));
        p.fabrication.min_bridge = 1.0;
        // Tuile trop petite pour la fente et le pont.
        if let Layout::Truchet(t) = &mut p.layout {
            t.side = 4.0;
        }
        assert_eq!(errors(&p), ["layout.tile_too_small"]);
        if let Layout::Truchet(t) = &mut p.layout {
            t.side = 12.0;
            t.proportion = 1.5;
        }
        assert_eq!(errors(&p), ["value.out_of_range"]);
        if let Layout::Truchet(t) = &mut p.layout {
            t.proportion = 0.5;
            t.bridge = 0.0;
        }
        assert_eq!(errors(&p), ["value.must_be_positive"]);
        // Canal Taille : des fentes trop larges pour leur tuile sont retirées
        // et signalées.
        if let Layout::Truchet(t) = &mut p.layout {
            t.bridge = 1.5;
        }
        p.controllers.push(Controller {
            size: Some(Influence::new(20.0, 9.0)),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(60.0, 45.0),
                },
            )
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(f.stats.too_wide > 0);
        assert!(f
            .issues
            .iter()
            .any(|i| i.code == "layout.slots_too_wide" && i.severity == Severity::Warning));
        assert_eq!(f.metrics.islands, 0);
        // Lecture : la disposition et ses valeurs par défaut.
        let json = r#"{"format":"fabvents.project","version":6,"layout":{"mode":"truchet","tile":"diagonals","side":8}}"#;
        let q = Project::from_json(json).unwrap();
        let t = q.layout_truchet();
        assert_eq!(t.tile, TruchetTile::Diagonals);
        assert_eq!(t.side, 8.0);
        assert_eq!(t.width, Truchet::default().width);
        assert_eq!(Project::from_json(&q.to_json()).unwrap(), q);
    }

    #[test]
    fn solver_and_determinism() {
        let p = project(Truchet::default());
        let a = Pipeline::new().compute(&p).fingerprint();
        let b = Pipeline::new().compute(&p).fingerprint();
        assert_eq!(a, b);
        for param in [
            crate::solve::SolveParam::Size,
            crate::solve::SolveParam::Spacing,
        ] {
            // Le côté de tuile change le nombre de tuiles par paliers : le
            // taux visé est approché au mieux.
            let (q, s) = crate::solve::solve_open_ratio(&p, 20.0, param).unwrap();
            let r = Pipeline::new().compute(&q).metrics.open_ratio;
            assert!((r - 20.0).abs() < 1.5, "{param:?} {r} {s:?}");
            assert!(s.bridge_min.unwrap() >= p.fabrication.min_bridge - 1e-9);
        }
    }
}
