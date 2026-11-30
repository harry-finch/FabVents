//! Formes des perforations : âme (point, segment, polygone ou chemin
//! d'arcs) + arrondi, pour une taille et un angle donnés (voir `contour`).

use crate::boolean::{combine, Shapes};
use crate::contour::{Contour, Vertex};
use crate::curve::flatten;
use crate::geom::{
    arc_segments, bulge_angle, bulge_arc, core_segments, dist_point_arc, edges_distance,
    point_in_polygon, signed_area, Arc, Edge, Vec2, DEG,
};
use crate::project::{
    Curve, CustomShape, LayerRole, Shape, ShapeKind, ShapeLayer, ShapeNode, Symmetry,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// Flèche de l'échantillonnage d'une âme courbe (mm), pour les tests de
/// bord et de zone (`core`) ; les nervures se mesurent sur les arcs exacts.
pub const CORE_SAMPLING: f64 = 0.001;
/// Écart maximal visé entre l'ellipse vraie et ses arcs (mm).
pub const ELLIPSE_TOLERANCE: f64 = 0.002;
/// Arcs au plus par quart d'ellipse (par paires).
const ELLIPSE_MAX_NODES: usize = 64;

/// Âme et arrondi d'un trou, en coordonnées de la plaque.
#[derive(Clone, Debug, PartialEq)]
pub struct HoleGeometry {
    /// Point, segment ou polygone. Pour une âme courbe (`curved`), son
    /// échantillonnage fin (flèche [`CORE_SAMPLING`]), parcouru en
    /// aller-retour pour un arc.
    pub core: Vec<Vec2>,
    pub round: f64,
    /// Rayon du cercle englobant, depuis le centre.
    pub bound: f64,
    /// Aire exacte.
    pub area: f64,
    /// Âme courbe exacte : sommets à bulge (sens trigonométrique) — un arc
    /// en aller-retour (fente courbe), une lentille (feuille), les arcs
    /// d'une ellipse. `None` : l'âme est `core`.
    pub curved: Option<Vec<Vertex>>,
}

impl HoleGeometry {
    /// Âme courbe `path` (sommets à bulge) arrondie de `round`, autour de
    /// `center`.
    pub fn curved(path: Vec<Vertex>, round: f64, center: Vec2) -> HoleGeometry {
        let area = Contour::rounded_path(&path, round).area();
        let core = sample_path(&path);
        let bound =
            core.iter().map(|v| v.distance(center)).fold(0.0, f64::max) + CORE_SAMPLING + round;
        HoleGeometry {
            core,
            round,
            bound,
            area,
            curved: Some(path),
        }
    }

    /// Fente courbe : arc de cercle de centre `center`, de rayon `radius`,
    /// de l'angle `start` sur `sweep` (radians, positif dans le sens
    /// trigonométrique, moins d'un tour), de demi-largeur `half_width`, à
    /// bouts ronds. Contour exact : deux arcs concentriques et deux
    /// demi-cercles.
    pub fn arc(center: Vec2, radius: f64, start: f64, sweep: f64, half_width: f64) -> HoleGeometry {
        let (start, sweep) = if sweep < 0.0 {
            (start + sweep, -sweep)
        } else {
            (start, sweep)
        };
        let b = (sweep / 4.0).tan();
        let path = vec![
            Vertex {
                p: center + Vec2::from_angle(start) * radius,
                bulge: b,
            },
            Vertex {
                p: center + Vec2::from_angle(start + sweep) * radius,
                bulge: -b,
            },
        ];
        HoleGeometry {
            area: 2.0 * radius * half_width * sweep + PI * half_width * half_width,
            bound: radius + half_width,
            ..HoleGeometry::curved(path, half_width, center)
        }
    }

    /// Contour exact.
    pub fn contour(&self) -> Contour {
        match &self.curved {
            Some(path) => Contour::rounded_path(path, self.round),
            None => Contour::rounded(&self.core, self.round),
        }
    }

    /// Côtés de l'âme : segments, et arcs d'une âme courbe.
    fn edges(&self) -> Vec<Edge> {
        match &self.curved {
            Some(path) => path_edges(path),
            None => core_segments(&self.core)
                .into_iter()
                .map(|(a, b)| Edge::Segment(a, b))
                .collect(),
        }
    }

    /// Vrai si l'âme est une surface (pas un point, un segment ou un arc) qui
    /// contient `p`.
    fn encloses(&self, p: Vec2) -> bool {
        self.core.len() >= 3
            && (self.curved.is_none() || signed_area(&self.core).abs() > 1e-12)
            && point_in_polygon(p, &self.core)
    }

    /// Distance entre les âmes de deux perforations, exacte (arcs compris) ;
    /// nulle si elles se coupent ou si l'une contient l'autre. La nervure
    /// est cette distance moins les deux arrondis.
    pub fn core_distance(&self, o: &HoleGeometry) -> f64 {
        if self.curved.is_none() && o.curved.is_none() {
            return crate::geom::core_distance(&self.core, &o.core);
        }
        if self.encloses(o.core[0]) || o.encloses(self.core[0]) {
            return 0.0;
        }
        edges_distance(&self.edges(), &o.edges())
    }

    /// [`Self::core_distance`] si elle est inférieure à `limit`, sinon
    /// `f64::INFINITY`.
    pub fn core_distance_within(&self, o: &HoleGeometry, limit: f64) -> f64 {
        if self.curved.is_none() && o.curved.is_none() {
            return crate::geom::core_distance_within(&self.core, &o.core, limit);
        }
        let d = self.core_distance(o);
        if d < limit {
            d
        } else {
            f64::INFINITY
        }
    }
}

/// Côtés d'un chemin à bulges ; un aller-retour (arc ou segment) n'en
/// garde qu'un.
fn path_edges(path: &[Vertex]) -> Vec<Edge> {
    let n = path.len();
    let edge = |i: usize| {
        let (p, q, b) = (path[i].p, path[(i + 1) % n].p, path[i].bulge);
        if b == 0.0 {
            Edge::Segment(p, q)
        } else {
            Edge::Arc(Arc::from_bulge(p, q, b))
        }
    };
    match n {
        0 => Vec::new(),
        1 => vec![Edge::Segment(path[0].p, path[0].p)],
        2 if path[0].bulge == -path[1].bulge => vec![edge(0)],
        _ => (0..n).map(edge).collect(),
    }
}

/// Sommets d'un chemin à bulges, arcs échantillonnés à [`CORE_SAMPLING`].
fn sample_path(path: &[Vertex]) -> Vec<Vec2> {
    let n = path.len();
    if n == 2 && path[0].bulge == 0.0 && path[1].bulge == 0.0 {
        return vec![path[0].p, path[1].p];
    }
    let mut out = Vec::with_capacity(4 * n);
    for i in 0..n {
        let (p, b) = (path[i].p, path[i].bulge);
        out.push(p);
        if b != 0.0 && n > 1 {
            let q = path[(i + 1) % n].p;
            let (c, r) = bulge_arc(p, q, b);
            let theta = bulge_angle(b);
            let segs = arc_segments(r, theta, CORE_SAMPLING, 1024);
            let start = (p - c).angle();
            for k in 1..segs {
                out.push(c + Vec2::from_angle(start + theta * k as f64 / segs as f64) * r);
            }
        }
    }
    out
}

/// Forme `shape` à la taille de référence `size`, tournée de `angle` degrés,
/// centrée en `center` (sans morphing). Pour beaucoup de trous, préparer la
/// forme une fois avec [`PreparedShape`].
pub fn hole_geometry(shape: &Shape, size: f64, angle: f64, center: Vec2) -> HoleGeometry {
    PreparedShape::new(shape).geometry(size, angle, 0.0, center)
}

/// Échantillons d'un contour pour le morphing.
const MORPH_SAMPLES: usize = 128;

/// Forme préparée une fois par calcul : contour de la forme dessinée (à la
/// taille de base, ou par taille si ses calques répondent différemment au
/// canal Taille), contours échantillonnés du morphing.
pub struct PreparedShape {
    shape: Shape,
    custom: Option<CustomPrep>,
    /// Départ et cible du morphing, en unités de taille, appariés.
    morph: Option<(Vec<Vec2>, Vec<Vec2>)>,
    /// Ellipse : écart à l'ellipse vraie de ses arcs à la taille 1, par
    /// nombre de nœuds par quart (rempli au besoin).
    ellipse: RefCell<Vec<f64>>,
}

struct CustomPrep {
    /// Contour quand tous les calques suivent la taille (unités de taille).
    uniform: Option<Vec<Vec2>>,
    /// Contours par taille (au centième de millimètre), sinon.
    cache: RefCell<HashMap<i64, Vec<Vec2>>>,
    /// Morceaux écartés et îlots de matière à la taille de base.
    dropped: usize,
}

impl PreparedShape {
    pub fn new(shape: &Shape) -> PreparedShape {
        let base = shape.size.max(1e-6);
        let custom = match &shape.kind {
            ShapeKind::Custom(c) => {
                let uniform = c.layers.iter().all(|l| l.response == 1.0);
                let (poly, dropped) = custom_polygon(c, base, base);
                Some(CustomPrep {
                    uniform: uniform.then_some(poly),
                    cache: RefCell::new(HashMap::new()),
                    dropped,
                })
            }
            _ => None,
        };
        let morph = shape.morph.as_deref().map(|target| {
            let a = resample(&unit_outline(&shape.kind, shape.size), MORPH_SAMPLES);
            let b = resample(&unit_outline(target, shape.size), MORPH_SAMPLES);
            (a.clone(), align(&a, &b))
        });
        PreparedShape {
            shape: shape.clone(),
            custom,
            morph,
            ellipse: RefCell::new(Vec::new()),
        }
    }

    /// Perforations d'une forme posée : une seule, ou une par arc d'un
    /// anneau à ponts (aucune si ses ponts mangent l'anneau à cette taille).
    pub fn pieces(&self, size: f64, angle: f64, morph: f64, center: Vec2) -> Vec<HoleGeometry> {
        match self.shape.kind {
            ShapeKind::BridgedRing {
                width,
                bridges,
                bridge,
            } => ring_pieces(width, bridges, bridge, size, angle * DEG, center),
            _ => vec![self.geometry(size, angle, morph, center)],
        }
    }

    /// Taille de référence du pas lié à la taille (R-031, ADR-0014) :
    /// diamètre du cercle circonscrit à la perforation (toutes ses pièces),
    /// centré sur son point de pose, à la taille `size` et au morphing
    /// `morph`. Nul pour une taille nulle ou négative. Quand il est
    /// proportionnel à la taille, [`Self::reference_ratio`] évite de
    /// reconstruire la forme à chaque appel.
    pub fn reference_diameter(&self, size: f64, morph: f64) -> f64 {
        if size.is_nan() || size <= 0.0 {
            return 0.0;
        }
        let bound = self
            .pieces(size, 0.0, morph, Vec2::ZERO)
            .iter()
            .map(|g| g.bound)
            .fold(0.0, f64::max);
        // Anneau dont les ponts mangent les arcs : son diamètre extérieur.
        if bound > 0.0 {
            2.0 * bound
        } else {
            size
        }
    }

    /// Diamètre de référence par millimètre de taille, quand il est
    /// proportionnel à la taille (toutes les formes, sauf avec un morphing
    /// ou une forme dessinée dont les calques répondent différemment au
    /// canal Taille).
    pub fn reference_ratio(&self) -> Option<f64> {
        if self.morph.is_some() {
            return None;
        }
        if let Some(prep) = &self.custom {
            prep.uniform.as_ref()?;
        }
        let base = if self.shape.size > 0.0 {
            self.shape.size
        } else {
            1.0
        };
        Some(self.reference_diameter(base, 0.0) / base)
    }

    /// Morceaux écartés (contour en plusieurs pièces, îlots) d'une forme dessinée.
    pub fn dropped_parts(&self) -> usize {
        self.custom.as_ref().map_or(0, |c| c.dropped)
    }

    /// Perforation à la taille `size`, tournée de `angle` degrés, déformée à
    /// `morph` (0 : la forme, 1 : la cible), posée en `center`. Pour un
    /// anneau à ponts, son premier arc (voir [`Self::pieces`]).
    pub fn geometry(&self, size: f64, angle: f64, morph: f64, center: Vec2) -> HoleGeometry {
        let rot = angle * DEG;
        if let Some((a, b)) = &self.morph {
            if morph >= 1.0 - 1e-9 {
                let target = Shape {
                    kind: self.shape.morph.as_deref().cloned().unwrap_or_default(),
                    morph: None,
                    ..self.shape.clone()
                };
                return PreparedShape::new(&target).geometry(size, angle, 0.0, center);
            }
            if morph > 1e-9 {
                let poly: Vec<Vec2> = a.iter().zip(b).map(|(p, q)| p.lerp(*q, morph)).collect();
                return polygon_geometry(&poly, size, rot, center);
            }
        }
        match (&self.shape.kind, &self.custom) {
            (ShapeKind::Custom(c), Some(prep)) => {
                if let Some(poly) = &prep.uniform {
                    return polygon_geometry(poly, size, rot, center);
                }
                let key = (size * 100.0).round() as i64;
                let mut cache = prep.cache.borrow_mut();
                let poly = cache
                    .entry(key)
                    .or_insert_with(|| custom_polygon(c, self.shape.size, key as f64 / 100.0).0);
                polygon_geometry(poly, size, rot, center)
            }
            (kind, _) => primitive(kind, self.shape.size, size, angle, center, &self.ellipse),
        }
    }
}

/// Polygone en unités de taille → perforation (âme sans arrondi).
fn polygon_geometry(poly: &[Vec2], size: f64, rot: f64, center: Vec2) -> HoleGeometry {
    if poly.len() < 3 || size <= 0.0 {
        return HoleGeometry {
            core: vec![center],
            round: 0.0,
            bound: 0.0,
            area: 0.0,
            curved: None,
        };
    }
    let core: Vec<Vec2> = poly
        .iter()
        .map(|&v| center + (v * size).rotated(rot))
        .collect();
    let bound = poly.iter().map(|v| v.length()).fold(0.0, f64::max) * size;
    HoleGeometry {
        area: signed_area(poly).abs() * size * size,
        core,
        round: 0.0,
        bound,
        curved: None,
    }
}

/// Contour d'une forme, en unités de taille, autour de son centre ou de
/// son pivot (sens trigonométrique, finement facettisé).
fn unit_outline(kind: &ShapeKind, base: f64) -> Vec<Vec2> {
    let base = base.max(1e-6);
    match kind {
        ShapeKind::Custom(c) => custom_polygon(c, base, base).0,
        k => {
            let g = primitive(k, base, base, 0.0, Vec2::ZERO, &RefCell::new(Vec::new()));
            let mut pts = g.contour().tessellated(0.002 * base);
            if g.core.len() == 2 && g.round <= 0.0 {
                pts = g.core.clone();
            }
            pts.into_iter().map(|p| p * (1.0 / base)).collect()
        }
    }
}

/// `n` points régulièrement espacés le long d'un contour fermé.
fn resample(poly: &[Vec2], n: usize) -> Vec<Vec2> {
    let m = poly.len();
    if m < 2 {
        return vec![poly.first().copied().unwrap_or(Vec2::ZERO); n];
    }
    let mut poly = poly.to_vec();
    if signed_area(&poly) < 0.0 {
        poly.reverse();
    }
    let lens: Vec<f64> = (0..m)
        .map(|i| poly[i].distance(poly[(i + 1) % m]))
        .collect();
    let total: f64 = lens.iter().sum();
    let mut out = Vec::with_capacity(n);
    let (mut seg, mut acc) = (0usize, 0.0);
    for k in 0..n {
        let target = total * k as f64 / n as f64;
        while seg < m - 1 && acc + lens[seg] < target {
            acc += lens[seg];
            seg += 1;
        }
        let t = if lens[seg] > 0.0 {
            ((target - acc) / lens[seg]).clamp(0.0, 1.0)
        } else {
            0.0
        };
        out.push(poly[seg].lerp(poly[(seg + 1) % m], t));
    }
    out
}

/// `b` décalé pour suivre `a` au plus près (pas de vrillage au morphing).
fn align(a: &[Vec2], b: &[Vec2]) -> Vec<Vec2> {
    let n = a.len();
    let cost = |k: usize| {
        (0..n)
            .map(|i| a[i].distance(b[(i + k) % n]).powi(2))
            .sum::<f64>()
    };
    let best = (0..n)
        .min_by(|&x, &y| cost(x).total_cmp(&cost(y)))
        .unwrap_or(0);
    (0..n).map(|i| b[(i + best) % n]).collect()
}

/// Contour d'une forme dessinée pour une perforation de taille `size`
/// (taille de base `base`), en unités de taille autour du pivot : calques
/// facettisés, copiés par symétrie, combinés dans l'ordre. Renvoie le plus
/// grand morceau et le nombre de morceaux et d'îlots écartés.
fn custom_polygon(c: &CustomShape, base: f64, size: f64) -> (Vec<Vec2>, usize) {
    let size = size.max(1e-6);
    // Flèche 0,004 mm à la taille de la perforation.
    let tol = 0.004 / size;
    let mut acc: Shapes = Vec::new();
    for layer in &c.layers {
        if layer.nodes.len() < 3 {
            continue;
        }
        // Échelle du calque relative à la perforation (réponse au canal Taille).
        let k = (base + layer.response * (size - base)) / size;
        let pts: Vec<Vec2> = flatten_layer(layer, tol / k.max(1e-6))
            .into_iter()
            .map(|p| (p - c.pivot) * k)
            .collect();
        let copies = symmetric(&pts, layer.symmetry);
        acc = combine(&acc, &copies, layer.role == LayerRole::Union);
    }
    let mut best: Option<(f64, Vec<Vec2>)> = None;
    let mut dropped = 0usize;
    for s in &acc {
        dropped += s.len().saturating_sub(1);
        let area = signed_area(&s[0]).abs();
        if best.as_ref().is_none_or(|b| area > b.0) {
            if best.is_some() {
                dropped += 1;
            }
            best = Some((area, s[0].clone()));
        } else {
            dropped += 1;
        }
    }
    let mut poly = best.map(|b| b.1).unwrap_or_default();
    if poly.len() >= 3 {
        let mut closed = poly.clone();
        closed.push(poly[0]);
        poly = crate::fit::simplify(&closed, tol * 0.5);
        if signed_area(&poly) < 0.0 {
            poly.reverse();
        }
    }
    (poly, dropped)
}

/// Contour d'un calque : segments droits ou courbes de Bézier cubiques,
/// congés aux coins entre deux segments droits.
pub fn flatten_layer(layer: &ShapeLayer, tol: f64) -> Vec<Vec2> {
    let n = layer.nodes.len();
    let curved = |i: usize| {
        let (a, b) = (&layer.nodes[i], &layer.nodes[(i + 1) % n]);
        a.handle_out.is_some() || b.handle_in.is_some()
    };
    let mut points = Vec::with_capacity(4 * n);
    let mut fillets = Vec::with_capacity(4 * n);
    for i in 0..n {
        let a = &layer.nodes[i];
        let straight = !curved(i) && !curved((i + n - 1) % n);
        points.push(a.at);
        fillets.push(if straight { a.fillet } else { 0.0 });
        if curved(i) {
            let b = &layer.nodes[(i + 1) % n];
            let c1 = a.at + a.handle_out.unwrap_or(Vec2::ZERO);
            let c2 = b.at + b.handle_in.unwrap_or(Vec2::ZERO);
            let span = a.at.distance(c1) + c1.distance(c2) + c2.distance(b.at);
            let k = ((span / tol.max(1e-6)).sqrt().ceil() as usize).clamp(4, 64);
            for j in 1..k {
                let t = j as f64 / k as f64;
                let u = 1.0 - t;
                points.push(
                    a.at * (u * u * u)
                        + c1 * (3.0 * u * u * t)
                        + c2 * (3.0 * u * t * t)
                        + b.at * (t * t * t),
                );
                fillets.push(0.0);
            }
        }
    }
    flatten(
        &Curve {
            points,
            closed: true,
            fillets,
        },
        tol,
    )
}

/// Copies d'un contour par symétrie autour de l'origine (le pivot).
fn symmetric(pts: &[Vec2], sym: Symmetry) -> Vec<Vec<Vec2>> {
    let map = |f: &dyn Fn(Vec2) -> Vec2| -> Vec<Vec2> {
        let mut v: Vec<Vec2> = pts.iter().map(|&p| f(p)).collect();
        if signed_area(&v) < 0.0 {
            v.reverse();
        }
        v
    };
    let mut out = vec![map(&|p| p)];
    match sym {
        Symmetry::None => {}
        Symmetry::Mirror {
            vertical,
            horizontal,
        } => {
            if vertical {
                out.push(map(&|p| Vec2::new(-p.x, p.y)));
            }
            if horizontal {
                out.push(map(&|p| Vec2::new(p.x, -p.y)));
            }
            if vertical && horizontal {
                out.push(map(&|p| Vec2::new(-p.x, -p.y)));
            }
        }
        Symmetry::Radial { count } => {
            for k in 1..count.max(1) {
                let a = TAU * k as f64 / count as f64;
                out.push(map(&|p| p.rotated(a)));
            }
        }
    }
    out
}

/// Forme dessinée depuis un contour importé (SVG, DXF) : le contour
/// extérieur en union, les contours intérieurs en soustraction, centrée sur
/// sa boîte et ramenée à une taille 1 (le plus grand côté).
pub fn shape_from_import(imp: &crate::import::Imported) -> CustomShape {
    let (mut lo, mut hi) = (
        Vec2::new(f64::INFINITY, f64::INFINITY),
        Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    for p in &imp.outer {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    let c = lo.lerp(hi, 0.5);
    let k = 1.0 / (hi.x - lo.x).max(hi.y - lo.y).max(1e-9);
    let layer = |pts: &[Vec2], role: LayerRole| {
        let mut closed: Vec<Vec2> = pts.iter().map(|&p| (p - c) * k).collect();
        closed.push(closed[0]);
        ShapeLayer {
            nodes: crate::fit::simplify(&closed, 0.001)
                .into_iter()
                .map(ShapeNode::at)
                .collect(),
            role,
            symmetry: Symmetry::None,
            response: 1.0,
        }
    };
    let mut layers = vec![layer(&imp.outer, LayerRole::Union)];
    layers.extend(
        imp.inner
            .iter()
            .filter(|i| i.len() >= 3)
            .map(|i| layer(i, LayerRole::Subtract)),
    );
    CustomShape {
        layers,
        pivot: Vec2::ZERO,
    }
}

/// Formes simples : âme + arrondi exacts.
fn primitive(
    kind: &ShapeKind,
    shape_size: f64,
    size: f64,
    angle: f64,
    center: Vec2,
    ellipse: &RefCell<Vec<f64>>,
) -> HoleGeometry {
    let rot = angle * DEG;
    let place = |v: Vec2| center + v.rotated(rot);
    // Congés et arrondis donnés à la taille de base : ils suivent la taille.
    let k = if shape_size > 0.0 {
        size / shape_size
    } else {
        1.0
    };
    match *kind {
        ShapeKind::Circle => {
            let r = size / 2.0;
            HoleGeometry {
                core: vec![center],
                round: r,
                bound: r,
                area: PI * r * r,
                curved: None,
            }
        }
        ShapeKind::Rectangle { aspect, corner } => {
            let (w, h) = (size, size * aspect);
            let rc = (corner * k).clamp(0.0, w.min(h) / 2.0);
            let (hx, hy) = (w / 2.0 - rc, h / 2.0 - rc);
            let core = degenerate(&[
                Vec2::new(-hx, -hy),
                Vec2::new(hx, -hy),
                Vec2::new(hx, hy),
                Vec2::new(-hx, hy),
            ]);
            HoleGeometry {
                core: core.into_iter().map(place).collect(),
                round: rc,
                bound: Vec2::new(hx, hy).length() + rc,
                area: w * h - (4.0 - PI) * rc * rc,
                curved: None,
            }
        }
        ShapeKind::Polygon { sides } => {
            let n = sides.max(3) as usize;
            let r = size / 2.0;
            let start = -PI / 2.0 + PI / n as f64;
            let core: Vec<Vec2> = (0..n)
                .map(|i| place(Vec2::from_angle(start + TAU * i as f64 / n as f64) * r))
                .collect();
            HoleGeometry {
                core,
                round: 0.0,
                bound: r,
                area: 0.5 * n as f64 * r * r * (TAU / n as f64).sin(),
                curved: None,
            }
        }
        ShapeKind::Star { points, inner } => {
            let n = points.max(3) as usize;
            let r = size / 2.0;
            let ri = r * inner;
            let core: Vec<Vec2> = (0..2 * n)
                .map(|i| {
                    let a = PI / 2.0 + PI * i as f64 / n as f64;
                    place(Vec2::from_angle(a) * if i % 2 == 0 { r } else { ri })
                })
                .collect();
            // 2n triangles (centre, sommet extérieur, sommet intérieur).
            let area = n as f64 * r * ri * (PI / n as f64).sin();
            HoleGeometry {
                core,
                round: 0.0,
                bound: r,
                area,
                curved: None,
            }
        }
        ShapeKind::Slot { aspect } => {
            let width = size * aspect;
            let half = (size - width).max(0.0) / 2.0;
            let core = degenerate(&[Vec2::new(-half, 0.0), Vec2::new(half, 0.0)]);
            let rr = width / 2.0;
            HoleGeometry {
                core: core.into_iter().map(place).collect(),
                round: rr,
                bound: half + rr,
                area: 2.0 * half * width + PI * rr * rr,
                curved: None,
            }
        }
        ShapeKind::BridgedRing {
            width,
            bridges,
            bridge,
        } => ring_pieces(width, bridges, bridge, size, rot, center)
            .into_iter()
            .next()
            .unwrap_or_else(|| polygon_geometry(&[], 0.0, rot, center)),
        ShapeKind::Diamond { aspect, corner } => {
            let (a, b) = (size / 2.0, size * aspect / 2.0);
            let poly = [
                Vec2::new(a, 0.0),
                Vec2::new(0.0, b),
                Vec2::new(-a, 0.0),
                Vec2::new(0.0, -b),
            ];
            filleted_geometry(&poly, corner * k, rot, center)
        }
        ShapeKind::Cross { arm, corner } => {
            filleted_geometry(&cross_polygon(size, arm), corner * k, rot, center)
        }
        ShapeKind::Chevron {
            opening,
            thickness,
            corner,
        } => filleted_geometry(
            &chevron_polygon(size, opening, thickness),
            corner * k,
            rot,
            center,
        ),
        ShapeKind::Ellipse { aspect } => {
            let (a, b) = (size / 2.0, size * aspect / 2.0);
            let n = ellipse_nodes(aspect, size, &mut ellipse.borrow_mut());
            let path = ellipse_arcs(a, b, n)
                .into_iter()
                .map(|v| Vertex {
                    p: place(v.p),
                    bulge: v.bulge,
                })
                .collect();
            HoleGeometry {
                bound: a.max(b),
                ..HoleGeometry::curved(path, 0.0, center)
            }
        }
        ShapeKind::Leaf { aspect, tip } => {
            // Lentille réduite des pointes, arrondie du rayon des pointes :
            // la largeur et la longueur restent celles demandées.
            let (a, b) = (size / 2.0, size * aspect / 2.0);
            let r = (tip * k).clamp(0.0, b);
            let (ac, bc) = ((a - r).max(0.0), (b - r).max(0.0));
            let path = if ac <= 1e-12 {
                vec![Vertex {
                    p: center,
                    bulge: 0.0,
                }]
            } else {
                // Arc d'une pointe à l'autre par le haut, puis par le bas :
                // flèche bc sur la demi-corde ac.
                let bulge = bc / ac;
                vec![
                    Vertex {
                        p: place(Vec2::new(ac, 0.0)),
                        bulge,
                    },
                    Vertex {
                        p: place(Vec2::new(-ac, 0.0)),
                        bulge,
                    },
                ]
            };
            HoleGeometry {
                bound: a.max(b),
                ..HoleGeometry::curved(path, r, center)
            }
        }
        // Une forme dessinée passe par `PreparedShape`.
        ShapeKind::Custom(_) => PreparedShape::new(&Shape {
            kind: kind.clone(),
            size: shape_size,
            rotation: 0.0,
            morph: None,
            ..Shape::default()
        })
        .geometry(size, angle, 0.0, center),
    }
}

/// Arcs d'un anneau à ponts (diamètre extérieur `size`, largeur
/// `size × width`, `bridges` ponts de `bridge` mm), tourné de `rot`
/// radians : un pont est centré en haut à 0°. Vide si les ponts ne
/// laissent rien de l'anneau.
fn ring_pieces(
    width: f64,
    bridges: u32,
    bridge: f64,
    size: f64,
    rot: f64,
    center: Vec2,
) -> Vec<HoleGeometry> {
    let Some((radius, half, gap)) = ring_layout(width, bridges, bridge, size) else {
        return Vec::new();
    };
    let n = bridges.max(1) as usize;
    let sweep = TAU / n as f64 - gap;
    (0..n)
        .map(|i| {
            let start = rot + PI / 2.0 + TAU * i as f64 / n as f64 + gap / 2.0;
            HoleGeometry::arc(center, radius, start, sweep, half)
        })
        .collect()
}

/// Rayon moyen, demi-largeur et angle d'un pont (entre les centres des
/// bouts ronds voisins) d'un anneau à ponts ; `None` si les ponts mangent
/// l'anneau. Les bouts ronds voisins sont à `bridge` mm l'un de l'autre.
pub fn ring_layout(width: f64, bridges: u32, bridge: f64, size: f64) -> Option<(f64, f64, f64)> {
    let half = size * width / 2.0;
    let radius = size / 2.0 - half;
    let n = bridges.max(1) as f64;
    let chord = bridge + 2.0 * half;
    if !(radius > 0.0 && half > 0.0) || chord >= 2.0 * radius {
        return None;
    }
    let gap = 2.0 * (chord / (2.0 * radius)).asin();
    (TAU / n - gap > 1e-9).then_some((radius, half, gap))
}

/// Pont le plus large que laisse un anneau à ponts de cette taille (mm).
pub fn ring_max_bridge(width: f64, bridges: u32, size: f64) -> f64 {
    let half = size * width / 2.0;
    let radius = size / 2.0 - half;
    2.0 * radius * (PI / bridges.max(1) as f64).sin() - 2.0 * half
}

/// Croix d'envergure `size`, bras de largeur `size × arm`.
fn cross_polygon(size: f64, arm: f64) -> Vec<Vec2> {
    let (s, t) = (size / 2.0, size * arm / 2.0);
    [
        (s, -t),
        (s, t),
        (t, t),
        (t, s),
        (-t, s),
        (-t, t),
        (-s, t),
        (-s, -t),
        (-t, -t),
        (-t, -s),
        (t, -s),
        (t, -t),
    ]
    .into_iter()
    .map(|(x, y)| Vec2::new(x, y))
    .collect()
}

/// Chevron pointé vers +X, centré sur sa boîte : envergure `size`, angle
/// `opening` (degrés) entre les bras, épaisseur `size × thickness`, dos
/// coupé perpendiculairement à la pointe.
pub fn chevron_polygon(size: f64, opening: f64, thickness: f64) -> Vec<Vec2> {
    let phi = (opening / 2.0).clamp(0.01, 89.99) * DEG;
    let (s, t) = (size / 2.0, size * thickness);
    // Pointe vers le haut (« ^ »), puis tournée de -90°.
    let h = s / phi.tan();
    let inner = (s - t / phi.cos()).max(0.0);
    let notch = h / 2.0 - (t / phi.sin()).min(h);
    [
        (0.0, h / 2.0),
        (-s, -h / 2.0),
        (-inner, -h / 2.0),
        (0.0, notch),
        (inner, -h / 2.0),
        (s, -h / 2.0),
    ]
    .into_iter()
    .map(|(x, y)| Vec2::new(y, -x))
    .collect()
}

/// Polygone (sens trigonométrique) aux coins saillants arrondis de `r`,
/// coins rentrants vifs : polygone réduit de `r` (onglets), arrondi de `r`.
/// Le congé est borné au plus grand que le polygone admet.
fn filleted_geometry(poly: &[Vec2], r: f64, rot: f64, center: Vec2) -> HoleGeometry {
    let r = r.clamp(0.0, fillet_limit(poly));
    let core: Vec<Vec2> = inset(poly, r)
        .into_iter()
        .map(|v| center + v.rotated(rot))
        .collect();
    let core = dedup_cyclic(core);
    let area = Contour::rounded(&core, r).area();
    let bound = core.iter().map(|v| v.distance(center)).fold(0.0, f64::max) + r;
    HoleGeometry {
        core,
        round: r,
        bound,
        area,
        curved: None,
    }
}

/// Angle de virage (signé, positif à gauche) en chaque sommet.
fn turns(poly: &[Vec2]) -> Vec<f64> {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let a = (poly[i] - poly[(i + n - 1) % n]).normalized();
            let b = (poly[(i + 1) % n] - poly[i]).normalized();
            a.cross(b).atan2(a.dot(b))
        })
        .collect()
}

/// Plus grand congé des coins saillants d'un polygone : celui qui réduit
/// un côté à rien (un coin saillant mange `r · tan(virage / 2)` de chaque
/// côté, un coin rentrant en rend autant).
pub fn fillet_limit(poly: &[Vec2]) -> f64 {
    let n = poly.len();
    let t = turns(poly);
    (0..n)
        .filter_map(|i| {
            let coef = (t[i] / 2.0).tan() + (t[(i + 1) % n] / 2.0).tan();
            (coef > 1e-12).then(|| poly[i].distance(poly[(i + 1) % n]) / coef)
        })
        .fold(f64::INFINITY, f64::min)
}

/// Polygone (sens trigonométrique) dont chaque côté recule de `r` vers
/// l'intérieur, sommets aux intersections des côtés reculés.
fn inset(poly: &[Vec2], r: f64) -> Vec<Vec2> {
    let n = poly.len();
    if r <= 0.0 {
        return poly.to_vec();
    }
    (0..n)
        .map(|i| {
            let n_in = (poly[i] - poly[(i + n - 1) % n]).normalized().right();
            let n_out = (poly[(i + 1) % n] - poly[i]).normalized().right();
            poly[i] - (n_in + n_out) * (r / (1.0 + n_in.dot(n_out)))
        })
        .collect()
}

/// Retire les sommets consécutifs confondus (le dernier compris).
fn dedup_cyclic(mut pts: Vec<Vec2>) -> Vec<Vec2> {
    pts.dedup_by(|a, b| a.distance(*b) < 1e-9);
    while pts.len() > 1 && pts[0].distance(*pts.last().unwrap()) < 1e-9 {
        pts.pop();
    }
    pts
}

/// Ellipse de demi-axes `a` (X) et `b` (Y) approchée par `8 n` arcs
/// tangents (biarcs entre `4 n` nœuds régulièrement espacés en paramètre,
/// sommets compris), sens trigonométrique, centrée sur l'origine.
fn ellipse_arcs(a: f64, b: f64, n: usize) -> Vec<Vertex> {
    let m = 4 * n;
    let node = |k: usize| {
        let t = TAU * k as f64 / m as f64;
        let (s, c) = t.sin_cos();
        (
            Vec2::new(a * c, b * s),
            Vec2::new(-a * s, b * c).normalized(),
        )
    };
    let mut out = Vec::with_capacity(2 * m);
    for k in 0..m {
        let ((p0, t0), (p1, t1)) = (node(k), node(k + 1));
        let (j, b0, b1) = biarc(p0, t0, p1, t1);
        out.push(Vertex { p: p0, bulge: b0 });
        out.push(Vertex { p: j, bulge: b1 });
    }
    out
}

/// Biarc de `p0` (tangente `t0`) à `p1` (tangente `t1`), branches de même
/// longueur de tangente : point de jonction et bulges des deux arcs.
fn biarc(p0: Vec2, t0: Vec2, p1: Vec2, t1: Vec2) -> (Vec2, f64, f64) {
    let v = p1 - p0;
    let t = t0 + t1;
    let den = 2.0 * (1.0 - t0.dot(t1));
    let d = if den.abs() < 1e-12 {
        v.dot(v) / (4.0 * v.dot(t1))
    } else {
        let vt = v.dot(t);
        (-vt + (vt * vt + den * v.dot(v)).sqrt()) / den
    };
    let j = (p0 + t0 * d + p1 - t1 * d) * 0.5;
    let c0 = j - p0;
    let c1 = p1 - j;
    let b0 = (t0.cross(c0).atan2(t0.dot(c0)) / 2.0).tan();
    let b1 = (c1.cross(t1).atan2(c1.dot(t1)) / 2.0).tan();
    (j, b0, b1)
}

/// Écart entre l'ellipse de largeur 1 (hauteur `aspect`) et ses `8 n` arcs,
/// mesuré sur le premier quart (symétrie).
fn ellipse_error(aspect: f64, n: usize) -> f64 {
    let (a, b) = (0.5, 0.5 * aspect);
    let arcs = ellipse_arcs(a, b, n);
    let m = 4 * n;
    let mut worst: f64 = 0.0;
    for k in 0..n {
        let (v0, v1) = (arcs[2 * k], arcs[2 * k + 1]);
        let p2 = arcs[(2 * k + 2) % (2 * m)].p;
        let e0 = Arc::from_bulge(v0.p, v1.p, v0.bulge);
        let e1 = Arc::from_bulge(v1.p, p2, v1.bulge);
        for j in 1..12 {
            let t = TAU * (k as f64 + j as f64 / 12.0) / m as f64;
            let q = Vec2::new(a * t.cos(), b * t.sin());
            worst = worst.max(dist_point_arc(q, &e0).min(dist_point_arc(q, &e1)));
        }
    }
    worst
}

/// Nœuds par quart d'ellipse pour rester à [`ELLIPSE_TOLERANCE`] de
/// l'ellipse vraie à la taille `size` (l'écart est proportionnel à la
/// taille). `levels` garde les écarts à la taille 1 déjà calculés.
fn ellipse_nodes(aspect: f64, size: f64, levels: &mut Vec<f64>) -> usize {
    for n in 1..=ELLIPSE_MAX_NODES {
        if levels.len() < n {
            levels.push(ellipse_error(aspect, n));
        }
        if levels[n - 1] * size <= ELLIPSE_TOLERANCE {
            return n;
        }
    }
    ELLIPSE_MAX_NODES
}

/// Retire les sommets confondus (rectangle réduit à un segment ou à un point).
fn degenerate(pts: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::with_capacity(pts.len());
    for &p in pts {
        if !out.iter().any(|q| q.distance(p) < 1e-9) {
            out.push(p);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(kind: ShapeKind) -> Shape {
        Shape {
            kind,
            size: 10.0,
            rotation: 0.0,
            morph: None,
            ..Shape::default()
        }
    }

    #[test]
    fn areas_match_contours() {
        let kinds = [
            ShapeKind::Circle,
            ShapeKind::Rectangle {
                aspect: 0.6,
                corner: 1.5,
            },
            ShapeKind::Polygon { sides: 6 },
            ShapeKind::Star {
                points: 5,
                inner: 0.45,
            },
            ShapeKind::Slot { aspect: 0.3 },
            ShapeKind::BridgedRing {
                width: 0.2,
                bridges: 4,
                bridge: 1.5,
            },
            ShapeKind::Diamond {
                aspect: 1.4,
                corner: 0.8,
            },
            ShapeKind::Cross {
                arm: 0.3,
                corner: 0.5,
            },
            ShapeKind::Chevron {
                opening: 90.0,
                thickness: 0.2,
                corner: 0.4,
            },
            ShapeKind::Ellipse { aspect: 0.6 },
            ShapeKind::Leaf {
                aspect: 0.5,
                tip: 0.5,
            },
        ];
        for k in kinds {
            let s = shape(k.clone());
            let h = hole_geometry(&s, 10.0, 17.0, Vec2::new(3.0, 4.0));
            let c = h.contour();
            assert!(
                (c.area() - h.area).abs() < 1e-9,
                "{k:?} : {} ≠ {}",
                c.area(),
                h.area
            );
        }
    }

    #[test]
    fn rectangle_with_full_corners_becomes_a_slot() {
        let s = shape(ShapeKind::Rectangle {
            aspect: 0.5,
            corner: 2.5,
        });
        let h = hole_geometry(&s, 10.0, 0.0, Vec2::ZERO);
        assert_eq!(h.core.len(), 2);
        assert_eq!(h.round, 2.5);
    }

    #[test]
    fn hexagon_has_flat_base() {
        let h = hole_geometry(
            &shape(ShapeKind::Polygon { sides: 6 }),
            10.0,
            0.0,
            Vec2::ZERO,
        );
        let min_y = h.core.iter().map(|p| p.y).fold(f64::INFINITY, f64::min);
        assert_eq!(
            h.core.iter().filter(|p| (p.y - min_y).abs() < 1e-9).count(),
            2
        );
    }

    fn layer(pts: &[(f64, f64)]) -> ShapeLayer {
        ShapeLayer {
            nodes: pts
                .iter()
                .map(|&(x, y)| ShapeNode::at(Vec2::new(x, y)))
                .collect(),
            ..ShapeLayer::default()
        }
    }

    fn custom(layers: Vec<ShapeLayer>) -> Shape {
        shape(ShapeKind::Custom(CustomShape {
            layers,
            pivot: Vec2::ZERO,
        }))
    }

    #[test]
    fn custom_square_and_filleted_circle() {
        let s = custom(vec![ShapeLayer::default()]);
        let h = hole_geometry(&s, 10.0, 30.0, Vec2::new(5.0, 5.0));
        assert!((h.area - 100.0).abs() < 1e-6, "{}", h.area);
        // Carré dont les congés valent la moitié du côté : un disque.
        let mut round = ShapeLayer::default();
        for n in &mut round.nodes {
            n.fillet = 0.5;
        }
        let h = hole_geometry(&custom(vec![round]), 10.0, 0.0, Vec2::ZERO);
        // Facettes à 0,004 mm près.
        assert!((h.area - PI * 25.0).abs() < 0.1, "{}", h.area);
    }

    #[test]
    fn subtract_mirror_and_radial_layers() {
        // Carré moins son quart haut droit : aire 0,75.
        let cut = ShapeLayer {
            role: LayerRole::Subtract,
            ..layer(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)])
        };
        let h = hole_geometry(
            &custom(vec![ShapeLayer::default(), cut]),
            10.0,
            0.0,
            Vec2::ZERO,
        );
        assert!((h.area - 75.0).abs() < 1e-6, "{}", h.area);
        // Demi-carré droit en miroir vertical : le carré entier.
        let half = ShapeLayer {
            symmetry: Symmetry::Mirror {
                vertical: true,
                horizontal: false,
            },
            ..layer(&[(0.0, -0.5), (0.5, -0.5), (0.5, 0.5), (0.0, 0.5)])
        };
        let h = hole_geometry(&custom(vec![half]), 10.0, 0.0, Vec2::ZERO);
        assert!((h.area - 100.0).abs() < 1e-6, "{}", h.area);
        // Barre 1 × 0,2 répétée 2 fois (90°) : croix d'aire 0,36.
        let bar = ShapeLayer {
            symmetry: Symmetry::Radial { count: 2 },
            ..layer(&[(-0.5, -0.1), (0.5, -0.1), (0.5, 0.1), (-0.5, 0.1)])
        };
        let h = hole_geometry(&custom(vec![bar]), 10.0, 0.0, Vec2::ZERO);
        assert!((h.area - 20.0).abs() < 1e-6, "{}", h.area);
        let bar4 = ShapeLayer {
            symmetry: Symmetry::Radial { count: 4 },
            ..layer(&[(-0.5, -0.1), (0.5, -0.1), (0.5, 0.1), (-0.5, 0.1)])
        };
        let h = hole_geometry(&custom(vec![bar4]), 10.0, 0.0, Vec2::ZERO);
        assert!((h.area - 36.0).abs() < 1e-6, "{}", h.area);
    }

    #[test]
    fn layer_response_and_bezier_nodes() {
        // Calque fixe (réponse 0) : sa taille ne suit pas le canal Taille.
        let fixed = ShapeLayer {
            response: 0.0,
            ..ShapeLayer::default()
        };
        let s = custom(vec![fixed]);
        let p = PreparedShape::new(&s);
        assert!((p.geometry(20.0, 0.0, 0.0, Vec2::ZERO).area - 100.0).abs() < 1e-6);
        // Cercle de Bézier (4 nœuds, poignées 0,5523 r) : aire π r² à 0,1 % près.
        let k = 0.5523 * 0.5;
        let n = |x: f64, y: f64, hx: f64, hy: f64| ShapeNode {
            handle_in: Some(Vec2::new(-hx, -hy)),
            handle_out: Some(Vec2::new(hx, hy)),
            ..ShapeNode::at(Vec2::new(x, y))
        };
        let circle = ShapeLayer {
            nodes: vec![
                n(0.5, 0.0, 0.0, k),
                n(0.0, 0.5, -k, 0.0),
                n(-0.5, 0.0, 0.0, -k),
                n(0.0, -0.5, k, 0.0),
            ],
            ..ShapeLayer::default()
        };
        let h = hole_geometry(&custom(vec![circle]), 10.0, 0.0, Vec2::ZERO);
        assert!((h.area / (PI * 25.0) - 1.0).abs() < 1e-3, "{}", h.area);
    }

    #[test]
    fn morph_goes_from_shape_to_target() {
        let s = Shape {
            morph: Some(Box::new(ShapeKind::Rectangle {
                aspect: 1.0,
                corner: 0.0,
            })),
            ..shape(ShapeKind::Circle)
        };
        let p = PreparedShape::new(&s);
        let a = p.geometry(10.0, 0.0, 0.0, Vec2::ZERO);
        assert_eq!(a.core.len(), 1);
        let b = p.geometry(10.0, 0.0, 1.0, Vec2::ZERO);
        assert!((b.area - 100.0).abs() < 1e-9);
        let m = p.geometry(10.0, 0.0, 0.5, Vec2::ZERO);
        assert!(
            m.area > a.area && m.area < b.area,
            "{} {} {}",
            a.area,
            m.area,
            b.area
        );
        assert_eq!(m.core.len(), MORPH_SAMPLES);
    }

    #[test]
    fn imported_outline_becomes_layers() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="10mm" viewBox="0 0 20 10"><path d="M0 0 H20 V10 H0 Z M5 3 H15 V7 H5 Z"/></svg>"#;
        let imp = crate::import::import_outline(svg).unwrap();
        let c = shape_from_import(&imp);
        assert_eq!(c.layers.len(), 2);
        assert_eq!(c.layers[1].role, LayerRole::Subtract);
        // 20 × 10 ramené à 1 × 0,5. Le contour intérieur laisserait un îlot
        // de matière dans la perforation : écarté, et compté.
        let s = custom(c.layers);
        let h = hole_geometry(&s, 10.0, 0.0, Vec2::ZERO);
        assert!((h.area - 50.0).abs() < 1e-6, "{}", h.area);
        assert_eq!(PreparedShape::new(&s).dropped_parts(), 1);
    }

    #[test]
    fn corner_scales_with_size() {
        let s = shape(ShapeKind::Rectangle {
            aspect: 1.0,
            corner: 2.0,
        });
        assert_eq!(hole_geometry(&s, 20.0, 0.0, Vec2::ZERO).round, 4.0);
    }

    fn ring(bridges: u32, bridge: f64) -> ShapeKind {
        ShapeKind::BridgedRing {
            width: 0.2,
            bridges,
            bridge,
        }
    }

    /// Contour bien orienté, sans recouvrement : aire de sa facettisation
    /// fine égale à l'aire exacte.
    fn assert_sound(h: &HoleGeometry) {
        let pts = h.contour().tessellated(0.0005);
        let a = signed_area(&pts);
        assert!(
            (a - h.area).abs() < 2e-3 * h.area.max(1.0),
            "{a} ≠ {}",
            h.area
        );
    }

    fn extent(h: &HoleGeometry) -> (f64, f64) {
        let pts = h.contour().tessellated(1e-5);
        let span = |f: fn(&Vec2) -> f64| {
            let (lo, hi) = pts
                .iter()
                .map(f)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| {
                    (l.min(v), h.max(v))
                });
            hi - lo
        };
        (span(|p| p.x), span(|p| p.y))
    }

    #[test]
    fn new_shapes_have_sound_contours() {
        let kinds = [
            ring(4, 1.5),
            ring(2, 0.8),
            ring(12, 0.5),
            ShapeKind::Diamond {
                aspect: 0.5,
                corner: 3.0,
            },
            ShapeKind::Cross {
                arm: 0.3,
                corner: 1.5,
            },
            ShapeKind::Cross {
                arm: 0.3,
                corner: 0.0,
            },
            ShapeKind::Chevron {
                opening: 60.0,
                thickness: 0.15,
                corner: 0.6,
            },
            ShapeKind::Chevron {
                opening: 150.0,
                thickness: 0.1,
                corner: 0.0,
            },
            ShapeKind::Ellipse { aspect: 0.3 },
            ShapeKind::Ellipse { aspect: 2.0 },
            ShapeKind::Leaf {
                aspect: 0.4,
                tip: 0.0,
            },
            ShapeKind::Leaf {
                aspect: 1.0,
                tip: 1.0,
            },
        ];
        for k in kinds {
            let p = PreparedShape::new(&shape(k.clone()));
            for g in p.pieces(10.0, 23.0, 0.0, Vec2::new(-4.0, 7.0)) {
                assert_sound(&g);
                let c = g.contour();
                assert!((c.area() - g.area).abs() < 1e-9, "{k:?}");
            }
        }
    }

    #[test]
    fn bridged_ring_gaps_equal_the_bridge() {
        // Anneau de 20 mm, 4 ponts de 1,5 mm : quatre arcs, et 1,5 mm entre
        // deux arcs voisins.
        let s = Shape {
            size: 20.0,
            ..shape(ring(4, 1.5))
        };
        let c = Vec2::new(10.0, 10.0);
        let arcs = PreparedShape::new(&s).pieces(20.0, 30.0, 0.0, c);
        assert_eq!(arcs.len(), 4);
        for (i, a) in arcs.iter().enumerate() {
            let b = &arcs[(i + 1) % 4];
            let gap = a.core_distance(b) - a.round - b.round;
            assert!((gap - 1.5).abs() < 1e-3, "{gap}");
            // Contour exact : deux arcs concentriques et deux demi-cercles.
            let Contour::Path(v) = a.contour() else {
                panic!()
            };
            assert_eq!(v.len(), 4);
            assert!(v.iter().all(|x| x.bulge != 0.0));
            assert_eq!(
                v.iter().filter(|x| (x.bulge - 1.0).abs() < 1e-12).count(),
                2
            );
            // Arcs opposés : séparés par le centre de l'anneau.
            let o = &arcs[(i + 2) % 4];
            let across = a.core_distance(o) - a.round - o.round;
            assert!(across > 10.0, "{across}");
        }
        // Largeur 4 mm, diamètre extérieur 20 mm.
        assert!((arcs[0].round - 2.0).abs() < 1e-12);
        assert!((arcs[0].bound - 10.0).abs() < 1e-12);
        // Ponts trop larges pour l'anneau : plus rien.
        let max = ring_max_bridge(0.2, 4, 20.0);
        assert!(ring_layout(0.2, 4, max - 1e-6, 20.0).is_some());
        assert!(ring_layout(0.2, 4, max + 1e-6, 20.0).is_none());
        assert!(PreparedShape::new(&shape(ring(4, 12.0)))
            .pieces(10.0, 0.0, 0.0, c)
            .is_empty());
    }

    #[test]
    fn ratio_two_gives_double_height() {
        for k in [
            ShapeKind::Diamond {
                aspect: 2.0,
                corner: 0.0,
            },
            ShapeKind::Ellipse { aspect: 2.0 },
        ] {
            let h = hole_geometry(&shape(k.clone()), 10.0, 0.0, Vec2::ZERO);
            let (w, ht) = extent(&h);
            assert!((w - 10.0).abs() < 1e-6, "{k:?} {w}");
            assert!((ht - 2.0 * w).abs() < 1e-6, "{k:?} {ht}");
        }
        // Losange à congés : les congés rognent les pointes, le losange vif
        // garde ses proportions (pointes à 5 et 10 mm du centre, réduites
        // de r (1 / sin(demi-angle) − 1)).
        let h = hole_geometry(
            &shape(ShapeKind::Diamond {
                aspect: 2.0,
                corner: 1.0,
            }),
            10.0,
            0.0,
            Vec2::ZERO,
        );
        let (w, ht) = extent(&h);
        let (ax, ay) = ((2.0f64).atan(), (0.5f64).atan());
        assert!(
            (w - 2.0 * (5.0 - (1.0 / ax.sin() - 1.0))).abs() < 1e-6,
            "{w}"
        );
        assert!(
            (ht - 2.0 * (10.0 - (1.0 / ay.sin() - 1.0))).abs() < 1e-6,
            "{ht}"
        );
    }

    #[test]
    fn ellipse_stays_close_to_the_true_ellipse() {
        for (aspect, size) in [(0.5, 10.0), (0.2, 40.0), (2.0, 150.0), (0.05, 30.0)] {
            let h = hole_geometry(&shape(ShapeKind::Ellipse { aspect }), size, 0.0, Vec2::ZERO);
            let (a, b) = (size / 2.0, size * aspect / 2.0);
            let Contour::Path(v) = h.contour() else {
                panic!()
            };
            let arcs: Vec<Arc> = (0..v.len())
                .map(|i| Arc::from_bulge(v[i].p, v[(i + 1) % v.len()].p, v[i].bulge))
                .collect();
            // Points de l'ellipse vraie contre les arcs.
            let mut worst: f64 = 0.0;
            for k in 0..4000 {
                let t = TAU * k as f64 / 4000.0;
                let q = Vec2::new(a * t.cos(), b * t.sin());
                let d = arcs
                    .iter()
                    .map(|e| dist_point_arc(q, e))
                    .fold(f64::INFINITY, f64::min);
                worst = worst.max(d);
            }
            assert!(
                worst <= ELLIPSE_TOLERANCE * 1.5,
                "{aspect} {size} : {worst}"
            );
            assert!(worst <= 0.01);
            // Aire de l'ellipse vraie, au périmètre × écart près.
            assert!((h.area - PI * a * b).abs() < 4.0 * (a + b) * 0.002);
        }
    }

    #[test]
    fn leaf_tips_are_rounded_to_the_requested_radius() {
        let s = shape(ShapeKind::Leaf {
            aspect: 0.4,
            tip: 0.6,
        });
        let h = hole_geometry(&s, 10.0, 0.0, Vec2::ZERO);
        let Contour::Path(v) = h.contour() else {
            panic!()
        };
        assert_eq!(v.len(), 4);
        let radii: Vec<f64> = (0..4)
            .map(|i| bulge_arc(v[i].p, v[(i + 1) % 4].p, v[i].bulge).1)
            .collect();
        // Côtés : arcs de la lentille de 10 × 4 mm (pointes vives) ; leur
        // rayon : (a'² + b'²) / 2b' + r, avec a' = 5 - r, b' = 2 - r.
        let (ac, bc) = (5.0 - 0.6, 2.0 - 0.6);
        let side = (ac * ac + bc * bc) / (2.0 * bc) + 0.6;
        assert_eq!(radii.iter().filter(|r| (*r - 0.6).abs() < 1e-9).count(), 2);
        assert_eq!(radii.iter().filter(|r| (*r - side).abs() < 1e-9).count(), 2);
        let (w, ht) = extent(&h);
        assert!(
            (w - 10.0).abs() < 1e-6 && (ht - 4.0).abs() < 1e-6,
            "{w} {ht}"
        );
        // Pointes aussi rondes que la feuille est large : une fente.
        let slot = hole_geometry(
            &shape(ShapeKind::Leaf {
                aspect: 0.4,
                tip: 5.0,
            }),
            10.0,
            0.0,
            Vec2::ZERO,
        );
        let want = hole_geometry(
            &shape(ShapeKind::Slot { aspect: 0.4 }),
            10.0,
            0.0,
            Vec2::ZERO,
        );
        assert!((slot.area - want.area).abs() < 1e-9);
    }

    #[test]
    fn cross_and_chevron_keep_inner_corners_sharp() {
        // Croix 10 mm, bras 3 mm : aire 2 × 10 × 3 − 3², moins (4 − π) r²
        // à chacun des 8 coins extérieurs.
        let h = hole_geometry(
            &shape(ShapeKind::Cross {
                arm: 0.3,
                corner: 1.0,
            }),
            10.0,
            0.0,
            Vec2::ZERO,
        );
        let want = 2.0 * 10.0 * 3.0 - 9.0 - 8.0 * (1.0 - PI / 4.0);
        assert!((h.area - want).abs() < 1e-9, "{}", h.area);
        let (w, ht) = extent(&h);
        assert!((w - 10.0).abs() < 1e-6 && (ht - 10.0).abs() < 1e-6);
        // Coin rentrant (1,5 ; 1,5) : sur le contour.
        let Contour::Path(v) = h.contour() else {
            panic!()
        };
        assert!(v.iter().any(|x| x.p.distance(Vec2::new(1.5, 1.5)) < 1e-9));
        // Congé au plus grand : bras ronds (deux fentes croisées).
        let full = hole_geometry(
            &shape(ShapeKind::Cross {
                arm: 0.3,
                corner: 9.0,
            }),
            10.0,
            0.0,
            Vec2::ZERO,
        );
        assert!((full.round - 1.5).abs() < 1e-9, "{}", full.round);
        assert_sound(&full);
        // Chevron 90°, envergure 10 mm, bras de 1 mm, pointé vers +X.
        let c = hole_geometry(
            &shape(ShapeKind::Chevron {
                opening: 90.0,
                thickness: 0.1,
                corner: 0.0,
            }),
            10.0,
            0.0,
            Vec2::ZERO,
        );
        let (w, ht) = extent(&c);
        assert!(
            (ht - 10.0).abs() < 1e-6 && (w - 5.0).abs() < 1e-6,
            "{w} {ht}"
        );
        let tip = c.core.iter().map(|p| p.x).fold(f64::NEG_INFINITY, f64::max);
        assert!((tip - 2.5).abs() < 1e-9);
        // Triangle extérieur (base 10, hauteur 5) moins l'encoche (triangle
        // semblable, réduit de l'épaisseur / sin 45°).
        let inner = 5.0 - 2f64.sqrt();
        let want = 25.0 - inner * inner;
        assert!((c.area - want).abs() < 1e-9, "{} {want}", c.area);
    }
}
