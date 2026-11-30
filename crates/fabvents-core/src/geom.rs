//! Géométrie plane de base : vecteur 2D en millimètres, distances, aires.
//!
//! Repère du moteur : Y vers le haut (convention CAO), angles en degrés dans
//! le projet, en radians dans les calculs.

use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};
use std::ops::{Add, AddAssign, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };

    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// Vecteur unitaire d'angle `a` (radians).
    pub fn from_angle(a: f64) -> Self {
        Self::new(a.cos(), a.sin())
    }

    pub fn dot(self, o: Vec2) -> f64 {
        self.x * o.x + self.y * o.y
    }

    /// Produit vectoriel (composante Z) : positif si `o` est à gauche de `self`.
    pub fn cross(self, o: Vec2) -> f64 {
        self.x * o.y - self.y * o.x
    }

    pub fn length(self) -> f64 {
        self.x.hypot(self.y)
    }

    pub fn length_sq(self) -> f64 {
        self.dot(self)
    }

    pub fn distance(self, o: Vec2) -> f64 {
        (self - o).length()
    }

    pub fn normalized(self) -> Vec2 {
        let l = self.length();
        if l > 0.0 {
            self * (1.0 / l)
        } else {
            Vec2::ZERO
        }
    }

    /// Rotation de `a` radians autour de l'origine (sens trigonométrique).
    pub fn rotated(self, a: f64) -> Vec2 {
        let (s, c) = a.sin_cos();
        Vec2::new(self.x * c - self.y * s, self.x * s + self.y * c)
    }

    /// Normale à droite (rotation de -90°) : normale extérieure d'une arête
    /// d'un contour parcouru dans le sens trigonométrique.
    pub fn right(self) -> Vec2 {
        Vec2::new(self.y, -self.x)
    }

    /// Normale à gauche (rotation de +90°).
    pub fn left(self) -> Vec2 {
        Vec2::new(-self.y, self.x)
    }

    pub fn angle(self) -> f64 {
        self.y.atan2(self.x)
    }

    pub fn lerp(self, o: Vec2, t: f64) -> Vec2 {
        self + (o - self) * t
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
}

impl AddAssign for Vec2 {
    fn add_assign(&mut self, o: Vec2) {
        self.x += o.x;
        self.y += o.y;
    }
}

impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f64> for Vec2 {
    type Output = Vec2;
    fn mul(self, k: f64) -> Vec2 {
        Vec2::new(self.x * k, self.y * k)
    }
}

impl Neg for Vec2 {
    type Output = Vec2;
    fn neg(self) -> Vec2 {
        Vec2::new(-self.x, -self.y)
    }
}

/// Aire algébrique (formule du lacet) : positive si le contour tourne dans le
/// sens trigonométrique.
pub fn signed_area(pts: &[Vec2]) -> f64 {
    let n = pts.len();
    if n < 3 {
        return 0.0;
    }
    let mut s = 0.0;
    for i in 0..n {
        s += pts[i].cross(pts[(i + 1) % n]);
    }
    0.5 * s
}

/// Distance d'un point au segment `[a, b]` (un segment nul est un point).
pub fn dist_point_segment(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    let ab = b - a;
    let l2 = ab.length_sq();
    if l2 <= 1e-24 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn orient(a: Vec2, b: Vec2, c: Vec2) -> f64 {
    (b - a).cross(c - a)
}

/// Vrai si les segments `[a, b]` et `[c, d]` se coupent ou se touchent.
pub fn segments_intersect(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let d1 = orient(c, d, a);
    let d2 = orient(c, d, b);
    let d3 = orient(a, b, c);
    let d4 = orient(a, b, d);
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
    {
        return true;
    }
    let on = |p: Vec2, q: Vec2, r: Vec2, o: f64| {
        o == 0.0
            && r.x >= p.x.min(q.x)
            && r.x <= p.x.max(q.x)
            && r.y >= p.y.min(q.y)
            && r.y <= p.y.max(q.y)
    };
    on(c, d, a, d1) || on(c, d, b, d2) || on(a, b, c, d3) || on(a, b, d, d4)
}

/// Distance entre deux segments (nulle s'ils se coupent).
pub fn dist_segment_segment(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> f64 {
    if segments_intersect(a, b, c, d) {
        return 0.0;
    }
    dist_point_segment(a, c, d)
        .min(dist_point_segment(b, c, d))
        .min(dist_point_segment(c, a, b))
        .min(dist_point_segment(d, a, b))
}

/// Point dans un polygone (règle pair-impair).
pub fn point_in_polygon(p: Vec2, poly: &[Vec2]) -> bool {
    let n = poly.len();
    if n < 3 {
        return false;
    }
    let mut inside = false;
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Segments d'une « âme » de trou : un point, un segment ou un contour fermé.
pub fn core_segments(core: &[Vec2]) -> Vec<(Vec2, Vec2)> {
    match core.len() {
        0 => Vec::new(),
        1 => vec![(core[0], core[0])],
        2 => vec![(core[0], core[1])],
        n => (0..n).map(|i| (core[i], core[(i + 1) % n])).collect(),
    }
}

/// Distance entre deux âmes (point, segment ou polygone fermé). Nulle si
/// elles se coupent ou si l'une contient l'autre.
pub fn core_distance(a: &[Vec2], b: &[Vec2]) -> f64 {
    if (a.len() >= 3 && point_in_polygon(b[0], a)) || (b.len() >= 3 && point_in_polygon(a[0], b)) {
        return 0.0;
    }
    let sa = core_segments(a);
    let sb = core_segments(b);
    let mut best = f64::INFINITY;
    for &(p, q) in &sa {
        for &(r, s) in &sb {
            best = best.min(dist_segment_segment(p, q, r, s));
            if best == 0.0 {
                return 0.0;
            }
        }
    }
    best
}

/// Distance entre deux âmes si elle est inférieure à `limit`, sinon
/// `f64::INFINITY`. Pour les âmes à nombreux sommets (formes dessinées,
/// morphing, rubans) : borne supérieure par les sommets qui se font face,
/// puis seuls les segments à moins de cette borne de la boîte de l'autre
/// âme sont comparés. Résultat exact.
pub fn core_distance_within(a: &[Vec2], b: &[Vec2], limit: f64) -> f64 {
    if a.len() * b.len() <= 256 {
        let d = core_distance(a, b);
        return if d < limit { d } else { f64::INFINITY };
    }
    if (a.len() >= 3 && point_in_polygon(b[0], a)) || (b.len() >= 3 && point_in_polygon(a[0], b)) {
        return 0.0;
    }
    let center = |v: &[Vec2]| v.iter().fold(Vec2::ZERO, |s, &p| s + p) * (1.0 / v.len() as f64);
    let dir = (center(b) - center(a)).normalized();
    // Borne supérieure : sommets les plus avancés l'un vers l'autre.
    let front = |v: &[Vec2], sign: f64| {
        let mut idx: Vec<usize> = (0..v.len()).collect();
        idx.sort_by(|&i, &j| (sign * v[j].dot(dir)).total_cmp(&(sign * v[i].dot(dir))));
        idx.truncate(8);
        idx
    };
    let (fa, fb) = (front(a, 1.0), front(b, -1.0));
    let mut ub = limit;
    for &i in &fa {
        for &j in &fb {
            ub = ub.min(a[i].distance(b[j]));
        }
    }
    let bbox = |v: &[Vec2]| {
        let mut lo = Vec2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in v {
            lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
        }
        (lo, hi)
    };
    let near = |(p, q): (Vec2, Vec2), (lo, hi): (Vec2, Vec2)| {
        let dx = (lo.x - p.x.max(q.x)).max(p.x.min(q.x) - hi.x).max(0.0);
        let dy = (lo.y - p.y.max(q.y)).max(p.y.min(q.y) - hi.y).max(0.0);
        dx * dx + dy * dy <= ub * ub
    };
    let (ba, bb) = (bbox(a), bbox(b));
    let sa: Vec<(Vec2, Vec2)> = core_segments(a)
        .into_iter()
        .filter(|&s| near(s, bb))
        .collect();
    let sb: Vec<(Vec2, Vec2)> = core_segments(b)
        .into_iter()
        .filter(|&s| near(s, ba))
        .collect();
    let mut best = segments_min_distance(&sa, &sb, ub);
    best = best.min(ub);
    if best < limit {
        best
    } else {
        f64::INFINITY
    }
}

/// Plus petite distance entre deux listes de segments, cherchée jusqu'à
/// `limit` : comparaison directe, ou grille de segments si les paires sont
/// nombreuses (longs rubans).
fn segments_min_distance(sa: &[(Vec2, Vec2)], sb: &[(Vec2, Vec2)], limit: f64) -> f64 {
    let mut best = f64::INFINITY;
    if sa.len() * sb.len() <= 20_000 {
        for &(p, q) in sa {
            for &(r, t) in sb {
                best = best.min(dist_segment_segment(p, q, r, t));
                if best == 0.0 {
                    return 0.0;
                }
            }
        }
        return best;
    }
    let cell = limit.max(0.5);
    let key = |x: f64, y: f64| ((x / cell).floor() as i64, (y / cell).floor() as i64);
    let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> =
        std::collections::HashMap::new();
    for (k, &(p, q)) in sb.iter().enumerate() {
        let (x0, y0) = key(p.x.min(q.x) - limit, p.y.min(q.y) - limit);
        let (x1, y1) = key(p.x.max(q.x) + limit, p.y.max(q.y) + limit);
        for gx in x0..=x1 {
            for gy in y0..=y1 {
                grid.entry((gx, gy)).or_default().push(k);
            }
        }
    }
    let mut seen = Vec::new();
    for &(p, q) in sa {
        let (x0, y0) = key(p.x.min(q.x), p.y.min(q.y));
        let (x1, y1) = key(p.x.max(q.x), p.y.max(q.y));
        seen.clear();
        for gx in x0..=x1 {
            for gy in y0..=y1 {
                if let Some(v) = grid.get(&(gx, gy)) {
                    seen.extend_from_slice(v);
                }
            }
        }
        seen.sort_unstable();
        seen.dedup();
        for &k in &seen {
            let (r, t) = sb[k];
            best = best.min(dist_segment_segment(p, q, r, t));
            if best == 0.0 {
                return 0.0;
            }
        }
    }
    best
}

/// Angle d'un arc de « bulge » DXF : `bulge = tan(angle / 4)`, positif dans le
/// sens trigonométrique.
pub fn bulge_angle(bulge: f64) -> f64 {
    4.0 * bulge.atan()
}

/// Centre et rayon de l'arc qui va de `p` à `q` avec le bulge donné.
pub fn bulge_arc(p: Vec2, q: Vec2, bulge: f64) -> (Vec2, f64) {
    let chord = q - p;
    let c = chord.length();
    let theta = bulge_angle(bulge);
    let r = c / (2.0 * (theta / 2.0).sin().abs());
    let m = p.lerp(q, 0.5);
    // Flèche de l'arc ; le centre est à gauche de la corde pour un arc
    // trigonométrique, à droite pour un arc horaire.
    let s = bulge.abs() * c / 2.0;
    let side = if bulge > 0.0 {
        chord.left()
    } else {
        chord.right()
    };
    (m + side.normalized() * (r - s), r)
}

/// Nombre de segments pour approcher un arc de rayon `r` et d'angle `theta`
/// avec une flèche maximale `tol`.
pub fn arc_segments(r: f64, theta: f64, tol: f64, max: usize) -> usize {
    if r <= tol {
        return 1;
    }
    let step = 2.0 * (1.0 - tol / r).clamp(-1.0, 1.0).acos();
    if step <= 0.0 {
        return max;
    }
    ((theta.abs() / step).ceil() as usize).clamp(1, max)
}

/// Ramène un angle (radians) dans `[0, 2π)`.
pub fn wrap_tau(a: f64) -> f64 {
    let r = a.rem_euclid(TAU);
    if r.is_finite() {
        r
    } else {
        0.0
    }
}

/// Arc de cercle parcouru dans le sens trigonométrique, de `start` (angle,
/// radians) sur `sweep` (dans `(0, 2π)`), avec ses extrémités.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    pub center: Vec2,
    pub radius: f64,
    pub start: f64,
    pub sweep: f64,
}

impl Arc {
    /// Arc de « bulge » DXF de `p` à `q` (bulge non nul), ramené au sens
    /// trigonométrique.
    pub fn from_bulge(p: Vec2, q: Vec2, bulge: f64) -> Arc {
        let (center, radius) = bulge_arc(p, q, bulge);
        let from = if bulge > 0.0 { p } else { q };
        Arc {
            center,
            radius,
            start: (from - center).angle(),
            sweep: bulge_angle(bulge).abs(),
        }
    }

    pub fn point(&self, a: f64) -> Vec2 {
        self.center + Vec2::from_angle(a) * self.radius
    }

    pub fn ends(&self) -> [Vec2; 2] {
        [self.point(self.start), self.point(self.start + self.sweep)]
    }

    /// Vrai si la direction d'angle `a` (radians) passe par l'arc.
    pub fn spans(&self, a: f64) -> bool {
        wrap_tau(a - self.start) <= self.sweep + 1e-12
    }

    fn spans_point(&self, p: Vec2) -> bool {
        self.spans((p - self.center).angle())
    }
}

/// Distance d'un point à un arc.
pub fn dist_point_arc(p: Vec2, arc: &Arc) -> f64 {
    let d = p - arc.center;
    let l = d.length();
    if l > 1e-15 && arc.spans(d.angle()) {
        return (l - arc.radius).abs();
    }
    let [a, b] = arc.ends();
    p.distance(a).min(p.distance(b))
}

/// Vrai si le segment `[a, b]` coupe ou touche l'arc.
fn segment_meets_arc(a: Vec2, b: Vec2, arc: &Arc) -> bool {
    let d = b - a;
    let f = a - arc.center;
    let qa = d.dot(d);
    if qa <= 1e-24 {
        return false;
    }
    let qb = 2.0 * f.dot(d);
    let qc = f.dot(f) - arc.radius * arc.radius;
    let disc = qb * qb - 4.0 * qa * qc;
    if disc < 0.0 {
        return false;
    }
    let s = disc.sqrt();
    [(-qb - s) / (2.0 * qa), (-qb + s) / (2.0 * qa)]
        .into_iter()
        .any(|t| (0.0..=1.0).contains(&t) && arc.spans_point(a + d * t))
}

/// Distance entre le segment `[a, b]` et un arc (nulle s'ils se coupent) :
/// extrémités contre l'autre pièce, et paire de points intérieurs sur la
/// perpendiculaire au segment qui passe par le centre de l'arc.
pub fn dist_segment_arc(a: Vec2, b: Vec2, arc: &Arc) -> f64 {
    if segment_meets_arc(a, b, arc) {
        return 0.0;
    }
    let [p, q] = arc.ends();
    let mut best = dist_point_arc(a, arc)
        .min(dist_point_arc(b, arc))
        .min(dist_point_segment(p, a, b))
        .min(dist_point_segment(q, a, b));
    let ab = b - a;
    let l2 = ab.length_sq();
    if l2 > 1e-24 {
        let t = (arc.center - a).dot(ab) / l2;
        if (0.0..=1.0).contains(&t) {
            let foot = a + ab * t;
            let n = foot - arc.center;
            let l = n.length();
            if l > 1e-15 && arc.spans(n.angle()) {
                best = best.min((l - arc.radius).abs());
            }
        }
    }
    best
}

/// Vrai si deux arcs se coupent ou se touchent.
fn arcs_meet(a: &Arc, b: &Arc) -> bool {
    let d = b.center - a.center;
    let l = d.length();
    if l < 1e-12 {
        // Même centre : même cercle, et des angles communs.
        return (a.radius - b.radius).abs() < 1e-12
            && (a.spans(b.start)
                || a.spans(b.start + b.sweep)
                || b.spans(a.start)
                || b.spans(a.start + a.sweep));
    }
    if l > a.radius + b.radius || l < (a.radius - b.radius).abs() {
        return false;
    }
    let u = d * (1.0 / l);
    let x = (a.radius * a.radius - b.radius * b.radius + l * l) / (2.0 * l);
    let h = (a.radius * a.radius - x * x).max(0.0).sqrt();
    let m = a.center + u * x;
    [m + u.left() * h, m - u.left() * h]
        .into_iter()
        .any(|p| a.spans_point(p) && b.spans_point(p))
}

/// Distance entre deux arcs (nulle s'ils se coupent) : extrémités contre
/// l'autre arc, et paires de points intérieurs sur la droite des centres.
pub fn dist_arc_arc(a: &Arc, b: &Arc) -> f64 {
    if arcs_meet(a, b) {
        return 0.0;
    }
    let mut best = f64::INFINITY;
    for p in a.ends() {
        best = best.min(dist_point_arc(p, b));
    }
    for p in b.ends() {
        best = best.min(dist_point_arc(p, a));
    }
    let d = b.center - a.center;
    let l = d.length();
    if l < 1e-12 {
        // Concentriques : écart des rayons là où les arcs se font face.
        if a.spans(b.start) || b.spans(a.start) {
            best = best.min((a.radius - b.radius).abs());
        }
        return best;
    }
    let u = d * (1.0 / l);
    for sa in [1.0, -1.0] {
        let pa = a.center + u * (sa * a.radius);
        if !a.spans_point(pa) {
            continue;
        }
        for sb in [1.0, -1.0] {
            let pb = b.center + u * (sb * b.radius);
            if b.spans_point(pb) {
                best = best.min(pa.distance(pb));
            }
        }
    }
    best
}

/// Pièce du bord d'une âme courbe : segment ou arc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    Segment(Vec2, Vec2),
    Arc(Arc),
}

impl Edge {
    /// Cercle englobant (centre, rayon).
    fn bounds(&self) -> (Vec2, f64) {
        match *self {
            Edge::Segment(a, b) => (a.lerp(b, 0.5), a.distance(b) / 2.0),
            Edge::Arc(arc) => {
                if arc.sweep >= std::f64::consts::PI {
                    (arc.center, arc.radius)
                } else {
                    let [p, q] = arc.ends();
                    (p.lerp(q, 0.5), p.distance(q) / 2.0)
                }
            }
        }
    }

    fn start(&self) -> Vec2 {
        match *self {
            Edge::Segment(a, _) => a,
            Edge::Arc(arc) => arc.ends()[0],
        }
    }

    pub fn distance(&self, o: &Edge) -> f64 {
        match (self, o) {
            (Edge::Segment(a, b), Edge::Segment(c, d)) => dist_segment_segment(*a, *b, *c, *d),
            (Edge::Segment(a, b), Edge::Arc(arc)) | (Edge::Arc(arc), Edge::Segment(a, b)) => {
                dist_segment_arc(*a, *b, arc)
            }
            (Edge::Arc(x), Edge::Arc(y)) => dist_arc_arc(x, y),
        }
    }
}

/// Plus petite distance entre deux bords faits de segments et d'arcs,
/// exacte : borne par les extrémités, puis seules les paires dont les
/// cercles englobants sont assez proches sont comparées.
pub fn edges_distance(a: &[Edge], b: &[Edge]) -> f64 {
    let mut best = f64::INFINITY;
    for x in a {
        for y in b {
            best = best.min(x.start().distance(y.start()));
        }
    }
    let bb: Vec<(Vec2, f64)> = b.iter().map(Edge::bounds).collect();
    for x in a {
        let (cx, rx) = x.bounds();
        for (y, &(cy, ry)) in b.iter().zip(&bb) {
            if cx.distance(cy) - rx - ry >= best {
                continue;
            }
            best = best.min(x.distance(y));
            if best == 0.0 {
                return 0.0;
            }
        }
    }
    best
}

pub const DEG: f64 = PI / 180.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_orientation() {
        let sq = [
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 0.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(0.0, 2.0),
        ];
        assert!((signed_area(&sq) - 4.0).abs() < 1e-12);
        let mut cw = sq;
        cw.reverse();
        assert!((signed_area(&cw) + 4.0).abs() < 1e-12);
    }

    #[test]
    fn segment_distances() {
        let d = dist_segment_segment(
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(0.0, 2.0),
            Vec2::new(1.0, 2.0),
        );
        assert!((d - 2.0).abs() < 1e-12);
        let x = dist_segment_segment(
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
            Vec2::new(1.0, 0.0),
        );
        assert_eq!(x, 0.0);
    }

    #[test]
    fn containment_counts_as_contact() {
        let big = [
            Vec2::new(-5.0, -5.0),
            Vec2::new(5.0, -5.0),
            Vec2::new(5.0, 5.0),
            Vec2::new(-5.0, 5.0),
        ];
        assert_eq!(core_distance(&big, &[Vec2::ZERO]), 0.0);
    }

    #[test]
    fn semicircle_bulge() {
        let (c, r) = bulge_arc(Vec2::new(-1.0, 1.0), Vec2::new(-1.0, -1.0), 1.0);
        assert!((r - 1.0).abs() < 1e-12);
        assert!(c.distance(Vec2::new(-1.0, 0.0)) < 1e-12);
        let (c2, r2) = bulge_arc(Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0), (PI / 8.0).tan());
        assert!((r2 - 1.0).abs() < 1e-9);
        assert!(c2.length() < 1e-9);
    }

    /// Distance par échantillonnage fin (contrôle des distances exactes).
    fn brute(a: &Edge, b: &Edge) -> f64 {
        let pts = |e: &Edge| -> Vec<Vec2> {
            (0..=2000)
                .map(|k| {
                    let t = k as f64 / 2000.0;
                    match *e {
                        Edge::Segment(p, q) => p.lerp(q, t),
                        Edge::Arc(arc) => arc.point(arc.start + arc.sweep * t),
                    }
                })
                .collect()
        };
        let (pa, pb) = (pts(a), pts(b));
        let mut best = f64::INFINITY;
        for p in &pa {
            for q in &pb {
                best = best.min(p.distance(*q));
            }
        }
        best
    }

    #[test]
    fn arc_distances_are_exact() {
        let arc = |cx: f64, cy: f64, r: f64, s: f64, w: f64| {
            Edge::Arc(Arc {
                center: Vec2::new(cx, cy),
                radius: r,
                start: s,
                sweep: w,
            })
        };
        let seg =
            |a: (f64, f64), b: (f64, f64)| Edge::Segment(Vec2::new(a.0, a.1), Vec2::new(b.0, b.1));
        let cases = [
            (arc(0.0, 0.0, 5.0, 0.3, 2.0), seg((7.0, -3.0), (8.0, 6.0))),
            (arc(0.0, 0.0, 5.0, 0.3, 2.0), seg((0.0, 0.0), (1.0, 1.0))),
            (arc(0.0, 0.0, 5.0, 0.3, 2.0), seg((-9.0, 2.0), (9.0, 2.5))),
            (arc(0.0, 0.0, 5.0, 0.3, 2.0), arc(12.0, 1.0, 4.0, 2.0, 2.5)),
            (arc(0.0, 0.0, 5.0, 0.3, 2.0), arc(0.0, 0.0, 3.0, 1.0, 0.5)),
            (arc(0.0, 0.0, 5.0, 0.3, 2.0), arc(0.0, 0.0, 5.0, 2.5, 1.0)),
            (arc(0.0, 0.0, 5.0, 4.0, 4.0), arc(3.0, 0.0, 1.0, 0.0, 6.0)),
            (arc(0.0, 0.0, 5.0, 0.0, 1.0), arc(9.0, 0.0, 5.0, 2.0, 2.5)),
        ];
        for (a, b) in cases {
            let d = a.distance(&b);
            let want = brute(&a, &b);
            // L'échantillonnage surestime, d'au plus un pas.
            assert!(
                d <= want + 1e-9 && want - d < 0.02,
                "{a:?} {b:?} : {d} ≠ {want}"
            );
            assert!((edges_distance(&[a], &[b]) - d).abs() < 1e-12);
        }
        // Arcs qui se coupent.
        assert_eq!(
            arc(0.0, 0.0, 5.0, 0.0, 3.0).distance(&arc(5.0, 0.0, 5.0, 0.0, 6.0)),
            0.0
        );
        // Bulge : arc horaire ramené au sens trigonométrique.
        let a = Arc::from_bulge(Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0), -(PI / 8.0).tan());
        assert!(a.center.length() < 1e-12 && (a.sweep - PI / 2.0).abs() < 1e-12);
        assert!(a.spans(PI / 4.0) && !a.spans(PI));
    }
}
