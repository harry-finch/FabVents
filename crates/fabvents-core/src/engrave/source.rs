//! Tracés guillochés de la disposition Chemin (R-036, ADR-0024).
//!
//! Un Chemin peut prendre ses tracés d'un générateur guilloché plutôt que
//! de tracés dessinés : le sien (générateur, masque, centre), ou celui d'un
//! calque de gravure, dont il suit alors les réglages et la modulation par
//! les contrôleurs. Les courbes sont celles du générateur **avant**
//! l'évitement des perforations (pas de dépendance circulaire
//! perforations → évitement → gravure → perforations), découpées par le
//! masque seulement :
//!
//! ```text
//! générateur (modulé si le calque lié suit des contrôleurs)
//!   ─► échantillonnage fin (SAMPLING / 4)
//!   ─► découpe par la région du masque (sans les obstacles)
//!   ─► simplification (SIMPLIFY)        ─► tracés (`Curve`, sans congé)
//! ```
//!
//! Chaque sommet d'un tracé, et chaque point de ses cordes, reste à
//! [`DEVIATION`] au plus de la courbe exacte. Les perforations y sont
//! posées exactement comme sur des tracés dessinés ; « Convertir en
//! tracés » ([`freeze`]) écrit ces mêmes tracés dans `paths` : la
//! géométrie des trous est identique avant et après.

use super::{clip, generate_lines, region, simplify, validate_layer, validate_source};
use crate::field::Field;
use crate::issue::{Issue, Severity};
use crate::project::{
    Controller, Curve, EngraveLayer, Engraving, GuillocheSource, Layout, PathLayout, PathSource,
    Plate, Project,
};
use std::borrow::Cow;

/// Tolérance passée au générateur : échantillonnage à `SAMPLING / 4`
/// (0,2 µm) de la courbe exacte.
pub const SAMPLING: f64 = 0.0008;

/// Tolérance de simplification des tracés (mm).
pub const SIMPLIFY: f64 = 0.0006;

/// Écart au plus entre un tracé et la courbe exacte du générateur (mm).
pub const DEVIATION: f64 = SAMPLING / 4.0 + SIMPLIFY;

/// Champ du calque lié dans les messages du Chemin.
pub const LAYER_FIELD: &str = "layout.source.layer";

/// Calque dont un Chemin suit les courbes : sa source guillochée vue comme
/// un calque (identifiant 0), ou le calque lié. `None` : tracés dessinés,
/// ou calque lié introuvable.
pub fn layer<'a>(
    source: &'a PathSource,
    engraving: &'a Engraving,
) -> Option<Cow<'a, EngraveLayer>> {
    match source {
        PathSource::Drawn => None,
        PathSource::Guilloche(g) => Some(Cow::Owned(g.layer())),
        PathSource::Layer { layer } => engraving
            .layers
            .iter()
            .find(|l| l.id == *layer)
            .map(Cow::Borrowed),
    }
}

/// Erreurs de la source d'un Chemin : réglages de la source guillochée
/// (champs `layout.source.…`), ou calque lié introuvable
/// (`layout.path_layer_missing`) ou en erreur (`layout.path_layer_invalid`,
/// ses propres erreurs étant signalées sur le calque).
pub fn validate(source: &PathSource, engraving: &Engraving) -> Vec<Issue> {
    match source {
        PathSource::Drawn => Vec::new(),
        PathSource::Guilloche(g) => validate_source(g),
        PathSource::Layer { layer } => match engraving.layers.iter().find(|l| l.id == *layer) {
            None => {
                vec![Issue::error("layout.path_layer_missing", LAYER_FIELD).value(*layer as f64)]
            }
            Some(l) if !validate_layer(l).is_empty() => {
                vec![Issue::error("layout.path_layer_invalid", LAYER_FIELD).value(*layer as f64)]
            }
            Some(_) => Vec::new(),
        },
    }
}

/// Tracés du générateur de `layer` (valide) sur la plaque : courbes du
/// générateur, modulées si le calque suit des contrôleurs (`controllers` :
/// ceux du projet), découpées par la région de son masque et simplifiées.
/// Erreur du générateur (`engraving.too_dense`,
/// `engraving.spacing_not_positive`) : champ `layout.source.<réglage>` pour
/// une source propre, [`LAYER_FIELD`] pour un calque lié.
pub fn curves(
    layer: &EngraveLayer,
    source: &PathSource,
    plate: &Plate,
    controllers: &[Controller],
) -> Result<Vec<Curve>, Issue> {
    let field = layer.follow.any().then(|| Field::new(controllers));
    let base = region::mask(&layer.mask, plate);
    let mut issues = Vec::new();
    let Some(raw) = generate_lines(layer, &base, SAMPLING, field.as_ref(), &mut issues) else {
        return match issues.into_iter().find(|i| i.severity == Severity::Error) {
            Some(mut e) => {
                e.field = Some(match source {
                    PathSource::Layer { .. } => LAYER_FIELD.to_string(),
                    _ => format!("layout.source.{}", e.field.as_deref().unwrap_or("")),
                });
                Err(e)
            }
            // Masque hors de la plaque : aucun tracé.
            None => Ok(Vec::new()),
        };
    };
    let mut clipper = clip::Clipper::new(&super::stroke_region(layer, &base));
    let mut out = Vec::new();
    for line in &raw {
        for piece in clipper.clip(line) {
            let s = simplify(&piece, SIMPLIFY);
            if s.points.len() >= 2 {
                out.push(Curve {
                    points: s.points,
                    closed: s.closed,
                    fillets: Vec::new(),
                });
            }
        }
    }
    Ok(out)
}

/// Tracés de la source du Chemin d'un projet ; `None` : pas un Chemin,
/// tracés dessinés, ou calque lié introuvable (erreur de
/// [`validate`]).
pub fn project_curves(p: &Project) -> Option<Result<Vec<Curve>, Issue>> {
    let Layout::Path(l) = &p.layout else {
        return None;
    };
    let layer = layer(&l.source, &p.engraving)?;
    Some(curves(&layer, &l.source, &p.plate, &p.controllers))
}

/// « Convertir en tracés » : le projet dont le Chemin prend pour tracés
/// dessinés les courbes de sa source guillochée (les tracés dessinés
/// précédents sont remplacés), source revenue aux tracés dessinés. La
/// géométrie des perforations est inchangée. Erreurs : `layout.not_path`
/// (la disposition n'est pas un Chemin), `layout.path_drawn` (déjà des
/// tracés dessinés), erreurs de la source.
pub fn freeze(p: &Project) -> Result<Project, Issue> {
    let Layout::Path(l) = &p.layout else {
        return Err(Issue::error("layout.not_path", "layout.mode"));
    };
    if l.source == PathSource::Drawn {
        return Err(Issue::error("layout.path_drawn", "layout.source"));
    }
    if let Some(e) = validate(&l.source, &p.engraving).into_iter().next() {
        return Err(e);
    }
    let paths = match project_curves(p) {
        Some(r) => r?,
        None => return Err(Issue::error("layout.path_layer_missing", LAYER_FIELD)),
    };
    let mut q = p.clone();
    q.layout = Layout::Path(PathLayout {
        paths,
        source: PathSource::Drawn,
        ..l.clone()
    });
    Ok(q)
}

/// Source guillochée du Chemin d'un projet vue comme un calque (sa source
/// propre, ou la source par défaut si le Chemin n'en a pas encore), et
/// l'adaptation des préréglages à ses perforations
/// ([`super::presets::Fit::for_holes`] : unité d'écart = espacement le
/// long du tracé).
pub fn fit(p: &Project) -> (EngraveLayer, super::presets::Fit) {
    let (layer, spacing) = match &p.layout {
        Layout::Path(l) => (
            match &l.source {
                PathSource::Guilloche(g) => g.layer(),
                _ => GuillocheSource::default().layer(),
            },
            l.spacing,
        ),
        _ => (
            GuillocheSource::default().layer(),
            PathLayout::default().spacing,
        ),
    };
    let fit = super::presets::Fit::for_holes(&layer, &p.plate, spacing);
    (layer, fit)
}

/// Générateur `kind` à ses réglages de départ pour la source guillochée
/// du Chemin d'un projet ([`fit`]). La rosette part d'anneaux qui ne se
/// croisent pas (six lobes, écart d'une fois et demie l'espacement des
/// perforations, amplitude de 0,3 espacement, amortie vers le centre) :
/// des rangées de trous nettes ; les autres générateurs partent de leur
/// préréglage de départ ([`super::presets::for_kind_fit`]).
pub fn for_kind(p: &Project, kind: &str) -> Option<crate::project::Generator> {
    let (_, f) = fit(p);
    if kind != "rosette" {
        return super::presets::for_kind_fit(kind, &f);
    }
    let r2 = |v: f64| (v * 100.0).round() / 100.0;
    let u = f.unit;
    Some(crate::project::Generator::Rosette(
        crate::project::Rosette {
            lobes: 6,
            radius: if f.r_in > 0.0 {
                r2(f.r_in + u)
            } else {
                r2(2.0 * u)
            },
            spacing: r2(1.5 * u),
            amplitude: r2(0.3 * u),
            phase: 0.0,
            damping: 0.5,
            harmonic: 0.0,
            rank: 3,
        },
    ))
}

/// Nombre de nœuds de tracés (taille d'une conversion).
pub fn nodes(curves: &[Curve]) -> usize {
    curves.iter().map(|c| c.points.len()).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Vec2;
    use crate::issue::Severity;
    use crate::pipeline::{Hole, Pipeline};
    use crate::project::{
        EngraveMask, Generator, GuillocheSource, Influence, Rosette, Shape, ShapeKind,
    };
    use crate::trig::{atan2_deg, cos_sin_deg};

    const C: Vec2 = Vec2 { x: 100.0, y: 100.0 };

    fn rosette(amplitude: f64) -> Generator {
        Generator::Rosette(Rosette {
            lobes: 6,
            radius: 40.0,
            spacing: 8.0,
            amplitude,
            phase: 0.0,
            damping: 0.0,
            harmonic: 0.0,
            rank: 3,
        })
    }

    fn dial() -> EngraveMask {
        EngraveMask::Dial {
            center: C,
            outer: 76.0,
            inner: 0.0,
        }
    }

    /// Plaque 200 × 200, trous ronds de 2 mm à 5 mm le long de la source.
    fn project(source: PathSource) -> Project {
        Project {
            plate: Plate {
                width: 200.0,
                height: 200.0,
                corner_radius: 0.0,
                margin: 5.0,
                ..Plate::default()
            },
            shape: Shape {
                kind: ShapeKind::Circle,
                size: 2.0,
                ..Shape::default()
            },
            layout: Layout::Path(PathLayout {
                spacing: 5.0,
                source,
                ..PathLayout::default()
            }),
            ..Project::default()
        }
    }

    fn own(amplitude: f64) -> PathSource {
        PathSource::Guilloche(GuillocheSource {
            generator: rosette(amplitude),
            mask: dial(),
            center: None,
        })
    }

    /// Projet dont le Chemin suit le calque de gravure 3.
    fn linked(amplitude: f64) -> Project {
        let mut p = project(PathSource::Layer { layer: 3 });
        p.engraving.layers.push(EngraveLayer {
            id: 3,
            generator: rosette(amplitude),
            mask: dial(),
            ..EngraveLayer::default()
        });
        p
    }

    /// Rayon de l'anneau k de la rosette (n = 6, R₀ = 40, d = 8) à θ.
    fn ring(k: usize, amplitude: f64, theta: f64) -> f64 {
        40.0 + 8.0 * k as f64 + amplitude * cos_sin_deg(6.0 * theta).1
    }

    /// Anneau le plus proche du trou, et l'écart radial (borne de la
    /// distance à la courbe).
    fn nearest(h: &Hole, amplitude: f64) -> (usize, f64) {
        let d = h.center - C;
        let theta = atan2_deg(d.y, d.x);
        (0..5)
            .map(|k| (k, (d.length() - ring(k, amplitude, theta)).abs()))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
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

    /// Longueur de l'anneau k entre les angles a et b (degrés, a < b).
    fn arc(k: usize, amplitude: f64, a: f64, b: f64) -> f64 {
        let n = 400;
        let point = |t: f64| {
            let (c, s) = cos_sin_deg(t);
            Vec2::new(c, s) * ring(k, amplitude, t)
        };
        (0..n)
            .map(|i| {
                let t0 = a + (b - a) * i as f64 / n as f64;
                let t1 = a + (b - a) * (i + 1) as f64 / n as f64;
                point(t0).distance(point(t1))
            })
            .sum()
    }

    #[test]
    fn rosette_holes_lie_on_the_curves_at_the_spacing() {
        let p = project(own(2.0));
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(
            f.issues.iter().all(|i| i.severity != Severity::Error),
            "{:?}",
            f.issues
        );
        let mut rings: Vec<Vec<f64>> = vec![Vec::new(); 5];
        for h in f.holes {
            let (k, e) = nearest(h, 2.0);
            assert!(e <= 0.001, "trou {:?} à {e} mm de l'anneau {k}", h.center);
            let d = h.center - C;
            rings[k].push(atan2_deg(d.y, d.x).rem_euclid(360.0));
        }
        for (k, angles) in rings.iter_mut().enumerate() {
            angles.sort_by(f64::total_cmp);
            let length = arc(k, 2.0, 0.0, 360.0);
            assert_eq!(angles.len(), (length / 5.0).round() as usize, "anneau {k}");
            for i in 0..angles.len() {
                let a = angles[i];
                let b = if i + 1 < angles.len() {
                    angles[i + 1]
                } else {
                    angles[0] + 360.0
                };
                let s = arc(k, 2.0, a, b);
                assert!((s / 5.0 - 1.0).abs() <= 0.01, "anneau {k} : {s}");
            }
        }
    }

    #[test]
    fn linked_layer_moves_the_holes_with_its_amplitude() {
        let mut p = linked(2.0);
        let mut pl = Pipeline::new();
        let before = pl.compute(&p).fingerprint();
        assert_eq!(
            before,
            Pipeline::new().compute(&project(own(2.0))).fingerprint()
        );
        // Épaisseur d'outil, garde, visibilité : courbes inchangées, pas de
        // nouvelle pose.
        p.engraving.layers[0].tool = 0.3;
        p.engraving.layers[0].guard = 1.0;
        p.engraving.layers[0].visible = false;
        pl.compute(&p);
        assert!(!pl.last_runs[0]);
        // Amplitude du calque : les trous suivent.
        p.engraving.layers[0].generator = rosette(3.0);
        let print = pl.compute(&p).fingerprint();
        assert!(pl.last_runs[0]);
        assert_ne!(print, before);
        let f = pl.compute(&p);
        assert!(!f.holes.is_empty());
        for h in f.holes {
            let (k, e) = nearest(h, 3.0);
            assert!(e <= 0.001, "trou {:?} à {e} mm de l'anneau {k}", h.center);
        }
    }

    #[test]
    fn linked_layer_that_follows_a_controller_gives_its_modulated_curves() {
        let mut p = linked(2.0);
        let plain = Pipeline::new().compute(&p).fingerprint();
        let mut c = crate::project::Controller::new(1, crate::project::Geometry::Point { at: C });
        c.size = Some(Influence::new(40.0, 0.0));
        p.controllers.push(c);
        // Le calque ne suit pas les contrôleurs : les trous sont ceux
        // d'avant (le canal Taille ne joue que sur la taille des trous).
        let layer_only = |p: &Project| {
            Pipeline::new()
                .compute(p)
                .holes
                .iter()
                .map(|h| h.center)
                .collect::<Vec<_>>()
        };
        let still = layer_only(&p);
        p.engraving.layers[0].follow.size = true;
        let moved = layer_only(&p);
        assert_ne!(still, moved);
        // Loin du contrôleur (au-delà de sa portée), l'amplitude est celle du
        // calque.
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert_ne!(f.fingerprint(), plain);
        for h in f.holes.iter().filter(|h| h.center.distance(C) > 45.0) {
            let (_, e) = nearest(h, 2.0);
            assert!(e <= 0.001, "{e}");
        }
    }

    #[test]
    fn converting_to_paths_keeps_the_holes() {
        for p in [project(own(2.0)), linked(2.5)] {
            let before: Vec<Hole> = Pipeline::new().compute(&p).holes.to_vec();
            let q = freeze(&p).unwrap();
            let Layout::Path(l) = &q.layout else { panic!() };
            assert_eq!(l.source, PathSource::Drawn);
            assert_eq!(l.paths.len(), 5);
            assert!(l.paths.iter().all(|c| c.closed && c.fillets.is_empty()));
            // Nœuds : quelques centaines par anneau.
            let n = nodes(&l.paths);
            assert!(n < 12_000, "{n} nœuds");
            let mut pl = Pipeline::new();
            let after = pl.compute(&q);
            assert_eq!(after.holes.len(), before.len());
            for (a, b) in before.iter().zip(after.holes) {
                assert_eq!(a.center, b.center);
                assert_eq!(a.angle, b.angle);
                assert_eq!(a.size, b.size);
            }
            // Relu depuis le fichier : même géométrie au micron.
            let r = Project::from_json(&q.to_json()).unwrap();
            assert_eq!(
                Pipeline::new().compute(&r).fingerprint(),
                crate::pipeline::fingerprint(&before)
            );
            // Une seconde conversion est refusée.
            assert_eq!(freeze(&q).unwrap_err().code, "layout.path_drawn");
        }
        assert_eq!(
            freeze(&Project::default()).unwrap_err().code,
            "layout.not_path"
        );
    }

    #[test]
    fn overlapping_holes_of_neighbouring_curves_are_reported() {
        // Anneaux à 6 mm, amplitude 3, en opposition d'un anneau au
        // suivant : deux anneaux voisins se touchent aux pincements, leurs
        // trous de 4 mm s'y chevauchent.
        let mut g = rosette(3.0);
        if let Generator::Rosette(r) = &mut g {
            r.phase = 180.0;
            r.spacing = 6.0;
        }
        let mut p = project(PathSource::Guilloche(GuillocheSource {
            generator: g,
            mask: dial(),
            center: None,
        }));
        p.shape.size = 4.0;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(
            f.metrics.overlaps > 0 && f.issues.iter().any(|i| i.code == "holes.merged"),
            "{:?}",
            f.issues
        );
    }

    #[test]
    fn source_errors_are_reported_on_the_layout() {
        let mut p = project(PathSource::Layer { layer: 9 });
        assert_eq!(errors(&p), ["layout.path_layer_missing"]);
        let mut q = linked(2.0);
        if let Generator::Rosette(r) = &mut q.engraving.layers[0].generator {
            r.spacing = 0.0;
        }
        let e = errors(&q);
        assert!(e.contains(&"layout.path_layer_invalid"), "{e:?}");
        p.layout = project(PathSource::Guilloche(GuillocheSource {
            generator: rosette(-1.0),
            mask: dial(),
            center: None,
        }))
        .layout;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let i = f
            .issues
            .iter()
            .find(|i| i.severity == Severity::Error)
            .unwrap();
        assert_eq!(
            (i.code, i.field.as_deref()),
            (
                "value.must_be_non_negative",
                Some("layout.source.amplitude")
            )
        );
        // Masque hors de la plaque : aucun tracé, aucune perforation.
        p.layout = project(PathSource::Guilloche(GuillocheSource {
            generator: rosette(2.0),
            mask: EngraveMask::Dial {
                center: Vec2::new(-500.0, 0.0),
                outer: 10.0,
                inner: 0.0,
            },
            center: None,
        }))
        .layout;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(f.holes.is_empty());
        assert!(f.issues.iter().any(|i| i.code == "holes.none"));
    }

    #[test]
    fn rosette_starter_gives_clean_rows_of_holes() {
        // Zone utile entière, perforations de 2 mm à 5 mm : anneaux à
        // 7,5 mm d'amplitude 1,5, aucun chevauchement.
        let mut p = project(PathSource::Guilloche(GuillocheSource::default()));
        let g = for_kind(&p, "rosette").unwrap();
        let Generator::Rosette(r) = &g else { panic!() };
        assert_eq!((r.lobes, r.spacing, r.amplitude), (6, 7.5, 1.5));
        if let Layout::Path(l) = &mut p.layout {
            l.source = PathSource::Guilloche(GuillocheSource {
                generator: g,
                ..GuillocheSource::default()
            });
        }
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(f.holes.len() > 300, "{}", f.holes.len());
        assert_eq!(f.metrics.overlaps, 0);
        assert!(for_kind(&p, "spirograph").is_some() && for_kind(&p, "rien").is_none());
    }

    #[test]
    fn source_is_written_only_when_guilloche() {
        let drawn = project(PathSource::Drawn);
        assert!(!drawn.to_json().contains("source"));
        // Projet v5 : Chemin dessiné, lu tel quel.
        let v5 = r#"{"format":"fabvents.project","version":5,"layout":{"mode":"path","paths":[{"points":[{"x":10.0,"y":10.0},{"x":90.0,"y":40.0}],"closed":false}],"spacing":8.0,"rows":1,"row_gap":8.0,"orient":true}}"#;
        let p = Project::from_json(v5).unwrap();
        let Layout::Path(l) = &p.layout else { panic!() };
        assert_eq!(l.source, PathSource::Drawn);
        assert!(!p.to_json().contains("source"));
        for src in [own(2.0), PathSource::Layer { layer: 3 }] {
            let p = project(src);
            let json = p.to_json();
            assert!(json.contains(r#""source":{"type":"#), "{json}");
            assert_eq!(Project::from_json(&json).unwrap(), p);
        }
        let json = r#"{"format":"fabvents.project","version":6,"layout":{"mode":"path","source":{"type":"guilloche"}}}"#;
        let p = Project::from_json(json).unwrap();
        let Layout::Path(l) = &p.layout else { panic!() };
        assert_eq!(l.source, PathSource::Guilloche(GuillocheSource::default()));
        assert!(!Pipeline::new().compute(&p).holes.is_empty());
    }
}
