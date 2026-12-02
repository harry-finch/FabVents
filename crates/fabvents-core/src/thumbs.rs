//! Vignettes des sélecteurs de l'interface (R-046) : une par disposition
//! et une par générateur de gravure, calculées par le moteur comme celles
//! de la galerie (R-028).
//!
//! - Disposition : le projet de démonstration de la disposition — ses
//!   réglages par défaut, une forme ronde de 5 mm — sur la petite plaque
//!   des vignettes de la galerie ([`gallery::thumbnail_plate`]) ; la
//!   vignette est la silhouette de la plaque (chemin à remplir en
//!   pair-impair). Le Chemin reçoit un tracé en S, les Nervures une racine
//!   au milieu du bas : sans eux, ces dispositions ne posent rien.
//! - Générateur de gravure : ses réglages de départ ([`presets::for_kind`])
//!   sur un petit cadran ; la vignette est le tracé des traits (chemin à
//!   dessiner en trait, pas à remplir).
//!
//! Déterministe : même identifiant, même vignette. Les identifiants sont
//! ceux des fichiers (`mode` d'une disposition, `type` d'un générateur).

use crate::engrave::{self, presets};
use crate::export::{num, svg, Drawing};
use crate::gallery::{thumbnail_plate, Thumbnail};
use crate::geom::Vec2;
use crate::project::*;
use crate::Pipeline;

/// Dispositions, dans l'ordre des fichiers et de l'interface.
pub const LAYOUT_MODES: [&str; 16] = [
    "grid",
    "mesh",
    "random",
    "spiral",
    "concentric",
    "polar",
    "fibonacci",
    "cross_hatch",
    "path",
    "contour",
    "voronoi",
    "flow",
    "turing",
    "veins",
    "truchet",
    "script",
];

/// Générateurs de gravure, dans l'ordre de l'interface.
pub const GENERATOR_TYPES: [&str; 10] = [
    "waves",
    "rosette",
    "barleycorn",
    "moire",
    "compass",
    "sunburst",
    "spirals",
    "spirograph",
    "hobnail",
    "truchet",
];

/// Disposition de démonstration du mode `mode` pour `plate` ; `None` si
/// le mode est inconnu.
pub fn layout_demo(mode: &str, plate: &Plate) -> Option<Layout> {
    let ext = plate.extent();
    Some(match mode {
        "grid" => Layout::Grid(Grid::default()),
        "mesh" => Layout::Mesh(Mesh::default()),
        "random" => Layout::Random(Random::default()),
        // Spirale et anneaux : un pas plus large que l'espacement des trous,
        // pour que les spires et les anneaux se lisent à petite taille.
        "spiral" => Layout::Spiral(Spiral {
            pitch: 10.0,
            spacing: 6.5,
            ..Spiral::default()
        }),
        "concentric" => Layout::Concentric(Concentric {
            pitch: 10.0,
            spacing: 6.5,
            ..Concentric::default()
        }),
        "polar" => Layout::Polar(Polar::default()),
        "fibonacci" => Layout::Fibonacci(Fibonacci::default()),
        "cross_hatch" => Layout::CrossHatch(CrossHatch::default()),
        "path" => {
            // Un S de bord à bord, trois rangées.
            let (w, h) = (ext.x, ext.y);
            Layout::Path(PathLayout {
                paths: vec![Curve {
                    points: vec![
                        Vec2::new(0.1 * w, 0.3 * h),
                        Vec2::new(0.37 * w, 0.75 * h),
                        Vec2::new(0.63 * w, 0.25 * h),
                        Vec2::new(0.9 * w, 0.7 * h),
                    ],
                    closed: false,
                    fillets: vec![0.0, 0.25 * h, 0.25 * h, 0.0],
                }],
                spacing: 7.0,
                rows: 3,
                row_gap: 7.0,
                ..PathLayout::default()
            })
        }
        "contour" => Layout::Contour(ContourLayout::default()),
        "voronoi" => Layout::Voronoi(Voronoi::default()),
        "flow" => Layout::Flow(Flow::default()),
        "turing" => Layout::Turing(Turing::default()),
        "veins" => {
            // Racine au milieu du bas de la zone utile (comme l'interface).
            let v = Veins::default();
            let root = Vec2::new(0.5 * ext.x, plate.margin + 0.5 * v.trunk + 0.5);
            Layout::Veins(Veins {
                points: vec![root],
                ..v
            })
        }
        "truchet" => Layout::Truchet(Truchet::default()),
        "script" => Layout::Script(ScriptLayout::default()),
        _ => return None,
    })
}

/// Projet de la vignette de la disposition `mode`.
pub fn layout_project(mode: &str) -> Option<Project> {
    let plate = thumbnail_plate();
    let layout = layout_demo(mode, &plate)?;
    // Hachures croisées : des fentes, qui font voir le treillis.
    let shape = match layout {
        Layout::CrossHatch(_) => Shape {
            kind: ShapeKind::Slot { aspect: 0.35 },
            size: 7.0,
            ..Shape::default()
        },
        _ => Shape::default(),
    };
    Some(Project {
        plate,
        layout,
        shape,
        ..Project::default()
    })
}

/// Vignette de la disposition `mode` : silhouette de son projet de
/// démonstration (chemin à remplir en pair-impair, Y vers le bas).
pub fn layout_thumbnail(mode: &str) -> Option<Thumbnail> {
    let p = layout_project(mode)?;
    let mut pl = Pipeline::new();
    let f = pl.compute(&p);
    let ext = p.plate.extent();
    Some(Thumbnail {
        width: ext.x,
        height: ext.y,
        path: svg::silhouette(&Drawing::new(&p, &f), 1),
    })
}

/// Plaque des vignettes de gravure : 64 × 48 mm, aux proportions des
/// vignettes de disposition, que le cadran remplit en hauteur.
pub fn engrave_plate() -> Plate {
    Plate {
        width: 64.0,
        height: 48.0,
        corner_radius: 0.0,
        margin: 1.0,
        ..Plate::default()
    }
}

/// Les écarts des vignettes de gravure valent ce multiple de ceux du
/// cadran : à la taille d'une vignette (≈ 1 px par mm), les traits de
/// départ se confondraient en un disque gris.
const ENGRAVE_COARSE: f64 = 3.0;

/// Projet de la vignette du générateur `kind` : un calque sur un cadran de
/// 23 mm de rayon au centre de la plaque, générateur à ses réglages de
/// départ adaptés au cadran, écarts et amplitudes agrandis
/// ([`ENGRAVE_COARSE`]) ; aucune perforation.
pub fn engrave_project(kind: &str) -> Option<Project> {
    let plate = engrave_plate();
    let mut layer = EngraveLayer {
        mask: EngraveMask::Dial {
            center: plate.center(),
            outer: 23.0,
            inner: 0.0,
        },
        ..EngraveLayer::default()
    };
    let mut fit = presets::Fit::of(&layer, &plate);
    // Truchet : des tuiles déjà grandes ; un agrandissement moindre garde
    // assez de tuiles sur le cadran pour lire boucles et méandres.
    fit.unit *= if kind == "truchet" {
        1.6
    } else {
        ENGRAVE_COARSE
    };
    layer.generator = presets::for_kind_fit(kind, &fit)?;
    Some(Project {
        plate,
        perforate: false,
        engraving: Engraving {
            layers: vec![layer],
            ..Engraving::default()
        },
        ..Project::default()
    })
}

/// Écart toléré en simplifiant les traits d'une vignette (mm) : invisible
/// à la taille d'une vignette, et un chemin bien plus court.
const STROKE_TOLERANCE: f64 = 0.05;

/// Vignette du générateur `kind` : ses traits (chemin à dessiner en trait,
/// Y vers le bas, repère `0 0 width height`, au dixième de millimètre).
pub fn engrave_thumbnail(kind: &str) -> Option<Thumbnail> {
    let p = engrave_project(kind)?;
    let mut pl = Pipeline::new();
    let f = pl.compute(&p);
    let ext = p.plate.extent();
    let mut path = String::new();
    for s in &f.engraving.strokes {
        let pts = engrave::simplify_open(&s.points, STROKE_TOLERANCE);
        for (i, q) in pts.iter().enumerate() {
            path.push(if i == 0 { 'M' } else { 'L' });
            path.push_str(&num(q.x, 1));
            path.push(' ');
            path.push_str(&num(ext.y - q.y, 1));
        }
        if s.closed {
            path.push('Z');
        }
    }
    Some(Thumbnail {
        width: ext.x,
        height: ext.y,
        path,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layout_has_a_drawn_thumbnail() {
        for mode in LAYOUT_MODES {
            let p = layout_project(mode).unwrap();
            // L'identifiant est bien celui du fichier.
            let json: serde_json::Value = serde_json::from_str(&p.to_json()).unwrap();
            assert_eq!(json["layout"]["mode"], mode);
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(!f.has_errors(), "{mode}: {:?}", f.issues);
            let t = layout_thumbnail(mode).unwrap();
            assert_eq!((t.width, t.height), (120.0, 90.0));
            // La plaque, puis au moins une perforation (les Nervures n'en
            // font qu'une, d'un seul tenant).
            assert!(t.path.matches('M').count() >= 2, "{mode}");
        }
        assert!(layout_thumbnail("nope").is_none());
    }

    #[test]
    fn every_generator_has_a_drawn_thumbnail() {
        for kind in GENERATOR_TYPES {
            let t = engrave_thumbnail(kind).unwrap();
            assert_eq!((t.width, t.height), (64.0, 48.0));
            assert!(t.path.matches('M').count() >= 2, "{kind}");
            // Traits dans la plaque (Y retourné compris).
            for n in t.path.split(['M', 'L', 'Z', ' ']).filter(|s| !s.is_empty()) {
                let v: f64 = n.parse().unwrap();
                assert!((-0.1..=64.1).contains(&v), "{kind}: {v}");
            }
        }
        assert!(engrave_thumbnail("nope").is_none());
    }

    #[test]
    fn thumbnails_are_deterministic() {
        assert_eq!(
            layout_thumbnail("voronoi").unwrap().path,
            layout_thumbnail("voronoi").unwrap().path
        );
        assert_eq!(
            engrave_thumbnail("spirograph").unwrap().path,
            engrave_thumbnail("spirograph").unwrap().path
        );
    }

    /// Temps de calcul de chaque vignette (natif) :
    /// `cargo test -p fabvents-core --release thumbs::tests::timing -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn timing() {
        let t0 = std::time::Instant::now();
        for mode in LAYOUT_MODES {
            let t = std::time::Instant::now();
            let th = layout_thumbnail(mode).unwrap();
            println!(
                "{mode:12} {:6.1} ms {:7} o",
                t.elapsed().as_secs_f64() * 1e3,
                th.path.len()
            );
        }
        for kind in GENERATOR_TYPES {
            let t = std::time::Instant::now();
            let th = engrave_thumbnail(kind).unwrap();
            println!(
                "{kind:12} {:6.1} ms {:7} o",
                t.elapsed().as_secs_f64() * 1e3,
                th.path.len()
            );
        }
        println!("total {:.1} ms", t0.elapsed().as_secs_f64() * 1e3);
    }
}
