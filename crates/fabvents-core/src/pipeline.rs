//! Calcul d'un motif par étages, avec cache :
//!
//! ```text
//! germes   (plaque, disposition, contrôleurs d'espacement ;  ─┐
//!           forme et contrôleurs de taille si le pas est lié) │
//! trous    (germes, forme, contrôleurs, bords, zone,          │
//!           éléments, taille mini)                            ├ recalculé seulement
//! mesures  (trous, nervure mini)                              │ si ses entrées changent
//! découpe  (trous qui se chevauchent ou dépassent : booléens) ─┘
//! ```
//!
//! Un trou isolé et entièrement dans la zone reste exact (cercle, arcs) ;
//! seuls les trous qui se chevauchent, ou qui dépassent du bord en mode
//! « découpe au contour », passent par les booléens et deviennent des
//! polygones (`cuts`).
//!
//! Déplacer un contrôleur de taille ne relance pas la disposition ; changer
//! la nervure minimale ne relance que les mesures.
//!
//! Le labyrinthe de Turing ajoute un étage avant les germes : la
//! simulation (préréglage, échelle, direction, graine, plaque, canaux
//! Espacement et Angle). Le taux d'ouverture, le lissage, le canal Taille
//! et les éléments de plaque ne relancent que ses contours (germes).
//!
//! Plaque sans perforation (`Project::perforate` faux, R-038) : ni
//! simulation ni tracés guillochés du Chemin, aucun germe, aucun trou ;
//! les étages suivants (découpe vide, pièces STEP, gravure) tournent comme
//! d'habitude.

use crate::boolean::{cut, Cut};
use crate::contour::Contour;
use crate::engrave::{self, EngraveMetrics, Engraved};
use crate::field::Field;
use crate::fit::{fit, Circles};
use crate::geom::Vec2;
use crate::issue::{Issue, Severity};
use crate::layout::{layout_seeds, Seeds, SizeRef};
use crate::metrics::{measure_with_overlaps, Metrics};
use crate::project::{
    Channel, Controller, Curve, EdgeMode, EngraveLayer, Fabrication, Feature, FeatureShape,
    FlowEnds, Layout, PathLayout, PathSource, Plate, Project, Scatter, Shape, ShapeKind, Turing,
};
use crate::region::Region;
use crate::rng::hash_unit;
use crate::shape::{HoleGeometry, PreparedShape};
use crate::solid::{self, SolidPlan};
use crate::validate::validate;
use serde::Serialize;

/// Flèche des arcs des trous découpés (mm) : écart de contour négligeable,
/// aire à 0,05 % près.
pub(crate) const CUT_TOLERANCE: f64 = 0.002;

/// Nombre maximal de perforations d'un motif.
pub const MAX_HOLES: usize = 150_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Hole {
    pub center: Vec2,
    /// Taille de référence (mm), après le canal Taille.
    pub size: f64,
    /// Angle (degrés), après le canal Angle et la disposition.
    pub angle: f64,
    pub geom: HoleGeometry,
}

impl Hole {
    pub fn contour(&self) -> Contour {
        self.geom.contour()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Stats {
    /// Germes placés par la disposition dans l'emprise de la plaque.
    pub seeds: usize,
    /// Trous retirés car hors de la zone perforable.
    pub removed_edge: usize,
    /// Trous retirés car plus petits que la taille minimale.
    pub removed_small: usize,
    /// Trous retirés par une disparition aléatoire.
    pub removed_cull: usize,
    /// Morceaux écartés de la forme dessinée (pièces détachées, îlots).
    pub shape_dropped: usize,
    /// Trous retirés car trop près d'un trou de fixation ou d'une zone réservée.
    pub removed_feature: usize,
    /// Trous fusionnés ou coupés au bord (devenus des polygones).
    pub merged: usize,
    /// Cellules du maillage dont le congé dépasse le cercle inscrit : elles
    /// deviennent ce cercle.
    pub fillet_limited: usize,
    /// Fentes de Truchet retirées car le canal Taille les rend trop larges
    /// pour leur tuile et le pont.
    pub too_wide: usize,
}

/// Résultat d'un calcul.
pub struct Frame<'a> {
    pub holes: &'a [Hole],
    /// Pour chaque trou : remplacé par les découpes (`cuts`).
    pub complex: &'a [bool],
    /// Perforations fusionnées ou coupées au bord (polygones fins, pour les
    /// aires).
    pub cuts: &'a [Cut],
    /// Les mêmes découpes aux contours exacts (arcs retrouvés), pour les
    /// exports.
    pub cut_contours: &'a [CutContour],
    pub metrics: Metrics,
    pub stats: Stats,
    pub issues: Vec<Issue>,
    /// Curseurs déclarés par une disposition scriptée.
    pub sliders: &'a [crate::script::Slider],
    /// Pièces à extruder et contrôles de l'export STEP, calculés seulement
    /// quand une dépouille ou des dalles sont demandées (sinon vide).
    pub plan: &'a SolidPlan,
    /// Gravure : traits ordonnés des calques visibles, et mesures.
    pub engraving: &'a Engraved,
}

impl Frame<'_> {
    pub fn has_errors(&self) -> bool {
        self.issues.iter().any(|i| i.severity == Severity::Error)
    }

    /// Empreinte de la géométrie (voir [`fingerprint`]).
    pub fn fingerprint(&self) -> String {
        fingerprint(self.holes)
    }
}

/// Empreinte de perforations au micromètre près (centres, tailles, aires ;
/// angles au millième de degré) : FNV-1a 64 bits, en hexadécimal. Deux
/// calculs du même projet, en natif ou en WebAssembly, donnent la même.
pub fn fingerprint(holes: &[Hole]) -> String {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    let mut eat = |v: f64| {
        let q = (v * 1e3).round() as i64;
        for b in q.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
        }
    };
    eat(holes.len() as f64);
    for hole in holes {
        eat(hole.center.x);
        eat(hole.center.y);
        eat(hole.size);
        eat(hole.angle);
        eat(hole.geom.area);
    }
    format!("{h:016x}")
}

#[derive(PartialEq)]
struct SeedsKey {
    layout: Layout,
    plate: Plate,
    /// Contrôleurs qui comptent pour les germes : canal Espacement pour les
    /// dispositions qui le suivent, tous pour les lignes fluides ; canaux
    /// Taille et Forme quand l'espacement est lié à la taille locale.
    spacing: Vec<Controller>,
    /// Éléments de plaque que contournent les lignes fluides, le
    /// labyrinthe, les nervures et les rangées le long du contour.
    features: Vec<Feature>,
    /// Forme des perforations, quand le pas est lié à la taille.
    shape: Option<Shape>,
    /// Simulation du labyrinthe de Turing dont les contours sont tirés.
    sim_gen: u64,
    /// Nervure minimale (nervures et lignes fluides de la v1.3 : écart
    /// entre les branches ou les rubans).
    min_bridge: f64,
    /// Tracés guillochés du Chemin dont les germes sont tirés (R-036).
    path_gen: u64,
    /// Perforations demandées (R-038) : sinon, aucun germe.
    perforate: bool,
}

/// Entrées des tracés guillochés d'un Chemin (R-036) : la source, le
/// calque qu'elle désigne (sans identifiant, visibilité, garde ni outil,
/// qui ne changent pas ses courbes), les contrôleurs s'il les suit, la
/// plaque.
#[derive(PartialEq)]
struct PathKey {
    source: PathSource,
    layer: Option<EngraveLayer>,
    controllers: Vec<Controller>,
    plate: Plate,
}

/// Entrées de la simulation du labyrinthe de Turing : la disposition sans
/// le taux d'ouverture ni le lissage, la plaque, les canaux Espacement et
/// Angle.
#[derive(PartialEq)]
struct SimKey {
    turing: Turing,
    plate: Plate,
    controllers: Vec<Controller>,
}

#[derive(PartialEq)]
struct HolesKey {
    seeds_gen: u64,
    plate: Plate,
    shape: Shape,
    controllers: Vec<Controller>,
    edge: EdgeMode,
    min_size: f64,
    features: Vec<Feature>,
}

#[derive(PartialEq)]
struct PlanKey {
    cut_gen: u64,
    plate: Plate,
    features: Vec<Feature>,
    fabrication: Fabrication,
}

#[derive(PartialEq)]
struct MetricsKey {
    holes_gen: u64,
    min_bridge: f64,
}

/// Calculs de calques de gravure gardés en plus de ceux en usage.
const ENGRAVE_SPARE: usize = 8;

/// Entrées d'un calque de gravure : ses réglages (sans visibilité ni
/// épaisseur d'outil), les contrôleurs qu'il suit, la plaque, les éléments
/// et les découpes.
#[derive(PartialEq)]
struct LayerKey {
    layer: EngraveLayer,
    controllers: Vec<Controller>,
    plate: Plate,
    features: Vec<Feature>,
    cut_gen: u64,
    tolerance: f64,
}

struct LayerCache {
    key: LayerKey,
    gen: u64,
    strokes: engrave::LayerStrokes,
    /// Plus petite distance entre traits voisins sous l'épaisseur d'outil
    /// mesurée (épaisseur, distance) : l'épaisseur n'est pas dans la clé,
    /// la changer ne refait que cette mesure.
    near: Option<(f64, Option<f64>)>,
}

#[derive(Default)]
pub struct Pipeline {
    sim_key: Option<SimKey>,
    sim: crate::turing::Simulation,
    sim_error: Option<Issue>,
    sim_gen: u64,
    /// La simulation du labyrinthe de Turing a été relancée au dernier appel.
    pub simulated: bool,
    path_key: Option<PathKey>,
    path_curves: Option<Result<Vec<Curve>, Issue>>,
    path_gen: u64,
    seeds_key: Option<SeedsKey>,
    seeds: Seeds,
    seeds_error: Option<Issue>,
    seeds_gen: u64,
    holes_key: Option<HolesKey>,
    holes: Vec<Hole>,
    /// Îlots de matière de chaque trou (labyrinthe de Turing), sinon vide.
    hole_islands: Vec<Vec<Vec<Vec2>>>,
    stats: Stats,
    holes_gen: u64,
    metrics_key: Option<MetricsKey>,
    metrics: Metrics,
    overlapping: Vec<bool>,
    metrics_gen: u64,
    cut_gen: u64,
    complex: Vec<bool>,
    cuts: Vec<Cut>,
    cut_contours: Vec<CutContour>,
    plan_key: Option<PlanKey>,
    plan: SolidPlan,
    empty_plan: SolidPlan,
    /// Étages recalculés au dernier appel (germes, trous, mesures, découpe,
    /// pièces de l'export STEP).
    pub last_runs: [bool; 5],
    /// Calques de gravure en cache (un par jeu d'entrées).
    engrave_cache: Vec<LayerCache>,
    engrave_gen: u64,
    /// Calques dont les traits ont été ordonnés (génération, ou rien pour
    /// un calque masqué ou en erreur).
    engrave_order: Option<Vec<Option<u64>>>,
    engraved: Engraved,
    empty_engraved: Engraved,
    /// Un calque de gravure au moins a été recalculé au dernier appel.
    pub engraved_run: bool,
    /// Sans gravure (solveur, vignettes) : l'étage n'est pas calculé.
    pub skip_engraving: bool,
}

impl Pipeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn compute(&mut self, p: &Project) -> Frame<'_> {
        // Le nom d'un contrôleur (R-048) n'agit pas sur la géométrie : retiré
        // avant les clés de cache, renommer ne recalcule rien.
        let unnamed;
        let p = if p.controllers.iter().any(|c| c.name.is_some()) {
            let mut q = p.clone();
            q.controllers.iter_mut().for_each(|c| c.name = None);
            unnamed = q;
            &unnamed
        } else {
            p
        };
        self.last_runs = [false; 5];
        self.simulated = false;
        self.engraved_run = false;
        let mut issues = validate(p);
        let invalid = issues.iter().any(|i| i.severity == Severity::Error);
        // Erreurs de gravure : signalées, mais seuls les calques en cause
        // ne sont pas calculés.
        issues.extend(engrave::validate(&p.engraving));
        if invalid {
            self.invalidate();
            // Plaque refusée (dimension négative ou nulle, tapée telle
            // quelle, R-041) : pas de surface.
            let plate_bad = issues.iter().any(|i| {
                i.severity == Severity::Error
                    && i.field.as_deref().is_some_and(|f| f.starts_with("plate."))
            });
            return Frame {
                holes: &[],
                complex: &[],
                cuts: &[],
                cut_contours: &[],
                metrics: Metrics {
                    plate_area: if plate_bad { 0.0 } else { p.plate.area() },
                    ..Metrics::default()
                },
                stats: Stats::default(),
                issues,
                plan: &self.empty_plan,
                sliders: &[],
                engraving: &self.empty_engraved,
            };
        }

        // Plaque sans perforation (R-038) : aucun germe, aucun trou ; la
        // disposition et la forme ne sont ni calculées ni contrôlées.
        let perforate = p.perforate;

        // Étage 0 : simulation du labyrinthe de Turing.
        let turing = match &p.layout {
            Layout::Turing(t) if perforate => Some(t),
            _ => None,
        };
        if let Some(t) = turing {
            let key = SimKey {
                turing: Turing {
                    open: 0.0,
                    smoothing: 0.0,
                    ..t.clone()
                },
                plate: p.plate.clone(),
                controllers: p
                    .controllers
                    .iter()
                    .filter(|c| c.spacing.is_some() || c.angle.is_some())
                    .map(|c| Controller {
                        size: None,
                        morph: None,
                        ..c.clone()
                    })
                    .collect(),
            };
            if self.sim_key.as_ref() != Some(&key) {
                let field = Field::new(&key.controllers);
                match crate::turing::simulate(
                    t,
                    &p.plate,
                    &field.channel(Channel::Spacing),
                    &field.channel(Channel::Angle),
                ) {
                    Ok(s) => {
                        self.sim = s;
                        self.sim_error = None;
                    }
                    Err(e) => {
                        self.sim = crate::turing::Simulation::default();
                        self.sim_error = Some(e);
                    }
                }
                self.sim_key = Some(key);
                self.sim_gen += 1;
                self.simulated = true;
            }
        }

        // Étage 0 bis : tracés d'une source guillochée du Chemin (R-036),
        // avant l'évitement des perforations : ils ne dépendent ni des
        // perforations ni de la gravure calculée.
        let path_source = match &p.layout {
            Layout::Path(l) if perforate && l.source != PathSource::Drawn => Some(l),
            _ => None,
        };
        if let Some(l) = path_source {
            let layer = engrave::source::layer(&l.source, &p.engraving);
            let key = PathKey {
                source: l.source.clone(),
                layer: layer.as_deref().map(|x| EngraveLayer {
                    id: 0,
                    visible: true,
                    guard: 0.0,
                    tool: 0.0,
                    ..x.clone()
                }),
                controllers: if layer.as_ref().is_some_and(|x| x.follow.any()) {
                    p.controllers.clone()
                } else {
                    Vec::new()
                },
                plate: p.plate.clone(),
            };
            if self.path_key.as_ref() != Some(&key) {
                self.path_curves = Some(match &layer {
                    Some(x) => engrave::source::curves(x, &l.source, &p.plate, &p.controllers),
                    None => Ok(Vec::new()),
                });
                self.path_key = Some(key);
                self.path_gen += 1;
            }
        }

        // Étage 1 : germes.
        let is_flow = matches!(p.layout, Layout::Flow(_));
        let veins = match &p.layout {
            Layout::Veins(v) => Some(v),
            _ => None,
        };
        // Lignes fluides selon les règles de la v1.3 : écart garanti de la
        // nervure minimale entre rubans.
        let flow = match &p.layout {
            Layout::Flow(f) if !f.legacy() => Some(f),
            _ => None,
        };
        let link = p.layout.linked_pitch();
        let spacing: Vec<Controller> = if turing.is_some() {
            // Labyrinthe : le canal Taille (taux local) règle les contours.
            p.controllers
                .iter()
                .filter(|c| c.size.is_some())
                .map(|c| Controller {
                    spacing: None,
                    angle: None,
                    morph: None,
                    ..c.clone()
                })
                .collect()
        } else if is_flow || veins.is_some() {
            p.controllers.clone()
        } else if link.is_some() {
            // Pas lié : le canal Espacement est inactif ; les dispositions
            // qui le suivent lisent la taille locale (canaux Taille et Forme).
            if p.layout.base_spacing().is_some() {
                p.controllers
                    .iter()
                    .filter(|c| c.size.is_some() || c.morph.is_some())
                    .map(|c| Controller {
                        spacing: None,
                        angle: None,
                        ..c.clone()
                    })
                    .collect()
            } else {
                Vec::new()
            }
        } else if p.layout.base_spacing().is_some() {
            p.controllers
                .iter()
                .filter(|c| c.spacing.is_some())
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        let key = SeedsKey {
            layout: p.layout.clone(),
            plate: p.plate.clone(),
            spacing,
            features: if is_flow
                || turing.is_some()
                || veins.is_some()
                || matches!(&p.layout, Layout::Contour(c) if c.around_features)
            {
                p.features.clone()
            } else {
                Vec::new()
            },
            shape: link.map(|_| p.shape.clone()),
            sim_gen: if turing.is_some() { self.sim_gen } else { 0 },
            min_bridge: if veins.is_some() || flow.is_some() {
                p.fabrication.min_bridge
            } else {
                0.0
            },
            path_gen: if path_source.is_some() {
                self.path_gen
            } else {
                0
            },
            perforate,
        };
        if self.seeds_key.as_ref() != Some(&key) {
            let field = Field::new(&key.spacing);
            let size = link.map(|l| SizeRef::new(l, &p.shape, &field));
            let result = match (turing, &self.sim_error, veins, flow) {
                _ if !perforate => Ok(Seeds::default()),
                (_, _, _, Some(f)) => crate::layout::flow_seeds(
                    f,
                    &p.plate,
                    &key.features,
                    &field.channel(Channel::Spacing),
                    &field,
                    p.fabrication.min_bridge,
                ),
                (_, _, Some(v), _) => crate::layout::veins_seeds(
                    v,
                    &p.plate,
                    &key.features,
                    p.fabrication.min_bridge,
                    &field,
                ),
                (Some(_), Some(e), _, _) => Err(e.clone()),
                (Some(t), None, _, _) => Ok(crate::layout::turing_seeds(
                    crate::turing::contours(
                        &self.sim,
                        t,
                        &p.plate,
                        &key.features,
                        &field.channel(Channel::Size),
                    ),
                    t,
                )),
                _ => {
                    // Chemin à source guillochée : ses tracés, posés comme
                    // des tracés dessinés.
                    let resolved;
                    let layout = match (path_source, &self.path_curves) {
                        (Some(l), Some(Ok(curves))) => {
                            resolved = Layout::Path(PathLayout {
                                paths: curves.clone(),
                                source: PathSource::Drawn,
                                ..l.clone()
                            });
                            Ok(&resolved)
                        }
                        (Some(_), Some(Err(e))) => Err(e.clone()),
                        _ => Ok(&p.layout),
                    };
                    layout.and_then(|layout| {
                        layout_seeds(
                            layout,
                            &p.plate,
                            &key.features,
                            &field.channel(Channel::Spacing),
                            &field,
                            size.as_ref(),
                        )
                    })
                }
            };
            match result {
                Ok(s) => {
                    self.seeds = s;
                    self.seeds_error = None;
                }
                Err(e) => {
                    self.seeds = Seeds::default();
                    self.seeds_error = Some(e);
                }
            }
            self.seeds_key = Some(key);
            self.seeds_gen += 1;
            self.last_runs[0] = true;
        }
        if let Some(e) = &self.seeds_error {
            issues.push(e.clone());
            self.holes_key = None;
            self.metrics_key = None;
            return Frame {
                holes: &[],
                complex: &[],
                cuts: &[],
                cut_contours: &[],
                metrics: Metrics {
                    plate_area: p.plate.area(),
                    ..Metrics::default()
                },
                stats: Stats::default(),
                issues,
                plan: &self.empty_plan,
                sliders: &[],
                engraving: &self.empty_engraved,
            };
        }

        issues.extend(self.seeds.issues.iter().cloned());

        // Étage 2 : trous.
        let key = HolesKey {
            seeds_gen: self.seeds_gen,
            plate: p.plate.clone(),
            shape: p.shape.clone(),
            controllers: p.controllers.clone(),
            edge: p.edge,
            min_size: p.fabrication.min_size,
            features: p.features.clone(),
        };
        if self.holes_key.as_ref() != Some(&key) {
            let (holes, stats, islands) = if perforate {
                build_holes(p, &self.seeds)
            } else {
                (Vec::new(), Stats::default(), Vec::new())
            };
            self.holes = holes;
            self.stats = stats;
            self.hole_islands = islands;
            self.holes_key = Some(key);
            self.holes_gen += 1;
            self.last_runs[1] = true;
        }
        if self.holes.len() > MAX_HOLES {
            issues.push(
                Issue::error("layout.too_many_holes", "layout.pitch_x").count(self.holes.len()),
            );
            return Frame {
                holes: &[],
                complex: &[],
                cuts: &[],
                cut_contours: &[],
                metrics: Metrics {
                    plate_area: p.plate.area(),
                    ..Metrics::default()
                },
                stats: self.stats,
                issues,
                plan: &self.empty_plan,
                sliders: &[],
                engraving: &self.empty_engraved,
            };
        }

        // Étage 3 : mesures.
        let key = MetricsKey {
            holes_gen: self.holes_gen,
            min_bridge: p.fabrication.min_bridge,
        };
        if self.metrics_key.as_ref() != Some(&key) {
            let (m, overlapping) = if turing.is_some() || veins.is_some() {
                crate::metrics::measure_regions(
                    &self.holes,
                    p.plate.area(),
                    p.fabrication.min_bridge,
                )
            } else {
                measure_with_overlaps(&self.holes, p.plate.area(), p.fabrication.min_bridge)
            };
            self.metrics = m;
            self.overlapping = overlapping;
            self.metrics_key = Some(key);
            self.metrics_gen += 1;
            self.last_runs[2] = true;
        }

        // Étage 4 : découpe (fusion des chevauchements, coupe au bord).
        if self.cut_gen != self.metrics_gen {
            let (complex, cuts, exact) =
                build_cuts(p, &self.holes, &self.overlapping, &self.hole_islands);
            self.complex = complex;
            self.cuts = cuts;
            self.cut_contours = exact;
            self.cut_gen = self.metrics_gen;
            self.last_runs[3] = true;
        }
        let simple_area: f64 = self
            .holes
            .iter()
            .zip(&self.complex)
            .filter(|(_, c)| !**c)
            .map(|(h, _)| h.geom.area)
            .sum();
        let cut_area: f64 = self.cuts.iter().map(Cut::area).sum();
        // `+ 0.0` : une somme vide de flottants vaut −0 (aucune perforation).
        self.metrics.open_area = simple_area + cut_area + 0.0;
        self.metrics.open_ratio = if self.metrics.plate_area > 0.0 {
            100.0 * self.metrics.open_area / self.metrics.plate_area
        } else {
            0.0
        };
        self.metrics.islands = self.cuts.iter().map(|c| c.islands.len()).sum();
        self.stats.merged = self.complex.iter().filter(|c| **c).count();

        let m = &self.metrics;
        if !perforate {
            // Plaque seulement gravée : l'absence de perforation est voulue.
        } else if matches!(&p.layout, Layout::Path(l) if l.source == PathSource::Drawn && l.paths.iter().all(|c| c.points.len() < 2))
        {
            issues.push(Issue::info("layout.no_path"));
        } else if self.holes.is_empty() {
            issues.push(Issue::info("holes.none"));
        }
        if self.stats.removed_small > 0 {
            issues.push(
                Issue::info("holes.removed_small")
                    .count(self.stats.removed_small)
                    .value(p.fabrication.min_size)
                    .field("fabrication.min_size"),
            );
        }
        if self.stats.fillet_limited > 0 {
            let mut i = Issue::warning("layout.fillet_limited")
                .count(self.stats.fillet_limited)
                .field("layout.fillet");
            if let Layout::Mesh(m) = &p.layout {
                i.value = Some(m.fillet);
            }
            issues.push(i);
        }
        if self.stats.too_wide > 0 {
            let mut i = Issue::warning("layout.slots_too_wide")
                .count(self.stats.too_wide)
                .field("layout.width");
            if let Layout::Truchet(t) = &p.layout {
                i.value = Some(crate::truchet::max_width(t));
            }
            issues.push(i);
        }
        if self.stats.shape_dropped > 0 {
            issues.push(
                Issue::warning("shape.parts_dropped")
                    .count(self.stats.shape_dropped)
                    .field("shape.layers"),
            );
        }
        if self.stats.removed_feature > 0 {
            issues.push(Issue::info("holes.removed_feature").count(self.stats.removed_feature));
        }
        let plate = p.plate.region();
        let outside = p
            .features
            .iter()
            .filter(|f| f.cut)
            .filter(|f| {
                let r = feature_region(f);
                !plate.fits(&r.core, r.round, 0.0)
            })
            .count();
        if outside > 0 {
            issues.push(Issue::warning("features.outside").count(outside));
        }
        if m.overlaps > 0 {
            issues.push(Issue::info("holes.merged").count(m.overlaps));
        }
        if m.islands > 0 {
            issues.push(Issue::warning("holes.islands").count(m.islands));
        }
        if m.thin_bridges > 0 {
            let mut i = Issue::warning("bridge.thin")
                .count(m.thin_bridges)
                .field("fabrication.min_bridge");
            i.value = m.bridge_min;
            issues.push(i);
        }

        // Étage 5 : pièces de l'export STEP, pour vérifier en direct une
        // dépouille ou un découpage en dalles.
        let wanted = p.fabrication.draft != 0.0 || p.fabrication.tiles != [1, 1];
        let key = PlanKey {
            cut_gen: self.cut_gen,
            plate: p.plate.clone(),
            features: p.features.clone(),
            fabrication: p.fabrication.clone(),
        };
        if !wanted {
            self.plan = SolidPlan::default();
            self.plan_key = None;
        } else if self.plan_key.as_ref() != Some(&key) {
            self.plan = solid::plan(p, &self.holes, &self.complex, &self.cut_contours);
            self.plan_key = Some(key);
            self.last_runs[4] = true;
        }
        issues.extend(self.plan.issues.iter().cloned());

        // Étage 6 : gravure, après la découpe (les traits évitent les
        // contours découpés).
        if self.skip_engraving {
            self.engraved = Engraved::default();
            self.engrave_order = None;
        } else {
            self.engrave(p, &mut issues);
        }

        Frame {
            holes: &self.holes,
            complex: &self.complex,
            cuts: &self.cuts,
            cut_contours: &self.cut_contours,
            metrics: self.metrics.clone(),
            stats: self.stats,
            issues,
            plan: &self.plan,
            sliders: &self.seeds.sliders,
            engraving: &self.engraved,
        }
    }

    /// Étage de gravure : chaque calque visible et valide est pris dans le
    /// cache ou recalculé, puis les traits sont ordonnés (seulement si un
    /// calque a changé) et mesurés.
    fn engrave(&mut self, p: &Project, issues: &mut Vec<Issue>) {
        let e = &p.engraving;
        let common_ok = engrave::validate_common(e).is_empty();
        let mut cache = std::mem::take(&mut self.engrave_cache);
        let mut kept: Vec<LayerCache> = Vec::with_capacity(e.layers.len());
        let mut order_key = Vec::with_capacity(e.layers.len());
        let mut slots: Vec<Option<usize>> = Vec::with_capacity(e.layers.len());
        let mut cut_contours: Option<Vec<Contour>> = None;
        let mut avoid: Vec<(f64, Vec<Vec<Vec2>>)> = Vec::new();
        for layer in &e.layers {
            if !layer.visible || !common_ok || !engrave::validate_layer(layer).is_empty() {
                order_key.push(None);
                slots.push(None);
                continue;
            }
            let key = LayerKey {
                layer: EngraveLayer {
                    id: 0,
                    visible: true,
                    tool: 0.0,
                    ..layer.clone()
                },
                // Contrôleurs : seulement pour un calque qui les suit (les
                // autres gardent leur cache quand un contrôleur bouge).
                controllers: if layer.follow.any() {
                    p.controllers.clone()
                } else {
                    Vec::new()
                },
                plate: p.plate.clone(),
                features: p.features.clone(),
                cut_gen: self.cut_gen,
                tolerance: e.tolerance,
            };
            let slot = if let Some(k) = kept.iter().position(|c| c.key == key) {
                k
            } else if let Some(k) = cache.iter().position(|c| c.key == key) {
                kept.push(cache.swap_remove(k));
                kept.len() - 1
            } else {
                let cuts = cut_contours.get_or_insert_with(|| {
                    crate::export::cut_contours(p, &self.holes, &self.complex, &self.cut_contours)
                });
                let a = match avoid.iter().position(|(g, _)| *g == layer.guard) {
                    Some(k) => k,
                    None => {
                        let reserved: Vec<Region> = p
                            .features
                            .iter()
                            .filter(|f| !f.cut)
                            .map(feature_region)
                            .collect();
                        let obs = engrave::Obstacles {
                            cuts,
                            reserved: &reserved,
                        };
                        avoid.push((layer.guard, engrave::region::obstacles(&obs, layer.guard)));
                        avoid.len() - 1
                    }
                };
                let field = layer
                    .follow
                    .any()
                    .then(|| crate::field::Field::new(&p.controllers));
                let strokes = engrave::layer_strokes(
                    layer,
                    &p.plate,
                    &avoid[a].1,
                    e.tolerance,
                    field.as_ref(),
                );
                self.engrave_gen += 1;
                self.engraved_run = true;
                kept.push(LayerCache {
                    key,
                    gen: self.engrave_gen,
                    strokes,
                    near: None,
                });
                kept.len() - 1
            };
            // Champs des messages relatifs au calque (le cache est partagé
            // par les calques de mêmes réglages, un calque dupliqué).
            issues.extend(kept[slot].strokes.issues.iter().map(|i| {
                let mut i = i.clone();
                i.field = Some(engrave::field(layer, i.field.as_deref().unwrap_or("")));
                i
            }));
            // Traits voisins plus proches que l'outil (mesure gardée pour
            // une même épaisseur).
            let c = &mut kept[slot];
            let near = match c.near {
                Some((tool, d)) if tool == layer.tool => d,
                _ => {
                    let d = c.strokes.closest(layer.tool);
                    c.near = Some((layer.tool, d));
                    d
                }
            };
            if let Some(d) = near {
                issues.push(engrave::too_close(layer, d));
            }
            order_key.push(Some(kept[slot].gen));
            slots.push(Some(slot));
        }
        // Calques masqués ou retirés : leurs calculs restent quelque temps
        // en cache (réafficher, annuler une suppression).
        let used = kept.len();
        kept.extend(cache.into_iter().filter(|c| c.key.cut_gen == self.cut_gen));
        kept.truncate(used + ENGRAVE_SPARE);
        self.engrave_cache = kept;
        if self.engrave_order.as_ref() != Some(&order_key) {
            let mut at = engrave::START;
            let mut strokes = Vec::new();
            for (i, slot) in slots.iter().enumerate() {
                if let Some(k) = slot {
                    let (s, end) =
                        engrave::order::order(self.engrave_cache[*k].strokes.lines.clone(), i, at);
                    at = end;
                    strokes.extend(s);
                }
            }
            self.engraved.metrics = engrave::measure(&strokes, e.feed, 0);
            self.engraved.strokes = strokes;
            self.engrave_order = Some(order_key.clone());
        }
        let m = &mut self.engraved.metrics;
        *m = EngraveMetrics {
            layers: order_key.iter().filter(|k| k.is_some()).count(),
            feed: e.feed,
            time: engrave::time(m.length, m.travel, e.feed),
            ..*m
        };
    }

    fn invalidate(&mut self) {
        self.seeds_key = None;
        self.holes_key = None;
        self.metrics_key = None;
        self.cut_gen = u64::MAX;
    }
}

/// Région d'un élément (trou de fixation, zone réservée).
/// Contour exact d'un élément de plaque (congés d'un tracé en arcs).
pub fn feature_contour(f: &Feature) -> Contour {
    match &f.shape {
        FeatureShape::Curve(c) => crate::curve::contour(c),
        _ => feature_region(f).contour(),
    }
}

pub fn feature_region(f: &Feature) -> Region {
    match &f.shape {
        FeatureShape::Circle { center, diameter } => Region::circle(*center, diameter / 2.0),
        FeatureShape::Rectangle {
            center,
            width,
            height,
            corner,
        } => Region::rounded_rect(*center, *width, *height, *corner),
        FeatureShape::Curve(c) => Region::polygon(crate::curve::flatten(c, 0.02)),
    }
}

/// Morceaux d'une forme dessinée écartés à la taille de base (pièces
/// détachées, îlots de matière).
fn prepared_dropped(shape: &Shape) -> usize {
    match &shape.kind {
        ShapeKind::Custom(_) => PreparedShape::new(shape).dropped_parts(),
        _ => 0,
    }
}

/// Perforation d'une cellule de Voronoï : cellule réduite de la
/// demi-nervure et du congé, arrondie du congé. `None` si elle disparaît.
fn cell_geometry(cell: &[Vec2], center: Vec2, rib: f64, fillet: f64) -> Option<HoleGeometry> {
    let core = crate::voronoi::inset(cell, rib / 2.0 + fillet)?;
    let perimeter: f64 = (0..core.len())
        .map(|i| core[i].distance(core[(i + 1) % core.len()]))
        .sum();
    let area = crate::geom::signed_area(&core)
        + perimeter * fillet
        + std::f64::consts::PI * fillet * fillet;
    let bound = core.iter().map(|v| v.distance(center)).fold(0.0, f64::max) + fillet;
    Some(HoleGeometry {
        core,
        round: fillet,
        bound,
        area,
        curved: None,
    })
}

/// Perforation d'une cellule du maillage, de rayon inscrit `r` autour de
/// `center` : réduite par homothétie de la demi-nervure et du congé (une
/// cellule régulière garde ainsi la même nervure sur chaque côté), arrondie
/// du congé. Un congé plus grand que le rayon inscrit de la cellule réduite
/// donne ce cercle inscrit (second terme : vrai). `None` si la nervure
/// remplit la cellule.
fn mesh_geometry(
    cell: &[Vec2],
    center: Vec2,
    r: f64,
    rib: f64,
    fillet: f64,
) -> Option<(HoleGeometry, bool)> {
    let r_in = r - rib / 2.0;
    if r_in.is_nan() || r_in <= 1e-9 {
        return None;
    }
    let limited = fillet > r_in * (1.0 + 1e-9);
    let fillet = fillet.min(r_in);
    let k = (r_in - fillet) / r;
    if k <= 1e-9 {
        let g = HoleGeometry {
            core: vec![center],
            round: r_in,
            bound: r_in,
            area: std::f64::consts::PI * r_in * r_in,
            curved: None,
        };
        return Some((g, limited));
    }
    let core: Vec<Vec2> = cell.iter().map(|&v| center + (v - center) * k).collect();
    let perimeter: f64 = (0..core.len())
        .map(|i| core[i].distance(core[(i + 1) % core.len()]))
        .sum();
    let area = crate::geom::signed_area(&core)
        + perimeter * fillet
        + std::f64::consts::PI * fillet * fillet;
    let bound = core.iter().map(|v| v.distance(center)).fold(0.0, f64::max) + fillet;
    Some((
        HoleGeometry {
            core,
            round: fillet,
            bound,
            area,
            curved: None,
        },
        limited,
    ))
}

/// Perforation d'une ligne fluide : son ruban.
fn ribbon_geometry(
    line: &[Vec2],
    center: Vec2,
    width: &dyn Fn(Vec2) -> f64,
    ends: FlowEnds,
) -> Option<HoleGeometry> {
    let core = crate::flow::ribbon(line, width, ends)?;
    let bound = core.iter().map(|v| v.distance(center)).fold(0.0, f64::max);
    let area = crate::geom::signed_area(&core).abs();
    Some(HoleGeometry {
        core,
        round: 0.0,
        bound,
        area,
        curved: None,
    })
}

/// Tirages de la dispersion d'une perforation : facteur de taille, angle
/// ajouté, déplacement. Uniformes dans `[−v, v]`, indépendants, attachés à
/// la position du germe (au micromètre) et à la graine.
struct Jitter {
    size: f64,
    angle: f64,
    offset: Vec2,
}

impl Jitter {
    fn draw(sc: &Scatter, at: Vec2) -> Self {
        let u = |salt: u64| 2.0 * hash_unit(sc.seed ^ salt, at) - 1.0;
        Self {
            size: 1.0 + sc.size * u(0x5CA7_7E55_1E00_0001),
            angle: sc.angle * u(0x5CA7_7E5A_A600_0002),
            offset: Vec2::new(
                sc.position * u(0x5CA7_7E5D_0C00_0003),
                sc.position * u(0x5CA7_7E5D_0C00_0004),
            ),
        }
    }
}

/// Perforation d'un contour du labyrinthe de Turing : le polygone.
fn region_geometry(poly: &[Vec2], center: Vec2) -> HoleGeometry {
    let bound = poly.iter().map(|v| v.distance(center)).fold(0.0, f64::max);
    HoleGeometry {
        core: poly.to_vec(),
        round: 0.0,
        bound,
        area: crate::geom::signed_area(poly).abs(),
        curved: None,
    }
}

/// Le labyrinthe de Turing remplit la zone utile, les nervures s'arrêtent
/// à son bord : leurs perforations sont toujours découpées au contour de la
/// zone et autour des éléments, quel que soit le mode de bord.
fn clips(p: &Project) -> bool {
    p.edge == EdgeMode::Clip || matches!(p.layout, Layout::Turing(_) | Layout::Veins(_))
}

/// Trous, statistiques et îlots de matière de chaque trou (labyrinthe de
/// Turing ; vide pour les autres dispositions).
#[allow(clippy::type_complexity)]
fn build_holes(p: &Project, seeds: &Seeds) -> (Vec<Hole>, Stats, Vec<Vec<Vec<Vec2>>>) {
    if let Layout::Truchet(t) = &p.layout {
        let (holes, stats) = truchet_holes(p, t, seeds);
        return (holes, stats, Vec::new());
    }
    let field = Field::new(&p.controllers);
    let size_field = field.channel(Channel::Size);
    let angle_field = field.channel(Channel::Angle);
    let morph_field = field.channel(Channel::Morph);
    let prepared = PreparedShape::new(&p.shape);
    let margin = p.plate.margin;
    let plate = p.plate.region();
    let zone = p.plate.zone_region();
    let features: Vec<(Region, f64)> = p
        .features
        .iter()
        .map(|f| (feature_region(f), f.clearance))
        .collect();
    let clip = clips(p);
    let mut islands = Vec::new();
    let mut stats = Stats {
        seeds: seeds.seeds.len(),
        shape_dropped: if p.layout.shapes_holes() {
            0
        } else {
            prepared_dropped(&p.shape)
        },
        ..Stats::default()
    };
    let base = p.layout.base_size(&p.shape);
    // Dispersion : seulement pour les formes placées (pas les cellules ni les rubans).
    let scatter =
        (!p.layout.shapes_holes() && p.shape.scatter.is_active()).then_some(&p.shape.scatter);
    let mesh = matches!(p.layout, Layout::Mesh(_));
    let mut holes = Vec::with_capacity(seeds.seeds.len());
    for s in &seeds.seeds {
        // Cellule du maillage ramenée à son cercle inscrit (comptée si gardée).
        let mut fillet_limited = false;
        // Tirages de la dispersion, attachés au germe : les canaux sont lus
        // au germe, puis la perforation varie et se déplace.
        let jitter = scatter
            .filter(|_| s.shape.is_none())
            .map(|sc| Jitter::draw(sc, s.pos));
        let pos = jitter.as_ref().map_or(s.pos, |j| s.pos + j.offset);
        // Tri rapide sur le centre : en découpe au bord, on garde tout centre
        // assez proche pour que le trou entre dans la zone.
        let reach = match s.shape {
            // Cellule du maillage : comme une forme posée, par son centre
            // (la découpe au bord décide plus bas sur sa forme).
            Some(_) if mesh && !clip => 0.0,
            // Cellule ou ruban : on décide sur sa forme, pas sur son centre.
            Some(_) => f64::INFINITY,
            None if clip => {
                p.shape.size * jitter.as_ref().map_or(1.0, |_| 1.0 + p.shape.scatter.size)
            }
            None => 0.0,
        };
        if plate.sdf(pos) > reach - margin || zone.as_ref().is_some_and(|z| z.sdf(pos) > reach) {
            stats.removed_edge += 1;
            continue;
        }
        let size = size_field.value(base, s.pos);
        let size = jitter.as_ref().map_or(size, |j| size * j.size);
        if s.shape.is_none() && (size < p.fabrication.min_size || size <= 0.0) {
            stats.removed_small += 1;
            continue;
        }
        if size_field.culled(s.pos) {
            stats.removed_cull += 1;
            continue;
        }
        // Une perforation, ou les arcs d'un anneau à ponts.
        let (angle, mut geoms) = match (s.shape, &p.layout) {
            (Some(k), Layout::Voronoi(v)) => {
                let cell = &seeds.shapes[k as usize];
                match cell_geometry(cell, s.pos, size.max(0.0), v.fillet) {
                    // Perforation plus petite que la taille mini (diamètre équivalent).
                    Some(g)
                        if 2.0 * (g.area / std::f64::consts::PI).sqrt()
                            >= p.fabrication.min_size =>
                    {
                        (0.0, vec![g])
                    }
                    _ => {
                        stats.removed_small += 1;
                        continue;
                    }
                }
            }
            (Some(k), Layout::Mesh(m)) => {
                // Canal Forme : du congé de base au cercle inscrit de la
                // cellule réduite.
                let r_in = m.pitch / 2.0 - size.max(0.0) / 2.0;
                let t = morph_field.value(0.0, s.pos).clamp(0.0, 1.0);
                let fillet = if m.fillet < r_in {
                    m.fillet + t * (r_in - m.fillet)
                } else {
                    m.fillet
                };
                let cell = &seeds.shapes[k as usize];
                match mesh_geometry(cell, s.pos, m.pitch / 2.0, size.max(0.0), fillet) {
                    Some((g, limited))
                        if 2.0 * (g.area / std::f64::consts::PI).sqrt()
                            >= p.fabrication.min_size =>
                    {
                        fillet_limited = limited;
                        (m.angle, vec![g])
                    }
                    _ => {
                        stats.removed_small += 1;
                        continue;
                    }
                }
            }
            (Some(k), Layout::Turing(_) | Layout::Veins(_)) => {
                let g = region_geometry(&seeds.shapes[k as usize], s.pos);
                if 2.0 * (g.area / std::f64::consts::PI).sqrt() < p.fabrication.min_size {
                    stats.removed_small += 1;
                    continue;
                }
                (0.0, vec![g])
            }
            (Some(k), Layout::Flow(f)) => {
                let line = &seeds.shapes[k as usize];
                let width = |q: Vec2| size_field.value(f.width, q).max(0.0);
                match ribbon_geometry(line, s.pos, &width, f.ends) {
                    Some(g) => (0.0, vec![g]),
                    None => {
                        stats.removed_small += 1;
                        continue;
                    }
                }
            }
            _ => {
                let mut angle = angle_field.value(p.shape.rotation, s.pos) + s.angle;
                if let Some(j) = &jitter {
                    angle += j.angle;
                }
                let morph = morph_field.value(0.0, s.pos).clamp(0.0, 1.0);
                let pieces = prepared.pieces(size, angle, morph, pos);
                if pieces.is_empty() {
                    // Anneau dont les ponts mangent les arcs à cette taille.
                    stats.removed_small += 1;
                    continue;
                }
                (angle, pieces)
            }
        };
        // Taille affichée d'une cellule ou d'un ruban : diamètre équivalent.
        let size = if s.shape.is_some() {
            2.0 * (geoms[0].area / std::f64::consts::PI).sqrt()
        } else {
            size
        };
        if clip {
            // Hors de la zone, ou entièrement dans une zone réservée : rien à découper.
            geoms.retain(|geom| {
                !(plate.sdf(pos) > geom.bound - margin
                    || zone.as_ref().is_some_and(|z| z.sdf(pos) > geom.bound)
                    || features.iter().any(|(r, c)| r.sdf(pos) < -(geom.bound + c)))
            });
            if geoms.is_empty() {
                stats.removed_edge += 1;
                continue;
            }
        } else {
            // Un anneau à ponts est gardé ou retiré entier.
            if p.edge == EdgeMode::Whole
                && geoms.iter().any(|geom| {
                    !plate.fits(&geom.core, geom.round, margin)
                        || zone
                            .as_ref()
                            .is_some_and(|z| !z.fits(&geom.core, geom.round, 0.0))
                })
            {
                stats.removed_edge += 1;
                continue;
            }
            if geoms.iter().any(|geom| {
                features
                    .iter()
                    .any(|(r, c)| r.gap(&geom.core, geom.round) < *c)
            }) {
                stats.removed_feature += 1;
                continue;
            }
        }
        stats.fillet_limited += usize::from(fillet_limited);
        if let (Some(k), false) = (s.shape, seeds.islands.is_empty()) {
            islands.resize(holes.len(), Vec::new());
            islands.push(seeds.islands[k as usize].clone());
        }
        for geom in geoms {
            holes.push(Hole {
                center: pos,
                size,
                angle,
                geom,
            });
        }
    }
    if !islands.is_empty() {
        islands.resize(holes.len(), Vec::new());
    }
    (holes, stats, islands)
}

/// Fentes des tuiles de Truchet (R-023). Par tuile : largeur (canal Taille
/// au centre de la tuile), disparition, orientation (canal Forme s'il est
/// piloté : au-dessus de 0,5, orientation B ; sinon tirage de la graine
/// selon la proportion), puis chaque fente est jugée seule au bord : son
/// milieu en mode « centre », la fente entière en mode « entiers », coupée
/// au contour en mode « découpe ». Les fentes retirées sont comptées une à
/// une.
fn truchet_holes(p: &Project, t: &crate::project::Truchet, seeds: &Seeds) -> (Vec<Hole>, Stats) {
    let field = Field::new(&p.controllers);
    let size_field = field.channel(Channel::Size);
    let morph = field.channel(Channel::Morph);
    let driven = !morph.is_empty();
    let margin = p.plate.margin;
    let plate = p.plate.region();
    let zone = p.plate.zone_region();
    let features: Vec<(Region, f64)> = p
        .features
        .iter()
        .map(|f| (feature_region(f), f.clearance))
        .collect();
    let per_tile = crate::truchet::pieces_per_tile(t);
    let reach = t.side * std::f64::consts::FRAC_1_SQRT_2 + t.width;
    let mut stats = Stats {
        seeds: seeds.seeds.len(),
        ..Stats::default()
    };
    let mut holes = Vec::with_capacity(seeds.seeds.len() * per_tile);
    for (k, s) in seeds.seeds.iter().enumerate() {
        // Tuile entièrement hors de la zone (avec la largeur de fente pour marge).
        if plate.sdf(s.pos) > reach - margin || zone.as_ref().is_some_and(|z| z.sdf(s.pos) > reach)
        {
            stats.removed_edge += per_tile;
            continue;
        }
        let width = size_field.value(t.width, s.pos);
        if width < p.fabrication.min_size || width <= 0.0 {
            stats.removed_small += per_tile;
            continue;
        }
        if size_field.culled(s.pos) {
            stats.removed_cull += per_tile;
            continue;
        }
        let b = if driven {
            morph.value(0.0, s.pos) > 0.5
        } else {
            crate::truchet::random_b(t, seeds.tiles.get(k).copied().unwrap_or([0, 0]))
        };
        let pieces = crate::truchet::pieces(t, s.pos, b, width);
        if pieces.is_empty() {
            stats.too_wide += per_tile;
            continue;
        }
        for piece in pieces {
            let g = piece.geom;
            match p.edge {
                EdgeMode::Clip => {
                    // Hors de la zone, ou entièrement dans une zone réservée.
                    if plate.sdf(s.pos) > g.bound - margin
                        || zone.as_ref().is_some_and(|z| z.sdf(s.pos) > g.bound)
                        || features.iter().any(|(r, c)| r.sdf(s.pos) < -(g.bound + c))
                    {
                        stats.removed_edge += 1;
                        continue;
                    }
                }
                mode => {
                    let out = if mode == EdgeMode::Whole {
                        !plate.fits(&g.core, g.round, margin)
                            || zone
                                .as_ref()
                                .is_some_and(|z| !z.fits(&g.core, g.round, 0.0))
                    } else {
                        plate.sdf(piece.anchor) > -margin
                            || zone.as_ref().is_some_and(|z| z.sdf(piece.anchor) > 0.0)
                    };
                    if out {
                        stats.removed_edge += 1;
                        continue;
                    }
                    if features.iter().any(|(r, c)| r.gap(&g.core, g.round) < *c) {
                        stats.removed_feature += 1;
                        continue;
                    }
                }
            }
            holes.push(Hole {
                center: s.pos,
                size: width,
                angle: s.angle,
                geom: g,
            });
        }
    }
    (holes, stats)
}

/// Trous à fusionner ou à couper, et leurs découpes.
/// Découpe aux contours exacts : arcs retrouvés sur les cercles connus.
#[derive(Clone, Debug, PartialEq)]
pub struct CutContour {
    pub outer: Contour,
    pub islands: Vec<Contour>,
}

/// Cercles sur lesquels une découpe peut s'appuyer : perforations
/// fusionnées, gardes des trous de fixation, zone perforée, plaque et
/// plaque réduite de la marge.
fn known_circles(p: &Project, holes: &[Hole], complex: &[bool]) -> Circles {
    let mut contours: Vec<Contour> = holes
        .iter()
        .zip(complex)
        .filter(|(_, c)| **c)
        .map(|(h, _)| h.contour())
        .collect();
    for f in &p.features {
        contours.push(feature_region(f).inflated(f.clearance).contour());
    }
    if let Some(z) = p.plate.zone_region() {
        contours.push(z.contour());
    }
    let plate = p.plate.region();
    contours.push(plate.contour());
    if plate.round > p.plate.margin {
        contours.push(
            Region {
                round: plate.round - p.plate.margin,
                ..plate
            }
            .contour(),
        );
    }
    Circles::from_contours(&contours)
}

/// `islands` : îlots de matière de chaque trou (labyrinthe de Turing),
/// ou vide. Un trou qui entoure des îlots passe par les booléens (ses
/// îlots, à l'envers, en sont retirés par la règle non nulle).
fn build_cuts(
    p: &Project,
    holes: &[Hole],
    overlapping: &[bool],
    islands: &[Vec<Vec<Vec2>>],
) -> (Vec<bool>, Vec<Cut>, Vec<CutContour>) {
    let clip = clips(p);
    let has_islands = |i: usize| islands.get(i).is_some_and(|v| !v.is_empty());
    let plate = p.plate.region();
    let zone = p.plate.zone_region();
    let features: Vec<(Region, f64)> = p
        .features
        .iter()
        .map(|f| (feature_region(f), f.clearance))
        .collect();
    let complex: Vec<bool> = holes
        .iter()
        .zip(overlapping)
        .enumerate()
        .map(|(i, (h, &o))| {
            o || has_islands(i)
                || (clip
                    && (!plate.fits(&h.geom.core, h.geom.round, p.plate.margin)
                        || zone
                            .as_ref()
                            .is_some_and(|z| !z.fits(&h.geom.core, h.geom.round, 0.0))
                        || features
                            .iter()
                            .any(|(r, c)| r.gap(&h.geom.core, h.geom.round) < *c)))
        })
        .collect();
    if !complex.iter().any(|c| *c) {
        return (complex, Vec::new(), Vec::new());
    }
    let mut polys: Vec<Vec<crate::geom::Vec2>> = Vec::new();
    for (i, h) in holes.iter().enumerate().filter(|(i, _)| complex[*i]) {
        let outer = h.contour().tessellated(CUT_TOLERANCE);
        let ccw = crate::geom::signed_area(&outer) > 0.0;
        polys.push(outer);
        for isl in islands.get(i).into_iter().flatten() {
            let mut r = isl.clone();
            if (crate::geom::signed_area(&r) > 0.0) == ccw {
                r.reverse();
            }
            polys.push(r);
        }
    }
    let (area, keepouts) = if clip {
        let k = features
            .iter()
            .map(|(r, c)| r.inflated(*c).contour().tessellated(CUT_TOLERANCE))
            .collect();
        (p.plate.perforable(), k)
    } else {
        // Seulement des chevauchements : la plaque elle-même borne la fusion.
        (
            vec![p.plate.contour().tessellated(CUT_TOLERANCE)],
            Vec::new(),
        )
    };
    let cuts = cut(&polys, &area, &keepouts);
    let circles = known_circles(p, holes, &complex);
    let exact = cuts
        .iter()
        .map(|c| CutContour {
            outer: fit(&c.outer, &circles),
            islands: c.islands.iter().map(|i| fit(i, &circles)).collect(),
        })
        .collect();
    (complex, cuts, exact)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{
        Concentric, CrossHatch, Cull, CullMode, Curve, Fibonacci, Geometry, Grid, GridPattern,
        Influence, PathLayout, Random, Spiral, Zone,
    };
    use std::f64::consts::PI;

    fn square(pitch: f64) -> Project {
        Project {
            layout: Layout::Grid(Grid {
                pattern: GridPattern::Square,
                pitch_x: pitch,
                pitch_y: pitch,
                ..Grid::default()
            }),
            plate: Plate {
                width: 100.0,
                height: 100.0,
                corner_radius: 0.0,
                margin: 0.0,
                ..Plate::default()
            },
            ..Project::default()
        }
    }

    /// Saisie non bridée (R-041) : chaque nombre du projet d'exemple et de
    /// motifs de la galerie, mis à −20 (comme tapé dans un champ), donne au
    /// plus des messages, jamais une panique.
    #[test]
    fn typed_negative_or_zero_values_never_panic() {
        fn leaves(v: &serde_json::Value, path: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
            match v {
                serde_json::Value::Number(_) => out.push(path.clone()),
                serde_json::Value::Object(m) => {
                    for (k, x) in m {
                        // Image : pas des réglages tapés.
                        if k == "raster" {
                            continue;
                        }
                        path.push(k.clone());
                        leaves(x, path, out);
                        path.pop();
                    }
                }
                serde_json::Value::Array(a) => {
                    for (i, x) in a.iter().enumerate().take(3) {
                        path.push(i.to_string());
                        leaves(x, path, out);
                        path.pop();
                    }
                }
                _ => {}
            }
        }
        // Exemple et un motif de galerie sur trois (temps de test borné).
        let mut projects = vec![Project::example()];
        projects.extend(
            crate::gallery::MOTIFS
                .iter()
                .step_by(3)
                .map(|m| m.project()),
        );
        let mut tried = 0;
        for base in &projects {
            let json = serde_json::to_value(base).unwrap();
            let mut paths = Vec::new();
            leaves(&json, &mut Vec::new(), &mut paths);
            for path in &paths {
                if path[0] == "version" {
                    continue;
                }
                for value in [-20.0] {
                    let mut v = json.clone();
                    let mut at = &mut v;
                    for k in path {
                        at = match at {
                            serde_json::Value::Array(a) => &mut a[k.parse::<usize>().unwrap()],
                            other => &mut other[k.as_str()],
                        };
                    }
                    *at = serde_json::json!(value);
                    // Entier non signé : refusé à la lecture, comme dans le champ.
                    let Ok(p) = serde_json::from_value::<Project>(v) else {
                        continue;
                    };
                    let _ = Pipeline::new().compute(&p).metrics;
                    tried += 1;
                }
            }
        }
        assert!(tried > 100, "{tried}");
    }

    #[test]
    fn whole_mode_drops_holes_crossing_the_edge() {
        let mut p = square(10.0);
        p.edge = EdgeMode::Center;
        let n_center = Pipeline::new().compute(&p).holes.len();
        p.edge = EdgeMode::Whole;
        let n_whole = Pipeline::new().compute(&p).holes.len();
        // 11 × 11 centres dans la plaque ; les 40 du bord dépassent.
        assert_eq!(n_center, 121);
        assert_eq!(n_whole, 81);
    }

    #[test]
    fn stages_are_cached() {
        let mut p = Project::example();
        let mut pl = Pipeline::new();
        pl.compute(&p);
        assert_eq!(pl.last_runs, [true, true, true, true, false]);
        pl.compute(&p);
        assert_eq!(pl.last_runs, [false, false, false, false, false]);
        if let Geometry::Point { at } = &mut p.controllers[0].geometry {
            at.x += 5.0;
        }
        pl.compute(&p);
        assert_eq!(pl.last_runs, [false, true, true, true, false]);
        p.fabrication.min_bridge = 2.0;
        pl.compute(&p);
        assert_eq!(pl.last_runs, [false, false, true, true, false]);
    }

    #[test]
    fn renaming_a_controller_changes_nothing() {
        // Le nom (R-048) ne touche ni la géométrie ni les étages en cache.
        let mut p = Project::example();
        let mut pl = Pipeline::new();
        let before = pl.compute(&p).fingerprint();
        p.controllers[0].name = Some("Centre".into());
        let after = pl.compute(&p).fingerprint();
        assert_eq!(pl.last_runs, [false; 5]);
        assert_eq!(before, after);
    }

    #[test]
    fn small_holes_are_removed_and_reported() {
        let mut p = square(10.0);
        p.controllers.push(Controller {
            size: Some(Influence {
                hard_edge: true,
                ..Influence::new(12.0, 0.0)
            }),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(50.0, 50.0),
                },
            )
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert_eq!(f.stats.removed_small, 5);
        assert!(f
            .issues
            .iter()
            .any(|i| i.code == "holes.removed_small" && i.count == Some(5)));
    }

    #[test]
    fn invalid_input_gives_errors_and_no_holes() {
        let mut p = Project::example();
        p.shape.size = -1.0;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(f.has_errors());
        assert!(f.holes.is_empty());
    }

    #[test]
    fn example_has_sound_metrics() {
        let mut pl = Pipeline::new();
        let f = pl.compute(&Project::example());
        assert!(f.holes.len() > 300);
        assert!(f.metrics.open_ratio > 20.0 && f.metrics.open_ratio < 60.0);
        assert!(f.metrics.bridge_min.unwrap() > 0.9);
        assert_eq!(f.metrics.overlaps, 0);
    }

    fn spacing_point() -> Controller {
        Controller {
            spacing: Some(Influence::new(30.0, 4.0)),
            ..Controller::new(
                9,
                Geometry::Point {
                    at: Vec2::new(50.0, 50.0),
                },
            )
        }
    }

    #[test]
    fn spacing_controllers_reseed_only_layouts_that_follow_them() {
        let mut grid = square(10.0);
        grid.controllers.push(spacing_point());
        let mut pl = Pipeline::new();
        pl.compute(&grid);
        if let Geometry::Point { at } = &mut grid.controllers[0].geometry {
            at.x += 5.0;
        }
        pl.compute(&grid);
        assert!(!pl.last_runs[0], "la grille ne suit pas l'espacement");

        let mut rnd = grid.clone();
        rnd.layout = Layout::Random(Random::default());
        pl.compute(&rnd);
        if let Geometry::Point { at } = &mut rnd.controllers[0].geometry {
            at.x += 5.0;
        }
        pl.compute(&rnd);
        assert!(pl.last_runs[0]);
    }

    #[test]
    fn every_layout_computes_a_sound_pattern() {
        let layouts = [
            Layout::Random(Random::default()),
            Layout::Spiral(Spiral::default()),
            Layout::Concentric(Concentric::default()),
            Layout::Fibonacci(Fibonacci::default()),
            Layout::CrossHatch(CrossHatch::default()),
            Layout::Path(PathLayout {
                paths: vec![Curve {
                    points: vec![Vec2::new(20.0, 20.0), Vec2::new(80.0, 80.0)],
                    closed: false,
                    fillets: vec![],
                }],
                ..PathLayout::default()
            }),
        ];
        for l in layouts {
            let mut p = square(10.0);
            p.shape.size = 3.0;
            p.layout = l.clone();
            p.controllers.push(spacing_point());
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(!f.has_errors(), "{l:?} : {:?}", f.issues);
            assert!(f.holes.len() > 5, "{l:?}");
            assert!(f.holes.iter().all(|h| p.plate.sdf(h.center) <= 0.0));
            // Déterminisme : même projet, même motif.
            let again: Vec<Vec2> = Pipeline::new()
                .compute(&p)
                .holes
                .iter()
                .map(|h| h.center)
                .collect();
            assert_eq!(again, f.holes.iter().map(|h| h.center).collect::<Vec<_>>());
        }
    }

    #[test]
    fn empty_path_layout_says_so() {
        let mut p = square(10.0);
        p.layout = Layout::Path(PathLayout::default());
        let f = Pipeline::new().compute(&p).issues;
        assert!(f.iter().any(|i| i.code == "layout.no_path"));
    }

    #[test]
    fn cull_removes_a_share_of_holes_reproducibly() {
        let mut p = square(2.0);
        p.shape.size = 1.0;
        p.controllers.push(Controller {
            size: Some(Influence {
                cull: Some(Cull {
                    amount: 0.4,
                    mode: CullMode::Uniform,
                    seed: 11,
                }),
                ..Influence::new(1000.0, 1.0)
            }),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(50.0, 50.0),
                },
            )
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let (kept, culled) = (f.holes.len(), f.stats.removed_cull);
        let share = culled as f64 / (kept + culled) as f64;
        assert!((share - 0.4).abs() < 0.03, "{share}");
        assert_eq!(Pipeline::new().compute(&p).stats.removed_cull, culled);
    }

    #[test]
    fn clip_mode_cuts_holes_at_the_edge_with_exact_area() {
        // Plaque 100 × 100 sans marge, trous de 6 mm au pas de 10 alignés sur le bord :
        // les 40 trous du bord sont coupés (demi- ou quart de disque).
        let mut p = square(10.0);
        p.shape.size = 6.0;
        p.edge = EdgeMode::Clip;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert_eq!(f.holes.len(), 121);
        assert_eq!(f.complex.iter().filter(|c| **c).count(), 40);
        let disc = PI * 9.0;
        let expected = 81.0 * disc + 36.0 * disc / 2.0 + 4.0 * disc / 4.0;
        assert!(
            (f.metrics.open_area / expected - 1.0).abs() < 5e-4,
            "{} / {expected}",
            f.metrics.open_area
        );
        assert_eq!(f.cuts.len(), 40);
    }

    #[test]
    fn overlaps_are_merged_and_counted_once() {
        let mut p = square(4.0);
        p.shape.size = 5.0;
        p.edge = EdgeMode::Whole;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        // Tous les trous se chevauchent : une seule grande découpe en forme de grille.
        assert!(f.complex.iter().all(|c| *c));
        let sum: f64 = f.holes.iter().map(|h| h.geom.area).sum();
        assert!(f.metrics.open_area < sum);
        assert!(
            f.metrics.islands > 0,
            "chaque maille entoure un îlot de matière"
        );
        assert!(f.issues.iter().any(|i| i.code == "holes.islands"));
    }

    fn panel(layout: Layout) -> Project {
        Project {
            layout,
            plate: Plate {
                width: 120.0,
                height: 80.0,
                corner_radius: 0.0,
                margin: 5.0,
                ..Plate::default()
            },
            ..Project::default()
        }
    }

    #[test]
    fn custom_shapes_and_morphing() {
        use crate::project::{CustomShape, ShapeLayer, Symmetry};
        let mut p = square(10.0);
        // Croix : barre en symétrie radiale d'ordre 4 (copies à 90°).
        let bar = ShapeLayer {
            symmetry: Symmetry::Radial { count: 4 },
            nodes: [(-0.5, -0.12), (0.5, -0.12), (0.5, 0.12), (-0.5, 0.12)]
                .into_iter()
                .map(|(x, y)| crate::project::ShapeNode::at(Vec2::new(x, y)))
                .collect(),
            ..ShapeLayer::default()
        };
        p.shape.kind = ShapeKind::Custom(CustomShape {
            layers: vec![bar],
            pivot: Vec2::ZERO,
        });
        p.shape.size = 8.0;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        // Grille 9 × 9 (les centres du bord ne laissent pas la croix entière).
        assert_eq!(f.holes.len(), 81);
        assert!(
            f.issues.iter().all(|i| i.severity != Severity::Error),
            "{:?}",
            f.issues
        );
        let cross = f.holes[0].geom.area;
        // 2 × (8 × 1,92) − 1,92² = 27,0336.
        assert!((cross - 27.0336).abs() < 1e-6, "{cross}");
        // Morphing vers un disque près d'un contrôleur du canal Forme.
        p.shape.morph = Some(Box::new(ShapeKind::Circle));
        p.controllers.push(Controller {
            morph: Some(Influence::new(40.0, 1.0)),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(10.0, 10.0),
                },
            )
        });
        let f = pl.compute(&p);
        let near = f
            .holes
            .iter()
            .min_by(|a, b| {
                a.center
                    .distance(Vec2::new(10.0, 10.0))
                    .total_cmp(&b.center.distance(Vec2::new(10.0, 10.0)))
            })
            .unwrap();
        assert_eq!(near.geom.core.len(), 1, "disque exact sous le contrôleur");
        let far = f
            .holes
            .iter()
            .min_by(|a, b| {
                a.center
                    .distance(Vec2::new(90.0, 90.0))
                    .total_cmp(&b.center.distance(Vec2::new(90.0, 90.0)))
            })
            .unwrap();
        assert!((far.geom.area - cross).abs() < 1e-6);
        assert!(
            f.holes.iter().any(|h| h.geom.core.len() == 128),
            "formes intermédiaires"
        );
    }

    #[test]
    fn scripted_layout_places_holes_and_reports_errors() {
        let mut p = panel(Layout::Script(crate::project::ScriptLayout::default()));
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(f.holes.len() > 50, "{}", f.holes.len());
        assert_eq!(f.sliders.len(), 3);
        if let Layout::Script(s) = &mut p.layout {
            s.source = "point(10.0, 10.0);\nlet = 3;".into();
        }
        let f = pl.compute(&p);
        let e = f
            .issues
            .iter()
            .find(|i| i.code == "layout.script_error")
            .unwrap();
        assert!(e.detail.as_deref().unwrap().contains("ligne 2"), "{e:?}");
    }

    #[test]
    fn voronoi_cells_keep_exact_ribs() {
        let p = panel(Layout::Voronoi(crate::project::Voronoi::default()));
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(f.holes.len() > 40, "{}", f.holes.len());
        assert_eq!(f.metrics.overlaps, 0);
        // Nervure entre deux cellules voisines : exactement 1,5 mm.
        let b = f.metrics.bridge_min.unwrap();
        assert!((b - 1.5).abs() < 1e-6, "{b}");
        assert!(f
            .holes
            .iter()
            .all(|h| h.geom.round == 1.0 && h.geom.core.len() >= 3));
        // Reproductible.
        let n = f.holes.len();
        let mut pl2 = Pipeline::new();
        assert_eq!(pl2.compute(&p).holes.len(), n);
    }

    #[test]
    fn voronoi_density_follows_the_spacing_channel() {
        let mut p = panel(Layout::Voronoi(crate::project::Voronoi::default()));
        p.controllers.push(Controller {
            spacing: Some(Influence::new(40.0, 5.0)),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(20.0, 40.0),
                },
            )
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let left = f.holes.iter().filter(|h| h.center.x < 40.0).count();
        let right = f.holes.iter().filter(|h| h.center.x > 80.0).count();
        // La relaxation lisse une partie de l'écart de densité.
        assert!(2 * left > 3 * right, "{left} {right}");
    }

    #[test]
    fn flow_lines_become_ribbons() {
        let mut p = panel(Layout::Flow(crate::project::Flow::default()));
        // Recherche des nervures jusqu'à 6 mm (3 × la nervure mini).
        p.fabrication.min_bridge = 2.0;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        // Axes entre y = 6,5 et 73,5, tous les 8 mm depuis y = 40.
        assert_eq!(f.holes.len(), 9);
        assert_eq!(f.metrics.overlaps, 0);
        let b = f.metrics.bridge_min.unwrap();
        assert!((b - 5.0).abs() < 1e-3, "{b}");
        // Une ligne courbée par le canal Angle reste un ruban sans chevauchement.
        p.controllers.push(Controller {
            angle: Some(Influence::new(50.0, 30.0)),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(60.0, 40.0),
                },
            )
        });
        let f = pl.compute(&p);
        assert!(f.holes.len() >= 6);
        assert_eq!(f.metrics.overlaps, 0);
        assert!(f.holes.iter().any(|h| {
            let ys: Vec<f64> = h.geom.core.iter().map(|v| v.y).collect();
            ys.iter().cloned().fold(f64::NEG_INFINITY, f64::max)
                - ys.iter().cloned().fold(f64::INFINITY, f64::min)
                > 6.0
        }));
    }

    #[test]
    fn zone_and_mounting_holes_restrict_holes() {
        let mut p = square(5.0);
        p.shape.size = 2.0;
        p.plate.zone = Zone::Circle {
            center: Vec2::new(50.0, 50.0),
            diameter: 60.0,
        };
        let mut pl = Pipeline::new();
        let n_zone = pl.compute(&p).holes.len();
        assert!(pl
            .compute(&p)
            .holes
            .iter()
            .all(|h| h.center.distance(Vec2::new(50.0, 50.0)) <= 29.0));
        p.features.push(Feature {
            id: 1,
            shape: FeatureShape::Circle {
                center: Vec2::new(50.0, 50.0),
                diameter: 10.0,
            },
            cut: true,
            clearance: 3.0,
        });
        let f = pl.compute(&p);
        assert!(f.holes.len() < n_zone);
        assert!(f.stats.removed_feature > 0);
        // Aucune perforation à moins de 3 mm du trou de fixation.
        assert!(f
            .holes
            .iter()
            .all(|h| h.center.distance(Vec2::new(50.0, 50.0)) - 1.0 - 5.0 >= 3.0 - 1e-9));
        assert!(!f.issues.iter().any(|i| i.code == "features.outside"));
        // Un trou de fixation à cheval sur le bord est signalé.
        p.features[0].shape = FeatureShape::Circle {
            center: Vec2::new(99.0, 50.0),
            diameter: 10.0,
        };
        let f = pl.compute(&p);
        assert!(f.issues.iter().any(|i| i.code == "features.outside"));
    }

    /// Grille hexagonale d'environ 2 000 trous de 5 mm.
    fn hex_2000() -> Project {
        Project {
            plate: Plate {
                width: 400.0,
                height: 300.0,
                corner_radius: 0.0,
                margin: 2.0,
                ..Plate::default()
            },
            ..Project::default()
        }
    }

    fn noise_controller(id: u32, seed: u64) -> Controller {
        Controller {
            size: Some(Influence::new(0.0, 7.0)),
            ..Controller::new(
                id,
                Geometry::Noise {
                    scale: 40.0,
                    octaves: 4,
                    seed,
                    offset: Vec2::ZERO,
                },
            )
        }
    }

    #[test]
    fn noise_controller_is_reproducible() {
        let mut p = hex_2000();
        p.controllers.push(noise_controller(1, 3));
        let mut pl0 = Pipeline::new();
        let f = pl0.compute(&p);
        assert!(!f.has_errors(), "{:?}", f.issues);
        assert!(f.holes.len() > 1900, "{}", f.holes.len());
        let fp = f.fingerprint();
        // Même projet, même graine : même géométrie au micron, dans un autre calcul.
        assert_eq!(Pipeline::new().compute(&p).fingerprint(), fp);
        // Les tailles couvrent l'intervalle base – cible, sans le dépasser.
        let (lo, hi) = f.holes.iter().fold((f64::MAX, f64::MIN), |(a, b), h| {
            (a.min(h.size), b.max(h.size))
        });
        assert!(lo >= 5.0 && hi <= 7.0, "{lo} – {hi}");
        assert!(lo < 5.3 && hi > 6.7, "{lo} – {hi}");
        // Une autre graine, un autre motif ; un décalage, le même motif déplacé.
        let mut q = p.clone();
        q.controllers[0] = noise_controller(1, 4);
        assert_ne!(Pipeline::new().compute(&q).fingerprint(), fp);
        let mut pl = Pipeline::new();
        q.controllers[0] = noise_controller(1, 3);
        let before: Vec<(Vec2, f64)> = pl
            .compute(&q)
            .holes
            .iter()
            .map(|h| (h.center, h.size))
            .collect();
        if let Geometry::Noise { offset, .. } = &mut q.controllers[0].geometry {
            *offset = Vec2::new(8.0, 0.0);
        }
        let after = pl.compute(&q);
        // Grille au pas de 8 mm : chaque trou prend la taille de son voisin de gauche.
        let mut matched = 0;
        for h in after.holes {
            let src = h.center - Vec2::new(8.0, 0.0);
            if let Some((_, s)) = before.iter().find(|(c, _)| c.distance(src) < 1e-6) {
                assert!((s - h.size).abs() < 1e-9);
                matched += 1;
            }
        }
        assert!(matched > 1800, "{matched}");
    }

    #[test]
    fn moving_the_noise_reruns_only_the_holes() {
        let mut p = hex_2000();
        p.controllers.push(noise_controller(1, 3));
        let mut pl = Pipeline::new();
        pl.compute(&p);
        if let Geometry::Noise { scale, .. } = &mut p.controllers[0].geometry {
            *scale = 55.0;
        }
        pl.compute(&p);
        assert_eq!(pl.last_runs, [false, true, true, true, false]);
    }

    #[test]
    fn noise_on_spacing_and_angle() {
        let mut p = panel(Layout::Random(Random::default()));
        p.shape.kind = ShapeKind::Slot { aspect: 0.3 };
        p.shape.size = 5.0;
        let mut c = noise_controller(1, 9);
        c.size = None;
        c.spacing = Some(Influence::new(0.0, 14.0));
        c.angle = Some(Influence {
            symmetric: true,
            ..Influence::new(0.0, 60.0)
        });
        p.controllers.push(c);
        let mut pl0 = Pipeline::new();
        let f = pl0.compute(&p);
        assert!(!f.has_errors(), "{:?}", f.issues);
        // Angle symétrique : d'un côté à l'autre de la mi-hauteur du bruit.
        assert!(f.holes.iter().any(|h| h.angle > 20.0));
        assert!(f.holes.iter().any(|h| h.angle < -20.0));
        assert!(f.holes.iter().all(|h| h.angle.abs() <= 60.0 + 1e-9));
    }

    fn scattered(size: f64, angle: f64, position: f64) -> Project {
        let mut p = hex_2000();
        p.edge = EdgeMode::Center;
        p.shape.kind = ShapeKind::Slot { aspect: 0.4 };
        p.shape.scatter = crate::project::Scatter {
            size,
            angle,
            position,
            seed: 5,
        };
        p
    }

    #[test]
    fn size_scatter_stays_within_bounds_around_the_channel() {
        let mut p = scattered(0.2, 0.0, 0.0);
        p.controllers.push(Controller {
            size: Some(Influence::new(150.0, 7.0)),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(200.0, 150.0),
                },
            )
        });
        let mut pl0 = Pipeline::new();
        let f = pl0.compute(&p);
        assert!(f.holes.len() >= 2000, "{}", f.holes.len());
        let field = Field::new(&p.controllers);
        let ch = field.channel(Channel::Size);
        let ratios: Vec<f64> = f
            .holes
            .iter()
            .map(|h| h.size / ch.value(p.shape.size, h.center))
            .collect();
        assert!(ratios.iter().all(|r| (0.8..=1.2).contains(r)));
        let mean = ratios.iter().sum::<f64>() / ratios.len() as f64;
        assert!((mean - 1.0).abs() < 0.02, "{mean}");
        // Tirée trou par trou : les tailles varient vraiment.
        assert!(ratios.iter().any(|r| *r < 0.85) && ratios.iter().any(|r| *r > 1.15));
        assert_eq!(Pipeline::new().compute(&p).fingerprint(), f.fingerprint());
        p.shape.scatter.seed = 6;
        assert_ne!(Pipeline::new().compute(&p).fingerprint(), f.fingerprint());
    }

    #[test]
    fn angle_and_position_scatter() {
        let reference = Pipeline::new()
            .compute(&scattered(0.0, 0.0, 0.0))
            .holes
            .to_vec();
        let p = scattered(0.0, 30.0, 1.5);
        let mut pl0 = Pipeline::new();
        let f = pl0.compute(&p);
        assert_eq!(f.holes.len(), reference.len());
        for (h, r) in f.holes.iter().zip(&reference) {
            assert!(h.angle.abs() <= 30.0);
            let d = h.center - r.center;
            assert!(d.x.abs() <= 1.5 && d.y.abs() <= 1.5);
            assert!((h.size - r.size).abs() < 1e-12);
        }
        assert!(f.holes.iter().any(|h| h.angle > 25.0));
        assert!(f
            .holes
            .iter()
            .any(|h| (h.center - reference[0].center).x != 0.0));
    }

    #[test]
    fn scatter_removes_and_reports_holes_it_makes_too_small_and_overlaps() {
        let mut p = scattered(0.5, 0.0, 0.0);
        p.fabrication.min_size = 3.0;
        let mut pl0 = Pipeline::new();
        let f = pl0.compute(&p);
        assert!(f.stats.removed_small > 100, "{}", f.stats.removed_small);
        assert!(f
            .issues
            .iter()
            .any(|i| i.code == "holes.removed_small" && i.count == Some(f.stats.removed_small)));
        assert!(f.holes.iter().all(|h| h.size >= 3.0));
        // Une forte dispersion de position fait se chevaucher des trous : détecté comme aujourd'hui.
        let p = scattered(0.0, 0.0, 3.0);
        let mut pl0 = Pipeline::new();
        let f = pl0.compute(&p);
        assert!(f.metrics.overlaps > 0);
        assert!(f.issues.iter().any(|i| i.code == "holes.merged"));
    }

    #[test]
    fn scatter_leaves_voronoi_cells_alone() {
        let mut p = panel(Layout::Voronoi(crate::project::Voronoi::default()));
        let fp = Pipeline::new().compute(&p).fingerprint();
        p.shape.scatter.size = 0.3;
        p.shape.scatter.position = 2.0;
        assert_eq!(Pipeline::new().compute(&p).fingerprint(), fp);
    }

    #[test]
    fn out_of_range_noise_and_scatter_are_errors() {
        let mut p = hex_2000();
        p.controllers.push(noise_controller(4, 1));
        if let Geometry::Noise { scale, octaves, .. } = &mut p.controllers[0].geometry {
            *scale = 0.0;
            *octaves = 7;
        }
        p.shape.scatter.size = 1.0;
        let mut pl0 = Pipeline::new();
        let f = pl0.compute(&p);
        assert!(f.holes.is_empty());
        let errors: Vec<(&str, &str)> = f
            .issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .map(|i| (i.code, i.field.as_deref().unwrap_or("")))
            .collect();
        assert!(errors.contains(&("value.must_be_positive", "controllers.4.geometry.scale")));
        assert!(errors.contains(&("value.out_of_range", "controllers.4.geometry.octaves")));
        assert!(errors.contains(&("value.out_of_range", "shape.scatter.size")));
    }

    #[test]
    fn clip_mode_subtracts_reserved_zones() {
        let mut p = square(10.0);
        p.shape.size = 8.0;
        p.edge = EdgeMode::Clip;
        let mut pl = Pipeline::new();
        let base = pl.compute(&p).metrics.open_area;
        p.features.push(Feature {
            id: 1,
            shape: FeatureShape::Rectangle {
                center: Vec2::new(50.0, 50.0),
                width: 30.0,
                height: 30.0,
                corner: 0.0,
            },
            cut: false,
            clearance: 0.0,
        });
        let f = pl.compute(&p);
        assert!(f.metrics.open_area < base);
        assert!(!f.cuts.is_empty());
    }
}

#[cfg(test)]
mod new_shapes {
    use super::*;
    use crate::geom::segments_intersect;
    use crate::project::{Geometry, Grid, GridPattern, Influence};
    use std::f64::consts::PI;

    fn grid(kind: ShapeKind, size: f64, pitch: f64) -> Project {
        let mut p = Project {
            layout: Layout::Grid(Grid {
                pattern: GridPattern::Square,
                pitch_x: pitch,
                pitch_y: pitch,
                ..Grid::default()
            }),
            plate: Plate {
                width: 120.0,
                height: 120.0,
                corner_radius: 0.0,
                margin: 0.0,
                ..Plate::default()
            },
            ..Project::default()
        };
        p.shape.kind = kind;
        p.shape.size = size;
        p
    }

    fn ring() -> ShapeKind {
        ShapeKind::BridgedRing {
            width: 0.2,
            bridges: 4,
            bridge: 1.5,
        }
    }

    fn errors(f: &Frame) -> Vec<&'static str> {
        f.issues
            .iter()
            .filter(|i| i.severity == Severity::Error)
            .map(|i| i.code)
            .collect()
    }

    #[test]
    fn bridged_rings_on_a_grid() {
        // Anneaux de 20 mm au pas de 30 : la nervure la plus fine est celle
        // des ponts (1,5 mm), et chaque anneau donne quatre arcs.
        let mut p = grid(ring(), 20.0, 30.0);
        p.edge = EdgeMode::Whole;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(errors(&f).is_empty(), "{:?}", f.issues);
        assert_eq!(f.holes.len(), 4 * 9, "3 × 3 anneaux entiers");
        assert_eq!(f.metrics.overlaps, 0);
        let b = f.metrics.bridge_min.unwrap();
        assert!((b - 1.5).abs() < 1e-3, "{b}");
        assert!(f.issues.iter().all(|i| i.code != "shape.bridge_thin"));
        // Ponts plus fins que la nervure minimale : signalés.
        p.fabrication.min_bridge = 2.0;
        let f = pl.compute(&p);
        assert!(f.issues.iter().any(|i| i.code == "shape.bridge_thin"
            && i.severity == Severity::Warning
            && i.field.as_deref() == Some("shape.bridge")));
        // Découpe au bord : les arcs qui dépassent sont coupés, sans erreur.
        p.edge = EdgeMode::Clip;
        p.fabrication.min_bridge = 1.0;
        let f = pl.compute(&p);
        assert!(errors(&f).is_empty());
        assert!(f.holes.len() > 4 * 9 && f.holes.len() % 4 == 0);
        // Le canal Taille fait varier l'anneau, pas ses ponts.
        p.edge = EdgeMode::Center;
        p.controllers.push(Controller {
            size: Some(Influence::new(80.0, 26.0)),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(60.0, 60.0),
                },
            )
        });
        let f = pl.compute(&p);
        assert!(errors(&f).is_empty());
        let b = f.metrics.bridge_min.unwrap();
        assert!((b - 1.5).abs() < 1e-3, "{b}");
    }

    #[test]
    fn bridged_rings_cannot_morph() {
        let mut p = grid(ring(), 20.0, 30.0);
        p.shape.morph = Some(Box::new(ShapeKind::Circle));
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert_eq!(errors(&f), ["shape.morph_multipart"]);
        assert!(f.holes.is_empty());
        let mut p = grid(ShapeKind::Circle, 20.0, 30.0);
        p.shape.morph = Some(Box::new(ring()));
        let f = pl.compute(&p);
        assert_eq!(errors(&f), ["shape.morph_multipart"]);
    }

    /// Polygone simple : aucun côté n'en coupe un autre non voisin.
    fn simple(poly: &[Vec2]) -> bool {
        let n = poly.len();
        for i in 0..n {
            for j in i + 2..n {
                if i == 0 && j == n - 1 {
                    continue;
                }
                if segments_intersect(poly[i], poly[(i + 1) % n], poly[j], poly[(j + 1) % n]) {
                    return false;
                }
            }
        }
        true
    }

    #[test]
    fn circle_morphs_into_cross_and_back() {
        let kinds = [
            ShapeKind::Cross {
                arm: 0.3,
                corner: 0.5,
            },
            ShapeKind::Diamond {
                aspect: 1.5,
                corner: 0.5,
            },
            ShapeKind::Chevron {
                opening: 90.0,
                thickness: 0.15,
                corner: 0.3,
            },
            ShapeKind::Ellipse { aspect: 0.5 },
            ShapeKind::Leaf {
                aspect: 0.5,
                tip: 0.5,
            },
        ];
        for k in kinds {
            for (from, to) in [
                (ShapeKind::Circle, k.clone()),
                (k.clone(), ShapeKind::Circle),
            ] {
                let mut p = grid(from, 10.0, 12.0);
                p.shape.morph = Some(Box::new(to.clone()));
                p.controllers.push(Controller {
                    morph: Some(Influence::new(120.0, 1.0)),
                    ..Controller::new(
                        1,
                        Geometry::Point {
                            at: Vec2::new(0.0, 0.0),
                        },
                    )
                });
                let mut pl = Pipeline::new();
                let f = pl.compute(&p);
                assert!(errors(&f).is_empty(), "{k:?} {:?}", f.issues);
                let mid: Vec<&Hole> = f
                    .holes
                    .iter()
                    .filter(|h| h.geom.core.len() == 128)
                    .collect();
                assert!(mid.len() > 20, "{k:?}");
                let target = crate::shape::hole_geometry(
                    &Shape {
                        kind: to.clone(),
                        ..p.shape.clone()
                    },
                    10.0,
                    0.0,
                    Vec2::ZERO,
                );
                for h in mid {
                    assert!(simple(&h.geom.core), "{k:?} : forme intermédiaire croisée");
                    assert!(h.geom.area > 0.0);
                    assert!(h.geom.area <= (PI * 25.0).max(target.area) * 1.02);
                }
            }
        }
    }
}

#[cfg(test)]
mod reference_set {
    use super::*;
    use crate::project::*;

    /// Projets de référence de la non-régression : exemple, gabarits,
    /// chaque disposition avec un contrôleur sur chaque canal.
    pub fn projects() -> Vec<(String, Project)> {
        let mut out = vec![("example".to_string(), Project::example())];
        for size in [40, 60, 80, 92, 120, 140] {
            out.push((
                format!("fan{size}"),
                crate::templates::fan_grill(size).unwrap(),
            ));
        }
        let layouts = [
            Layout::Grid(Grid::default()),
            Layout::Grid(Grid {
                pattern: GridPattern::Square,
                angle: 15.0,
                row_twist: 10.0,
                ..Grid::default()
            }),
            Layout::Random(Random::default()),
            Layout::Spiral(Spiral::default()),
            Layout::Concentric(Concentric::default()),
            Layout::Fibonacci(Fibonacci::default()),
            Layout::CrossHatch(CrossHatch::default()),
            Layout::Path(PathLayout {
                paths: vec![Curve {
                    points: vec![Vec2::new(20.0, 20.0), Vec2::new(100.0, 60.0)],
                    closed: false,
                    fillets: vec![],
                }],
                rows: 3,
                ..PathLayout::default()
            }),
            Layout::Voronoi(Voronoi::default()),
            Layout::Flow(Flow::default()),
            Layout::Script(ScriptLayout::default()),
        ];
        for (i, l) in layouts.into_iter().enumerate() {
            let mut p = Project {
                layout: l,
                plate: Plate {
                    width: 120.0,
                    height: 80.0,
                    margin: 4.0,
                    ..Plate::default()
                },
                ..Project::default()
            };
            p.shape.size = 3.0;
            if i % 2 == 1 {
                p.shape.kind = ShapeKind::Slot { aspect: 0.4 };
            }
            let mut c = Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(50.0, 40.0),
                },
            );
            c.size = Some(Influence::new(40.0, 4.5));
            c.spacing = Some(Influence::new(40.0, 6.0));
            c.angle = Some(Influence::new(50.0, 60.0));
            p.controllers.push(c);
            out.push((format!("layout{i}"), p));
        }
        out
    }

    /// Empreintes calculées par FabVents 1.0.0 (avant le bruit et la
    /// dispersion) : les projets existants gardent leur géométrie au micron.
    const V1_0: [(&str, &str, usize); 18] = [
        ("example", "8d69c52b3d92b860", 427),
        ("fan40", "fb8b9eba5299f493", 85),
        ("fan60", "2491cb2dd34bfc36", 187),
        ("fan80", "dda05f943487701d", 253),
        ("fan92", "3f2834f663c0566d", 337),
        ("fan120", "d6526ca83315b4e6", 595),
        ("fan140", "114cb1470c74f792", 823),
        ("layout0", "3b1fd4f10af3db32", 121),
        ("layout1", "143f5fd344d18bb6", 119),
        ("layout2", "c92b2b6c547bd841", 85),
        ("layout3", "8390b9c7a9c25543", 126),
        ("layout4", "2c86d944f1fe2d70", 123),
        ("layout5", "8fb23eb236393201", 156),
        ("layout6", "be0d4f019ea97414", 160),
        ("layout7", "25cbccc17f5b2e06", 39),
        ("layout8", "8b8fd09f4f735872", 66),
        ("layout9", "3d593a903146a7af", 9),
        ("layout10", "0922af14cdbc3965", 148),
    ];

    #[test]
    fn geometry_is_unchanged_since_v1_0() {
        let set = projects();
        assert_eq!(set.len(), V1_0.len());
        for ((name, p), (n, fp, holes)) in set.into_iter().zip(V1_0) {
            assert_eq!(name, n);
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert_eq!(f.holes.len(), holes, "{name}");
            assert_eq!(f.fingerprint(), fp, "{name}");
            // Une dispersion nulle, quelle que soit sa graine, ne change rien.
            let mut q = p.clone();
            q.shape.scatter.seed = 77;
            assert_eq!(pl.compute(&q).fingerprint(), fp, "{name}");
        }
    }

    /// Sans perforation (R-038) : aucun trou, aucun message sur les
    /// perforations ; recocher rend la géométrie de la v1.0. Le champ
    /// n'est pas écrit quand les perforations sont actives.
    #[test]
    fn perforations_off_and_back_on() {
        for ((name, p), (_, fp, holes)) in projects().into_iter().zip(V1_0) {
            assert!(!p.to_json().contains("perforate"), "{name}");
            let mut pl = Pipeline::new();
            let off = Project {
                perforate: false,
                ..p.clone()
            };
            let f = pl.compute(&off);
            assert_eq!(f.holes.len(), 0, "{name}");
            assert!(f.cuts.is_empty(), "{name}");
            assert!(
                f.issues.iter().all(|i| !matches!(
                    i.code,
                    "holes.none" | "layout.no_path" | "holes.removed_small" | "holes.merged"
                ) && !i.field.as_deref().is_some_and(|f| f.starts_with("layout")
                    || f.starts_with("shape"))),
                "{name} {:?}",
                f.issues
            );
            let f = pl.compute(&p);
            assert_eq!((f.holes.len(), f.fingerprint()), (holes, fp.to_string()), "{name}");
        }
    }

    /// Pas libre (R-031), quelles que soient les valeurs des modes liés :
    /// la géométrie de la v1.0, et les champs du mode de pas restent hors
    /// du fichier tant qu'ils valent leur défaut.
    #[test]
    fn free_pitch_mode_keeps_the_v1_0_geometry() {
        for ((name, mut p), (_, fp, holes)) in projects().into_iter().zip(V1_0) {
            let json = p.to_json();
            assert!(!json.contains("pitch_link"), "{name}");
            if let Some(l) = p.layout.pitch_link_mut() {
                *l = PitchLink {
                    mode: PitchMode::Free,
                    factor: 3.0,
                    factor_across: 0.5,
                    gap: 7.0,
                    gap_across: 0.0,
                };
            }
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert_eq!(f.holes.len(), holes, "{name}");
            assert_eq!(f.fingerprint(), fp, "{name}");
        }
    }

    /// Spirale, anneaux et grilles avec des réglages non nuls (départ, sens,
    /// rotation par anneau, quinconce tournée et décalée) : le Bruit et
    /// les options ajoutées en v1.1 (spirale logarithmique, anneaux
    /// polygonaux, ondulation) laissent ces projets identiques.
    fn radial_and_grid_projects() -> Vec<(&'static str, Project)> {
        let layouts = [
            (
                "spiral",
                Layout::Spiral(Spiral {
                    pitch: 6.0,
                    spacing: 5.0,
                    start: 5.0,
                    clockwise: true,
                    offset_x: 3.0,
                    offset_y: -2.0,
                    orient: true,
                    ..Spiral::default()
                }),
            ),
            (
                "concentric",
                Layout::Concentric(Concentric {
                    pitch: 6.0,
                    spacing: 5.5,
                    start: 4.0,
                    phase: 7.0,
                    offset_x: -4.0,
                    offset_y: 1.5,
                    orient: true,
                    ..Concentric::default()
                }),
            ),
            (
                "staggered",
                Layout::Grid(Grid {
                    pattern: GridPattern::Staggered,
                    pitch_x: 7.0,
                    pitch_y: 5.0,
                    angle: 20.0,
                    offset_x: 1.5,
                    offset_y: -2.5,
                    col_twist: 5.0,
                    ..Grid::default()
                }),
            ),
        ];
        layouts
            .into_iter()
            .map(|(name, l)| {
                let mut p = Project {
                    layout: l,
                    plate: Plate {
                        width: 120.0,
                        height: 80.0,
                        margin: 4.0,
                        ..Plate::default()
                    },
                    ..Project::default()
                };
                p.shape.size = 3.0;
                p.shape.kind = ShapeKind::Slot { aspect: 0.4 };
                let mut c = Controller::new(
                    1,
                    Geometry::Point {
                        at: Vec2::new(70.0, 30.0),
                    },
                );
                c.spacing = Some(Influence::new(40.0, 7.0));
                c.angle = Some(Influence::new(50.0, 30.0));
                p.controllers.push(c);
                (name, p)
            })
            .collect()
    }

    /// Empreintes calculées avant R-029 et R-030 (code de la v1.0 pour ces
    /// dispositions).
    const RADIAL_AND_GRID: [(&str, &str, usize); 3] = [
        ("spiral", "d90d2c4ad70bbd92", 234),
        ("concentric", "4a92e9cb2e27a75c", 223),
        ("staggered", "6e044b5035b2a59f", 220),
    ];

    #[test]
    fn radial_and_grid_geometry_is_unchanged() {
        for ((name, p), (n, fp, holes)) in
            radial_and_grid_projects().into_iter().zip(RADIAL_AND_GRID)
        {
            assert_eq!(name, n);
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(!f.has_errors(), "{name}");
            assert_eq!(f.holes.len(), holes, "{name}");
            assert_eq!(f.fingerprint(), fp, "{name}");
            // Options de la v1.1 au neutre : ondulation d'amplitude nulle,
            // croissance logarithmique sans effet sur une spirale d'Archimède.
            let mut q = p.clone();
            match &mut q.layout {
                Layout::Grid(g) => {
                    g.wave = Some(GridWave {
                        amplitude: 0.0,
                        ..GridWave::default()
                    })
                }
                Layout::Spiral(sp) => sp.growth = 0.8,
                _ => {}
            }
            assert_eq!(pl.compute(&q).fingerprint(), fp, "{name}");
        }
    }

    /// Image de référence 48 × 32 px : dégradé de gauche à droite, disque
    /// sombre, barre claire.
    pub fn reference_raster() -> Raster {
        let (w, h) = (48usize, 32usize);
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let (dx, dy) = (x as f64 - 30.0, y as f64 - 16.0);
                let v = if dx * dx + dy * dy <= 81.0 {
                    20
                } else if (4..8).contains(&y) && (6..20).contains(&x) {
                    245
                } else {
                    40 + (x * 190 / (w - 1)) as u8
                };
                px.push(v);
            }
        }
        Raster {
            width: w as u32,
            height: h as u32,
            luma: crate::raster::base64_encode(&px),
        }
    }

    /// Contrôleurs Image tels qu'avant R-027 (luminance, contraste,
    /// inversion, seuil franc) sur une grille et un semis aléatoire.
    pub fn image_projects() -> Vec<(&'static str, Project)> {
        let image = Geometry::Image {
            at: Vec2::new(8.0, 6.0),
            width: 104.0,
            height: 69.0,
            raster: reference_raster(),
        };
        let layouts = [
            ("image_grid", Layout::Grid(Grid::default())),
            ("image_random", Layout::Random(Random::default())),
        ];
        layouts
            .into_iter()
            .enumerate()
            .map(|(i, (name, l))| {
                let mut p = Project {
                    layout: l,
                    plate: Plate {
                        width: 120.0,
                        height: 80.0,
                        margin: 4.0,
                        ..Plate::default()
                    },
                    ..Project::default()
                };
                p.shape.size = 3.0;
                p.shape.kind = ShapeKind::Slot { aspect: 0.5 };
                let mut c = Controller::new(1, image.clone());
                c.size = Some(Influence {
                    contrast: 1.3,
                    ..Influence::new(1.0, 5.0)
                });
                c.angle = Some(Influence {
                    invert: true,
                    hard_edge: i == 1,
                    ..Influence::new(1.0, 45.0)
                });
                if i == 1 {
                    c.spacing = Some(Influence::new(1.0, 7.0));
                }
                p.controllers.push(c);
                (name, p)
            })
            .collect()
    }

    /// Empreintes calculées avant R-027 (code de l'image de la v1.0).
    const IMAGE: [(&str, &str, usize); 2] = [
        ("image_grid", "ab17e05a7e2eb693", 141),
        ("image_random", "6be82b718c9b723e", 87),
    ];

    #[test]
    fn image_geometry_is_unchanged() {
        for ((name, p), (n, fp, holes)) in image_projects().into_iter().zip(IMAGE) {
            assert_eq!(name, n);
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(!f.has_errors(), "{name} {:?}", f.issues);
            assert_eq!(f.holes.len(), holes, "{name}");
            assert_eq!(f.fingerprint(), fp, "{name}");
        }
    }

    /// Réglages de l'image écrits à leur valeur neutre (gamma 1, seuil 0,
    /// niveaux 0 et 255) : géométrie identique au micron.
    #[test]
    fn neutral_image_adjustments_keep_the_geometry() {
        for ((name, p), (_, fp, holes)) in image_projects().into_iter().zip(IMAGE) {
            let mut v: serde_json::Value = serde_json::from_str(&p.to_json()).unwrap();
            for ch in ["size", "spacing", "angle"] {
                if let Some(i) = v["controllers"][0][ch].as_object_mut() {
                    i.insert("gamma".into(), 1.0.into());
                    i.insert("threshold".into(), 0.0.into());
                    i.insert("black".into(), 0.0.into());
                    i.insert("white".into(), 255.0.into());
                }
            }
            let q = Project::from_json(&v.to_string()).unwrap();
            let mut pl = Pipeline::new();
            let f = pl.compute(&q);
            assert_eq!(f.holes.len(), holes, "{name}");
            assert_eq!(f.fingerprint(), fp, "{name}");
        }
    }

    /// Seuil 128 sur le canal Taille : deux tailles seulement sur la plaque
    /// (la base et la cible) ; les contrôles du projet passent.
    #[test]
    fn image_threshold_gives_two_sizes_on_the_plate() {
        let (_, mut p) = image_projects().remove(0);
        // L'image couvre toute la plaque.
        if let Geometry::Image {
            at, width, height, ..
        } = &mut p.controllers[0].geometry
        {
            *at = Vec2::ZERO;
            *width = 120.0;
            *height = 80.0;
        }
        p.controllers[0].angle = None;
        p.controllers[0].size.as_mut().unwrap().threshold = 128.0;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(
            f.issues
                .iter()
                .all(|i| i.severity != crate::issue::Severity::Error),
            "{:?}",
            f.issues
        );
        let mut sizes: Vec<f64> = f.holes.iter().map(|h| h.size).collect();
        sizes.sort_by(f64::total_cmp);
        sizes.dedup();
        assert_eq!(sizes, [3.0, 5.0]);
    }

    /// Mode Contours sur le canal Forme d'une grille : les perforations
    /// changent de forme le long du contour du disque de l'image seulement.
    #[test]
    fn image_edges_drive_the_morph_channel() {
        let (_, mut p) = image_projects().remove(0);
        p.shape.kind = ShapeKind::Circle;
        p.shape.morph = Some(Box::new(ShapeKind::Rectangle {
            aspect: 1.0,
            corner: 0.0,
        }));
        let c = &mut p.controllers[0];
        c.size = None;
        c.angle = None;
        c.morph = Some(Influence {
            edges: Some(Edges { width: 4.0 }),
            ..Influence::new(1.0, 1.0)
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(!f.has_errors(), "{:?}", f.issues);
        // Image : 104 × 69 mm en (8, 6), 48 × 32 px ; disque de 9 px de rayon
        // centré au pixel (30, 16).
        let (sx, sy) = (104.0 / 48.0, 69.0 / 32.0);
        let centre = Vec2::new(8.0 + 30.5 * sx, 6.0 + 69.0 - 16.5 * sy);
        let rim = 9.0 * (sx + sy) / 2.0;
        let mut on_rim = 0;
        for h in f.holes {
            let d = h.center.distance(centre);
            let circle = (h.geom.area - std::f64::consts::PI * h.size * h.size / 4.0).abs() < 1e-6;
            if d < rim - 8.0 {
                assert!(circle, "intérieur {d}");
            }
            if (d - rim).abs() < 1.0 {
                on_rim += usize::from(!circle);
            }
        }
        assert!(on_rim > 0);
    }

    /// Exemple documenté (docs/exemples/logo-contour.md) : lu et calculé
    /// sans message, deux tailles (seuil), des trous ronds et d'autres
    /// changés en étoiles (contours sur le canal Forme).
    #[test]
    fn documented_logo_example_computes() {
        let p = Project::from_json(include_str!(
            "../../../docs/exemples/logo-contour.fabvents.json"
        ))
        .unwrap();
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(f.issues.is_empty(), "{:?}", f.issues);
        let mut sizes: Vec<f64> = f.holes.iter().map(|h| h.size).collect();
        sizes.sort_by(f64::total_cmp);
        sizes.dedup();
        assert_eq!(sizes, [3.4, 4.6]);
        let round = f
            .holes
            .iter()
            .filter(|h| (h.geom.area - std::f64::consts::PI * h.size * h.size / 4.0).abs() < 1e-6)
            .count();
        assert!(round > 0 && round < f.holes.len());
    }

    /// Bruit à 4 octaves sur la taille et l'angle, dispersion de taille,
    /// d'angle et de position : empreinte figée, identique à celle que
    /// calcule le moteur WebAssembly de l'interface (vérifiée avec Node sur
    /// le paquet `ui/src/wasm`).
    #[test]
    fn noise_and_scatter_fingerprint_is_stable() {
        let p = Project::from_json(NOISE_PROJECT).unwrap();
        let mut pl0 = Pipeline::new();
        let f = pl0.compute(&p);
        assert!(!f.has_errors(), "{:?}", f.issues);
        assert_eq!(f.holes.len(), 2082);
        assert_eq!(f.fingerprint(), "9ea2fd245dd2a451");
    }

    const NOISE_PROJECT: &str = r#"{"format":"fabvents.project","version":6,"name":"bruit","plate":{"outline":"rectangle","width":400,"height":300,"corner_radius":0,"thickness":3,"margin":2},"layout":{"mode":"grid","pattern":"hexagonal","pitch_x":8,"pitch_y":8,"angle":0,"offset_x":0,"offset_y":0,"row_twist":0,"col_twist":0},"shape":{"kind":{"type":"slot","aspect":0.4},"size":5,"rotation":0,"scatter":{"size":0.2,"angle":15,"position":0.6,"seed":7}},"edge":"whole","fabrication":{"min_size":0.5,"min_bridge":1},"controllers":[{"id":1,"geometry":{"type":"noise","scale":40,"octaves":4,"seed":3,"offset":{"x":5.5,"y":-2}},"size":{"reach":1,"target":7,"hard_edge":false,"contrast":1.4},"angle":{"reach":1,"target":40,"hard_edge":false,"symmetric":true}}]}"#;
}

#[cfg(test)]
mod wave {
    use super::*;
    use crate::project::*;

    /// Une forte amplitude en opposition rapproche les rangées : les
    /// chevauchements sont comptés et signalés comme pour toute grille.
    #[test]
    fn strong_wave_overlaps_are_reported() {
        let mut p = Project {
            layout: Layout::Grid(Grid {
                pattern: GridPattern::Square,
                pitch_x: 8.0,
                pitch_y: 8.0,
                ..Grid::default()
            }),
            ..Project::default()
        };
        p.shape.size = 5.0;
        let mut pl = Pipeline::new();
        assert_eq!(pl.compute(&p).metrics.overlaps, 0);
        if let Layout::Grid(g) = &mut p.layout {
            g.wave = Some(GridWave {
                amplitude: 4.0,
                wavelength: 30.0,
                phase: 180.0,
                ..GridWave::default()
            });
        }
        let f = pl.compute(&p);
        assert!(!f.has_errors());
        assert!(f.metrics.overlaps > 10, "{}", f.metrics.overlaps);
        assert!(f.issues.iter().any(|i| i.code == "holes.merged"));
    }
}

#[cfg(test)]
mod alternate {
    use super::*;
    use crate::geom::core_distance;
    use crate::project::*;

    fn grid_project(g: Grid, kind: ShapeKind, size: f64) -> Project {
        let mut p = Project {
            layout: Layout::Grid(g),
            plate: Plate {
                width: 200.0,
                height: 150.0,
                corner_radius: 0.0,
                margin: 0.0,
                ..Plate::default()
            },
            ..Project::default()
        };
        p.shape.kind = kind;
        p.shape.size = size;
        p
    }

    /// Voisins de chaque trou dont le centre est à moins de `within` mm.
    fn neighbours(holes: &[Hole], n: usize, within: f64) -> Vec<usize> {
        (0..holes.len())
            .filter(|&m| m != n && holes[m].center.distance(holes[n].center) < within)
            .collect()
    }

    #[test]
    fn slot_weave_turns_every_direct_neighbour() {
        let g = Grid {
            pattern: GridPattern::Square,
            pitch_x: 10.0,
            pitch_y: 10.0,
            alternate: Some(Alternate {
                mode: AlternateMode::Checker,
                rotation: 90.0,
                ..Alternate::default()
            }),
            ..Grid::default()
        };
        let p = grid_project(g, ShapeKind::Slot { aspect: 0.3 }, 8.0);
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(!f.has_errors());
        assert!(f.holes.len() > 200);
        let mut full = 0;
        for n in 0..f.holes.len() {
            let direct = neighbours(f.holes, n, 10.0 + 1e-6);
            assert!(direct.len() <= 4);
            for m in &direct {
                let d = (f.holes[n].angle - f.holes[*m].angle).abs();
                assert!((d - 90.0).abs() < 1e-9, "{d}");
            }
            full += usize::from(direct.len() == 4);
        }
        assert!(full > 150, "{full}");
        // Vannerie : aucune fente ne touche ses voisines.
        assert_eq!(f.metrics.overlaps, 0);
    }

    /// Triangles qui pavent une grille carrée en damier, nervure `rib` :
    /// pas et décalage calculés comme le fait l'interface (bouton « Paver
    /// des triangles », `triangleTiling` de `ui/src/lib/geometry.ts`).
    /// Triangle de diamètre `size` (cercle circonscrit), pointe en haut :
    /// la grille d'un triangle « plein » de côté S a pour pas X = S / 2 et
    /// pour pas Y = S·√3 / 2 ; le triangle retourné a son centre un tiers de
    /// pas Y plus haut.
    fn triangle_grid(size: f64, rib: f64) -> Grid {
        let pitch_x = 3f64.sqrt() / 2.0 * (size / 2.0 + rib);
        let pitch_y = pitch_x * 3f64.sqrt();
        Grid {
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
        }
    }

    #[test]
    fn alternating_triangles_tile_with_an_even_rib() {
        for (size, rib, angle) in [(12.0, 1.0, 0.0), (7.5, 0.6, 25.0)] {
            let g = Grid {
                angle,
                ..triangle_grid(size, rib)
            };
            let p = grid_project(g, ShapeKind::Polygon { sides: 3 }, size);
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(!f.has_errors());
            assert!(f.holes.len() > 300, "{}", f.holes.len());
            assert_eq!(f.metrics.overlaps, 0);
            let reach = size * 1.5;
            let (mut lo, mut hi) = (f64::INFINITY, 0.0f64);
            let mut full = 0;
            for n in 0..f.holes.len() {
                let mut nearest = f64::INFINITY;
                let mut at_rib = 0;
                for m in neighbours(f.holes, n, reach) {
                    let d = core_distance(&f.holes[n].geom.core, &f.holes[m].geom.core);
                    nearest = nearest.min(d);
                    at_rib += usize::from((d - rib).abs() < 1e-6);
                }
                // Nervure minimale et maximale entre voisins directs.
                lo = lo.min(nearest);
                hi = hi.max(nearest);
                assert!(at_rib <= 3);
                full += usize::from(at_rib == 3);
            }
            assert!((lo - rib).abs() < 1e-6, "{lo}");
            assert!((hi - rib).abs() < 1e-6, "{hi}");
            assert!((f.metrics.bridge_min.unwrap() - rib).abs() < 1e-6);
            // Pavage : l'intérieur a ses trois voisins par les côtés.
            assert!(full > f.holes.len() / 2, "{full} / {}", f.holes.len());
        }
    }

    #[test]
    fn neutral_alternation_changes_nothing() {
        for pattern in [
            GridPattern::Square,
            GridPattern::Hexagonal,
            GridPattern::Staggered,
        ] {
            let base = Grid {
                pattern,
                angle: 15.0,
                row_twist: 3.0,
                ..Grid::default()
            };
            let p = grid_project(base.clone(), ShapeKind::Slot { aspect: 0.4 }, 4.0);
            let fp = Pipeline::new().compute(&p).fingerprint();
            for mode in [
                AlternateMode::Checker,
                AlternateMode::Rows,
                AlternateMode::Columns,
            ] {
                let q = grid_project(
                    Grid {
                        alternate: Some(Alternate {
                            mode,
                            rotation: 0.0,
                            offset_x: 0.0,
                            offset_y: 0.0,
                        }),
                        ..base.clone()
                    },
                    ShapeKind::Slot { aspect: 0.4 },
                    4.0,
                );
                assert_eq!(Pipeline::new().compute(&q).fingerprint(), fp);
            }
        }
    }

    #[test]
    fn rows_and_columns_alternate_separately() {
        let g = |mode| Grid {
            pattern: GridPattern::Square,
            pitch_x: 10.0,
            pitch_y: 10.0,
            alternate: Some(Alternate {
                mode,
                rotation: 30.0,
                offset_x: 1.0,
                offset_y: 2.0,
            }),
            ..Grid::default()
        };
        let plate = Plate {
            width: 100.0,
            height: 100.0,
            ..Plate::default()
        };
        let seeds = |mode| {
            crate::layout::seeds(
                &Layout::Grid(g(mode)),
                &plate,
                &crate::field::Field::new(&[]).channel(Channel::Size),
            )
            .unwrap()
        };
        // Case (1, 0) : décalée en colonnes et en damier, pas en rangées.
        let has = |s: &[crate::layout::Seed], x: f64, y: f64, a: f64| {
            s.iter()
                .any(|q| q.pos.distance(Vec2::new(x, y)) < 1e-9 && q.angle == a)
        };
        let rows = seeds(AlternateMode::Rows);
        assert!(has(&rows, 60.0, 50.0, 0.0));
        assert!(has(&rows, 51.0, 62.0, 30.0));
        let cols = seeds(AlternateMode::Columns);
        assert!(has(&cols, 61.0, 52.0, 30.0));
        assert!(has(&cols, 50.0, 60.0, 0.0));
        let checker = seeds(AlternateMode::Checker);
        assert!(has(&checker, 61.0, 52.0, 30.0));
        assert!(has(&checker, 51.0, 62.0, 30.0));
        assert!(has(&checker, 60.0, 60.0, 0.0));
    }
}

/// Maillage (nid d'abeille à nervure réglée) et Rayons (réseau polaire).
#[cfg(test)]
mod mesh_and_polar {
    use super::*;
    use crate::export::{dxf::dxf, step::step_file, svg::svg, Drawing};
    use crate::geom::core_distance;
    use crate::project::*;
    use std::f64::consts::PI;

    fn mesh_project(cell: MeshCell, pitch: f64, rib: f64, fillet: f64) -> Project {
        Project {
            layout: Layout::Mesh(Mesh {
                cell,
                pitch,
                rib,
                fillet,
                ..Mesh::default()
            }),
            plate: Plate {
                width: 200.0,
                height: 160.0,
                corner_radius: 0.0,
                margin: 0.0,
                ..Plate::default()
            },
            edge: EdgeMode::Whole,
            ..Project::default()
        }
    }

    /// Aire d'une cellule de rayon inscrit `r`.
    fn cell_area(cell: MeshCell, r: f64, acute: f64) -> f64 {
        match cell {
            MeshCell::Hexagon => 2.0 * 3f64.sqrt() * r * r,
            MeshCell::Square => 4.0 * r * r,
            MeshCell::Triangle => 3.0 * 3f64.sqrt() * r * r,
            MeshCell::Rhombus => 4.0 * r * r / (acute * crate::geom::DEG).sin(),
        }
    }

    /// Nervure de chaque perforation à sa plus proche voisine.
    fn nearest_ribs(holes: &[Hole]) -> Vec<f64> {
        holes
            .iter()
            .enumerate()
            .map(|(i, a)| {
                holes
                    .iter()
                    .enumerate()
                    .filter(|(j, b)| {
                        *j != i && a.center.distance(b.center) < a.geom.bound + b.geom.bound + 5.0
                    })
                    .map(|(_, b)| {
                        core_distance(&a.geom.core, &b.geom.core) - a.geom.round - b.geom.round
                    })
                    .fold(f64::INFINITY, f64::min)
            })
            .collect()
    }

    #[test]
    fn honeycomb_has_the_requested_rib_and_open_ratio() {
        let p = mesh_project(MeshCell::Hexagon, 10.0, 1.5, 0.0);
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(
            !f.has_errors() && f.issues.iter().all(|i| i.severity == Severity::Info),
            "{:?}",
            f.issues
        );
        assert!(f.holes.len() > 200, "{}", f.holes.len());
        assert_eq!(f.metrics.overlaps, 0);
        let b = f.metrics.bridge_min.unwrap();
        assert!((b - 1.5).abs() < 1e-3, "{b}");
        // Hors effets de bord : chaque cellule entière ouvre ((10 − 1,5) / 10)².
        let expected = (8.5f64 / 10.0).powi(2);
        let cell = cell_area(MeshCell::Hexagon, 5.0, 0.0);
        for h in f.holes {
            assert!((h.geom.area / cell / expected - 1.0).abs() < 1e-3);
            assert_eq!(h.contour().tessellated(0.01).len(), 6);
        }
        let ratio = f.metrics.open_area / (f.holes.len() as f64 * cell);
        assert!((ratio / expected - 1.0).abs() < 1e-3, "{ratio}");
        // Les cellules pavent : leurs centres voisins sont au pas.
        let d = f
            .holes
            .iter()
            .skip(1)
            .map(|h| h.center.distance(f.holes[0].center))
            .fold(f64::INFINITY, f64::min);
        assert!((d - 10.0).abs() < 1e-9, "{d}");
    }

    #[test]
    fn every_cell_keeps_the_requested_rib() {
        let cases = [
            (MeshCell::Square, 60.0),
            (MeshCell::Triangle, 60.0),
            (MeshCell::Rhombus, 30.0),
            (MeshCell::Rhombus, 60.0),
            (MeshCell::Rhombus, 90.0),
        ];
        for (cell, acute) in cases {
            for fillet in [0.0, 0.8] {
                let mut p = mesh_project(cell, 8.0, 1.2, fillet);
                if let Layout::Mesh(m) = &mut p.layout {
                    m.acute = acute;
                    m.angle = 17.0;
                }
                let mut pl = Pipeline::new();
                let f = pl.compute(&p);
                assert!(!f.has_errors(), "{cell:?} {:?}", f.issues);
                assert!(f.holes.len() > 50, "{cell:?} {}", f.holes.len());
                assert_eq!(f.metrics.overlaps, 0, "{cell:?}");
                let b = f.metrics.bridge_min.unwrap();
                assert!((b - 1.2).abs() < 1e-6, "{cell:?} {acute} {b}");
                if fillet == 0.0 {
                    let expected = (6.8f64 / 8.0).powi(2) * cell_area(cell, 4.0, acute);
                    for h in f.holes {
                        assert!((h.geom.area / expected - 1.0).abs() < 1e-9, "{cell:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn size_channel_varies_the_rib_without_overlap() {
        let mut p = mesh_project(MeshCell::Hexagon, 10.0, 1.0, 0.5);
        p.controllers.push(Controller {
            size: Some(Influence::new(150.0, 3.0)),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(30.0, 80.0),
                },
            )
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert_eq!(f.metrics.overlaps, 0);
        let ribs = nearest_ribs(f.holes);
        let (lo, hi) = ribs
            .iter()
            .fold((f64::INFINITY, 0.0f64), |(a, b), &r| (a.min(r), b.max(r)));
        assert!(lo >= 1.0 - 1e-9 && hi <= 3.0 + 1e-9, "{lo} {hi}");
        assert!(hi - lo > 1.0, "la nervure varie : {lo} {hi}");
    }

    #[test]
    fn fillet_beyond_the_inscribed_circle_warns_and_stays_valid() {
        // Rayon inscrit de la cellule réduite : (10 − 1,5) / 2 = 4,25.
        let p = mesh_project(MeshCell::Square, 10.0, 1.5, 6.0);
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(!f.has_errors());
        let w = f
            .issues
            .iter()
            .find(|i| i.code == "layout.fillet_limited")
            .unwrap();
        assert_eq!(w.severity, Severity::Warning);
        assert_eq!(w.count, Some(f.holes.len()));
        assert!(f
            .holes
            .iter()
            .all(|h| h.geom.core.len() == 1 && (h.geom.round - 4.25).abs() < 1e-12));
        assert!((f.metrics.bridge_min.unwrap() - 1.5).abs() < 1e-9);
        // Exactement le cercle inscrit : pas d'avertissement.
        let p = mesh_project(MeshCell::Square, 10.0, 1.5, 4.25);
        assert!(Pipeline::new()
            .compute(&p)
            .issues
            .iter()
            .all(|i| i.code != "layout.fillet_limited"));
    }

    #[test]
    fn morph_channel_rounds_up_to_the_inscribed_circle() {
        let mut p = mesh_project(MeshCell::Hexagon, 10.0, 1.5, 0.0);
        p.controllers.push(Controller {
            morph: Some(Influence {
                hard_edge: true,
                ..Influence::new(40.0, 1.0)
            }),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(100.0, 80.0),
                },
            )
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        // Pas d'avertissement de forme cible : le canal règle le congé.
        assert!(
            f.issues.iter().all(|i| i.severity == Severity::Info),
            "{:?}",
            f.issues
        );
        let near: Vec<_> = f
            .holes
            .iter()
            .filter(|h| h.center.distance(Vec2::new(100.0, 80.0)) < 35.0)
            .collect();
        let far: Vec<_> = f
            .holes
            .iter()
            .filter(|h| h.center.distance(Vec2::new(100.0, 80.0)) > 45.0)
            .collect();
        assert!(near
            .iter()
            .all(|h| h.geom.core.len() == 1 && (h.geom.round - 4.25).abs() < 1e-12));
        assert!(far
            .iter()
            .all(|h| h.geom.core.len() == 6 && h.geom.round == 0.0));
        assert!((f.metrics.bridge_min.unwrap() - 1.5).abs() < 1e-9);
    }

    #[test]
    fn spacing_and_angle_channels_have_no_effect() {
        let p = mesh_project(MeshCell::Triangle, 9.0, 1.0, 0.5);
        let base = Pipeline::new().compute(&p).fingerprint();
        let mut q = p.clone();
        let mut c = Controller::new(
            1,
            Geometry::Point {
                at: Vec2::new(60.0, 60.0),
            },
        );
        c.spacing = Some(Influence::new(80.0, 3.0));
        c.angle = Some(Influence::new(80.0, 45.0));
        q.controllers.push(c);
        q.shape.rotation = 30.0;
        q.shape.scatter.size = 0.3;
        assert_eq!(Pipeline::new().compute(&q).fingerprint(), base);
    }

    #[test]
    fn edge_modes_apply_to_cells() {
        let mut p = mesh_project(MeshCell::Hexagon, 12.0, 1.5, 1.0);
        p.plate.outline = Outline::Circle;
        p.plate.width = 120.0;
        p.plate.margin = 3.0;
        let count = |e: EdgeMode| {
            let mut q = p.clone();
            q.edge = e;
            let mut pl = Pipeline::new();
            let f = pl.compute(&q);
            assert!(!f.has_errors());
            (f.holes.len(), f.cuts.len(), f.metrics.open_area)
        };
        let (whole, wc, _) = count(EdgeMode::Whole);
        let (center, _, _) = count(EdgeMode::Center);
        let (clip, cc, area) = count(EdgeMode::Clip);
        assert_eq!(wc, 0);
        assert!(whole < center && center < clip, "{whole} {center} {clip}");
        assert!(cc > 0);
        // Découpé au bord : jamais plus que le disque perforable.
        assert!(area < PI * 57.0 * 57.0);
    }

    #[test]
    fn mesh_exports_exact_contours() {
        let mut p = mesh_project(MeshCell::Hexagon, 10.0, 1.5, 1.0);
        p.plate.width = 60.0;
        p.plate.height = 50.0;
        p.plate.margin = 3.0;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let n = f.holes.len();
        assert!(n > 10);
        let d = Drawing::new(&p, &f);
        // Six arcs par cellule (congés), en SVG et en DXF (bulge).
        let s = svg(&d);
        assert_eq!(s.matches("A1 1 0 0 0").count(), 6 * n);
        let x = dxf(&d);
        assert_eq!(x.matches("\n 42\n").count(), 6 * n);
        let st = step_file(&p, &f, "2026-11-30T00:00:00").unwrap();
        assert_eq!(st.matches("MANIFOLD_SOLID_BREP").count(), 1);
        // Un cylindre par congé.
        assert!(st.matches("CYLINDRICAL_SURFACE").count() >= 6 * n);
    }

    #[test]
    fn solver_targets_the_rib_or_the_pitch() {
        let mut p = mesh_project(MeshCell::Hexagon, 10.0, 1.5, 0.5);
        p.plate.width = 120.0;
        p.plate.height = 80.0;
        p.plate.margin = 4.0;
        for (param, target) in [
            (crate::solve::SolveParam::Size, 50.0),
            (crate::solve::SolveParam::Spacing, 55.0),
        ] {
            let (q, s) = crate::solve::solve_open_ratio(&p, target, param).unwrap();
            assert!(s.reached, "{param:?} {s:?}");
            assert!(s.bridge_min.unwrap() >= p.fabrication.min_bridge - 1e-9);
            assert_eq!(crate::solve::get(&q, param), Some(s.value));
        }
    }

    #[test]
    fn mesh_and_polar_roundtrip() {
        for layout in [
            Layout::Mesh(Mesh {
                cell: MeshCell::Rhombus,
                acute: 45.0,
                ..Mesh::default()
            }),
            Layout::Polar(Polar {
                count: PolarCount::Fixed,
                orient: PolarOrient::Tangential,
                twist: 3.0,
                ..Polar::default()
            }),
        ] {
            let p = Project {
                layout,
                ..Project::example()
            };
            assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
        }
        // Écrits à la main (agent, CLI) : valeurs par défaut.
        let m: Layout = serde_json::from_str(r#"{"mode":"mesh","cell":"triangle"}"#).unwrap();
        assert_eq!(
            m,
            Layout::Mesh(Mesh {
                cell: MeshCell::Triangle,
                ..Mesh::default()
            })
        );
        let r: Layout = serde_json::from_str(r#"{"mode":"polar","spokes":8}"#).unwrap();
        assert_eq!(
            r,
            Layout::Polar(Polar {
                spokes: 8,
                ..Polar::default()
            })
        );
    }

    #[test]
    fn out_of_range_values_are_errors() {
        let mut p = mesh_project(MeshCell::Rhombus, 10.0, 1.5, 0.0);
        if let Layout::Mesh(m) = &mut p.layout {
            m.acute = 20.0;
        }
        let f = validate(&p);
        assert!(f
            .iter()
            .any(|i| i.code == "value.out_of_range" && i.field.as_deref() == Some("layout.acute")));
        p.layout = Layout::Polar(Polar {
            spokes: 1,
            ..Polar::default()
        });
        let f = validate(&p);
        assert!(
            f.iter()
                .any(|i| i.code == "value.out_of_range"
                    && i.field.as_deref() == Some("layout.spokes"))
        );
    }

    fn polar_project(polar: Polar) -> Project {
        Project {
            layout: Layout::Polar(polar),
            plate: Plate {
                outline: Outline::Circle,
                width: 160.0,
                margin: 2.0,
                ..Plate::default()
            },
            shape: Shape {
                size: 2.0,
                ..Shape::default()
            },
            edge: EdgeMode::Center,
            ..Project::default()
        }
    }

    /// Perforations par anneau (rayon au micron), angles polaires en degrés.
    fn rings(holes: &[Hole], o: Vec2) -> Vec<(f64, Vec<f64>)> {
        let mut out: Vec<(f64, Vec<f64>)> = Vec::new();
        for h in holes {
            let d = h.center - o;
            let r = d.length();
            let a = d.y.atan2(d.x).to_degrees().rem_euclid(360.0);
            match out.iter_mut().find(|(q, _)| (q - r).abs() < 1e-6) {
                Some((_, v)) => v.push(a),
                None => out.push((r, vec![a])),
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    fn same_angle(a: f64, b: f64) -> bool {
        let d = (a - b).rem_euclid(360.0);
        !(1e-3..=360.0 - 1e-3).contains(&d)
    }

    #[test]
    fn fixed_spokes_fall_on_multiples_of_the_spoke_angle() {
        let p = polar_project(Polar {
            spokes: 12,
            count: PolarCount::Fixed,
            pitch: 7.0,
            ..Polar::default()
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(!f.has_errors());
        let rs = rings(f.holes, Vec2::new(80.0, 80.0));
        assert!(rs.len() > 8);
        // Départ 0 : une seule perforation au centre.
        assert_eq!(rs[0].0, 0.0);
        assert_eq!(rs[0].1.len(), 1);
        for (_, angles) in &rs[1..] {
            assert_eq!(angles.len(), 12);
            for &a in angles {
                assert!(same_angle(a, 30.0 * (a / 30.0).round()), "{a}");
            }
        }
        // Pas des anneaux : 7 mm.
        assert!(rs.windows(2).all(|w| (w[1].0 - w[0].0 - 7.0).abs() < 1e-6));
    }

    #[test]
    fn doubling_keeps_the_gap_between_one_and_two_first_gaps() {
        let p = polar_project(Polar {
            spokes: 6,
            count: PolarCount::Doubling,
            pitch: 5.0,
            start: 4.0,
            ..Polar::default()
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let rs = rings(f.holes, Vec2::new(80.0, 80.0));
        assert!(rs[0].0 > 3.9, "pas de perforation au centre");
        let g1 = 2.0 * PI * rs[0].0 / rs[0].1.len() as f64;
        let mut counts = Vec::new();
        for (i, (r, angles)) in rs.iter().enumerate() {
            let gap = 2.0 * PI * r / angles.len() as f64;
            assert!(gap >= g1 - 1e-9 && gap <= 2.0 * g1 + 1e-9, "{r} {gap} {g1}");
            counts.push(angles.len());
            for outer in &rs[i + 1..] {
                for &a in angles {
                    assert!(
                        outer.1.iter().any(|&b| same_angle(a, b)),
                        "{a} absent à {}",
                        outer.0
                    );
                }
            }
        }
        assert!(
            counts.contains(&12) && counts.contains(&24) && counts.contains(&48),
            "{counts:?}"
        );
    }

    #[test]
    fn twist_turns_ring_k_by_k_steps() {
        let p = polar_project(Polar {
            spokes: 12,
            count: PolarCount::Fixed,
            pitch: 8.0,
            twist: 5.0,
            ..Polar::default()
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let rs = rings(f.holes, Vec2::new(80.0, 80.0));
        for (k, (r, angles)) in rs.iter().enumerate().skip(1) {
            assert!((r - 8.0 * k as f64).abs() < 1e-6);
            for i in 0..12 {
                let want = 30.0 * i as f64 + 5.0 * k as f64;
                assert!(
                    angles.iter().any(|&a| same_angle(a, want)),
                    "anneau {k} : {want}"
                );
            }
        }
    }

    #[test]
    fn polar_orientation_and_channels() {
        let mut p = polar_project(Polar {
            spokes: 8,
            count: PolarCount::Fixed,
            pitch: 10.0,
            start: 10.0,
            orient: PolarOrient::Tangential,
            ..Polar::default()
        });
        p.shape.kind = ShapeKind::Slot { aspect: 0.4 };
        p.shape.size = 5.0;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        for h in f.holes {
            let d = h.center - Vec2::new(80.0, 80.0);
            let a = d.y.atan2(d.x).to_degrees();
            assert!(same_angle(h.angle, a + 90.0), "{} {a}", h.angle);
        }
        // Canal Espacement : des anneaux plus serrés près d'un contrôleur au centre.
        let before = f.holes.len();
        p.controllers.push(Controller {
            spacing: Some(Influence::new(60.0, 5.0)),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(80.0, 80.0),
                },
            )
        });
        let f = pl.compute(&p);
        assert!(f.holes.len() > before, "{} {before}", f.holes.len());
        let rs = rings(f.holes, Vec2::new(80.0, 80.0));
        assert!(rs[1].0 - rs[0].0 < 10.0 - 1.0);
    }
}

#[cfg(test)]
mod mesh_and_polar_reference {
    use super::*;

    /// Empreintes figées des dispositions Maillage et Rayons (v1.1).
    #[test]
    fn mesh_and_polar_fingerprints_are_stable() {
        for (json, fp, n) in [
            (
                r#"{"format":"fabvents.project","version":6,"name":"hex","plate":{"outline":"rectangle","width":80,"height":60,"corner_radius":4,"thickness":3,"margin":3},"layout":{"mode":"mesh","cell":"hexagon","pitch":10,"rib":1.5,"fillet":1},"edge":"whole"}"#,
                "f8f29ea3c4eccb5e",
                33,
            ),
            (
                r#"{"format":"fabvents.project","version":6,"name":"polar","plate":{"outline":"circle","width":100,"thickness":2,"margin":3},"layout":{"mode":"polar","spokes":8,"count":"doubling","pitch":6,"start":0,"twist":4,"orient":"radial"},"shape":{"kind":{"type":"slot","aspect":0.5},"size":3.5},"edge":"whole"}"#,
                "bdfd334d8f9b223e",
                145,
            ),
        ] {
            let p = Project::from_json(json).unwrap();
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert_eq!(f.holes.len(), n);
            assert_eq!(f.fingerprint(), fp);
        }
    }
}

#[cfg(test)]
mod pitch_link {
    //! Pas lié à la taille (R-031).
    use super::*;
    use crate::project::{
        Concentric, CrossHatch, Curve, Fibonacci, Geometry, Grid, GridPattern, Influence,
        PathLayout, PitchLink, PitchMode, Polar, Random, Spiral,
    };

    fn link(mode: PitchMode, v: f64) -> PitchLink {
        PitchLink {
            mode,
            factor: v,
            factor_across: v,
            gap: v,
            gap_across: v,
        }
    }

    fn project(layout: Layout, size: f64) -> Project {
        let mut p = Project {
            layout,
            plate: Plate {
                width: 200.0,
                height: 150.0,
                margin: 5.0,
                ..Plate::default()
            },
            ..Project::default()
        };
        p.shape.size = size;
        p.fabrication.min_bridge = 0.0;
        p
    }

    fn hex(l: PitchLink) -> Layout {
        Layout::Grid(Grid {
            pattern: GridPattern::Hexagonal,
            pitch_link: l,
            ..Grid::default()
        })
    }

    /// Distance de chaque centre à son plus proche voisin.
    fn nearest(holes: &[Hole]) -> Vec<f64> {
        holes
            .iter()
            .enumerate()
            .map(|(i, a)| {
                holes
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, b)| a.center.distance(b.center))
                    .fold(f64::INFINITY, f64::min)
            })
            .collect()
    }

    #[test]
    fn hexagonal_grid_with_a_constant_gap_keeps_the_rib_at_every_size() {
        for size in [3.0, 4.0, 5.0, 5.5, 6.0, 7.0, 8.0] {
            let p = project(hex(link(PitchMode::Gap, 1.5)), size);
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(!f.has_errors(), "{:?}", f.issues);
            assert!(f.holes.len() > 100, "{size} : {}", f.holes.len());
            assert_eq!(f.metrics.overlaps, 0);
            let rib = f.metrics.bridge_min.unwrap();
            assert!((rib - 1.5).abs() <= 0.001, "{size} : {rib}");
            // Pas = diamètre + écart.
            for d in nearest(f.holes) {
                assert!((d - (size + 1.5)).abs() < 1e-9, "{size} : {d}");
            }
        }
    }

    #[test]
    fn random_layout_with_a_constant_gap_keeps_the_rib_where_the_size_grows() {
        let mut p = project(
            Layout::Random(Random {
                pitch_link: link(PitchMode::Gap, 1.5),
                ..Random::default()
            }),
            3.0,
        );
        // Un point au centre fait passer la taille de 3 à 8 mm.
        let mut c = Controller::new(
            1,
            Geometry::Point {
                at: Vec2::new(100.0, 75.0),
            },
        );
        c.size = Some(Influence::new(90.0, 8.0));
        p.controllers.push(c);
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(!f.has_errors(), "{:?}", f.issues);
        assert!(f.holes.len() > 150, "{}", f.holes.len());
        let m = &f.metrics;
        let (lo, hi) = (m.size_min.unwrap(), m.size_max.unwrap());
        assert!(lo < 3.5 && hi > 7.5, "{lo} … {hi}");
        assert_eq!(m.overlaps, 0);
        let rib = m.bridge_min.unwrap();
        assert!(rib >= 1.5 - 1e-9, "{rib}");
        // Le dégradé écarte les trous de lui-même : plus serrés au bord.
        let far = f
            .holes
            .iter()
            .filter(|h| h.center.distance(Vec2::new(100.0, 75.0)) > 85.0)
            .count();
        let near = f
            .holes
            .iter()
            .filter(|h| h.center.distance(Vec2::new(100.0, 75.0)) < 25.0)
            .count();
        assert!(far > 2 * near, "{far} / {near}");
    }

    #[test]
    fn proportional_pitch_keeps_the_open_ratio_whatever_the_size() {
        // Plaque sans marge ni coins, découpe au bord, d'un nombre entier
        // de périodes du réseau pour les deux tailles (pas 6 et 12 mm) :
        // le taux est celui du réseau, sans effet de bord.
        let ratio = |size: f64| {
            let mut p = project(hex(link(PitchMode::Proportional, 1.5)), size);
            p.plate.width = 240.0;
            p.plate.height = 12.0 * 3f64.sqrt() * 8.0;
            p.plate.margin = 0.0;
            p.plate.corner_radius = 0.0;
            p.edge = EdgeMode::Clip;
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(!f.has_errors(), "{:?}", f.issues);
            f.metrics.open_ratio
        };
        let (a, b) = (ratio(4.0), ratio(8.0));
        assert!((a - b).abs() <= 0.1, "{a} / {b}");
        // Celui d'un pavage hexagonal de cercles au pas 1,5 × d.
        let ideal = 100.0 * std::f64::consts::PI / 4.0 / (1.5 * 1.5 * 3f64.sqrt() / 2.0);
        assert!((a - ideal).abs() <= 0.1, "{a} / {ideal}");
    }

    #[test]
    fn reference_size_is_the_circumscribed_diameter() {
        // Rectangle 10 × 5 sans congé : cercle circonscrit de √125 mm.
        let mut p = project(
            Layout::Grid(Grid {
                pattern: GridPattern::Square,
                pitch_link: PitchLink {
                    mode: PitchMode::Gap,
                    gap: 1.0,
                    gap_across: 2.0,
                    ..PitchLink::default()
                },
                ..Grid::default()
            }),
            10.0,
        );
        p.shape.kind = ShapeKind::Rectangle {
            aspect: 0.5,
            corner: 0.0,
        };
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let d = 125f64.sqrt();
        let c = f
            .holes
            .iter()
            .min_by(|a, b| {
                let o = Vec2::new(100.0, 75.0);
                a.center.distance(o).total_cmp(&b.center.distance(o))
            })
            .unwrap()
            .center;
        let has = |q: Vec2| f.holes.iter().any(|h| h.center.distance(q) < 1e-9);
        assert!(has(c + Vec2::new(d + 1.0, 0.0)));
        assert!(has(c + Vec2::new(0.0, d + 2.0)));
        // Fente : sa longueur.
        p.shape.kind = ShapeKind::Slot { aspect: 0.3 };
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(nearest(f.holes).iter().all(|&x| (x - 11.0).abs() < 1e-9));
    }

    fn spacing_point() -> Controller {
        let mut c = Controller::new(
            1,
            Geometry::Point {
                at: Vec2::new(100.0, 75.0),
            },
        );
        c.spacing = Some(Influence::new(60.0, 20.0));
        c
    }

    #[test]
    fn spacing_channel_is_inactive_when_the_pitch_is_linked() {
        let random = |mode| {
            project(
                Layout::Random(Random {
                    pitch_link: link(mode, 1.5),
                    ..Random::default()
                }),
                4.0,
            )
        };
        for (mode, changes) in [
            (PitchMode::Free, true),
            (PitchMode::Gap, false),
            (PitchMode::Proportional, false),
        ] {
            let p = random(mode);
            let mut q = p.clone();
            q.controllers.push(spacing_point());
            let a = Pipeline::new().compute(&p).fingerprint();
            let b = Pipeline::new().compute(&q).fingerprint();
            assert_eq!(a != b, changes, "{mode:?}");
        }
    }

    #[test]
    fn linked_layouts_reseed_when_the_size_changes() {
        let mut p = project(
            Layout::Random(Random {
                pitch_link: link(PitchMode::Gap, 1.0),
                ..Random::default()
            }),
            4.0,
        );
        let mut c = Controller::new(
            1,
            Geometry::Point {
                at: Vec2::new(100.0, 75.0),
            },
        );
        c.size = Some(Influence::new(40.0, 7.0));
        p.controllers.push(c);
        let mut pl = Pipeline::new();
        pl.compute(&p);
        // Déplacer le contrôleur de taille relance la disposition…
        if let Geometry::Point { at } = &mut p.controllers[0].geometry {
            at.x = 60.0;
        }
        pl.compute(&p);
        assert!(pl.last_runs[0]);
        // … pas une influence d'angle.
        p.controllers[0].angle = Some(Influence::new(40.0, 30.0));
        pl.compute(&p);
        assert!(!pl.last_runs[0] && pl.last_runs[1]);
        // Pas libre : la taille ne touche plus aux germes.
        p.layout.pitch_link_mut().unwrap().mode = PitchMode::Free;
        pl.compute(&p);
        p.shape.size = 5.0;
        pl.compute(&p);
        assert!(!pl.last_runs[0] && pl.last_runs[1]);
    }

    /// Les dispositions qui posent des formes, chacune liée à la taille.
    fn linkable(l: PitchLink) -> Vec<Layout> {
        vec![
            Layout::Grid(Grid {
                pitch_link: l.clone(),
                ..Grid::default()
            }),
            Layout::Grid(Grid {
                pattern: GridPattern::Staggered,
                wave: Some(crate::project::GridWave::default()),
                alternate: Some(crate::project::Alternate::default()),
                pitch_link: l.clone(),
                ..Grid::default()
            }),
            Layout::CrossHatch(CrossHatch {
                pitch_link: l.clone(),
                ..CrossHatch::default()
            }),
            Layout::Random(Random {
                pitch_link: l.clone(),
                ..Random::default()
            }),
            Layout::Spiral(Spiral {
                pitch_link: l.clone(),
                ..Spiral::default()
            }),
            Layout::Spiral(Spiral {
                kind: crate::project::SpiralKind::Logarithmic,
                start: 6.0,
                pitch_link: l.clone(),
                ..Spiral::default()
            }),
            Layout::Concentric(Concentric {
                pitch_link: l.clone(),
                ..Concentric::default()
            }),
            Layout::Concentric(Concentric {
                polygon: Some(crate::project::RingPolygon::default()),
                pitch_link: l.clone(),
                ..Concentric::default()
            }),
            Layout::Fibonacci(Fibonacci {
                pitch_link: l.clone(),
                ..Fibonacci::default()
            }),
            Layout::Path(PathLayout {
                paths: vec![Curve {
                    points: vec![Vec2::new(20.0, 30.0), Vec2::new(180.0, 120.0)],
                    closed: false,
                    fillets: vec![],
                }],
                rows: 3,
                pitch_link: l.clone(),
                ..PathLayout::default()
            }),
            Layout::Polar(Polar {
                pitch_link: l.clone(),
                ..Polar::default()
            }),
            Layout::Contour(crate::project::ContourLayout {
                pitch_link: l.clone(),
                ..Default::default()
            }),
        ]
    }

    #[test]
    fn every_linkable_layout_follows_the_size() {
        for l in [
            link(PitchMode::Gap, 1.5),
            link(PitchMode::Proportional, 1.6),
        ] {
            for layout in linkable(l.clone()) {
                let count = |size: f64| {
                    let p = project(layout.clone(), size);
                    let mut pl = Pipeline::new();
                    let f = pl.compute(&p);
                    assert!(!f.has_errors(), "{layout:?} : {:?}", f.issues);
                    (f.holes.len(), f.metrics.overlaps)
                };
                let (small, o1) = count(3.0);
                let (big, o2) = count(6.0);
                assert!(small > big && big > 0, "{layout:?} : {small} / {big}");
                // Rien ne se chevauche, sauf au centre d'une spirale (comme
                // en pas libre, les premiers points s'y touchent), sur les
                // premiers anneaux des rayons (nombre de rayons imposé) et
                // entre les deux familles des hachures (posées en vannerie).
                if !matches!(
                    layout,
                    Layout::Spiral(_) | Layout::CrossHatch(_) | Layout::Polar(_)
                ) {
                    assert_eq!((o1, o2), (0, 0), "{layout:?}");
                }
            }
        }
    }

    #[test]
    fn polar_rings_are_one_size_plus_the_gap_apart() {
        let p = project(
            Layout::Polar(Polar {
                pitch_link: link(PitchMode::Gap, 2.0),
                start: 10.0,
                ..Polar::default()
            }),
            4.0,
        );
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let o = Vec2::new(100.0, 75.0);
        let mut radii: Vec<f64> = f.holes.iter().map(|h| h.center.distance(o)).collect();
        radii.sort_by(f64::total_cmp);
        radii.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
        assert!(radii.len() > 5);
        for w in radii.windows(2) {
            assert!((w[1] - w[0] - 6.0).abs() < 1e-9, "{w:?}");
        }
    }

    #[test]
    fn too_small_a_factor_blames_the_factor() {
        let p = project(hex(link(PitchMode::Proportional, 0.01)), 5.0);
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let e = f
            .issues
            .iter()
            .find(|i| i.code == "layout.too_many_holes")
            .unwrap();
        assert_eq!(e.field.as_deref(), Some("layout.pitch_link.factor"));
    }
}

#[cfg(test)]
mod along_contour {
    //! Disposition Le long du contour (R-024).
    use super::*;
    use crate::layout::layout_seeds;
    use crate::project::{ContourLayout, Outline, PitchLink, PitchMode};

    fn project(c: ContourLayout) -> Project {
        let mut p = Project {
            layout: Layout::Contour(c),
            ..Project::default()
        };
        p.shape.size = 4.0;
        p
    }

    fn seeds(p: &Project) -> Vec<crate::layout::Seed> {
        let field = Field::new(&[]);
        layout_seeds(
            &p.layout,
            &p.plate,
            &p.features,
            &field.channel(Channel::Spacing),
            &field,
            None,
        )
        .unwrap()
        .seeds
    }

    /// Rang de rangée d'une distance au contour de la zone utile, et écart
    /// à la distance exacte de ce rang.
    fn row_of(d: f64, first: f64, pitch: f64) -> (i64, f64) {
        let k = ((d - first) / pitch).round();
        (k as i64, (d - first - k * pitch).abs())
    }

    /// Contour libre du jeu de tests : un haricot à deux creux (courbes de
    /// Bézier), dont les rangées se scindent au col.
    const BEAN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="180mm" height="120mm" viewBox="0 0 180 120">
        <path d="M 20 60 C 20 10, 80 0, 100 30 C 120 0, 170 10, 165 60 C 160 110, 110 120, 90 90 C 70 120, 20 110, 20 60 Z"/>
    </svg>"#;

    fn bean() -> Plate {
        let r = crate::import::import_outline(BEAN).unwrap();
        Plate {
            outline: Outline::Custom,
            width: r.width,
            height: r.height,
            custom: r.outer,
            margin: 5.0,
            ..Plate::default()
        }
    }

    #[test]
    fn rows_are_margin_plus_k_pitches_from_the_edge() {
        // Plaque 200 × 150, marge 6, pas 8, première rangée sur le contour.
        let p = project(ContourLayout {
            pitch: 8.0,
            start: Some(0.0),
            ..ContourLayout::default()
        });
        assert_eq!(
            (p.plate.width, p.plate.height, p.plate.margin),
            (200.0, 150.0, 6.0)
        );
        let s = seeds(&p);
        assert!(s.len() > 300, "{}", s.len());
        let mut rows = std::collections::BTreeSet::new();
        for q in &s {
            let d = -p.plate.sdf(q.pos);
            let (k, err) = row_of(d, 6.0, 8.0);
            assert!(err <= 0.01, "{:?} à {d} mm du bord", q.pos);
            rows.insert(k);
        }
        // 150 mm de haut : rangées 0 à 8 (la 9ᵉ serait à 78 mm du bord).
        assert_eq!(
            rows.into_iter().collect::<Vec<_>>(),
            (0..=8).collect::<Vec<_>>()
        );
        // Coins arrondis de la plaque (6 mm) : même résultat.
        let mut q = p.clone();
        q.plate.corner_radius = 0.0;
        for s in seeds(&q) {
            assert!(row_of(-q.plate.sdf(s.pos), 6.0, 8.0).1 <= 0.01);
        }
    }

    #[test]
    fn the_first_row_sits_half_a_pitch_inside_and_holes_stay_whole() {
        let p = project(ContourLayout::default());
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(!f.has_errors(), "{:?}", f.issues);
        assert_eq!(f.stats.removed_edge, 0);
        // Le fond de la zone (rangée de 2 mm de large) : une perforation sur
        // deux côtés opposés n'est pas posée, rien ne se chevauche.
        assert_eq!(f.metrics.overlaps, 0);
        let crowded = f
            .issues
            .iter()
            .find(|i| i.code == "layout.rows_crowded")
            .unwrap();
        assert!(crowded.count.unwrap() > 0);
        let near = f
            .holes
            .iter()
            .map(|h| -p.plate.sdf(h.center))
            .fold(f64::INFINITY, f64::min);
        assert!((near - 10.0).abs() < 0.01, "{near}");
        // Nombre maximal de rangées.
        let mut q = p.clone();
        if let Layout::Contour(c) = &mut q.layout {
            c.rows = 2;
        }
        let s = seeds(&q);
        assert!(s
            .iter()
            .all(|s| -q.plate.sdf(s.pos) < 6.0 + 4.0 + 8.0 + 0.01));
        assert!(s
            .iter()
            .any(|s| -q.plate.sdf(s.pos) > 6.0 + 4.0 + 8.0 - 0.01));
    }

    #[test]
    fn closed_rows_are_evenly_filled() {
        // Disque : chaque rangée est un cercle, perforations à égale distance.
        let mut p = project(ContourLayout::default());
        p.plate.outline = Outline::Circle;
        p.plate.width = 120.0;
        let s = seeds(&p);
        let c = p.plate.center();
        let mut rows: std::collections::BTreeMap<i64, Vec<Vec2>> = Default::default();
        for q in &s {
            rows.entry((q.pos.distance(c) * 10.0).round() as i64)
                .or_default()
                .push(q.pos);
        }
        assert!(rows.len() >= 5);
        for pts in rows.values() {
            let n = pts.len();
            let gaps: Vec<f64> = (0..n).map(|i| pts[i].distance(pts[(i + 1) % n])).collect();
            let (lo, hi) = gaps
                .iter()
                .fold((f64::INFINITY, 0f64), |(a, b), &g| (a.min(g), b.max(g)));
            assert!(hi - lo < 0.02, "{lo} … {hi}");
            assert!((hi - 8.0).abs() < 8.0 / n as f64 + 0.3, "{hi}");
        }
    }

    #[test]
    fn stagger_shifts_every_other_row_by_half_a_spacing() {
        let mut p = project(ContourLayout::default());
        p.plate.outline = Outline::Circle;
        p.plate.width = 120.0;
        let plain = seeds(&p);
        if let Layout::Contour(c) = &mut p.layout {
            c.stagger = true;
        }
        let staggered = seeds(&p);
        assert_eq!(plain.len(), staggered.len());
        // Premier point de chaque rangée : en bas (rangées paires), à un
        // demi-espacement plus loin (impaires).
        let c = p.plate.center();
        let first = |s: &[crate::layout::Seed], r: f64| {
            *s.iter()
                .find(|q| (q.pos.distance(c) - r).abs() < 0.01)
                .unwrap()
        };
        let r0 = 60.0 - 6.0 - 4.0;
        let a = first(&staggered, r0);
        assert!((a.pos.x - c.x).abs() < 1e-6 && a.pos.y < c.y);
        let r1 = r0 - 8.0;
        let b = first(&staggered, r1);
        let n = plain
            .iter()
            .filter(|q| (q.pos.distance(c) - r1).abs() < 0.01)
            .count();
        let arc = (b.pos - c).angle() - (-std::f64::consts::FRAC_PI_2);
        assert!((arc * r1 - std::f64::consts::TAU * r1 / n as f64 / 2.0).abs() < 0.05);
    }

    #[test]
    fn imported_outline_rows_stay_inside_at_constant_distance() {
        let plate = bean();
        let mut p = project(ContourLayout {
            pitch: 7.0,
            spacing: 6.0,
            ..ContourLayout::default()
        });
        p.plate = plate;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(!f.has_errors(), "{:?}", f.issues);
        assert!(f.holes.len() > 100, "{}", f.holes.len());
        assert_eq!(f.stats.removed_edge, 0);
        let region = p.plate.region();
        let mut rows = std::collections::BTreeSet::new();
        for h in f.holes {
            // Aucune perforation hors de la zone utile.
            assert!(region.fits(&h.geom.core, h.geom.round, p.plate.margin - 1e-6));
            // Rangées à distance constante du contour de la zone utile.
            let d = -p.plate.sdf(h.center) - p.plate.margin;
            let (k, err) = row_of(d, 3.5, 7.0);
            assert!(err < 0.02, "{:?} : {d}", h.center);
            rows.insert(k);
        }
        assert!(rows.len() >= 4, "{rows:?}");
        // Le col scinde les rangées profondes : deux boucles distinctes.
        let region = crate::boolean::region(&p.plate.perforable(), &[]);
        assert_eq!(region.len(), 1);
        let mut loops = Vec::new();
        let mut r = crate::boolean::inset(&region, 3.5);
        while !r.is_empty() {
            loops.push(r.len());
            r = crate::boolean::inset(&r, 7.0);
        }
        assert!(loops.contains(&2), "{loops:?}");
    }

    #[test]
    fn rows_can_go_around_plate_features() {
        let feature = Feature {
            id: 1,
            shape: FeatureShape::Circle {
                center: Vec2::new(100.0, 75.0),
                diameter: 10.0,
            },
            cut: true,
            clearance: 3.0,
        };
        let mut p = project(ContourLayout {
            around_features: true,
            ..ContourLayout::default()
        });
        p.features = vec![feature.clone()];
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(!f.has_errors(), "{:?}", f.issues);
        let r = feature_region(&feature);
        // Aucune perforation dans la garde ; une rangée fait le tour du trou.
        let gaps: Vec<f64> = f
            .holes
            .iter()
            .map(|h| r.gap(&h.geom.core, h.geom.round))
            .collect();
        assert!(
            gaps.iter().all(|g| *g >= 3.0 - 1e-6),
            "{:?}",
            gaps.iter().cloned().fold(f64::INFINITY, f64::min)
        );
        assert_eq!(f.stats.removed_feature, 0);
        let around = f
            .holes
            .iter()
            .filter(|h| {
                (h.center.distance(Vec2::new(100.0, 75.0)) - (5.0 + 3.0 + 4.0)).abs() < 0.02
            })
            .count();
        assert!(around >= 6, "{around}");
        // Sans l'option, les rangées ignorent le trou : les perforations
        // dans la garde sont retirées par le pipeline, comme ailleurs.
        if let Layout::Contour(c) = &mut p.layout {
            c.around_features = false;
        }
        let f = pl.compute(&p);
        assert!(f.stats.removed_feature > 0);
        assert!(f
            .holes
            .iter()
            .all(|h| r.gap(&h.geom.core, h.geom.round) >= 3.0 - 1e-6));
    }

    #[test]
    fn a_large_imported_outline_is_handled() {
        // Contour libre de 5 000 sommets (fleur ondulée).
        let n = 5000;
        let c = Vec2::new(100.0, 100.0);
        let custom: Vec<Vec2> = (0..n)
            .map(|i| {
                let t = std::f64::consts::TAU * i as f64 / n as f64;
                let r = 80.0 + 12.0 * (7.0 * t).sin() + 3.0 * (31.0 * t).cos();
                c + Vec2::from_angle(t) * r
            })
            .collect();
        let mut p = project(ContourLayout::default());
        p.plate = Plate {
            outline: Outline::Custom,
            width: 200.0,
            height: 200.0,
            custom,
            ..Plate::default()
        };
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(!f.has_errors(), "{:?}", f.issues);
        assert!(f.holes.len() > 200, "{}", f.holes.len());
        assert_eq!(f.stats.removed_edge, 0);
        for h in f.holes {
            let d = -p.plate.sdf(h.center) - p.plate.margin;
            assert!(row_of(d, 4.0, 8.0).1 < 0.02, "{d}");
        }
    }

    #[test]
    fn linked_pitch_and_errors() {
        // Pas lié : rangées à taille + écart.
        let mut p = project(ContourLayout {
            start: Some(0.0),
            pitch_link: PitchLink {
                mode: PitchMode::Gap,
                gap: 2.0,
                gap_across: 3.0,
                ..PitchLink::default()
            },
            ..ContourLayout::default()
        });
        p.edge = EdgeMode::Center;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(!f.has_errors(), "{:?}", f.issues);
        for h in f.holes {
            assert!(row_of(-p.plate.sdf(h.center), 6.0, 7.0).1 < 0.01);
        }
        // Pas trop fin : trop de perforations, rapporté au pas.
        let p = project(ContourLayout {
            pitch: 0.01,
            ..ContourLayout::default()
        });
        let f = pl.compute(&p);
        let e = f
            .issues
            .iter()
            .find(|i| i.code == "layout.too_many_holes")
            .unwrap();
        assert_eq!(e.field.as_deref(), Some("layout.pitch"));
    }
}

/// Lignes fluides de la v1.3 (R-025) : semis complet, turbulence,
/// ondulation, tourbillon.
#[cfg(test)]
mod flow_v13 {
    use super::*;
    use crate::geom::dist_point_segment;
    use crate::project::*;

    /// Plaque en U (160 × 120, encoche de 40 × 80 par le haut), marge 5.
    fn u_plate() -> Plate {
        Plate {
            outline: Outline::Custom,
            width: 160.0,
            height: 120.0,
            margin: 5.0,
            custom: vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(160.0, 0.0),
                Vec2::new(160.0, 120.0),
                Vec2::new(100.0, 120.0),
                Vec2::new(100.0, 40.0),
                Vec2::new(60.0, 40.0),
                Vec2::new(60.0, 120.0),
                Vec2::new(0.0, 120.0),
            ],
            ..Plate::default()
        }
    }

    fn lines(f: &Flow, plate: &Plate) -> Vec<Vec<Vec2>> {
        let field = Field::new(&[]);
        crate::layout::flow_seeds(
            f,
            plate,
            &[],
            &field.channel(Channel::Spacing),
            &field,
            Fabrication::default().min_bridge,
        )
        .unwrap()
        .shapes
    }

    /// Plus grande distance entre une sonde de la zone utile (où tient un
    /// demi-ruban) et l'axe de ligne le plus proche.
    fn largest_gap(lines: &[Vec<Vec2>], plate: &Plate, width: f64) -> f64 {
        let region = plate.region();
        let ext = plate.extent();
        let mut worst = 0.0f64;
        let mut y = 0.5;
        while y < ext.y {
            let mut x = 0.5;
            while x < ext.x {
                let p = Vec2::new(x, y);
                if region.sdf(p) <= -(plate.margin + width / 2.0) {
                    let d = lines
                        .iter()
                        .flat_map(|l| l.windows(2).map(move |w| dist_point_segment(p, w[0], w[1])))
                        .fold(f64::INFINITY, f64::min);
                    worst = worst.max(d);
                }
                x += 2.0;
            }
            y += 2.0;
        }
        worst
    }

    #[test]
    fn full_seeding_covers_a_u_plate() {
        let plate = u_plate();
        let legacy = Flow::default();
        let full = Flow {
            fill: true,
            ..Flow::default()
        };
        let before = largest_gap(&lines(&legacy, &plate), &plate, legacy.width);
        let l = lines(&full, &plate);
        let after = largest_gap(&l, &plate, full.width);
        // Semis d'origine : les bras du U, que la transverse ne traverse
        // pas, restent vides.
        assert!(before > 2.0 * legacy.spacing, "{before}");
        // Semis complet : aucune zone de plus de deux écarts sans ligne
        // (aucune sonde à plus d'un écart de la ligne la plus proche).
        assert!(after <= full.spacing, "{after}");
        assert!(l.len() > 15, "{}", l.len());
    }

    fn panel(f: Flow) -> Project {
        Project {
            layout: Layout::Flow(f),
            plate: Plate {
                width: 120.0,
                height: 80.0,
                corner_radius: 0.0,
                margin: 5.0,
                ..Plate::default()
            },
            ..Project::default()
        }
    }

    #[test]
    fn ribbons_keep_the_minimum_bridge_under_maximal_turbulence_and_wave() {
        for (spacing, width, bridge) in [(8.0, 3.0, 1.0), (4.0, 2.0, 1.0), (6.0, 1.0, 2.5)] {
            let mut p = panel(Flow {
                spacing,
                width,
                fill: true,
                turbulence: Some(FlowTurbulence {
                    amplitude: 90.0,
                    scale: 20.0,
                    seed: 3,
                }),
                wave: Some(FlowWave {
                    amplitude: 90.0,
                    wavelength: 15.0,
                }),
                ..Flow::default()
            });
            p.fabrication.min_bridge = bridge;
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(
                f.issues.iter().all(|i| i.severity != Severity::Error),
                "{:?}",
                f.issues
            );
            assert!(f.holes.len() > 10, "{}", f.holes.len());
            assert_eq!(f.metrics.overlaps, 0);
            assert_eq!(f.metrics.thin_bridges, 0);
            let b = f.metrics.bridge_min.unwrap();
            assert!(b >= bridge - 1e-9, "{spacing} {width} {bridge}: {b}");
        }
    }

    #[test]
    fn swirl_lines_are_tangent_to_circles() {
        let c = Vec2::new(60.0, 40.0);
        let f = Flow {
            fill: true,
            swirl: Some(FlowSwirl {
                center: c,
                inward: 0.0,
            }),
            ..Flow::default()
        };
        let field = Field::new(&[]);
        let angle = field.channel(Channel::Angle);
        let dirs = crate::flow::Directions::new(&f, &angle, c, 72.0);
        for i in 0..50 {
            let p = c + Vec2::from_angle(i as f64 * 0.7) * (3.0 + i as f64);
            let tangent = (p - c).left().angle() / crate::geom::DEG;
            let d = (dirs.degrees(p) - tangent).rem_euclid(360.0);
            assert!(d.min(360.0 - d) < 1e-9, "{d}");
        }
        let p = panel(f);
        let l = lines(
            match &p.layout {
                Layout::Flow(f) => f,
                _ => unreachable!(),
            },
            &p.plate,
        );
        assert!(l.len() >= 4, "{}", l.len());
        let mut worst = 0.0f64;
        for line in &l {
            for w in line.windows(2) {
                let m = (w[0] + w[1]) * 0.5;
                let tangent = (m - c).left();
                let a = (w[1] - w[0]).angle() - tangent.angle();
                // Écart d'orientation, au demi-tour près (lignes non orientées).
                let a = a.rem_euclid(std::f64::consts::PI);
                worst = worst.max(a.min(std::f64::consts::PI - a));
            }
        }
        assert!(
            worst / crate::geom::DEG <= 1.0,
            "{}",
            worst / crate::geom::DEG
        );
        // Ribbons fermés sur eux-mêmes : jamais (pas d'îlot), nervure tenue.
        let mut pl = Pipeline::new();
        let fr = pl.compute(&p);
        assert_eq!(fr.metrics.overlaps, 0);
        assert_eq!(fr.metrics.islands, 0);
        assert!(fr.metrics.bridge_min.unwrap() >= p.fabrication.min_bridge - 1e-9);
    }
}

/// Projets sans réglage de la v1.3 (lignes fluides au semis d'origine,
/// Voronoï sans étirement) : empreintes calculées par la v1.2 (commit
/// 715bd1b), sur une plaque ronde avec un élément et un contour en U.
#[cfg(test)]
mod v1_3_reference {
    use super::*;

    const V1_2: [(&str, &str, usize); 3] = [
        (
            r#"{"format":"fabvents.project","version":6,"plate":{"outline":"circle","width":120,"margin":4},"layout":{"mode":"flow","spacing":6,"angle":30,"width":2,"ends":"flat"},"features":[{"id":1,"shape":{"type":"circle","center":{"x":40,"y":60},"diameter":8},"cut":true,"clearance":2}],"controllers":[{"id":1,"geometry":{"type":"point","at":{"x":80,"y":50}},"angle":{"reach":40,"target":90},"size":{"reach":30,"target":3.5}}]}"#,
            "41d57ba8be3f73c0",
            19,
        ),
        (
            r#"{"format":"fabvents.project","version":6,"plate":{"outline":"custom","width":160,"height":120,"margin":5,"custom":[{"x":0,"y":0},{"x":160,"y":0},{"x":160,"y":120},{"x":100,"y":120},{"x":100,"y":40},{"x":60,"y":40},{"x":60,"y":120},{"x":0,"y":120}]},"layout":{"mode":"voronoi","spacing":7,"relax":5,"seed":3,"rib":1.2,"fillet":0.5},"controllers":[{"id":1,"geometry":{"type":"point","at":{"x":30,"y":30}},"spacing":{"reach":40,"target":4},"size":{"reach":40,"target":2}}]}"#,
            "6d9449cd1f96b391",
            176,
        ),
        (
            r#"{"format":"fabvents.project","version":6,"plate":{"outline":"custom","width":160,"height":120,"margin":5,"custom":[{"x":0,"y":0},{"x":160,"y":0},{"x":160,"y":120},{"x":100,"y":120},{"x":100,"y":40},{"x":60,"y":40},{"x":60,"y":120},{"x":0,"y":120}]},"layout":{"mode":"flow"},"controllers":[{"id":1,"geometry":{"type":"line","a":{"x":0,"y":60},"b":{"x":160,"y":60}},"spacing":{"reach":30,"target":5}}]}"#,
            "e5b2edceb8bf9a41",
            3,
        ),
    ];

    #[test]
    fn projects_without_v1_3_settings_keep_their_geometry() {
        for (json, fp, holes) in V1_2 {
            let p = Project::from_json(json).unwrap();
            if let Layout::Flow(f) = &p.layout {
                assert!(f.legacy());
            }
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert_eq!(f.holes.len(), holes, "{json}");
            assert_eq!(f.fingerprint(), fp, "{json}");
            // Réécrit sans les champs de la v1.3.
            let out = p.to_json();
            for k in ["\"fill\"", "turbulence", "swirl", "stretch"] {
                assert!(!out.contains(k), "{k}");
            }
        }
    }

    /// Empreintes figées des réglages de la v1.3 : les mêmes en
    /// WebAssembly (vérifiées sous Node avec le moteur de l'interface ; aucune
    /// fonction transcendante dans les directions ni dans l'étirement).
    #[test]
    fn v1_3_fingerprints_are_stable() {
        for (json, fp) in [
            (
                r#"{"format":"fabvents.project","version":6,"plate":{"outline":"circle","width":120,"margin":4},"layout":{"mode":"flow","spacing":5,"width":2,"fill":true,"swirl":{"center":{"x":50,"y":65},"inward":-30},"wave":{"amplitude":25,"wavelength":20},"turbulence":{"amplitude":20,"scale":30,"seed":4}},"controllers":[{"id":1,"geometry":{"type":"point","at":{"x":80,"y":40}},"angle":{"reach":30,"target":60},"size":{"reach":25,"target":3}}]}"#,
                "e78423a7914b5970",
            ),
            (
                r#"{"format":"fabvents.project","version":6,"plate":{"outline":"custom","width":160,"height":120,"margin":5,"custom":[{"x":0,"y":0},{"x":160,"y":0},{"x":160,"y":120},{"x":100,"y":120},{"x":100,"y":40},{"x":60,"y":40},{"x":60,"y":120},{"x":0,"y":120}]},"layout":{"mode":"flow","spacing":7,"width":2.5,"angle":30,"fill":true,"ends":"flat","wave":{"amplitude":15,"wavelength":40}},"features":[{"id":1,"shape":{"type":"circle","center":{"x":30,"y":30},"diameter":8},"cut":true,"clearance":2}],"controllers":[{"id":1,"geometry":{"type":"line","a":{"x":0,"y":60},"b":{"x":160,"y":60}},"spacing":{"reach":30,"target":4}}]}"#,
                "21003884e79edf6e",
            ),
            (
                r#"{"format":"fabvents.project","version":6,"plate":{"outline":"rectangle","width":200,"height":150,"corner_radius":6,"thickness":3,"margin":6},"layout":{"mode":"voronoi","spacing":9,"relax":3,"seed":1,"rib":1.2,"fillet":0.8,"stretch":4,"stretch_angle":75},"shape":{"kind":{"type":"circle"},"size":5,"rotation":0},"edge":"whole","fabrication":{"min_size":0.5,"min_bridge":1.0},"controllers":[{"id":1,"geometry":{"type":"point","at":{"x":60,"y":75}},"spacing":{"reach":60,"target":5,"hard_edge":false}}]}"#,
                "a82119050264f7b0",
            ),
        ] {
            let p = Project::from_json(json).unwrap();
            let mut pl = Pipeline::new();
            assert_eq!(pl.compute(&p).fingerprint(), fp, "{json}");
        }
    }
}

/// Voronoï étiré (R-026).
#[cfg(test)]
mod voronoi_stretch {
    use super::*;
    use crate::project::*;

    fn panel(v: Voronoi, w: f64, h: f64) -> Project {
        Project {
            layout: Layout::Voronoi(v),
            plate: Plate {
                width: w,
                height: h,
                corner_radius: 0.0,
                margin: 5.0,
                ..Plate::default()
            },
            ..Project::default()
        }
    }

    /// Rapport longueur / largeur d'un polygone convexe le long de x et y
    /// (moments d'inertie autour de son centre de gravité).
    fn aspect(poly: &[Vec2]) -> f64 {
        let n = poly.len();
        let c = crate::voronoi::weighted_centroid(poly, &|_| 1.0);
        let (mut ixx, mut iyy) = (0.0, 0.0);
        for i in 0..n {
            let (a, b) = (poly[i] - c, poly[(i + 1) % n] - c);
            let cr = a.cross(b);
            ixx += cr * (a.x * a.x + a.x * b.x + b.x * b.x);
            iyy += cr * (a.y * a.y + a.y * b.y + b.y * b.y);
        }
        (ixx / iyy).sqrt()
    }

    #[test]
    fn stretched_cells_have_the_requested_aspect() {
        let p = panel(
            Voronoi {
                spacing: 8.0,
                stretch: 3.0,
                ..Voronoi::default()
            },
            240.0,
            160.0,
        );
        let field = Field::new(&[]);
        let s = layout_seeds(
            &p.layout,
            &p.plate,
            &[],
            &field.channel(Channel::Spacing),
            &field,
            None,
        )
        .unwrap();
        // Cellules intérieures (pas coupées par la boîte de la zone).
        let inner: Vec<&Vec<Vec2>> = s
            .shapes
            .iter()
            .filter(|c| {
                c.iter()
                    .all(|v| v.x > 6.0 && v.x < 234.0 && v.y > 6.0 && v.y < 154.0)
            })
            .collect();
        assert!(inner.len() >= 200, "{}", inner.len());
        let mean = inner.iter().map(|c| aspect(c)).sum::<f64>() / inner.len() as f64;
        assert!((2.5..=3.5).contains(&mean), "{mean}");
        // Sans étirement : cellules rondes.
        let q = panel(
            Voronoi {
                spacing: 8.0,
                ..Voronoi::default()
            },
            240.0,
            160.0,
        );
        let s = layout_seeds(
            &q.layout,
            &q.plate,
            &[],
            &field.channel(Channel::Spacing),
            &field,
            None,
        )
        .unwrap();
        let mean1 = s.shapes.iter().map(|c| aspect(c)).sum::<f64>() / s.shapes.len() as f64;
        assert!((0.8..=1.25).contains(&mean1), "{mean1}");
        // L'aire moyenne reste celle de l'espacement au carré (densité).
        let n3 = p.layout_count();
        let n1 = q.layout_count();
        assert!((n3 as f64 / n1 as f64 - 1.0).abs() < 0.15, "{n3} {n1}");
    }

    trait Count {
        fn layout_count(&self) -> usize;
    }
    impl Count for Project {
        fn layout_count(&self) -> usize {
            let field = Field::new(&[]);
            layout_seeds(
                &self.layout,
                &self.plate,
                &[],
                &field.channel(Channel::Spacing),
                &field,
                None,
            )
            .unwrap()
            .seeds
            .len()
        }
    }

    #[test]
    fn stretched_cells_keep_the_exact_rib() {
        for (k, a, fillet) in [(2.5, 30.0, 1.0), (5.0, -70.0, 0.0), (1.7, 90.0, 0.5)] {
            let p = panel(
                Voronoi {
                    stretch: k,
                    stretch_angle: a,
                    fillet,
                    ..Voronoi::default()
                },
                120.0,
                80.0,
            );
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(f.holes.len() > 20, "{}", f.holes.len());
            assert_eq!(f.metrics.overlaps, 0);
            let b = f.metrics.bridge_min.unwrap();
            assert!((b - 1.5).abs() < 1e-3, "{k} {a}: {b}");
        }
    }

    #[test]
    fn stretch_one_is_the_original_geometry() {
        let base = panel(Voronoi::default(), 120.0, 80.0);
        let turned = panel(
            Voronoi {
                stretch_angle: 37.0,
                ..Voronoi::default()
            },
            120.0,
            80.0,
        );
        let mut pl = Pipeline::new();
        let fp = pl.compute(&base).fingerprint();
        assert_eq!(pl.compute(&turned).fingerprint(), fp);
        let json = base.to_json();
        assert!(!json.contains("stretch"));
    }

    #[test]
    fn stretch_out_of_range_is_an_error() {
        for k in [0.5, 5.5, f64::NAN] {
            let p = panel(
                Voronoi {
                    stretch: k,
                    ..Voronoi::default()
                },
                120.0,
                80.0,
            );
            let issues = crate::validate::validate(&p);
            assert!(
                issues.iter().any(|i| i.code == "value.out_of_range"
                    && i.field.as_deref() == Some("layout.stretch")),
                "{k}"
            );
        }
    }
}
