//! Galerie de motifs intégrée (R-028) : une quinzaine de motifs prêts à
//! l'emploi, chacun un projet partiel (disposition, forme, bords,
//! contrôleurs) construit pour la plaque à laquelle on l'applique.
//!
//! Adaptation à la plaque : les longueurs du motif (tailles, pas, échelles,
//! périodes) suivent la taille de la zone utile (plaque moins la marge, ∩
//! zone perforée), comparée à celle de la plaque de référence 200 × 150 mm
//! (marge de 6 mm). Le facteur est amorti — racine carrée du rapport des
//! tailles — pour qu'une petite plaque garde des perforations fabricables
//! et qu'un grand panneau ne devienne pas grossier. Les nervures, ponts et
//! écarts entre perforations sont des valeurs de fabrication : ils ne
//! suivent pas la plaque. Le contour, les dimensions, la marge, la zone,
//! l'épaisseur, les éléments de plaque et la fabrication du projet ne
//! changent pas.
//!
//! Les identifiants sont stables (fichiers, CLI, MCP, textes de
//! l'interface `gallery.items.<id>`). Le titre et la description portés ici
//! (en français) servent à la ligne de commande et au serveur MCP ;
//! l'interface affiche ses propres textes, traduits.

use crate::geom::Vec2;
use crate::project::*;

/// Zone utile de référence : plaque par défaut (200 × 150 mm) moins sa
/// marge de 6 mm.
const REF_W: f64 = 188.0;
const REF_H: f64 = 138.0;

/// Nervure des motifs (mm) : au-dessus de la nervure minimale par défaut
/// (1 mm), pour garder de la marge à la fabrication.
const RIB: f64 = 1.8;

/// Ce qu'un motif sait de la plaque : facteur d'échelle de ses longueurs,
/// centre de la plaque (centre des dispositions rayonnantes).
#[derive(Clone, Copy, Debug)]
pub struct Fit {
    /// Facteur d'échelle des longueurs (1 sur la plaque de référence).
    pub k: f64,
    /// Centre de la plaque.
    pub center: Vec2,
    /// Dimensions de la boîte englobante de la zone utile.
    pub zone: Vec2,
}

impl Fit {
    /// Adaptation à une plaque : facteur amorti `(aire zone / aire réf.)^¼`.
    pub fn of(plate: &Plate) -> Fit {
        let pts: Vec<Vec2> = plate.perforable().into_iter().flatten().collect();
        let zone = if pts.is_empty() {
            plate.extent()
        } else {
            let (mut lo, mut hi) = (pts[0], pts[0]);
            for p in &pts {
                lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
                hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
            }
            hi - lo
        };
        let a = zone.x * zone.y;
        let k = if a.is_finite() && a > 0.0 {
            (a / (REF_W * REF_H)).sqrt().sqrt()
        } else {
            1.0
        };
        Fit {
            k,
            center: plate.center(),
            zone,
        }
    }

    /// Longueur du motif à la plaque de référence, mise à l'échelle et
    /// arrondie au dixième de millimètre (des valeurs lisibles dans les
    /// champs de l'interface).
    pub fn len(&self, mm: f64) -> f64 {
        round1(mm * self.k)
    }

    /// Rayon qui couvre toute la zone utile depuis le centre.
    pub fn radius(&self) -> f64 {
        round1(self.zone.length() / 2.0)
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Partie « motif » d'un projet.
#[derive(Clone, Debug)]
pub struct Pattern {
    pub layout: Layout,
    pub shape: Shape,
    pub edge: EdgeMode,
    pub controllers: Vec<Controller>,
}

impl Pattern {
    fn new(layout: Layout, shape: Shape) -> Self {
        Self {
            layout,
            shape,
            edge: EdgeMode::Whole,
            controllers: Vec::new(),
        }
    }
}

/// Un motif de la galerie.
pub struct Motif {
    /// Identifiant stable.
    pub id: &'static str,
    /// Titre court (français ; l'interface a ses propres textes).
    pub title: &'static str,
    /// Description en une ligne (français).
    pub description: &'static str,
    build: fn(&Fit) -> Pattern,
}

impl Motif {
    /// Partie « motif » construite pour `plate`.
    pub fn pattern(&self, plate: &Plate) -> Pattern {
        (self.build)(&Fit::of(plate))
    }

    /// Le motif appliqué au projet : disposition, forme, bords et
    /// contrôleurs remplacés ; nom, plaque, éléments de plaque et
    /// fabrication gardés. Les perforations sont réactivées (R-038) : un
    /// motif choisi doit se voir.
    pub fn apply(&self, base: &Project) -> Project {
        let p = self.pattern(&base.plate);
        Project {
            perforate: true,
            layout: p.layout,
            shape: p.shape,
            edge: p.edge,
            controllers: p.controllers,
            ..base.clone()
        }
    }

    /// Projet complet : le motif sur la plaque par défaut (200 × 150 mm,
    /// 3 mm d'épaisseur), nommé d'après le motif.
    pub fn project(&self) -> Project {
        let mut p = self.apply(&Project::default());
        p.name = self.title.into();
        p
    }
}

/// Les motifs de la galerie, dans l'ordre d'affichage.
pub const MOTIFS: [Motif; 15] = [
    Motif {
        id: "honeycomb",
        title: "Nid d'abeille",
        description: "Maillage hexagonal à nervure constante, le plus ouvert pour une nervure donnée.",
        build: honeycomb,
    },
    Motif {
        id: "louvers",
        title: "Persiennes",
        description: "Fentes horizontales en rangées décalées.",
        build: louvers,
    },
    Motif {
        id: "speaker",
        title: "Grille d'enceinte",
        description: "Trous ronds alignés sur des rayons, plus nombreux vers le bord.",
        build: speaker,
    },
    Motif {
        id: "fibonacci",
        title: "Fibonacci",
        description: "Tournesol : trous à l'angle d'or, qui grandissent vers le bord.",
        build: fibonacci,
    },
    Motif {
        id: "nautilus",
        title: "Coquille",
        description: "Spirale logarithmique : spires et trous qui s'ouvrent vers le bord.",
        build: nautilus,
    },
    Motif {
        id: "slot-waves",
        title: "Vagues de fentes",
        description: "Rangées de fentes qui ondulent en suivant la vague.",
        build: slot_waves,
    },
    Motif {
        id: "triangles",
        title: "Triangles alternés",
        description: "Triangles tête-bêche, une case sur deux retournée.",
        build: triangles,
    },
    Motif {
        id: "basketweave",
        title: "Vannerie",
        description: "Fentes tournées d'un quart de tour une case sur deux, comme un tressage.",
        build: basketweave,
    },
    Motif {
        id: "waves",
        title: "Vagues",
        description: "Trous dont la taille ondule en bandes obliques.",
        build: waves,
    },
    Motif {
        id: "maze",
        title: "Labyrinthe",
        description: "Labyrinthe organique par réaction-diffusion.",
        build: maze,
    },
    Motif {
        id: "fingerprint",
        title: "Empreinte",
        description: "Bandes orientées avec fourches, comme une empreinte digitale.",
        build: fingerprint,
    },
    Motif {
        id: "leaf",
        title: "Feuille",
        description: "Nervures ramifiées qui partent du bas, effilées vers les pointes.",
        build: leaf,
    },
    Motif {
        id: "truchet",
        title: "Truchet",
        description: "Tuiles d'arcs tirées au hasard : un labyrinthe de courbes continues.",
        build: truchet,
    },
    Motif {
        id: "wood",
        title: "Bois",
        description: "Cellules de Voronoï étirées comme le fil du bois.",
        build: wood,
    },
    Motif {
        id: "swirl",
        title: "Tourbillon",
        description: "Rubans en spirale autour du centre de la plaque.",
        build: swirl,
    },
];

/// Motif d'identifiant `id`.
pub fn find(id: &str) -> Option<&'static Motif> {
    MOTIFS.iter().find(|m| m.id == id)
}

/// Plaque des vignettes de l'interface : petite (calcul rapide), aux
/// proportions de la plaque par défaut.
pub fn thumbnail_plate() -> Plate {
    Plate {
        width: 120.0,
        height: 90.0,
        corner_radius: 4.0,
        margin: 4.0,
        ..Plate::default()
    }
}

/// Projet d'une vignette : le motif sur `thumbnail_plate`.
pub fn thumbnail_project(m: &Motif) -> Project {
    m.apply(&Project {
        plate: thumbnail_plate(),
        ..Project::default()
    })
}

/// Vignette d'un motif : silhouette du motif sur `thumbnail_plate`.
#[derive(Clone, Debug)]
pub struct Thumbnail {
    /// Dimensions de la plaque (mm) : repère `0 0 width height` du chemin.
    pub width: f64,
    pub height: f64,
    /// Chemin SVG (Y vers le bas), à remplir en pair-impair : plaque, puis
    /// perforations ; au dixième de millimètre.
    pub path: String,
}

/// Vignette de `m`, calculée par le moteur.
pub fn thumbnail(m: &Motif) -> Thumbnail {
    let p = thumbnail_project(m);
    let mut pl = crate::Pipeline::new();
    let f = pl.compute(&p);
    let ext = p.plate.extent();
    Thumbnail {
        width: ext.x,
        height: ext.y,
        path: crate::export::svg::silhouette(&crate::export::Drawing::new(&p, &f), 1),
    }
}

fn shape(kind: ShapeKind, size: f64, rotation: f64) -> Shape {
    Shape {
        kind,
        size,
        rotation,
        ..Shape::default()
    }
}

// ---------------------------------------------------------------------------
// Motifs

fn honeycomb(f: &Fit) -> Pattern {
    Pattern::new(
        Layout::Mesh(Mesh {
            cell: MeshCell::Hexagon,
            pitch: f.len(8.0) + RIB,
            rib: RIB,
            fillet: f.len(0.6),
            ..Mesh::default()
        }),
        Shape::default(),
    )
}

fn louvers(f: &Fit) -> Pattern {
    let length = f.len(22.0);
    let width = round1(length * 0.2);
    Pattern::new(
        Layout::Grid(Grid {
            pattern: GridPattern::Staggered,
            pitch_x: length + 2.5,
            pitch_y: width + 2.2,
            ..Grid::default()
        }),
        shape(ShapeKind::Slot { aspect: 0.2 }, length, 0.0),
    )
}

fn speaker(f: &Fit) -> Pattern {
    let size = f.len(3.6);
    Pattern::new(
        Layout::Polar(Polar {
            spokes: 6,
            count: PolarCount::Doubling,
            pitch: size + RIB,
            start: 0.0,
            twist: 0.0,
            orient: PolarOrient::None,
            ..Polar::default()
        }),
        shape(ShapeKind::Circle, size, 0.0),
    )
}

fn fibonacci(f: &Fit) -> Pattern {
    let mut c = Controller::new(1, Geometry::Point { at: f.center });
    c.size = Some(Influence::new(f.radius(), f.len(2.2)));
    Pattern {
        controllers: vec![c],
        ..Pattern::new(
            Layout::Fibonacci(Fibonacci {
                // Écart entre voisins de l'angle d'or un peu plus grand que
                // le pas : nervure ≈ 1,7 mm.
                pitch_link: PitchLink {
                    mode: PitchMode::Gap,
                    gap: 2.8,
                    gap_across: 2.8,
                    ..PitchLink::default()
                },
                ..Fibonacci::default()
            }),
            shape(ShapeKind::Circle, f.len(7.5), 0.0),
        )
    }
}

fn nautilus(f: &Fit) -> Pattern {
    // Trous de plus en plus grands vers le bord, comme les spires.
    let mut c = Controller::new(1, Geometry::Point { at: f.center });
    c.size = Some(Influence::new(f.len(90.0), f.len(1.0)));
    Pattern {
        controllers: vec![c],
        ..Pattern::new(
            Layout::Spiral(Spiral {
                kind: SpiralKind::Logarithmic,
                growth: 0.25,
                // Près du centre, l'écart entre spires (un quart du rayon)
                // doit loger un trou et une nervure : départ décalé de 2 RIB.
                start: f.len(16.0) + 2.0 * RIB,
                spacing: f.len(5.0),
                spacing_mode: SpiralSpacing::Constant,
                orient: true,
                pitch_link: PitchLink {
                    mode: PitchMode::Gap,
                    gap: 2.0,
                    gap_across: 2.0,
                    ..PitchLink::default()
                },
                ..Spiral::default()
            }),
            shape(ShapeKind::Circle, f.len(12.0), 0.0),
        )
    }
}

fn slot_waves(f: &Fit) -> Pattern {
    let length = f.len(14.0);
    let width = round1(length * 0.25);
    // Pente maximale de la vague : 2π·7/72 ≈ 0,61 (31°) ; deux rangées
    // voisines, parallèles, restent séparées de pitch_y·cos 31°.
    Pattern::new(
        Layout::Grid(Grid {
            pattern: GridPattern::Square,
            pitch_x: length + 2.0,
            pitch_y: round1((width + RIB) / 0.85),
            wave: Some(GridWave {
                axis: WaveAxis::Rows,
                amplitude: f.len(7.0),
                wavelength: f.len(72.0),
                ..GridWave::default()
            }),
            ..Grid::default()
        }),
        shape(ShapeKind::Slot { aspect: 0.25 }, length, 0.0),
    )
}

fn triangles(f: &Fit) -> Pattern {
    let size = f.len(10.0);
    let pitch_x = round1((size + 2.0 * RIB) * 3f64.sqrt() / 4.0);
    let pitch_y = pitch_x * 3f64.sqrt();
    Pattern::new(
        Layout::Grid(Grid {
            pattern: GridPattern::Square,
            pitch_x,
            pitch_y,
            alternate: Some(Alternate {
                mode: AlternateMode::Checker,
                rotation: 180.0,
                offset_x: 0.0,
                offset_y: pitch_y / 3.0,
            }),
            ..Grid::default()
        }),
        shape(ShapeKind::Polygon { sides: 3 }, size, 0.0),
    )
}

fn basketweave(f: &Fit) -> Pattern {
    let length = f.len(12.0);
    let width = round1(length * 0.28);
    let pitch = round1((length + width) / 2.0 + RIB);
    Pattern::new(
        Layout::Grid(Grid {
            pattern: GridPattern::Square,
            pitch_x: pitch,
            pitch_y: pitch,
            alternate: Some(Alternate {
                mode: AlternateMode::Checker,
                rotation: 90.0,
                ..Alternate::default()
            }),
            ..Grid::default()
        }),
        shape(ShapeKind::Slot { aspect: 0.28 }, length, 0.0),
    )
}

fn waves(f: &Fit) -> Pattern {
    let size = f.len(5.0);
    let c0 = f.center;
    let mut c = Controller::new(
        1,
        Geometry::Line {
            a: c0 + Vec2::new(-f.len(40.0), -f.len(16.0)),
            b: c0 + Vec2::new(f.len(40.0), f.len(16.0)),
        },
    );
    c.extend = true;
    let mut inf = Influence::new(f.radius(), f.len(1.4));
    inf.repeat = Some(Repeat {
        period: f.len(30.0),
        wave: Wave::Sine,
        phase: 0.0,
        everywhere: true,
    });
    c.size = Some(inf);
    Pattern {
        controllers: vec![c],
        ..Pattern::new(
            Layout::Grid(Grid {
                pattern: GridPattern::Hexagonal,
                pitch_x: size + RIB,
                pitch_y: size + RIB,
                ..Grid::default()
            }),
            shape(ShapeKind::Circle, size, 0.0),
        )
    }
}

// Labyrinthe et empreinte : graine, échelle, taux et lissage choisis pour
// une nervure ≥ 1 mm sur les plaques usuelles (ventilateurs de 60 et
// 120 mm, plaque ronde de 120 mm, plaque de référence) ; la réaction-
// diffusion ne la garantit pas sur toute plaque (`bridge.thin` le dit).
fn maze(f: &Fit) -> Pattern {
    Pattern::new(
        Layout::Turing(Turing {
            preset: TuringPreset::Labyrinth,
            scale: f.len(3.4),
            open: 35.0,
            smoothing: 0.4,
            angle: 0.0,
            seed: 4,
        }),
        Shape::default(),
    )
}

fn fingerprint(f: &Fit) -> Pattern {
    Pattern::new(
        Layout::Turing(Turing {
            preset: TuringPreset::Fingerprint,
            scale: f.len(3.4),
            open: 30.0,
            smoothing: 0.8,
            angle: 30.0,
            seed: 6,
        }),
        Shape::default(),
    )
}

fn leaf(f: &Fit) -> Pattern {
    Pattern::new(
        Layout::Veins(Veins {
            roots: VeinRoots::Points,
            points: Vec::new(),
            spacing: f.len(5.5),
            coverage: 95.0,
            depth: 7,
            trunk: f.len(4.2),
            tip: 1.2,
            smoothing: 0.5,
            angle: 90.0,
            bias: 0.25,
            seed: 1,
        }),
        Shape::default(),
    )
}

fn truchet(f: &Fit) -> Pattern {
    Pattern::new(
        Layout::Truchet(Truchet {
            tile: TruchetTile::Arcs,
            side: f.len(12.0),
            width: f.len(2.4),
            bridge: RIB,
            proportion: 0.5,
            seed: 7,
            ..Truchet::default()
        }),
        Shape::default(),
    )
}

fn wood(f: &Fit) -> Pattern {
    Pattern::new(
        Layout::Voronoi(Voronoi {
            spacing: f.len(9.0),
            relax: 2,
            seed: 5,
            rib: 1.6,
            fillet: f.len(1.2),
            stretch: 4.0,
            stretch_angle: 0.0,
        }),
        Shape::default(),
    )
}

fn swirl(f: &Fit) -> Pattern {
    Pattern::new(
        Layout::Flow(Flow {
            spacing: f.len(6.0),
            angle: 0.0,
            width: f.len(2.4),
            ends: FlowEnds::Round,
            swirl: Some(FlowSwirl {
                center: f.center,
                inward: 30.0,
            }),
            fill: true,
            ..Flow::default()
        }),
        Shape::default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::step;
    use crate::pipeline::Pipeline;
    use crate::region::Region;
    use crate::Severity;

    #[test]
    fn identifiers_are_unique_and_found() {
        for (i, m) in MOTIFS.iter().enumerate() {
            assert!(MOTIFS[i + 1..].iter().all(|o| o.id != m.id), "{}", m.id);
            assert_eq!(find(m.id).map(|f| f.id), Some(m.id));
        }
        assert!(MOTIFS.len() >= 12);
        assert!(find("inconnu").is_none());
    }

    #[test]
    fn reference_plate_has_unit_scale() {
        let f = Fit::of(&Plate::default());
        assert!((f.k - 1.0).abs() < 1e-3, "{}", f.k);
    }

    /// Plaque de 200 × 150 mm en 3 mm : aucune erreur, nervure minimale
    /// ≥ 1 mm, export STEP accepté (R-028).
    #[test]
    fn every_motif_is_sound_on_the_reference_plate() {
        for m in &MOTIFS {
            let p = m.project();
            assert_eq!(p.plate, Plate::default());
            assert_eq!(p.plate.thickness, 3.0);
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            let errors: Vec<_> = f
                .issues
                .iter()
                .filter(|i| i.severity == Severity::Error)
                .collect();
            assert!(errors.is_empty(), "{} : {errors:?}", m.id);
            assert!(f.metrics.holes > 0, "{}", m.id);
            if let Some(b) = f.metrics.bridge_min {
                assert!(b >= 1.0, "{} : nervure {b}", m.id);
            }
            assert_eq!(f.metrics.thin_bridges, 0, "{} : {:?}", m.id, f.issues);
            assert!(
                step::step_file(&p, &f, "2026-12-01T00:00:00").is_ok(),
                "{} : STEP refusé",
                m.id
            );
        }
    }

    /// Plaque ronde de 120 mm : toutes les perforations restent dans la
    /// zone utile.
    #[test]
    fn every_motif_stays_in_a_round_plate() {
        let base = Project {
            plate: Plate {
                outline: Outline::Circle,
                width: 120.0,
                height: 120.0,
                ..Plate::default()
            },
            ..Project::default()
        };
        let zone = Region::polygon(base.plate.perforable().remove(0));
        for m in &MOTIFS {
            let p = m.apply(&base);
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(!f.has_errors(), "{} : {:?}", m.id, f.issues);
            assert!(f.metrics.holes > 0, "{}", m.id);
            assert_eq!(f.metrics.thin_bridges, 0, "{} : {:?}", m.id, f.issues);
            let d = crate::export::Drawing::new(&p, &f);
            for c in d.inner_contours() {
                for q in c.tessellated(0.01) {
                    let s = zone.sdf(q);
                    assert!(s < 0.06, "{} : perforation hors zone ({s:.3} mm)", m.id);
                }
            }
        }
    }

    #[test]
    fn applying_keeps_plate_features_and_fabrication() {
        let mut base = crate::templates::fan_grill(120).unwrap();
        base.fabrication.min_bridge = 1.2;
        base.name = "Ma grille".into();
        // Plaque sans perforation (R-038) : le motif choisi les réactive.
        base.perforate = false;
        for m in &MOTIFS {
            let p = m.apply(&base);
            assert!(p.perforate);
            assert_eq!(p.plate, base.plate);
            assert_eq!(p.features, base.features);
            assert_eq!(p.fabrication, base.fabrication);
            assert_eq!(p.name, base.name);
            assert_eq!(p.version, base.version);
        }
    }

    #[test]
    fn motifs_follow_the_plate_size() {
        let small = Fit::of(&Plate {
            width: 100.0,
            height: 75.0,
            margin: 3.0,
            ..Plate::default()
        });
        let big = Fit::of(&Plate {
            width: 400.0,
            height: 300.0,
            margin: 12.0,
            ..Plate::default()
        });
        assert!((small.k - 0.5f64.sqrt()).abs() < 1e-3, "{}", small.k);
        assert!((big.k - 2f64.sqrt()).abs() < 1e-3, "{}", big.k);
        let Layout::Mesh(a) = honeycomb(&small).layout else {
            panic!()
        };
        let Layout::Mesh(b) = honeycomb(&big).layout else {
            panic!()
        };
        assert!(a.pitch < b.pitch);
        assert_eq!(a.rib, b.rib);
    }

    #[test]
    fn thumbnails_are_drawn() {
        for m in MOTIFS.iter().filter(|m| !matches!(m.id, "maze" | "fingerprint")) {
            let t = thumbnail(m);
            assert_eq!((t.width, t.height), (120.0, 90.0));
            assert!(t.path.matches('M').count() >= 2, "{}", m.id);
        }
    }

    #[test]
    fn projects_round_trip_through_json() {
        for m in &MOTIFS {
            let p = m.project();
            assert_eq!(Project::from_json(&p.to_json()).unwrap(), p, "{}", m.id);
        }
    }
}

