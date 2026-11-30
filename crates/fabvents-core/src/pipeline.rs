//! Calcul d'un motif par étages, avec cache :
//!
//! ```text
//! germes   (plaque, disposition, contrôleurs d'espacement)   ─┐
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

use crate::boolean::{cut, Cut};
use crate::contour::Contour;
use crate::field::Field;
use crate::fit::{fit, Circles};
use crate::geom::Vec2;
use crate::issue::{Issue, Severity};
use crate::layout::{layout_seeds, Seeds};
use crate::metrics::{measure_with_overlaps, Metrics};
use crate::project::{
    Channel, Controller, EdgeMode, Fabrication, Feature, FeatureShape, FlowEnds, Layout, Plate,
    Project, Scatter, Shape, ShapeKind,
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
        Contour::rounded(&self.geom.core, self.geom.round)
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
    /// dispositions qui le suivent, tous pour les lignes fluides.
    spacing: Vec<Controller>,
    /// Trous de fixation que contournent les lignes fluides.
    features: Vec<Feature>,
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

#[derive(Default)]
pub struct Pipeline {
    seeds_key: Option<SeedsKey>,
    seeds: Seeds,
    seeds_error: Option<Issue>,
    seeds_gen: u64,
    holes_key: Option<HolesKey>,
    holes: Vec<Hole>,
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
}

impl Pipeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn compute(&mut self, p: &Project) -> Frame<'_> {
        self.last_runs = [false; 5];
        let mut issues = validate(p);
        if issues.iter().any(|i| i.severity == Severity::Error) {
            self.invalidate();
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
            };
        }

        // Étage 1 : germes.
        let is_flow = matches!(p.layout, Layout::Flow(_));
        let spacing: Vec<Controller> = if is_flow {
            p.controllers.clone()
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
            features: if is_flow {
                p.features.clone()
            } else {
                Vec::new()
            },
        };
        if self.seeds_key.as_ref() != Some(&key) {
            let field = Field::new(&key.spacing);
            let result = layout_seeds(
                &p.layout,
                &p.plate,
                &key.features,
                &field.channel(Channel::Spacing),
                &field,
            );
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
            };
        }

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
            let (holes, stats) = build_holes(p, &self.seeds);
            self.holes = holes;
            self.stats = stats;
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
            };
        }

        // Étage 3 : mesures.
        let key = MetricsKey {
            holes_gen: self.holes_gen,
            min_bridge: p.fabrication.min_bridge,
        };
        if self.metrics_key.as_ref() != Some(&key) {
            let (m, overlapping) =
                measure_with_overlaps(&self.holes, p.plate.area(), p.fabrication.min_bridge);
            self.metrics = m;
            self.overlapping = overlapping;
            self.metrics_key = Some(key);
            self.metrics_gen += 1;
            self.last_runs[2] = true;
        }

        // Étage 4 : découpe (fusion des chevauchements, coupe au bord).
        if self.cut_gen != self.metrics_gen {
            let (complex, cuts, exact) = build_cuts(p, &self.holes, &self.overlapping);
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
        self.metrics.open_area = simple_area + cut_area;
        self.metrics.open_ratio = if self.metrics.plate_area > 0.0 {
            100.0 * self.metrics.open_area / self.metrics.plate_area
        } else {
            0.0
        };
        self.metrics.islands = self.cuts.iter().map(|c| c.islands.len()).sum();
        self.stats.merged = self.complex.iter().filter(|c| **c).count();

        let m = &self.metrics;
        if matches!(&p.layout, Layout::Path(l) if l.paths.iter().all(|c| c.points.len() < 2)) {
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
        }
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
    })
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

fn build_holes(p: &Project, seeds: &Seeds) -> (Vec<Hole>, Stats) {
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
    let clip = p.edge == EdgeMode::Clip;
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
    let mut holes = Vec::with_capacity(seeds.seeds.len());
    for s in &seeds.seeds {
        // Tirages de la dispersion, attachés au germe : les canaux sont lus
        // au germe, puis la perforation varie et se déplace.
        let jitter = scatter
            .filter(|_| s.shape.is_none())
            .map(|sc| Jitter::draw(sc, s.pos));
        let pos = jitter.as_ref().map_or(s.pos, |j| s.pos + j.offset);
        // Tri rapide sur le centre : en découpe au bord, on garde tout centre
        // assez proche pour que le trou entre dans la zone.
        let reach = match s.shape {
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
        let (angle, geom) = match (s.shape, &p.layout) {
            (Some(k), Layout::Voronoi(v)) => {
                let cell = &seeds.shapes[k as usize];
                match cell_geometry(cell, s.pos, size.max(0.0), v.fillet) {
                    // Perforation plus petite que la taille mini (diamètre équivalent).
                    Some(g)
                        if 2.0 * (g.area / std::f64::consts::PI).sqrt()
                            >= p.fabrication.min_size =>
                    {
                        (0.0, g)
                    }
                    _ => {
                        stats.removed_small += 1;
                        continue;
                    }
                }
            }
            (Some(k), Layout::Flow(f)) => {
                let line = &seeds.shapes[k as usize];
                let width = |q: Vec2| size_field.value(f.width, q).max(0.0);
                match ribbon_geometry(line, s.pos, &width, f.ends) {
                    Some(g) => (0.0, g),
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
                (angle, prepared.geometry(size, angle, morph, pos))
            }
        };
        // Taille affichée d'une cellule ou d'un ruban : diamètre équivalent.
        let size = if s.shape.is_some() {
            2.0 * (geom.area / std::f64::consts::PI).sqrt()
        } else {
            size
        };
        if clip {
            // Hors de la zone, ou entièrement dans une zone réservée : rien à découper.
            if plate.sdf(pos) > geom.bound - margin
                || zone.as_ref().is_some_and(|z| z.sdf(pos) > geom.bound)
                || features.iter().any(|(r, c)| r.sdf(pos) < -(geom.bound + c))
            {
                stats.removed_edge += 1;
                continue;
            }
        } else {
            if p.edge == EdgeMode::Whole
                && (!plate.fits(&geom.core, geom.round, margin)
                    || zone
                        .as_ref()
                        .is_some_and(|z| !z.fits(&geom.core, geom.round, 0.0)))
            {
                stats.removed_edge += 1;
                continue;
            }
            if features
                .iter()
                .any(|(r, c)| r.gap(&geom.core, geom.round) < *c)
            {
                stats.removed_feature += 1;
                continue;
            }
        }
        holes.push(Hole {
            center: pos,
            size,
            angle,
            geom,
        });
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

fn build_cuts(
    p: &Project,
    holes: &[Hole],
    overlapping: &[bool],
) -> (Vec<bool>, Vec<Cut>, Vec<CutContour>) {
    let clip = p.edge == EdgeMode::Clip;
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
        .map(|(h, &o)| {
            o || (clip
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
    let polys: Vec<Vec<crate::geom::Vec2>> = holes
        .iter()
        .zip(&complex)
        .filter(|(_, c)| **c)
        .map(|(h, _)| h.contour().tessellated(CUT_TOLERANCE))
        .collect();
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
