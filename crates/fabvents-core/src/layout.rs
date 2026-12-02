//! Dispositions : placement des germes (centres des perforations). Les
//! dispositions à espacement libre (aléatoire, spirale, concentrique,
//! Fibonacci, chemin, rayons) suivent le canal Espacement. Elles ne
//! connaissent la forme que si le pas est lié à la taille (R-031,
//! [`SizeRef`]) : le pas suit alors la taille de référence des perforations.

use crate::curve::{densify, flatten, offset, place_along, place_from_start};
use crate::field::{ChannelField, Field};
use crate::geom::{Vec2, DEG};
use crate::issue::{Issue, Severity};
use crate::project::{
    AlternateMode, Channel, Concentric, ContourLayout, CrossHatch, Feature, Fibonacci, Flow, Grid,
    GridPattern, GridWave, Layout, Mesh, MeshCell, PathLayout, PitchLink, PitchMode, Plate, Polar,
    PolarCount, PolarOrient, Random, RingPolygon, Shape, Spiral, SpiralKind, SpiralSpacing,
    Voronoi, WaveAxis,
};
use crate::rng::Rng;
use crate::shape::PreparedShape;
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, PI, TAU};

/// Nombre maximal de positions candidates explorées par une disposition.
pub const MAX_CANDIDATES: usize = 400_000;
/// Espacement local minimal accepté (mm).
pub const MIN_SPACING: f64 = 0.2;
/// Cases maximales de la grille d'accélération du tirage aléatoire.
const MAX_CELLS: f64 = 8.0e6;
/// Sommets maximaux des tracés denses (spirale, anneaux, chemins).
const MAX_DENSE: usize = 2_000_000;

/// Position d'un germe et angle propre à la disposition (degrés). `shape` :
/// rang de son contour dans [`Seeds::shapes`] quand la disposition donne la
/// forme (cellule de Voronoï, ligne fluide).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seed {
    pub pos: Vec2,
    pub angle: f64,
    pub shape: Option<u32>,
}

/// Germes d'une disposition et contours qu'elle impose.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seeds {
    pub seeds: Vec<Seed>,
    /// Cellules de Voronoï (polygones convexes) ou lignes fluides (polylignes).
    pub shapes: Vec<Vec<Vec2>>,
    /// Curseurs déclarés par une disposition scriptée.
    pub sliders: Vec<crate::script::Slider>,
    /// Îlots de matière de chaque contour imposé (labyrinthe de Turing),
    /// rangés comme `shapes` ; vide pour les autres dispositions.
    pub islands: Vec<Vec<Vec<Vec2>>>,
    /// Messages de la disposition (taux d'ouverture hors d'atteinte).
    pub issues: Vec<Issue>,
    /// Indices entiers de la tuile de chaque germe (Truchet), rangés comme
    /// `seeds` ; vide pour les autres dispositions.
    pub tiles: Vec<[i32; 2]>,
}

pub fn seeds(layout: &Layout, plate: &Plate, spacing: &ChannelField) -> Result<Vec<Seed>, Issue> {
    Ok(layout_seeds(layout, plate, &[], spacing, &Field::new(&[]), None)?.seeds)
}

/// Taille des perforations vue par une disposition dont le pas est lié à
/// la taille (R-031) : mode de pas, canaux Taille et Forme, forme préparée.
/// La taille de référence d'une perforation est le diamètre de son cercle
/// circonscrit ([`PreparedShape::reference_diameter`], ADR-0014), à la
/// taille et au morphing lus au germe, comme pour la perforation elle-même.
pub struct SizeRef<'a> {
    pub link: PitchLink,
    size: ChannelField<'a>,
    morph: ChannelField<'a>,
    /// Taille de base (valeur de base du canal Taille).
    base: f64,
    morphing: bool,
    shape: PreparedShape,
    /// Diamètre de référence par mm de taille, s'il y est proportionnel.
    ratio: Option<f64>,
}

impl<'a> SizeRef<'a> {
    /// `field` : contrôleurs des canaux Taille et Forme.
    pub fn new(link: &PitchLink, shape: &Shape, field: &'a Field<'_>) -> Self {
        let prepared = PreparedShape::new(shape);
        Self {
            link: link.clone(),
            size: field.channel(Channel::Size),
            morph: field.channel(Channel::Morph),
            base: shape.size,
            morphing: shape.morph.is_some(),
            ratio: prepared.reference_ratio(),
            shape: prepared,
        }
    }

    fn diameter(&self, size: f64, morph: f64) -> f64 {
        if size.is_nan() || size <= 0.0 {
            return 0.0;
        }
        match self.ratio {
            Some(k) => k * size,
            None => self.shape.reference_diameter(size, morph),
        }
    }

    /// Taille de référence à la taille de base (grille, hachures, distances
    /// entre les lignes).
    pub fn base_diameter(&self) -> f64 {
        self.diameter(self.base, 0.0)
    }

    /// Taille de référence locale : canal Taille (et Forme) au point `p`.
    pub fn at(&self, p: Vec2) -> f64 {
        let morph = if self.morphing {
            self.morph.value(0.0, p).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.diameter(self.size.value(self.base, p), morph)
    }

    /// Plus petite et plus grande taille de référence que le canal Taille
    /// peut donner. Avec un morphing ou une forme dont les calques
    /// répondent différemment à la taille, le diamètre n'est pas
    /// proportionnel à la taille : on l'échantillonne entre les bornes (le
    /// cercle circonscrit d'un mélange de deux contours est au plus celui
    /// du plus grand des deux).
    fn range(&self) -> (f64, f64) {
        let (lo, hi) = self.size.bounds(self.base);
        if self.ratio.is_some() {
            return (self.diameter(lo, 0.0), self.diameter(hi, 0.0));
        }
        let morphs: &[f64] = if self.morphing { &[0.0, 1.0] } else { &[0.0] };
        let (mut dlo, mut dhi) = (f64::INFINITY, 0.0f64);
        const SAMPLES: usize = 8;
        for i in 0..=SAMPLES {
            let size = lo + (hi - lo) * i as f64 / SAMPLES as f64;
            for &m in morphs {
                let d = self.diameter(size, m);
                dlo = dlo.min(d);
                dhi = dhi.max(d);
            }
        }
        (dlo, dhi)
    }

    /// Disposition dont les pas réglés par la taille de base (pas de la
    /// grille et des hachures, distances entre les lignes) sont remplacés
    /// par ceux du mode de pas. Les espacements locaux passent par
    /// [`local_spacing`].
    pub fn resolve(&self, layout: &Layout) -> Layout {
        let d = self.base_diameter();
        let (along, across) = (self.link.along(d), self.link.across(d));
        let mut out = layout.clone();
        match &mut out {
            Layout::Grid(g) => {
                g.pitch_x = along;
                g.pitch_y = across;
            }
            Layout::CrossHatch(c) => {
                c.step = along;
                c.line_spacing = across;
            }
            Layout::Spiral(s) => s.pitch = across,
            Layout::Concentric(c) => c.pitch = across,
            Layout::Path(p) => p.row_gap = across,
            Layout::Contour(c) => c.pitch = across,
            _ => {}
        }
        out
    }

    /// Champ du réglage qui fixe le pas, pour les messages.
    fn field(&self, across: bool) -> &'static str {
        match (self.link.mode, across) {
            (PitchMode::Proportional, false) => "layout.pitch_link.factor",
            (PitchMode::Proportional, true) => "layout.pitch_link.factor_across",
            (_, false) => "layout.pitch_link.gap",
            (_, true) => "layout.pitch_link.gap_across",
        }
    }
}

/// Germes et contours imposés. `spacing` : canal Espacement ; `field` :
/// tous les contrôleurs (les lignes fluides suivent aussi les canaux Angle
/// et Taille) ; `features` : trous de fixation que contournent les lignes ;
/// `size` : taille des perforations quand le pas y est lié (le canal
/// Espacement est alors inactif).
pub fn layout_seeds(
    layout: &Layout,
    plate: &Plate,
    features: &[Feature],
    spacing: &ChannelField,
    field: &Field,
    size: Option<&SizeRef>,
) -> Result<Seeds, Issue> {
    let size = size.filter(|_| layout.linked_pitch().is_some());
    let resolved;
    let layout = match size {
        Some(s) => {
            resolved = s.resolve(layout);
            &resolved
        }
        None => layout,
    };
    let sp = Spacing {
        field: spacing,
        size,
    };
    let raw = match layout {
        Layout::Voronoi(v) => return voronoi(v, plate, spacing),
        Layout::Mesh(m) => return mesh(m, plate),
        Layout::Truchet(t) => return crate::truchet::tiles(t, plate),
        Layout::Flow(f) => {
            // Sans la fabrication : nervure minimale par défaut (le pipeline
            // passe celle du projet, `flow_seeds`).
            let min_bridge = crate::project::Fabrication::default().min_bridge;
            return flow_seeds(f, plate, features, spacing, field, min_bridge);
        }
        Layout::Turing(t) => {
            let sim = crate::turing::simulate(t, plate, spacing, &field.channel(Channel::Angle))?;
            return Ok(turing_seeds(
                crate::turing::contours(&sim, t, plate, features, &field.channel(Channel::Size)),
                t,
            ));
        }
        Layout::Veins(v) => {
            // Sans la fabrication : nervure minimale par défaut (le pipeline
            // passe celle du projet, `veins_seeds`).
            let min_bridge = crate::project::Fabrication::default().min_bridge;
            return veins_seeds(v, plate, features, min_bridge, field);
        }
        Layout::Script(s) => {
            let r = crate::script::run(s, plate)?;
            return Ok(Seeds {
                seeds: inside_extent(r.seeds, plate),
                sliders: r.sliders,
                issues: r.issues,
                ..Seeds::default()
            });
        }
        Layout::CrossHatch(c) => cross_hatch(c, plate),
        Layout::Random(r) => random(r, plate, &sp),
        Layout::Spiral(s) => spiral(s, plate, &sp),
        Layout::Concentric(c) => concentric(c, plate, &sp),
        Layout::Polar(r) => polar(r, plate, &sp),
        Layout::Fibonacci(f) => fibonacci(f, plate, &sp),
        Layout::Path(p) => path(p, &sp),
        Layout::Contour(c) => {
            let (seeds, crowded) =
                along_contour(c, plate, features, &sp).map_err(|e| sp.blame(e, layout))?;
            let mut issues = Vec::new();
            if crowded > 0 {
                issues.push(
                    Issue::info("layout.rows_crowded")
                        .count(crowded)
                        .field("layout.pitch"),
                );
            }
            return Ok(Seeds {
                seeds: inside_extent(seeds, plate),
                issues,
                ..Seeds::default()
            });
        }
        Layout::Grid(g) => {
            return Ok(Seeds {
                seeds: grid(g, plate).map_err(|e| sp.blame(e, layout))?,
                ..Seeds::default()
            })
        }
    };
    let raw = raw.map_err(|e| sp.blame(e, layout))?;
    Ok(Seeds {
        seeds: inside_extent(raw, plate),
        ..Seeds::default()
    })
}

/// Voronoï : germes Poisson-disc, relaxation de Lloyd pondérée par la
/// densité voulue (`1 / espacement²`), cellules bornées par la boîte de la
/// zone perforable : au bord, la matière vaut la marge plus une demi-nervure.
fn voronoi(v: &Voronoi, plate: &Plate, field: &ChannelField) -> Result<Seeds, Issue> {
    if v.stretch != 1.0 {
        return voronoi_stretched(v, plate, field);
    }
    let rnd = Random {
        spacing: v.spacing,
        seed: v.seed,
        ..Random::default()
    };
    let (sp, lo_s, _) = spacing_fn(field, v.spacing);
    let area = plate.perforable();
    let (mut lo, mut hi) = (
        Vec2::new(f64::INFINITY, f64::INFINITY),
        Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    for p in area.iter().flatten() {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    if !(lo.x < hi.x && lo.y < hi.y) {
        return Ok(Seeds::default());
    }
    let inside = |p: &Vec2| p.x >= lo.x && p.y >= lo.y && p.x <= hi.x && p.y <= hi.y;
    let mut pts: Vec<Vec2> = random(&rnd, plate, &Spacing { field, size: None })?
        .into_iter()
        .map(|s| s.pos)
        .filter(inside)
        .collect();
    let weight = |q: Vec2| {
        let s = sp(q);
        1.0 / (s * s)
    };
    for _ in 0..v.relax {
        let cells = crate::voronoi::cells(&pts, lo, hi, lo_s);
        pts = cells
            .iter()
            .zip(&pts)
            .map(|(c, &p)| {
                if c.len() >= 3 {
                    crate::voronoi::weighted_centroid(c, &weight)
                } else {
                    p
                }
            })
            .collect();
    }
    let cells = crate::voronoi::cells(&pts, lo, hi, lo_s);
    let mut out = Seeds::default();
    for c in cells.into_iter().filter(|c| c.len() >= 3) {
        let pos = crate::voronoi::weighted_centroid(&c, &|_| 1.0);
        out.seeds.push(Seed {
            pos,
            angle: 0.0,
            shape: Some(out.shapes.len() as u32),
        });
        out.shapes.push(c);
    }
    Ok(out)
}

/// Voronoï étiré (R-026) : germes, relaxation et cellules calculés dans un
/// espace comprimé du facteur d'étirement `k` le long de la direction
/// d'étirement, puis cellules ramenées sur la plaque (application linéaire :
/// les cellules restent convexes et voisines par des côtés communs). La
/// réduction de la nervure et le congé se font ensuite sur la plaque, donc
/// exacts. Dans l'espace comprimé, l'espacement vaut celui du canal (lu à
/// la position réelle) divisé par √k : l'aire moyenne d'une cellule reste
/// celle de l'espacement au carré, longueur √k fois, largeur 1/√k fois.
fn voronoi_stretched(v: &Voronoi, plate: &Plate, field: &ChannelField) -> Result<Seeds, Issue> {
    let k = v.stretch;
    let rk = k.sqrt();
    let (sp, lo_s, hi_s) = spacing_fn(field, v.spacing);
    let area = plate.perforable();
    let (mut lo, mut hi) = (
        Vec2::new(f64::INFINITY, f64::INFINITY),
        Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    for p in area.iter().flatten() {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    if !(lo.x < hi.x && lo.y < hi.y) {
        return Ok(Seeds::default());
    }
    let o = (lo + hi) * 0.5;
    // Sans fonction transcendante : même résultat en natif et en WebAssembly.
    let (c, s) = crate::turing::cos_sin_deg(v.stretch_angle);
    let u = Vec2::new(c, s);
    let w = u.left();
    let to_s = |x: Vec2| {
        let d = x - o;
        Vec2::new(d.dot(u) / k, d.dot(w))
    };
    let to_real = |q: Vec2| o + u * (q.x * k) + w * q.y;
    // Boîte de la zone perforable dans l'espace comprimé : un
    // parallélogramme (même sens de parcours, déterminant positif).
    let boundary: Vec<Vec2> = [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)]
        .into_iter()
        .map(to_s)
        .collect();
    let (mut slo, mut shi) = (boundary[0], boundary[0]);
    for &q in &boundary {
        slo = Vec2::new(slo.x.min(q.x), slo.y.min(q.y));
        shi = Vec2::new(shi.x.max(q.x), shi.y.max(q.y));
    }
    let n = boundary.len();
    let inside = |q: Vec2| {
        (0..n).all(|i| (boundary[(i + 1) % n] - boundary[i]).cross(q - boundary[i]) >= 0.0)
    };
    let local = |q: Vec2| sp(to_real(q + slo)) / rk;
    let mut pts: Vec<Vec2> = poisson_box(
        shi - slo,
        to_s(o) - slo,
        &local,
        lo_s / rk,
        hi_s / rk,
        v.seed,
    )?
    .into_iter()
    .map(|q| q + slo)
    .filter(|&q| inside(q))
    .collect();
    let weight = |q: Vec2| {
        let s = sp(to_real(q)) / rk;
        1.0 / (s * s)
    };
    let cell = lo_s / rk;
    for _ in 0..v.relax {
        let cells = crate::voronoi::cells_in(&pts, &boundary, cell);
        pts = cells
            .iter()
            .zip(&pts)
            .map(|(c, &p)| {
                if c.len() >= 3 {
                    crate::voronoi::weighted_centroid(c, &weight)
                } else {
                    p
                }
            })
            .collect();
    }
    let cells = crate::voronoi::cells_in(&pts, &boundary, cell);
    let mut out = Seeds::default();
    for c in cells.into_iter().filter(|c| c.len() >= 3) {
        let real: Vec<Vec2> = c.into_iter().map(to_real).collect();
        let pos = crate::voronoi::weighted_centroid(&real, &|_| 1.0);
        out.seeds.push(Seed {
            pos,
            angle: 0.0,
            shape: Some(out.shapes.len() as u32),
        });
        out.shapes.push(real);
    }
    Ok(out)
}

/// Réseau d'un maillage : vecteurs du réseau et, pour chaque cellule du
/// motif, son centre (centre du cercle inscrit) et ses sommets relatifs
/// (sens trigonométrique), avant rotation. Toutes les cellules ont pour
/// rayon inscrit `pas / 2`.
pub(crate) fn mesh_lattice(m: &Mesh) -> (Vec2, Vec2, Vec<(Vec2, Vec<Vec2>)>) {
    let r = m.pitch / 2.0;
    let ring = |n: usize, radius: f64, first: f64| -> Vec<Vec2> {
        (0..n)
            .map(|k| Vec2::from_angle((first + 360.0 * k as f64 / n as f64) * DEG) * radius)
            .collect()
    };
    let s3 = 3f64.sqrt();
    match m.cell {
        MeshCell::Hexagon => (
            Vec2::new(2.0 * r, 0.0),
            Vec2::new(r, s3 * r),
            vec![(Vec2::ZERO, ring(6, 2.0 * r / s3, 30.0))],
        ),
        MeshCell::Square => (
            Vec2::new(2.0 * r, 0.0),
            Vec2::new(0.0, 2.0 * r),
            vec![(Vec2::ZERO, ring(4, r * 2f64.sqrt(), 45.0))],
        ),
        MeshCell::Triangle => {
            // Côté 2√3·r, rangées de 3·r ; triangle pointe en bas à droite
            // de chaque triangle pointe en haut.
            let side = 2.0 * s3 * r;
            (
                Vec2::new(side, 0.0),
                Vec2::new(side / 2.0, 3.0 * r),
                vec![
                    (Vec2::ZERO, ring(3, 2.0 * r, 90.0)),
                    (Vec2::new(side / 2.0, r), ring(3, 2.0 * r, 270.0)),
                ],
            )
        }
        MeshCell::Rhombus => {
            // Hauteur 2·r : côté 2·r / sin α ; grande diagonale horizontale.
            let a = m.acute * DEG;
            let side = 2.0 * r / a.sin();
            let a1 = Vec2::from_angle(-a / 2.0) * side;
            let a2 = Vec2::from_angle(a / 2.0) * side;
            let v0 = (a1 + a2) * -0.5;
            (
                a1,
                a2,
                vec![(Vec2::ZERO, vec![v0, v0 + a1, v0 + a1 + a2, v0 + a2])],
            )
        }
    }
}

/// Maillage : cellules du réseau, centré sur la plaque (puis décalé et
/// tourné). Une cellule est gardée si elle peut toucher l'emprise de la
/// plaque ; le mode de bord décide ensuite.
fn mesh(m: &Mesh, plate: &Plate) -> Result<Seeds, Issue> {
    let (a1, a2, motif) = mesh_lattice(m);
    // Rayon circonscrit d'une cellule, et portée autour de l'origine.
    let r_out = motif
        .iter()
        .flat_map(|(_, v)| v.iter().map(|p| p.length()))
        .fold(0.0, f64::max);
    let det = a1.cross(a2).abs();
    let margin = r_out + a1.length() + a2.length();
    let (o, reach) = center_and_reach(plate, m.offset_x, m.offset_y, margin);
    let ni = (reach * a2.length() / det).ceil() + 1.0;
    let nj = (reach * a1.length() / det).ceil() + 1.0;
    let candidates = (2.0 * ni + 1.0) * (2.0 * nj + 1.0) * motif.len() as f64;
    // Couvre aussi un pas nul ou dégénéré (division par zéro).
    if candidates.is_nan() || candidates > MAX_CANDIDATES as f64 {
        return Err(too_many("layout.pitch", candidates.min(1e12) as usize));
    }
    let (ni, nj) = (ni as i64, nj as i64);
    let rot = m.angle * DEG;
    let ext = plate.extent();
    let mut out = Seeds::default();
    for j in -nj..=nj {
        for i in -ni..=ni {
            let node = a1 * i as f64 + a2 * j as f64;
            for (c, verts) in &motif {
                let pos = o + (node + *c).rotated(rot);
                if pos.x < -r_out
                    || pos.y < -r_out
                    || pos.x > ext.x + r_out
                    || pos.y > ext.y + r_out
                {
                    continue;
                }
                out.seeds.push(Seed {
                    pos,
                    angle: m.angle,
                    shape: Some(out.shapes.len() as u32),
                });
                out.shapes
                    .push(verts.iter().map(|v| pos + v.rotated(rot)).collect());
            }
        }
    }
    Ok(out)
}

/// Lignes fluides : lignes de courant et leur point milieu comme germe.
/// `min_bridge` : écart garanti entre deux rubans (règles de la v1.3).
pub(crate) fn flow_seeds(
    f: &Flow,
    plate: &Plate,
    features: &[Feature],
    spacing: &ChannelField,
    field: &Field,
    min_bridge: f64,
) -> Result<Seeds, Issue> {
    let (sp, s_lo, _) = spacing_fn(spacing, f.spacing);
    let region = plate.region();
    let zone = plate.zone_region();
    let keepouts: Vec<(crate::region::Region, f64)> = features
        .iter()
        .map(|ft| (crate::pipeline::feature_region(ft), ft.clearance))
        .collect();
    let bounds = crate::flow::Bounds {
        plate: &region,
        margin: plate.margin,
        zone: zone.as_ref(),
        keepouts: &keepouts,
    };
    let size = field.channel(Channel::Size);
    let width = |p: Vec2| size.value(f.width, p).max(0.0);
    let angle = field.channel(Channel::Angle);
    let setup = crate::flow::Setup {
        center: plate.center(),
        half_diag: 0.5 * plate.extent().length(),
        bounds: &bounds,
        spacing: &sp,
        spacing_lo: s_lo,
        angle: &angle,
        width: &width,
        min_bridge,
    };
    let lines = crate::flow::lines(f, &setup).map_err(|n| too_many("layout.spacing", n))?;
    let mut out = Seeds::default();
    for l in lines {
        out.seeds.push(Seed {
            pos: l[l.len() / 2],
            angle: 0.0,
            shape: Some(out.shapes.len() as u32),
        });
        out.shapes.push(l);
    }
    Ok(out)
}

/// Labyrinthe de Turing : un germe par contour extérieur (son centre de
/// gravité), le contour imposé et ses îlots.
pub(crate) fn turing_seeds(c: crate::turing::Contours, t: &crate::project::Turing) -> Seeds {
    let mut out = Seeds::default();
    for (outer, islands) in c.outers.into_iter().zip(c.islands) {
        out.seeds.push(Seed {
            pos: crate::turing::centroid(&outer),
            angle: 0.0,
            shape: Some(out.shapes.len() as u32),
        });
        out.shapes.push(outer);
        out.islands.push(islands);
    }
    if let Some(limit) = c.limit {
        out.issues.push(
            Issue::warning("layout.open_limited")
                .field("layout.open")
                .value(limit.min(t.open)),
        );
    }
    out
}

/// Nervures : arborescences (`veins::grow`), une découpe par racine (son
/// contour imposé et ses îlots éventuels) ; racines sans branche signalées.
pub(crate) fn veins_seeds(
    v: &crate::project::Veins,
    plate: &Plate,
    features: &[Feature],
    min_bridge: f64,
    field: &Field,
) -> Result<Seeds, Issue> {
    let (spacing, angle, size) = (
        field.channel(Channel::Spacing),
        field.channel(Channel::Angle),
        field.channel(Channel::Size),
    );
    let sk = crate::veins::grow(&crate::veins::Inputs {
        veins: v,
        plate,
        features,
        min_bridge,
        spacing: &spacing,
        angle: &angle,
        size: &size,
    })?;
    let mut out = Seeds::default();
    for o in crate::veins::outlines(&sk) {
        out.seeds.push(Seed {
            pos: crate::turing::centroid(&o.outer),
            angle: 0.0,
            shape: Some(out.shapes.len() as u32),
        });
        out.shapes.push(o.outer);
        out.islands.push(o.islands);
    }
    if sk.blocked > 0 {
        out.issues.push(
            Issue::warning("layout.roots_blocked")
                .field("layout.points")
                .count(sk.blocked),
        );
    }
    Ok(out)
}

fn too_many(field: &str, n: usize) -> Issue {
    Issue::new("layout.too_many_holes", Severity::Error)
        .field(field)
        .count(n)
}

/// Garde les germes dans l'emprise de la plaque.
fn inside_extent(seeds: Vec<Seed>, plate: &Plate) -> Vec<Seed> {
    let ext = plate.extent();
    seeds
        .into_iter()
        .filter(|s| s.pos.x >= 0.0 && s.pos.y >= 0.0 && s.pos.x <= ext.x && s.pos.y <= ext.y)
        .collect()
}

/// Origine d'une disposition centrée (centre de la plaque + décalage) et
/// rayon à couvrir pour atteindre tous les coins.
fn center_and_reach(plate: &Plate, ox: f64, oy: f64, margin: f64) -> (Vec2, f64) {
    let off = Vec2::new(ox, oy);
    (
        plate.center() + off,
        0.5 * plate.extent().length() + off.length() + margin,
    )
}

/// Espacement local du canal Espacement, borné à `[lo, hi]`.
fn spacing_fn<'a>(field: &'a ChannelField, base: f64) -> (impl Fn(Vec2) -> f64 + 'a, f64, f64) {
    let (lo, hi) = field.bounds(base);
    let lo = lo.max(MIN_SPACING);
    let hi = hi.max(lo);
    (move |p: Vec2| field.value(base, p).clamp(lo, hi), lo, hi)
}

/// Espacement local d'une disposition qui suit le canal Espacement : ce
/// canal en pas libre, sinon le pas « le long » du mode de pas à la taille
/// de référence locale.
struct Spacing<'a, 'b> {
    field: &'a ChannelField<'b>,
    size: Option<&'a SizeRef<'b>>,
}

type LocalSpacing<'a> = (Box<dyn Fn(Vec2) -> f64 + 'a>, f64, f64);

impl<'a> Spacing<'a, '_> {
    /// Fonction d'espacement local et ses bornes `[lo, hi]` ; `base` :
    /// espacement de base de la disposition (pas libre).
    fn local(&self, base: f64) -> LocalSpacing<'a> {
        match self.size {
            Some(s) => {
                let (dlo, dhi) = s.range();
                let lo = s.link.along(dlo).max(MIN_SPACING);
                let hi = s.link.along(dhi).max(lo);
                (
                    Box::new(move |p: Vec2| s.link.along(s.at(p)).clamp(lo, hi)),
                    lo,
                    hi,
                )
            }
            None => {
                let (f, lo, hi) = spacing_fn(self.field, base);
                (Box::new(f), lo, hi)
            }
        }
    }

    /// Message « trop de perforations » rapporté au réglage du mode de pas
    /// quand le pas est lié.
    fn blame(&self, mut e: Issue, layout: &Layout) -> Issue {
        let Some(s) = self.size else { return e };
        let across = match e.field.as_deref().unwrap_or_default() {
            "layout.spacing" | "layout.pitch_x" | "layout.step" => false,
            "layout.pitch_y" | "layout.line_spacing" | "layout.row_gap" => true,
            // Écart entre anneaux des rayons : réglé « le long » (seul pas).
            "layout.pitch" => !matches!(layout, Layout::Polar(_)),
            // Croissance de la spirale logarithmique : pas un pas.
            _ => return e,
        };
        e.field = Some(s.field(across).to_string());
        e
    }
}

fn along(
    pts: &[Vec2],
    closed: bool,
    s: &dyn Fn(Vec2) -> f64,
    orient: bool,
    out: &mut Vec<Seed>,
    field: &str,
) -> Result<(), Issue> {
    let left = MAX_CANDIDATES.saturating_sub(out.len());
    let placed =
        place_along(pts, closed, s, 0.0, left).map_err(|n| too_many(field, out.len() + n))?;
    out.extend(placed.into_iter().map(|q| Seed {
        shape: None,
        pos: q.pos,
        angle: if orient { q.angle } else { 0.0 },
    }));
    Ok(())
}

/// Points Poisson-disc dans l'emprise de la plaque, au pas du canal
/// Espacement (attracteurs des nervures).
pub(crate) fn poisson(
    spacing: f64,
    seed: u64,
    plate: &Plate,
    field: &ChannelField,
) -> Result<Vec<Vec2>, Issue> {
    let r = Random {
        spacing,
        seed,
        ..Random::default()
    };
    let sp = Spacing { field, size: None };
    let raw = random(&r, plate, &sp)?;
    Ok(inside_extent(raw, plate)
        .into_iter()
        .map(|s| s.pos)
        .collect())
}

/// Poisson-disc à rayon variable (Bridson généralisé) : deux points restent
/// au moins à la moyenne de leurs espacements locaux.
fn random(r: &Random, plate: &Plate, sp: &Spacing) -> Result<Vec<Seed>, Issue> {
    let (spacing, lo, hi) = sp.local(r.spacing);
    let pts = poisson_box(plate.extent(), plate.center(), &spacing, lo, hi, r.seed)?;
    Ok(pts
        .into_iter()
        .map(|pos| Seed {
            pos,
            angle: 0.0,
            shape: None,
        })
        .collect())
}

/// Poisson-disc à rayon variable dans `[0, ext[`, depuis `start` ;
/// espacement local `spacing`, borné à `[lo, hi]`.
fn poisson_box(
    ext: Vec2,
    start: Vec2,
    spacing: &dyn Fn(Vec2) -> f64,
    lo: f64,
    hi: f64,
    seed: u64,
) -> Result<Vec<Vec2>, Issue> {
    let cell = lo * FRAC_1_SQRT_2;
    let (gw, gh) = ((ext.x / cell).ceil() + 1.0, (ext.y / cell).ceil() + 1.0);
    if gw * gh > MAX_CELLS {
        return Err(too_many(
            "layout.spacing",
            (ext.x * ext.y / (lo * lo)) as usize,
        ));
    }
    let (gw, gh) = (gw as usize, gh as usize);
    let mut grid = vec![u32::MAX; gw * gh];
    let mut pts: Vec<Vec2> = Vec::new();
    let mut radii: Vec<f64> = Vec::new();
    let mut active: Vec<usize> = Vec::new();
    let mut rng = Rng::new(seed);
    let cell_of = |p: Vec2| ((p.x / cell) as usize, (p.y / cell) as usize);

    let insert = |p: Vec2,
                  rad: f64,
                  grid: &mut Vec<u32>,
                  pts: &mut Vec<Vec2>,
                  radii: &mut Vec<f64>,
                  active: &mut Vec<usize>| {
        let (cx, cy) = cell_of(p);
        grid[cy * gw + cx] = pts.len() as u32;
        active.push(pts.len());
        pts.push(p);
        radii.push(rad);
    };
    insert(
        start,
        spacing(start),
        &mut grid,
        &mut pts,
        &mut radii,
        &mut active,
    );

    const ATTEMPTS: usize = 30;
    while !active.is_empty() {
        let k = (rng.unit() * active.len() as f64) as usize % active.len();
        let parent = active[k];
        let (pp, pr) = (pts[parent], radii[parent]);
        let mut placed = false;
        for _ in 0..ATTEMPTS {
            let q = pp + Vec2::from_angle(rng.range(0.0, TAU)) * rng.range(pr, 2.0 * pr);
            if q.x < 0.0 || q.y < 0.0 || q.x >= ext.x || q.y >= ext.y {
                continue;
            }
            let qr = spacing(q);
            let reach = ((0.5 * (qr + hi)) / cell).ceil() as isize;
            let (cx, cy) = cell_of(q);
            let (cx, cy) = (cx as isize, cy as isize);
            let mut ok = true;
            'search: for gy in (cy - reach).max(0)..=(cy + reach).min(gh as isize - 1) {
                for gx in (cx - reach).max(0)..=(cx + reach).min(gw as isize - 1) {
                    let n = grid[gy as usize * gw + gx as usize];
                    if n != u32::MAX {
                        let n = n as usize;
                        let min = 0.5 * (qr + radii[n]);
                        if q.distance(pts[n]) < min {
                            ok = false;
                            break 'search;
                        }
                    }
                }
            }
            if ok {
                insert(q, qr, &mut grid, &mut pts, &mut radii, &mut active);
                placed = true;
                if pts.len() > MAX_CANDIDATES {
                    return Err(too_many("layout.spacing", pts.len()));
                }
                break;
            }
        }
        if !placed {
            active.swap_remove(k);
        }
    }
    Ok(pts)
}

/// Rayon de la spirale à l'angle `θ` (radians, depuis le départ) :
/// Archimède `départ + pas · θ / 2π`, logarithmique
/// `départ · (1 + croissance)^(θ / 2π)`.
pub(crate) fn spiral_radius(s: &Spiral, theta: f64) -> f64 {
    match s.kind {
        SpiralKind::Archimedean => s.start + s.pitch / TAU * theta,
        SpiralKind::Logarithmic => s.start * (1.0 + s.growth).powf(theta / TAU),
    }
}

/// Spirale d'Archimède ou logarithmique. Espacement proportionnel : le
/// canal Espacement est multiplié par `rayon / départ`.
fn spiral(s: &Spiral, plate: &Plate, sp: &Spacing) -> Result<Vec<Seed>, Issue> {
    let (spacing, lo, hi) = sp.local(s.spacing);
    let (o, reach) = center_and_reach(plate, s.offset_x, s.offset_y, hi);
    let pts = match s.kind {
        SpiralKind::Archimedean => archimedean(s, o, reach, lo)?,
        SpiralKind::Logarithmic => logarithmic(s, o, reach, lo)?,
    };
    let mut out = Vec::new();
    match s.spacing_mode {
        SpiralSpacing::Constant => {
            along(&pts, false, &spacing, s.orient, &mut out, "layout.spacing")?
        }
        SpiralSpacing::Proportional => {
            let start = s.start;
            let prop = |p: Vec2| spacing(p) * (p - o).length() / start;
            along(&pts, false, &prop, s.orient, &mut out, "layout.spacing")?
        }
    }
    Ok(out)
}

/// Spirale logarithmique dense, de `départ` à `reach` : pas de tracé
/// `ds` (le quart de l'espacement mini ; proportionnel au rayon si
/// l'espacement l'est), au plus 2° d'angle par pas.
fn logarithmic(s: &Spiral, o: Vec2, reach: f64, lo: f64) -> Result<Vec<Vec2>, Issue> {
    let ds = (lo / 4.0).max(0.25);
    // r = départ · e^(bθ) : ds = r · √(1 + b²) · dθ, longueur jusqu'au
    // rayon R = (R − départ) · √(1 + b²) / b.
    let b = (1.0 + s.growth).ln() / TAU;
    let k = (1.0 + b * b).sqrt();
    let cap = 2.0 * DEG;
    let sweep = ((reach / s.start).ln() / b).max(0.0);
    let proportional = s.spacing_mode == SpiralSpacing::Proportional;
    let dense = if proportional {
        sweep / (ds / (s.start * k)).min(cap)
    } else {
        (reach - s.start).max(0.0) * k / b / ds + sweep / cap
    };
    if dense.is_nan() || dense > MAX_DENSE as f64 {
        return Err(too_many(
            "layout.growth",
            (dense * ds / lo).min(1e12) as usize,
        ));
    }
    let dir = if s.clockwise { -1.0 } else { 1.0 };
    let mut pts = Vec::new();
    let mut theta = 0.0f64;
    loop {
        let r = spiral_radius(s, theta);
        pts.push(o + Vec2::from_angle(dir * theta) * r);
        if r > reach {
            break;
        }
        let step = if proportional { ds * r / s.start } else { ds };
        theta += (step / (r * k)).min(cap);
    }
    Ok(pts)
}

/// Spirale d'Archimède `r = départ + pas · θ / 2π`, dense.
fn archimedean(s: &Spiral, o: Vec2, reach: f64, lo: f64) -> Result<Vec<Vec2>, Issue> {
    let b = s.pitch / TAU;
    let ds = (lo / 4.0).max(0.25);
    let length =
        std::f64::consts::PI * (reach * reach - s.start * s.start).max(0.0) / s.pitch + reach;
    if length / ds > MAX_DENSE as f64 {
        return Err(too_many("layout.pitch", (length / lo) as usize));
    }
    let dir = if s.clockwise { -1.0 } else { 1.0 };
    let mut pts = Vec::new();
    let mut theta = 0.0f64;
    loop {
        let r = s.start + b * theta;
        pts.push(o + Vec2::from_angle(dir * theta) * r);
        if r > reach {
            break;
        }
        theta += ds / (r * r + b * b).sqrt().max(1e-6);
    }
    Ok(pts)
}

/// Anneaux `r = départ + k · pas`, chacun tourné de `k · phase`.
fn concentric(c: &Concentric, plate: &Plate, sp: &Spacing) -> Result<Vec<Seed>, Issue> {
    if let Some(poly) = &c.polygon {
        return polygon_rings(c, poly, plate, sp);
    }
    let (spacing, lo, hi) = sp.local(c.spacing);
    let (o, reach) = center_and_reach(plate, c.offset_x, c.offset_y, hi);
    let ds = (lo / 4.0).max(0.25);
    let rings = ((reach - c.start) / c.pitch).floor().max(0.0) as usize + 1;
    let dense: f64 = (0..rings)
        .map(|k| TAU * (c.start + k as f64 * c.pitch) / ds)
        .sum();
    if dense > MAX_DENSE as f64 {
        return Err(too_many("layout.pitch", (dense * ds / lo) as usize));
    }
    let mut out = Vec::new();
    for k in 0..rings {
        let r = c.start + k as f64 * c.pitch;
        if r < 1e-9 {
            out.push(Seed {
                pos: o,
                angle: 0.0,
                shape: None,
            });
            continue;
        }
        let n = ((TAU * r / ds).ceil() as usize).max(24);
        let a0 = k as f64 * c.phase * DEG;
        let ring: Vec<Vec2> = (0..n)
            .map(|i| o + Vec2::from_angle(a0 + TAU * i as f64 / n as f64) * r)
            .collect();
        let first = out.len();
        along(&ring, true, &spacing, c.orient, &mut out, "layout.spacing")?;
        // Points ramenés sur le cercle exact (la polyligne passe sous les arcs).
        for q in &mut out[first..] {
            q.pos = o + (q.pos - o).normalized() * r;
        }
    }
    Ok(out)
}

/// Sommets de l'anneau polygonal d'apothème `a` (sens trigonométrique),
/// tourné de `rotation` (radians) : à rotation nulle, un côté à plat en bas.
pub(crate) fn ring_polygon(o: Vec2, sides: usize, a: f64, rotation: f64) -> Vec<Vec2> {
    let n = sides as f64;
    let circum = a / (PI / n).cos();
    let first = rotation - FRAC_PI_2 + PI / n;
    (0..sides)
        .map(|i| o + Vec2::from_angle(first + TAU * i as f64 / n) * circum)
        .collect()
}

/// Anneaux polygonaux : l'anneau `k` a pour apothème `départ + k · pas`
/// (le pas se mesure entre côtés parallèles) et tourne de la rotation du
/// polygone plus `k · phase`. Sommets marqués : une perforation sur chaque
/// sommet, les autres réparties sur chaque côté ; sinon réparties sur tout
/// le périmètre depuis le premier sommet. Une perforation posée sur un
/// sommet suit la bissectrice des deux côtés.
fn polygon_rings(
    c: &Concentric,
    poly: &RingPolygon,
    plate: &Plate,
    sp: &Spacing,
) -> Result<Vec<Seed>, Issue> {
    let (spacing, lo, hi) = sp.local(c.spacing);
    let (o, reach) = center_and_reach(plate, c.offset_x, c.offset_y, hi);
    let ds = (lo / 4.0).max(0.25);
    let n = poly.sides.max(3) as usize;
    // Périmètre d'un polygone régulier d'apothème 1.
    let perimeter = 2.0 * n as f64 * (PI / n as f64).tan();
    let rings = ((reach - c.start) / c.pitch).floor().max(0.0) as usize + 1;
    let dense: f64 = (0..rings)
        .map(|k| perimeter * (c.start + k as f64 * c.pitch) / ds + n as f64)
        .sum();
    if dense > MAX_DENSE as f64 {
        return Err(too_many("layout.pitch", (dense * ds / lo) as usize));
    }
    let mut out: Vec<Seed> = Vec::new();
    for k in 0..rings {
        let a = c.start + k as f64 * c.pitch;
        if a < 1e-9 {
            out.push(Seed {
                pos: o,
                angle: 0.0,
                shape: None,
            });
            continue;
        }
        let rot = (poly.rotation + k as f64 * c.phase) * DEG;
        let verts = ring_polygon(o, n, a, rot);
        let first = out.len();
        if poly.vertices {
            for i in 0..n {
                let side = densify(&[verts[i], verts[(i + 1) % n]], false, ds);
                let left = MAX_CANDIDATES.saturating_sub(out.len());
                let placed = place_from_start(&side, &spacing, left)
                    .map_err(|m| too_many("layout.spacing", out.len() + m))?;
                out.extend(placed.into_iter().map(|q| Seed {
                    pos: q.pos,
                    angle: q.angle,
                    shape: None,
                }));
            }
        } else {
            let ring = densify(&verts, true, ds);
            along(&ring, true, &spacing, true, &mut out, "layout.spacing")?;
        }
        // Sur un sommet (à 1 nm près) : la bissectrice, perpendiculaire au
        // rayon du sommet ; sans orientation, la rotation de la forme seule.
        for q in &mut out[first..] {
            if let Some(v) = verts.iter().find(|v| v.distance(q.pos) < 1e-6) {
                q.pos = *v;
                q.angle = (*v - o).angle().to_degrees() + 90.0;
            }
            if !c.orient {
                q.angle = 0.0;
            }
        }
    }
    Ok(out)
}

/// Rayons : anneaux dont les perforations tombent sur des rayons communs.
/// L'anneau `k` (le premier est l'anneau 0) tourne de `k · torsion` ; l'écart
/// entre deux anneaux est la moyenne du canal Espacement sur les
/// perforations de l'anneau intérieur. En doublement, le nombre de
/// perforations double dès que l'écart le long de l'anneau dépasse le
/// double de celui du premier anneau (hors centre) : les nouvelles tombent
/// au milieu des anciennes.
fn polar(pl: &Polar, plate: &Plate, sp: &Spacing) -> Result<Vec<Seed>, Issue> {
    let (spacing, _, hi) = sp.local(pl.pitch);
    let (o, reach) = center_and_reach(plate, pl.offset_x, pl.offset_y, hi);
    let mut n = pl.spokes.max(1) as usize;
    let mut first_gap: Option<f64> = None;
    let mut out: Vec<Seed> = Vec::new();
    let mut r = pl.start;
    let mut k = 0usize;
    while r <= reach {
        let ring = out.len();
        if r < 1e-9 {
            out.push(Seed {
                pos: o,
                angle: 0.0,
                shape: None,
            });
        } else {
            if pl.count == PolarCount::Doubling {
                match first_gap {
                    None => first_gap = Some(TAU * r / n as f64),
                    Some(g1) => {
                        while TAU * r / n as f64 > 2.0 * g1 * (1.0 + 1e-12) {
                            n *= 2;
                        }
                    }
                }
            }
            if out.len() + n > MAX_CANDIDATES {
                return Err(too_many("layout.pitch", out.len() + n));
            }
            let twist = k as f64 * pl.twist;
            for i in 0..n {
                let a = 360.0 * i as f64 / n as f64 + twist;
                out.push(Seed {
                    pos: o + Vec2::from_angle(a * DEG) * r,
                    angle: match pl.orient {
                        PolarOrient::None => 0.0,
                        PolarOrient::Radial => a,
                        PolarOrient::Tangential => a + 90.0,
                    },
                    shape: None,
                });
            }
        }
        let placed = &out[ring..];
        r += placed.iter().map(|s| spacing(s.pos)).sum::<f64>() / placed.len() as f64;
        k += 1;
    }
    Ok(out)
}

/// Phyllotaxie : le point `k` tourne de `k · divergence` et son rayon
/// suit l'aire déjà occupée, chaque point comptant `√3/2 · espacement²`
/// (la densité d'un pavage hexagonal du même espacement).
fn fibonacci(f: &Fibonacci, plate: &Plate, sp: &Spacing) -> Result<Vec<Seed>, Issue> {
    let (spacing, _, hi) = sp.local(f.spacing);
    let (o, reach) = center_and_reach(plate, f.offset_x, f.offset_y, hi);
    let cell = |s: f64| 3f64.sqrt() / 2.0 * s * s;
    let mut out = Vec::new();
    let mut area = 0.0;
    let mut last = cell(spacing(o));
    for k in 0.. {
        let r = ((area + 0.5 * last) / std::f64::consts::PI).sqrt();
        if r > reach {
            break;
        }
        let a = k as f64 * f.divergence * DEG;
        let pos = o + Vec2::from_angle(a) * r;
        last = cell(spacing(pos));
        area += last;
        out.push(Seed {
            pos,
            angle: if f.orient { a.to_degrees() } else { 0.0 },
            shape: None,
        });
        if out.len() > MAX_CANDIDATES {
            return Err(too_many("layout.spacing", out.len()));
        }
    }
    Ok(out)
}

/// Treillis : nœuds `o + i·step·u + j·line_spacing·w` (`u` à `angle`, `w` à
/// `angle + cross`). Les formes de la première famille sont au milieu des
/// arêtes selon `u`, celles de la seconde au milieu des arêtes selon `w` ;
/// la matière reste aux nœuds. Chaque forme suit son arête.
fn cross_hatch(c: &CrossHatch, plate: &Plate) -> Result<Vec<Seed>, Issue> {
    let (o, reach) = center_and_reach(plate, c.offset_x, c.offset_y, c.step.max(c.line_spacing));
    let sin = (c.cross * DEG).sin().abs().max(0.05);
    let ni = (reach / (c.step * sin)).ceil() as i64 + 1;
    let nj = (reach / (c.line_spacing * sin)).ceil() as i64 + 1;
    let candidates = 2.0 * (2 * ni + 1) as f64 * (2 * nj + 1) as f64;
    if candidates > MAX_CANDIDATES as f64 {
        return Err(too_many("layout.step", candidates as usize));
    }
    let u = Vec2::from_angle(c.angle * DEG) * c.step;
    let w = Vec2::from_angle((c.angle + c.cross) * DEG) * c.line_spacing;
    let mut out = Vec::new();
    for j in -nj..=nj {
        for i in -ni..=ni {
            let node = o + u * i as f64 + w * j as f64;
            out.push(Seed {
                shape: None,
                pos: node + u * 0.5,
                angle: c.angle,
            });
            out.push(Seed {
                shape: None,
                pos: node + w * 0.5,
                angle: c.angle + c.cross,
            });
        }
    }
    Ok(out)
}

/// Rangées parallèles le long des tracés.
fn path(p: &PathLayout, sp: &Spacing) -> Result<Vec<Seed>, Issue> {
    let (spacing, lo, _) = sp.local(p.spacing);
    let ds = (lo / 4.0).max(0.25);
    let rows = p.rows.max(1);
    let mut out = Vec::new();
    for curve in &p.paths {
        if curve.points.len() < 2 {
            continue;
        }
        let flat = flatten(curve, 0.05);
        let dense = densify(&flat, curve.closed, ds);
        if dense.len() * rows as usize > MAX_DENSE {
            return Err(too_many("layout.spacing", dense.len()));
        }
        for r in 0..rows {
            let d = (r as f64 - (rows - 1) as f64 / 2.0) * p.row_gap;
            let row = offset(&dense, curve.closed, d);
            along(
                &row,
                curve.closed,
                &spacing,
                p.orient,
                &mut out,
                "layout.spacing",
            )?;
        }
    }
    Ok(out)
}

/// Rangées maximales d'une disposition Le long du contour (une érosion de
/// la zone par rangée).
const MAX_CONTOUR_ROWS: usize = 2_000;
/// Le long du contour : une perforation n'est pas posée à moins de
/// `CROWDED × min(espacement local, pas)` d'une perforation déjà posée
/// (coin aigu d'une rangée, côtés opposés d'une rangée au fond étroit de la
/// zone). Deux voisines d'une même rangée autour d'un coin droit restent à
/// au moins `espacement / √2`.
const CROWDED: f64 = 0.6;

/// Le long du contour : la rangée `k` est la boucle (ou les boucles) de la
/// zone utile érodée de `retrait + k · pas`. Zone utile : plaque réduite de
/// la marge ∩ zone perforée, privée des éléments de plaque et de leur garde
/// si les rangées en font le tour. Chaque boucle fermée commence au point
/// le plus proche du milieu du bas de la zone (les rangées successives
/// partent ainsi du même endroit) ; ses perforations y sont réparties
/// régulièrement, une rangée sur deux décalée d'un demi-espacement si
/// demandé. Extérieurs dans le sens trigonométrique, tours des éléments
/// dans le sens horaire : la zone est à gauche de chaque rangée. Renvoie
/// aussi le nombre de perforations non posées car trop serrées ([`CROWDED`]).
fn along_contour(
    c: &ContourLayout,
    plate: &Plate,
    features: &[Feature],
    sp: &Spacing,
) -> Result<(Vec<Seed>, usize), Issue> {
    let (spacing, lo, hi) = sp.local(c.spacing);
    let ds = (lo / 4.0).max(0.25);
    let keepouts: Vec<Vec<Vec2>> = if c.around_features {
        features
            .iter()
            .map(|f| {
                crate::pipeline::feature_region(f)
                    .inflated(f.clearance)
                    .contour()
                    .tessellated(crate::pipeline::CUT_TOLERANCE)
            })
            .collect()
    } else {
        Vec::new()
    };
    let region = crate::boolean::region(&plate.perforable(), &keepouts);
    let (mut lo_p, mut hi_p) = (
        Vec2::new(f64::INFINITY, f64::INFINITY),
        Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    let mut perimeter = 0.0;
    for ring in region.iter().flatten() {
        for (i, p) in ring.iter().enumerate() {
            lo_p = Vec2::new(lo_p.x.min(p.x), lo_p.y.min(p.y));
            hi_p = Vec2::new(hi_p.x.max(p.x), hi_p.y.max(p.y));
            perimeter += p.distance(ring[(i + 1) % ring.len()]);
        }
    }
    if !(lo_p.x < hi_p.x && lo_p.y < hi_p.y) {
        return Ok((Vec::new(), 0));
    }
    // Rangées possibles : jusqu'au demi-côté le plus court de la boîte.
    let first = c.first();
    let depth = (hi_p - lo_p).x.min((hi_p - lo_p).y) / 2.0;
    let mut rows = ((depth - first) / c.pitch).floor().max(0.0) + 1.0;
    if c.rows > 0 {
        rows = rows.min(c.rows as f64);
    }
    let dense = rows * perimeter / ds;
    if rows.is_nan() || rows > MAX_CONTOUR_ROWS as f64 || dense > MAX_DENSE as f64 {
        let n = if dense.is_finite() {
            dense * ds / lo
        } else {
            1e12
        };
        return Err(too_many("layout.pitch", n.min(1e12) as usize));
    }
    let anchor = Vec2::new((lo_p.x + hi_p.x) / 2.0, lo_p.y);
    // Perforations déjà posées, rangées par cases de la plus grande
    // distance d'exclusion.
    let cell = (CROWDED * hi.min(c.pitch)).max(1e-3);
    let key = |p: Vec2| ((p.x / cell).floor() as i64, (p.y / cell).floor() as i64);
    let mut grid: std::collections::HashMap<(i64, i64), Vec<Vec2>> = Default::default();
    let mut crowded = 0;
    let mut out = Vec::new();
    // Érosion par pas d'au plus un pas entre rangées, depuis la rangée
    // précédente (une érosion profonde d'un coup est très lente).
    let mut current = region;
    let mut depth = 0.0;
    for k in 0..rows as usize {
        let target = first + k as f64 * c.pitch;
        while depth < target && !current.is_empty() {
            let step = (target - depth).min(c.pitch);
            current = crate::boolean::inset(&current, step);
            depth += step;
        }
        if current.is_empty() {
            break;
        }
        let phase = if c.stagger && k % 2 == 1 { 0.5 } else { 0.0 };
        for ring in current.iter().flatten() {
            let ring = densify(&start_near(ring, anchor), true, ds);
            let left = MAX_CANDIDATES.saturating_sub(out.len());
            let placed = place_along(&ring, true, &spacing, phase, left)
                .map_err(|n| too_many("layout.spacing", out.len() + n))?;
            for q in placed {
                let min = CROWDED * spacing(q.pos).min(c.pitch);
                let (i, j) = key(q.pos);
                let near = (i - 1..=i + 1)
                    .flat_map(|x| (j - 1..=j + 1).map(move |y| (x, y)))
                    .filter_map(|k| grid.get(&k))
                    .flatten()
                    .any(|p| p.distance(q.pos) < min);
                if near {
                    crowded += 1;
                    continue;
                }
                grid.entry((i, j)).or_default().push(q.pos);
                out.push(Seed {
                    pos: q.pos,
                    angle: if c.orient { q.angle } else { 0.0 },
                    shape: None,
                });
            }
        }
    }
    Ok((out, crowded))
}

/// Boucle fermée qui commence au point le plus proche de `anchor` (ajouté
/// comme sommet s'il tombe au milieu d'une arête).
fn start_near(ring: &[Vec2], anchor: Vec2) -> Vec<Vec2> {
    let n = ring.len();
    let (mut best, mut at, mut point) = (f64::INFINITY, 0, ring[0]);
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let ab = b - a;
        let l2 = ab.length_sq();
        let t = if l2 > 1e-24 {
            ((anchor - a).dot(ab) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = a + ab * t;
        let d = q.distance(anchor);
        if d < best - 1e-12 {
            best = d;
            at = i;
            point = q;
        }
    }
    let mut out = Vec::with_capacity(n + 1);
    out.push(point);
    for j in 1..=n {
        let v = ring[(at + j) % n];
        if v.distance(point) > 1e-9 {
            out.push(v);
        }
    }
    out
}

/// Grille centrée sur la plaque (puis décalée) : le motif reste symétrique
/// quand on change les dimensions. Alternance : les cases d'indice impair
/// (rangée + colonne en damier, rangée, colonne ; la case centrale est
/// d'indice 0) tournent de la rotation alternée et sont décalées, dans le
/// repère de la grille tournée.
pub(crate) fn grid(g: &Grid, plate: &Plate) -> Result<Vec<Seed>, Issue> {
    let (px, py, stagger) = match g.pattern {
        GridPattern::Square => (g.pitch_x, g.pitch_y, false),
        GridPattern::Staggered => (g.pitch_x, g.pitch_y, true),
        GridPattern::Hexagonal => (g.pitch_x, g.pitch_x * 3f64.sqrt() / 2.0, true),
    };
    let ext = plate.extent();
    let origin = plate.center() + Vec2::new(g.offset_x, g.offset_y);
    // Rayon à couvrir autour de l'origine de la grille, quelle que soit sa rotation.
    let mut reach = 0.5 * ext.length() + Vec2::new(g.offset_x, g.offset_y).length() + px.max(py);
    if let Some(a) = &g.alternate {
        // Les cases décalées peuvent venir de plus loin.
        reach += Vec2::new(a.offset_x, a.offset_y).length();
    }
    // Ondulation (amplitude nulle : la grille droite, sans aucun calcul).
    let wave = g
        .wave
        .as_ref()
        .filter(|w| w.amplitude != 0.0)
        .map(|w| (w, WaveTable::new(w.amplitude, w.wavelength)));
    let (mut rx, mut ry) = (reach, reach);
    if let Some((w, table)) = &wave {
        // Les lignes s'écartent de l'amplitude ; à pas mesuré le long de la
        // vague, les cases se resserrent le long de la ligne.
        let stretch = if w.along { table.stretch() } else { 1.0 };
        match w.axis {
            WaveAxis::Rows => {
                rx *= stretch;
                ry += w.amplitude;
            }
            WaveAxis::Columns => {
                ry *= stretch;
                rx += w.amplitude;
            }
        }
    }
    let nx = (rx / px).ceil() as i64 + 1;
    let ny = (ry / py).ceil() as i64 + 1;
    let candidates = (2 * nx + 1) as f64 * (2 * ny + 1) as f64;
    if candidates > MAX_CANDIDATES as f64 {
        return Err(Issue::new("layout.too_many_holes", Severity::Error)
            .field("layout.pitch_x")
            .count(candidates as usize));
    }

    let rot = g.angle * DEG;
    let mut out = Vec::new();
    for j in -ny..=ny {
        let shift = if stagger && j.rem_euclid(2) == 1 {
            px / 2.0
        } else {
            0.0
        };
        for i in -nx..=nx {
            let mut local = Vec2::new(i as f64 * px + shift, j as f64 * py);
            let mut angle = g.angle + j as f64 * g.row_twist + i as f64 * g.col_twist;
            if let Some((w, table)) = &wave {
                let (line, t) = match w.axis {
                    WaveAxis::Rows => (j, local.x),
                    WaveAxis::Columns => (i, local.y),
                };
                let (t, d, slope) = table.place(w, line, t);
                let tilt = slope.atan().to_degrees();
                match w.axis {
                    WaveAxis::Rows => {
                        local = Vec2::new(t, local.y + d);
                        if w.orient {
                            angle += tilt;
                        }
                    }
                    WaveAxis::Columns => {
                        local = Vec2::new(local.x + d, t);
                        if w.orient {
                            angle -= tilt;
                        }
                    }
                }
            }
            if let Some(a) = &g.alternate {
                let odd = match a.mode {
                    AlternateMode::Checker => (i + j).rem_euclid(2) == 1,
                    AlternateMode::Rows => j.rem_euclid(2) == 1,
                    AlternateMode::Columns => i.rem_euclid(2) == 1,
                };
                if odd {
                    local += Vec2::new(a.offset_x, a.offset_y);
                    angle += a.rotation;
                }
            }
            let pos = origin + local.rotated(rot);
            if pos.x < 0.0 || pos.y < 0.0 || pos.x > ext.x || pos.y > ext.y {
                continue;
            }
            out.push(Seed {
                pos,
                angle,
                shape: None,
            });
        }
    }
    Ok(out)
}

/// Sinusoïde d'une grille ondulée `d(t) = A · sin(k·t + φ)` et son abscisse
/// curviligne, tabulée sur une période (Simpson composite, 1024 intervalles)
/// en fonction de la phase `u = k·t + φ` : `arc(u)` est la longueur de la
/// courbe (mm) de la phase 0 à `u`. Calcul déterministe, sans itération
/// dépendant de l'ordre des cases.
pub(crate) struct WaveTable {
    amplitude: f64,
    k: f64,
    /// `A · k`, pente maximale.
    ak: f64,
    /// Longueur cumulée aux nœuds `u_i = 2π · i / N`, `N + 1` valeurs.
    cum: Vec<f64>,
}

impl WaveTable {
    const N: usize = 1024;

    pub(crate) fn new(amplitude: f64, wavelength: f64) -> Self {
        let k = TAU / wavelength;
        let mut t = Self {
            amplitude,
            k,
            ak: amplitude * k,
            cum: Vec::with_capacity(Self::N + 1),
        };
        let h = TAU / Self::N as f64;
        let mut acc = 0.0;
        t.cum.push(0.0);
        for i in 0..Self::N {
            let u = i as f64 * h;
            acc += t.simpson(u, u + h);
            t.cum.push(acc);
        }
        t
    }

    /// Longueur de courbe par unité de phase.
    fn g(&self, u: f64) -> f64 {
        let s = self.ak * u.cos();
        (1.0 + s * s).sqrt() / self.k
    }

    fn simpson(&self, a: f64, b: f64) -> f64 {
        (b - a) / 6.0 * (self.g(a) + 4.0 * self.g(0.5 * (a + b)) + self.g(b))
    }

    /// Longueur d'une période divisée par la longueur d'onde (≥ 1).
    pub(crate) fn stretch(&self) -> f64 {
        self.cum[Self::N] * self.k / TAU
    }

    /// Abscisse curviligne de la phase `u` (fonction impaire, croissante).
    pub(crate) fn arc(&self, u: f64) -> f64 {
        let turns = (u / TAU).floor();
        let r = u - turns * TAU;
        let h = TAU / Self::N as f64;
        let i = ((r / h) as usize).min(Self::N - 1);
        let ui = i as f64 * h;
        turns * self.cum[Self::N] + self.cum[i] + self.simpson(ui, r)
    }

    /// Phase `u` telle que `arc(u) = s` : Newton gardé par un encadrement
    /// (la pente de `arc` est comprise entre `1/k` et `√(1 + (Ak)²)/k`).
    fn inverse(&self, s: f64) -> f64 {
        let gmin = 1.0 / self.k;
        let gmax = (1.0 + self.ak * self.ak).sqrt() / self.k;
        let (a, b) = (s / gmax, s / gmin);
        let (mut lo, mut hi) = (a.min(b), a.max(b));
        let mut u = s / (self.cum[Self::N] / TAU);
        for _ in 0..60 {
            let f = self.arc(u) - s;
            if f.abs() < 1e-12 * (1.0 + s.abs()) {
                break;
            }
            if f > 0.0 {
                hi = u;
            } else {
                lo = u;
            }
            let next = u - f / self.g(u);
            u = if next > lo && next < hi {
                next
            } else {
                0.5 * (lo + hi)
            };
        }
        u
    }

    /// Case à la position `t` le long de la ligne `line` (sans ondulation) :
    /// position le long de la ligne (reparamétrée par l'abscisse curviligne
    /// si le pas est mesuré sur la vague), écart à l'axe de la ligne, pente.
    pub(crate) fn place(&self, w: &GridWave, line: i64, t: f64) -> (f64, f64, f64) {
        let phi = (line as f64 * w.phase).rem_euclid(360.0) * DEG;
        let t = if w.along {
            // Abscisse curviligne mesurée depuis la case centrale de la ligne.
            (self.inverse(self.arc(phi) + t) - phi) / self.k
        } else {
            t
        };
        let u = self.k * t + phi;
        (t, self.amplitude * u.sin(), self.ak * u.cos())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plate(w: f64, h: f64) -> Plate {
        Plate {
            width: w,
            height: h,
            ..Plate::default()
        }
    }

    #[test]
    fn square_grid_is_centered_and_counted() {
        let g = Grid {
            pattern: GridPattern::Square,
            pitch_x: 10.0,
            pitch_y: 10.0,
            ..Grid::default()
        };
        let s = grid(&g, &plate(100.0, 50.0)).unwrap();
        // x = 0, 10, … 100 (11 colonnes) ; y = 5, 15, … 45 (5 rangées).
        assert_eq!(s.len(), 55);
        assert!(s.iter().any(|q| q.pos == Vec2::new(50.0, 25.0)));
    }

    #[test]
    fn hexagonal_rows_are_offset_by_half_pitch() {
        let g = Grid {
            pattern: GridPattern::Hexagonal,
            pitch_x: 10.0,
            ..Grid::default()
        };
        let s = grid(&g, &plate(100.0, 100.0)).unwrap();
        let dy = 10.0 * 3f64.sqrt() / 2.0;
        let row1: Vec<_> = s
            .iter()
            .filter(|q| (q.pos.y - (50.0 + dy)).abs() < 1e-9)
            .collect();
        assert!(row1.iter().any(|q| (q.pos.x - 55.0).abs() < 1e-9));
    }

    #[test]
    fn twist_accumulates_per_row_and_column() {
        let g = Grid {
            pattern: GridPattern::Square,
            row_twist: 5.0,
            col_twist: 1.0,
            ..Grid::default()
        };
        let s = grid(&g, &plate(100.0, 100.0)).unwrap();
        let at = |x: f64, y: f64| {
            s.iter()
                .find(|q| q.pos.distance(Vec2::new(x, y)) < 1e-9)
                .unwrap()
                .angle
        };
        assert_eq!(at(50.0, 50.0), 0.0);
        assert_eq!(at(58.0, 50.0), 1.0);
        assert_eq!(at(50.0, 58.0), 5.0);
    }

    use crate::field::Field;
    use crate::project::{Controller, Curve, Geometry, Influence};

    fn run(layout: &Layout, plate: &Plate, ctrls: &[Controller]) -> Vec<Seed> {
        let f = Field::new(ctrls);
        seeds(layout, plate, &f.channel(crate::project::Channel::Spacing)).unwrap()
    }

    fn min_distance(s: &[Seed]) -> f64 {
        let mut best = f64::INFINITY;
        for i in 0..s.len() {
            for j in i + 1..s.len() {
                best = best.min(s[i].pos.distance(s[j].pos));
            }
        }
        best
    }

    #[test]
    fn random_is_reproducible_and_respects_spacing() {
        let p = plate(100.0, 80.0);
        let l = Layout::Random(Random {
            spacing: 6.0,
            seed: 4,
            ..Random::default()
        });
        let a = run(&l, &p, &[]);
        let b = run(&l, &p, &[]);
        assert_eq!(a, b);
        assert!(min_distance(&a) >= 6.0 - 1e-9);
        // Poisson-disc : densité proche de 1 point pour 1,1 à 1,6 × s².
        let per = 100.0 * 80.0 / a.len() as f64;
        assert!(per > 36.0 && per < 70.0, "{per}");
        let c = run(
            &Layout::Random(Random {
                spacing: 6.0,
                seed: 5,
                ..Random::default()
            }),
            &p,
            &[],
        );
        assert_ne!(a, c);
    }

    #[test]
    fn spacing_controller_densifies_random_layout() {
        let p = plate(100.0, 100.0);
        let dense = Controller {
            spacing: Some(Influence {
                hard_edge: true,
                ..Influence::new(25.0, 3.0)
            }),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(25.0, 50.0),
                },
            )
        };
        let s = run(
            &Layout::Random(Random {
                spacing: 9.0,
                seed: 1,
                ..Random::default()
            }),
            &p,
            &[dense],
        );
        let near = s
            .iter()
            .filter(|q| q.pos.distance(Vec2::new(25.0, 50.0)) < 20.0)
            .count();
        let far = s
            .iter()
            .filter(|q| q.pos.distance(Vec2::new(75.0, 50.0)) < 20.0)
            .count();
        assert!(near > 4 * far, "{near} / {far}");
    }

    #[test]
    fn spiral_points_follow_the_spiral() {
        let p = plate(100.0, 100.0);
        let sp = Spiral {
            pitch: 10.0,
            spacing: 5.0,
            ..Spiral::default()
        };
        let s = run(&Layout::Spiral(sp), &p, &[]);
        assert!(s.len() > 100);
        // Espacement le long de la spirale : voisins successifs à ~5 mm.
        let d = s[40].pos.distance(s[41].pos);
        assert!((d - 5.0).abs() < 0.2, "{d}");
        // Le rayon croît de 10 mm par tour.
        let r = |q: &Seed| q.pos.distance(Vec2::new(50.0, 50.0));
        assert!(s.windows(2).all(|w| r(&w[1]) >= r(&w[0]) - 1e-9));
    }

    #[test]
    fn concentric_rings_have_a_centre_and_even_counts() {
        let p = plate(100.0, 100.0);
        let s = run(
            &Layout::Concentric(Concentric {
                pitch: 10.0,
                spacing: 2.0 * std::f64::consts::PI,
                ..Concentric::default()
            }),
            &p,
            &[],
        );
        let ring = |r: f64| {
            s.iter()
                .filter(|q| (q.pos.distance(Vec2::new(50.0, 50.0)) - r).abs() < 1e-6)
                .count()
        };
        assert_eq!(ring(0.0), 1);
        // Anneau de rayon 10 : circonférence 20π, espacement 2π → 10 points.
        assert_eq!(ring(10.0), 10);
        assert_eq!(ring(20.0), 20);
    }

    #[test]
    fn fibonacci_density_matches_its_spacing() {
        let p = plate(200.0, 200.0);
        let s = run(
            &Layout::Fibonacci(Fibonacci {
                spacing: 6.0,
                ..Fibonacci::default()
            }),
            &p,
            &[],
        );
        let inner = s
            .iter()
            .filter(|q| q.pos.distance(Vec2::new(100.0, 100.0)) < 80.0)
            .count() as f64;
        let expected = std::f64::consts::PI * 80.0 * 80.0 / (3f64.sqrt() / 2.0 * 36.0);
        assert!(
            (inner / expected - 1.0).abs() < 0.03,
            "{inner} / {expected}"
        );
        assert!(min_distance(&s[..300]) > 4.0);
    }

    #[test]
    fn cross_hatch_has_two_orientations() {
        let p = plate(100.0, 100.0);
        let s = run(&Layout::CrossHatch(CrossHatch::default()), &p, &[]);
        let a = s.iter().filter(|q| q.angle == 45.0).count();
        let b = s.iter().filter(|q| q.angle == 135.0).count();
        assert!(a > 50 && b > 50 && a + b == s.len());
    }

    #[test]
    fn path_rows_follow_the_curve() {
        let p = plate(100.0, 100.0);
        let l = Layout::Path(PathLayout {
            paths: vec![Curve {
                points: vec![Vec2::new(10.0, 50.0), Vec2::new(90.0, 50.0)],
                closed: false,
                fillets: vec![],
            }],
            spacing: 10.0,
            rows: 3,
            row_gap: 6.0,
            orient: true,
            ..PathLayout::default()
        });
        let s = run(&l, &p, &[]);
        // 80 mm à 10 mm : 9 points par rangée, 3 rangées à y = 44, 50, 56.
        assert_eq!(s.len(), 27);
        for y in [44.0, 50.0, 56.0] {
            assert_eq!(s.iter().filter(|q| (q.pos.y - y).abs() < 1e-9).count(), 9);
        }
        assert!(s.iter().all(|q| q.angle.abs() < 1e-9));
    }

    #[test]
    fn logarithmic_spiral_grows_by_its_ratio_each_turn() {
        let sp = Spiral {
            kind: SpiralKind::Logarithmic,
            start: 10.0,
            growth: 0.5,
            spacing: 4.0,
            ..Spiral::default()
        };
        assert!((spiral_radius(&sp, TAU) - 15.0).abs() < 1e-9);
        assert!((spiral_radius(&sp, 2.0 * TAU) - 22.5).abs() < 1e-9);
        // Les perforations sont sur la spirale (à la flèche du tracé dense
        // près, pas de 1 mm) et à 4 mm les unes des autres (dans le disque
        // inscrit : au-delà, la spirale sort de la plaque et y revient).
        let p = plate(200.0, 200.0);
        let o = Vec2::new(100.0, 100.0);
        let s = run(&Layout::Spiral(sp.clone()), &p, &[]);
        assert!(s.len() > 50);
        let b = 1.5f64.ln() / TAU;
        for q in &s {
            // Écart radial à la spire la plus proche, sous l'angle polaire
            // du point.
            let r = q.pos.distance(o);
            let a = (q.pos - o).angle().rem_euclid(TAU);
            let turn = (((r / 10.0).ln() / b - a) / TAU).round();
            let on = 10.0 * (b * (a + turn * TAU)).exp();
            assert!((on - r).abs() < 0.02, "{}", on - r);
        }
        for w in s.windows(2).filter(|w| w[1].pos.distance(o) < 95.0) {
            let d = w[0].pos.distance(w[1].pos);
            assert!((d - 4.0).abs() < 0.05, "{d}");
        }
    }

    #[test]
    fn proportional_spacing_keeps_the_spiral_self_similar() {
        let p = plate(200.0, 200.0);
        let o = Vec2::new(100.0, 100.0);
        let s = run(
            &Layout::Spiral(Spiral {
                kind: SpiralKind::Logarithmic,
                start: 5.0,
                growth: 0.3,
                spacing: 2.0,
                spacing_mode: SpiralSpacing::Proportional,
                ..Spiral::default()
            }),
            &p,
            &[],
        );
        let ratios: Vec<f64> = s
            .windows(2)
            .filter(|w| w[1].pos.distance(o) < 95.0)
            .map(|w| w[0].pos.distance(w[1].pos) / w[0].pos.distance(o))
            .collect();
        assert!(ratios.len() > 30, "{}", ratios.len());
        let lo = ratios.iter().cloned().fold(f64::INFINITY, f64::min);
        let hi = ratios.iter().cloned().fold(0.0, f64::max);
        assert!(hi / lo - 1.0 < 0.01, "{lo} … {hi}");
        // Au départ, l'espacement vaut la base (2 mm à 5 mm du centre).
        assert!((ratios[0] - 0.4).abs() < 0.01, "{}", ratios[0]);
    }

    #[test]
    fn hexagonal_rings_are_one_pitch_apart_with_marked_vertices() {
        let p = plate(160.0, 160.0);
        let o = Vec2::new(80.0, 80.0);
        let c = Concentric {
            pitch: 8.0,
            spacing: 5.0,
            phase: 4.0,
            polygon: Some(RingPolygon {
                sides: 6,
                rotation: 10.0,
                vertices: true,
            }),
            ..Concentric::default()
        };
        let s = run(&Layout::Concentric(c), &p, &[]);
        // Apothème d'un point : sa plus grande projection sur les normales
        // des côtés de son anneau (qui tourne de 4° par anneau).
        let apothem = |q: Vec2, k: usize| {
            let verts = ring_polygon(o, 6, 1.0, (10.0 + 4.0 * k as f64) * DEG);
            (0..6)
                .map(|i| {
                    let n = ((verts[i] + verts[(i + 1) % 6]) * 0.5 - o).normalized();
                    (q - o).dot(n)
                })
                .fold(f64::NEG_INFINITY, f64::max)
        };
        let mut rings = std::collections::BTreeSet::new();
        for q in &s {
            let r = q.pos.distance(o);
            if r < 1e-9 {
                rings.insert(0);
                continue;
            }
            // Anneau k : apothème 8k ; on cherche celui qui convient.
            let k = (1..20)
                .find(|&k| (apothem(q.pos, k) - 8.0 * k as f64).abs() < 1e-9)
                .unwrap_or_else(|| panic!("{:?} hors des anneaux", q.pos));
            rings.insert(k);
        }
        // Côtés parallèles d'anneaux voisins à 8 mm : apothèmes 0, 8, 16…
        assert!(rings.len() >= 9, "{rings:?}");
        assert!(rings.iter().enumerate().all(|(i, &k)| i == k));
        // Une perforation exactement sur chaque sommet des anneaux entiers.
        for k in 1..9 {
            let a = 8.0 * k as f64;
            for v in ring_polygon(o, 6, a, (10.0 + 4.0 * k as f64) * DEG) {
                assert!(
                    s.iter().any(|q| q.pos.distance(v) < 1e-9),
                    "sommet {v:?} de l'anneau {k}"
                );
            }
        }
    }

    #[test]
    fn square_rings_spread_evenly_without_marked_vertices() {
        let p = plate(100.0, 100.0);
        let o = Vec2::new(50.0, 50.0);
        let c = Concentric {
            pitch: 10.0,
            spacing: 5.0,
            start: 10.0,
            orient: false,
            polygon: Some(RingPolygon {
                sides: 4,
                rotation: 0.0,
                vertices: false,
            }),
            ..Concentric::default()
        };
        let s = run(&Layout::Concentric(c), &p, &[]);
        // Premier anneau : carré de 20 mm à côtés horizontaux, 80 mm de
        // périmètre, 16 perforations.
        let first: Vec<_> = s
            .iter()
            .filter(|q| {
                let d = q.pos - o;
                (d.x.abs().max(d.y.abs()) - 10.0).abs() < 1e-9
            })
            .collect();
        assert_eq!(first.len(), 16);
        assert!(s.iter().all(|q| q.angle == 0.0));
    }

    /// Grille carrée ondulée de pas 8 × 20 sur une plaque 200 × 200.
    fn wavy(w: GridWave) -> (Vec<Seed>, Vec2) {
        let g = Grid {
            pattern: GridPattern::Square,
            pitch_x: 8.0,
            pitch_y: 20.0,
            wave: Some(w),
            ..Grid::default()
        };
        (
            grid(&g, &plate(200.0, 200.0)).unwrap(),
            Vec2::new(100.0, 100.0),
        )
    }

    /// Longueur de la sinusoïde `A · sin(k·x + φ)` entre `x0` et `x1`.
    fn sine_length(a: f64, lambda: f64, phi: f64, x0: f64, x1: f64) -> f64 {
        let k = TAU / lambda;
        let n = 4000;
        let h = (x1 - x0) / n as f64;
        let f = |x: f64| (1.0 + (a * k * (k * x + phi).cos()).powi(2)).sqrt();
        (0..n)
            .map(|i| {
                let x = x0 + i as f64 * h;
                h / 6.0 * (f(x) + 4.0 * f(x + h / 2.0) + f(x + h))
            })
            .sum()
    }

    #[test]
    fn wavy_rows_follow_their_sine_at_constant_arc_spacing() {
        let k = TAU / 40.0;
        for along in [false, true] {
            let (s, o) = wavy(GridWave {
                amplitude: 5.0,
                wavelength: 40.0,
                along,
                ..GridWave::default()
            });
            assert!(s.len() > 200);
            for q in &s {
                let l = q.pos - o;
                let row = (l.y - 5.0 * (k * l.x).sin()) / 20.0;
                assert!((row - row.round()).abs() * 20.0 < 1e-3, "{:?}", q.pos);
                // Orientation : la tangente de la vague.
                let tilt = (5.0 * k * (k * l.x).cos()).atan().to_degrees();
                assert!((q.angle - tilt).abs() < 1e-9);
            }
            // Rangée centrale, de gauche à droite.
            let mut row: Vec<Vec2> = s
                .iter()
                .map(|q| q.pos - o)
                .filter(|l| (l.y - 5.0 * (k * l.x).sin()).abs() < 1e-6)
                .collect();
            row.sort_by(|a, b| a.x.total_cmp(&b.x));
            assert!(row.iter().any(|l| l.length() < 1e-9));
            for w in row.windows(2) {
                if along {
                    let arc = sine_length(5.0, 40.0, 0.0, w[0].x, w[1].x);
                    assert!((arc / 8.0 - 1.0).abs() < 0.005, "{arc}");
                } else {
                    assert!((w[1].x - w[0].x - 8.0).abs() < 1e-9);
                }
            }
        }
    }

    #[test]
    fn half_turn_phase_puts_neighbouring_rows_in_opposition() {
        let k = TAU / 40.0;
        let (s, o) = wavy(GridWave {
            amplitude: 5.0,
            wavelength: 40.0,
            phase: 180.0,
            ..GridWave::default()
        });
        let offset = |j: f64| -> Vec<(f64, f64)> {
            let mut v: Vec<(f64, f64)> = s
                .iter()
                .map(|q| q.pos - o)
                .filter(|l| ((l.y / 20.0).round() - j).abs() < 1e-9)
                .map(|l| (l.x, l.y - 20.0 * j))
                .collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            v
        };
        let (r0, r1) = (offset(0.0), offset(1.0));
        assert!(r0.len() > 15 && r0.len() == r1.len());
        let mut peaks = 0;
        for ((x0, d0), (x1, d1)) in r0.iter().zip(&r1) {
            assert!((x0 - x1).abs() < 1e-9);
            assert!((d0 + d1).abs() < 1e-9, "{d0} {d1}");
            assert!((d0 - 5.0 * (k * x0).sin()).abs() < 1e-9);
            peaks += usize::from(d0.abs() > 3.0);
        }
        assert!(peaks > 4);
    }

    #[test]
    fn wavy_columns_and_alternate_combine() {
        let g = Grid {
            pattern: GridPattern::Hexagonal,
            pitch_x: 10.0,
            angle: 30.0,
            row_twist: 2.0,
            alternate: Some(crate::project::Alternate::default()),
            wave: Some(GridWave {
                axis: WaveAxis::Columns,
                amplitude: 2.0,
                wavelength: 30.0,
                orient: false,
                ..GridWave::default()
            }),
            ..Grid::default()
        };
        let s = grid(&g, &plate(150.0, 150.0)).unwrap();
        assert!(s.len() > 150);
        // Case centrale en place ; ses voisines de damier tournent de 90°.
        let c = s
            .iter()
            .find(|q| q.pos.distance(Vec2::new(75.0, 75.0)) < 1e-9)
            .unwrap();
        assert_eq!(c.angle, 30.0);
        assert!(s.iter().any(|q| (q.angle - 120.0).abs() < 1e-9));
    }

    #[test]
    fn zero_amplitude_keeps_the_straight_grid() {
        let base = Grid {
            pattern: GridPattern::Staggered,
            pitch_x: 7.0,
            pitch_y: 5.0,
            angle: 12.0,
            ..Grid::default()
        };
        let flat = Grid {
            wave: Some(GridWave {
                amplitude: 0.0,
                ..GridWave::default()
            }),
            ..base.clone()
        };
        let p = plate(100.0, 70.0);
        assert_eq!(grid(&base, &p).unwrap(), grid(&flat, &p).unwrap());
    }

    #[test]
    fn wave_table_inverts_its_arc_length() {
        let t = WaveTable::new(6.0, 25.0);
        for s in [-100.0, -3.3, 0.0, 0.7, 12.5, 400.0] {
            assert!((t.arc(t.inverse(s)) - s).abs() < 1e-9, "{s}");
        }
        assert!((t.stretch() * 25.0 - sine_length(6.0, 25.0, 0.0, 0.0, 25.0)).abs() < 1e-6);
    }

    #[test]
    fn tiny_pitch_is_refused() {
        let g = Grid {
            pitch_x: 0.01,
            pitch_y: 0.01,
            ..Grid::default()
        };
        assert_eq!(
            grid(&g, &plate(200.0, 150.0)).unwrap_err().code,
            "layout.too_many_holes"
        );
    }
}
