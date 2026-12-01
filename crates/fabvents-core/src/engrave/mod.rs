//! Couche de gravure (ADR-0021) : des calques de traits fins gravés sur la
//! plaque (fraise en V, laser en gravure vectorielle, stylo de traceur).
//!
//! Un calque passe par quatre étapes, chacune dans son module :
//!
//! ```text
//! générateur (generate)  polylignes fines couvrant la boîte du masque
//!   ─► région permise (region)  masque ∩ plaque réduite de la marge,
//!                               privé des perforations, trous de fixation
//!                               et zones réservées élargis de la garde
//!   ─► découpe (clip)          morceaux de polylignes dans la région
//!   ─► simplification          Ramer-Douglas-Peucker à la tolérance
//! ```
//!
//! puis les traits de tous les calques visibles sont ordonnés (`order`) pour
//! limiter les déplacements à vide, et mesurés (longueurs, temps estimé).
//! Le pipeline garde chaque calque en cache : un changement de gravure ne
//! recalcule ni les perforations, ni les autres calques.

pub mod clip;
pub mod generate;
pub mod near;
pub mod order;
pub mod presets;
pub mod region;

use crate::contour::Contour;
use crate::geom::Vec2;
use crate::issue::Issue;
use crate::project::{
    EngraveLayer, EngraveMask, Engraving, Generator, HobnailCell, Plate, SpiralKind, Trochoid,
};
use crate::region::Region;
use serde::Serialize;

/// Flèche des contours des masques et des obstacles (mm). Les obstacles
/// sont élargis d'autant : un trait ne passe jamais plus près que la garde.
pub const TOL: f64 = 0.002;

/// Nombre maximal de points échantillonnés pour un calque.
pub const MAX_POINTS: usize = 4_000_000;

/// Tolérance de simplification minimale (mm).
pub const MIN_TOLERANCE: f64 = 0.0001;

/// Dents au plus de l'anneau et de la roue d'un spirographe.
pub const MAX_TEETH: f64 = 1000.0;

/// Polyligne ouverte ou fermée (le dernier point d'une polyligne fermée
/// n'est pas répété), en mm.
#[derive(Clone, Debug, PartialEq)]
pub struct Polyline {
    pub points: Vec<Vec2>,
    pub closed: bool,
}

impl Polyline {
    pub fn open(points: Vec<Vec2>) -> Self {
        Self {
            points,
            closed: false,
        }
    }

    /// Longueur parcourue (segment de fermeture compris).
    pub fn length(&self) -> f64 {
        path_length(&self.points, self.closed)
    }
}

pub(crate) fn path_length(pts: &[Vec2], closed: bool) -> f64 {
    let mut l: f64 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    if closed && pts.len() > 2 {
        l += pts[pts.len() - 1].distance(pts[0]);
    }
    l
}

/// Un trait gravé, dans l'ordre de gravure : ses points dans le sens de
/// parcours, et l'indice de son calque dans `Engraving::layers`.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub points: Vec<Vec2>,
    pub closed: bool,
    pub layer: usize,
}

impl Stroke {
    pub fn length(&self) -> f64 {
        path_length(&self.points, self.closed)
    }

    /// Premier point (point d'attaque).
    pub fn start(&self) -> Vec2 {
        self.points[0]
    }

    /// Point où l'outil se relève : le départ pour un trait fermé.
    pub fn end(&self) -> Vec2 {
        if self.closed {
            self.points[0]
        } else {
            self.points[self.points.len() - 1]
        }
    }
}

/// Mesures de la gravure (calques visibles).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct EngraveMetrics {
    /// Calques gravés (visibles et sans erreur).
    pub layers: usize,
    /// Nombre de traits (levées d'outil).
    pub strokes: usize,
    /// Longueur totale des traits (mm).
    pub length: f64,
    /// Déplacements à vide, du coin bas gauche de la plaque au premier
    /// trait puis d'un trait au suivant (mm).
    pub travel: f64,
    /// Avance de l'outil (mm/min).
    pub feed: f64,
    /// Temps estimé (s) : (longueur + déplacements à vide) / avance.
    pub time: f64,
}

/// Gravure calculée : traits ordonnés de tous les calques visibles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Engraved {
    pub strokes: Vec<Stroke>,
    pub metrics: EngraveMetrics,
}

/// Point de départ de l'outil : coin bas gauche de la plaque (origine).
pub const START: Vec2 = Vec2::ZERO;

/// Temps estimé (s) pour une longueur gravée et une longueur à vide (mm) à
/// une avance (mm/min).
pub fn time(length: f64, travel: f64, feed: f64) -> f64 {
    if feed > 0.0 {
        60.0 * (length + travel) / feed
    } else {
        0.0
    }
}

/// Mesures de traits déjà ordonnés, depuis [`START`].
pub fn measure(strokes: &[Stroke], feed: f64, layers: usize) -> EngraveMetrics {
    let length: f64 = strokes.iter().map(Stroke::length).sum();
    let travel = order::travel(strokes, START);
    EngraveMetrics {
        layers,
        strokes: strokes.len(),
        length,
        travel,
        feed,
        time: time(length, travel, feed),
    }
}

/// Chemin du champ d'un calque dans les messages (`engraving.3.spacing`).
pub fn field(layer: &EngraveLayer, name: &str) -> String {
    if name.is_empty() {
        format!("engraving.{}", layer.id)
    } else {
        format!("engraving.{}.{name}", layer.id)
    }
}

/// Réglages communs : erreurs.
pub fn validate_common(e: &Engraving) -> Vec<Issue> {
    let mut out = Vec::new();
    if !(e.feed.is_finite() && e.feed > 0.0) {
        out.push(Issue::error("value.must_be_positive", "engraving.feed").value(e.feed));
    }
    if !(e.tolerance.is_finite() && e.tolerance >= MIN_TOLERANCE) {
        out.push(Issue::error("value.out_of_range", "engraving.tolerance").value(e.tolerance));
    }
    out
}

/// Réglages d'un calque : erreurs. Rien n'est corrigé.
pub fn validate_layer(l: &EngraveLayer) -> Vec<Issue> {
    let mut out = Vec::new();
    let positive = |v: f64, name: &str, out: &mut Vec<Issue>| {
        if !(v.is_finite() && v > 0.0) {
            out.push(Issue::error("value.must_be_positive", field(l, name)).value(v));
        }
    };
    let non_negative = |v: f64, name: &str, out: &mut Vec<Issue>| {
        if !(v.is_finite() && v >= 0.0) {
            out.push(Issue::error("value.must_be_non_negative", field(l, name)).value(v));
        }
    };
    let finite = |v: f64, name: &str, out: &mut Vec<Issue>| {
        if !v.is_finite() {
            out.push(Issue::error("value.must_be_finite", field(l, name)));
        }
    };
    let count = |v: u32, name: &str, out: &mut Vec<Issue>| {
        if v == 0 {
            out.push(Issue::error("value.must_be_positive", field(l, name)).value(0.0));
        }
    };
    let range = |v: f64, lo: f64, hi: f64, name: &str, out: &mut Vec<Issue>| {
        if !(v.is_finite() && v >= lo && v <= hi) {
            out.push(Issue::error("value.out_of_range", field(l, name)).value(v));
        }
    };
    non_negative(l.guard, "guard", &mut out);
    positive(l.tool, "tool", &mut out);
    if let Some(c) = l.center {
        if !(c.x.is_finite() && c.y.is_finite()) {
            out.push(Issue::error("value.must_be_finite", field(l, "center")));
        }
    }
    match &l.generator {
        Generator::Waves(w) => {
            positive(w.spacing, "spacing", &mut out);
            non_negative(w.amplitude, "amplitude", &mut out);
            positive(w.wavelength, "wavelength", &mut out);
            finite(w.phase, "phase", &mut out);
            finite(w.angle, "angle", &mut out);
        }
        Generator::Rosette(r) => {
            count(r.lobes, "lobes", &mut out);
            non_negative(r.radius, "radius", &mut out);
            positive(r.spacing, "spacing", &mut out);
            non_negative(r.amplitude, "amplitude", &mut out);
            finite(r.phase, "phase", &mut out);
            range(r.damping, 0.0, 1.0, "damping", &mut out);
            non_negative(r.harmonic, "harmonic", &mut out);
            count(r.rank, "rank", &mut out);
        }
        Generator::Barleycorn(b) => {
            count(b.lobes, "lobes", &mut out);
            non_negative(b.radius, "radius", &mut out);
            positive(b.spacing, "spacing", &mut out);
            non_negative(b.amplitude, "amplitude", &mut out);
            finite(b.phase, "phase", &mut out);
        }
        Generator::Moire(o) => {
            count(o.lobes, "lobes", &mut out);
            range(o.symmetry as f64, 1.0, 4.0, "symmetry", &mut out);
            non_negative(o.radius, "radius", &mut out);
            positive(o.spacing, "spacing", &mut out);
            non_negative(o.amplitude, "amplitude", &mut out);
            finite(o.phase, "phase", &mut out);
        }
        Generator::Compass(c) => {
            count(c.lobes, "lobes", &mut out);
            non_negative(c.radius, "radius", &mut out);
            positive(c.spacing, "spacing", &mut out);
            non_negative(c.amplitude, "amplitude", &mut out);
            positive(c.sharpness, "sharpness", &mut out);
            finite(c.rotation, "rotation", &mut out);
        }
        Generator::Sunburst(b) => {
            count(b.rays, "rays", &mut out);
            non_negative(b.radius, "radius", &mut out);
            finite(b.twist, "twist", &mut out);
            non_negative(b.amplitude, "amplitude", &mut out);
            positive(b.wavelength, "wavelength", &mut out);
            finite(b.rotation, "rotation", &mut out);
        }
        Generator::Spirals(s) => {
            count(s.arms, "arms", &mut out);
            match s.kind {
                SpiralKind::Archimedean => {
                    non_negative(s.radius, "radius", &mut out);
                    positive(s.pitch, "pitch", &mut out);
                }
                SpiralKind::Logarithmic => {
                    positive(s.radius, "radius", &mut out);
                    if !(s.golden || s.growth.is_finite() && s.growth > 1.0) {
                        out.push(
                            Issue::error("value.out_of_range", field(l, "growth")).value(s.growth),
                        );
                    }
                }
            }
            non_negative(s.amplitude, "amplitude", &mut out);
            finite(s.rotation, "rotation", &mut out);
        }
        Generator::Spirograph(s) => {
            range(s.p as f64, 1.0, MAX_TEETH, "p", &mut out);
            range(s.q as f64, 1.0, MAX_TEETH, "q", &mut out);
            if s.kind == Trochoid::Hypo && s.q >= s.p && s.p > 0 {
                out.push(
                    Issue::error("engraving.wheel_too_large", field(l, "q")).value(s.q as f64),
                );
            }
            non_negative(s.pen, "pen", &mut out);
            positive(s.radius, "radius", &mut out);
            count(s.copies, "copies", &mut out);
            non_negative(s.shrink, "shrink", &mut out);
            finite(s.turn, "turn", &mut out);
            finite(s.rotation, "rotation", &mut out);
        }
        Generator::Hobnail(h) => {
            positive(h.spacing, "spacing", &mut out);
            if h.cell == HobnailCell::Diamond
                && !(h.angle.is_finite() && h.angle > 0.0 && h.angle < 180.0)
            {
                out.push(Issue::error("value.out_of_range", field(l, "angle")).value(h.angle));
            }
            finite(h.rotation, "rotation", &mut out);
        }
    }
    match &l.mask {
        EngraveMask::Zone => {}
        EngraveMask::Dial {
            center,
            outer,
            inner,
        } => {
            if !(center.x.is_finite() && center.y.is_finite()) {
                out.push(Issue::error("value.must_be_finite", field(l, "mask")));
            }
            positive(*outer, "mask.outer", &mut out);
            non_negative(*inner, "mask.inner", &mut out);
            if inner.is_finite() && outer.is_finite() && *inner >= *outer && *outer > 0.0 {
                out.push(
                    Issue::error("engraving.dial_inverted", field(l, "mask.inner")).value(*inner),
                );
            }
        }
        EngraveMask::Curve(c) => {
            if !c.closed || c.points.len() < 3 {
                out.push(
                    Issue::error("controller.curve_too_short", field(l, "mask"))
                        .count(c.points.len()),
                );
            }
            if c.points
                .iter()
                .any(|q| !(q.x.is_finite() && q.y.is_finite()))
            {
                out.push(Issue::error("value.must_be_finite", field(l, "mask")));
            }
            if !c.fillets.is_empty() && c.fillets.len() != c.points.len() {
                out.push(Issue::error("controller.fillets_invalid", field(l, "mask")));
            }
            if c.fillets.iter().any(|r| !(r.is_finite() && *r >= 0.0)) {
                out.push(Issue::error(
                    "value.must_be_non_negative",
                    field(l, "mask.fillets"),
                ));
            }
        }
    }
    out
}

/// Avertissement : deux traits voisins du calque (qui ne se croisent pas)
/// sont à `distance` l'un de l'autre, moins que l'épaisseur d'outil.
pub fn too_close(layer: &EngraveLayer, distance: f64) -> Issue {
    Issue::warning("engraving.strokes_too_close")
        .field(field(layer, generate::density_field(&layer.generator)))
        .value(distance)
}

/// Toutes les erreurs de la couche de gravure.
pub fn validate(e: &Engraving) -> Vec<Issue> {
    let mut out = validate_common(e);
    for l in &e.layers {
        out.extend(validate_layer(l));
    }
    out
}

/// Obstacles que les traits évitent : contours exacts découpés dans la
/// plaque (perforations, découpes, trous de fixation) et zones réservées.
pub struct Obstacles<'a> {
    pub cuts: &'a [Contour],
    pub reserved: &'a [Region],
}

/// Traits d'un calque, avant l'ordre de gravure.
#[derive(Clone, Debug, Default)]
pub struct LayerStrokes {
    /// Traits, dans l'ordre de génération.
    pub lines: Vec<Polyline>,
    /// Trace de chaque trait (courbe du générateur dont il est un morceau,
    /// bouts coupés).
    pub traces: Vec<near::Trace>,
    /// Paires de courbes du générateur qui se croisent dans le masque.
    pub crossings: Vec<(u32, u32)>,
    /// Messages, champ relatif au calque (`""`, `"spacing"`…, voir
    /// [`field`]).
    pub issues: Vec<Issue>,
}

impl LayerStrokes {
    /// Plus petite distance entre deux traits voisins qui ne se croisent
    /// pas, si elle est sous `tool` ([`near::closest`]).
    pub fn closest(&self, tool: f64) -> Option<f64> {
        near::closest(&self.lines, &self.traces, &self.crossings, tool)
    }
}

/// Traits d'un calque. Le calque doit être valide ([`validate_layer`]) ;
/// `avoid` : contours des obstacles élargis de la garde du calque
/// ([`region::obstacles`]).
pub fn layer_strokes(
    layer: &EngraveLayer,
    plate: &Plate,
    avoid: &[Vec<Vec2>],
    tolerance: f64,
) -> LayerStrokes {
    let mut out = LayerStrokes::default();
    let base = region::mask(&layer.mask, plate);
    let Some(frame) = generate::GenFrame::of(&base, &layer.mask, layer.center) else {
        out.issues
            .push(Issue::info("engraving.layer_empty").field(""));
        return out;
    };
    let raw = match generate::generate(&layer.generator, &frame, tolerance) {
        Ok(r) => r,
        Err(n) => {
            out.issues.push(
                Issue::error(
                    "engraving.too_dense",
                    generate::density_field(&layer.generator),
                )
                .count(n),
            );
            return out;
        }
    };
    let allowed = region::subtract(&base, avoid);
    let mut clipper = clip::Clipper::new(&allowed);
    let mut simple = Vec::with_capacity(raw.len());
    for (k, line) in raw.iter().enumerate() {
        for piece in clipper.clip(line) {
            let s = simplify(&piece, tolerance);
            if s.points.len() >= 2 {
                // Bouts coupés par la région (bord du masque, garde d'un
                // obstacle) : tout bout d'une boucle ouverte, ou un bout
                // qui n'est pas celui de la courbe.
                let cut = if s.closed {
                    [false, false]
                } else if line.closed {
                    [true, true]
                } else {
                    [
                        s.points[0] != line.points[0],
                        s.points[s.points.len() - 1] != line.points[line.points.len() - 1],
                    ]
                };
                out.lines.push(s);
                out.traces.push(near::Trace {
                    origin: k as u32,
                    cut,
                });
            }
        }
        simple.push(simplify(line, tolerance));
    }
    if out.lines.is_empty() {
        out.issues
            .push(Issue::info("engraving.layer_empty").field(""));
    } else {
        // Croisements des courbes entières, dans le masque (sous les
        // perforations comprises) ; simplifiées à la tolérance, deux
        // courbes qui se croisent restent à deux tolérances au plus.
        let in_mask = clip::Clipper::new(&base);
        out.crossings = near::crossings(&simple, 2.0 * tolerance, &|p| in_mask.contains(p));
    }
    out
}

/// Polyligne simplifiée à `tol` près (Ramer-Douglas-Peucker itératif) :
/// extrémités gardées, une polyligne fermée reste fermée.
pub fn simplify(line: &Polyline, tol: f64) -> Polyline {
    let pts = &line.points;
    if !line.closed {
        return Polyline::open(simplify_open(pts, tol));
    }
    if pts.len() < 3 {
        return line.clone();
    }
    // Fermée : coupée au point le plus éloigné du départ, chaque moitié
    // simplifiée.
    let far = (1..pts.len())
        .max_by(|&a, &b| {
            pts[a]
                .distance(pts[0])
                .total_cmp(&pts[b].distance(pts[0]))
                .then(b.cmp(&a))
        })
        .unwrap_or(1);
    let mut first = simplify_open(&pts[..=far], tol);
    let mut chain: Vec<Vec2> = pts[far..].to_vec();
    chain.push(pts[0]);
    let second = simplify_open(&chain, tol);
    first.pop();
    first.extend_from_slice(&second[..second.len() - 1]);
    if first.len() < 3 {
        return Polyline {
            points: first,
            closed: false,
        };
    }
    Polyline {
        points: first,
        closed: true,
    }
}

/// Ramer-Douglas-Peucker sur une chaîne ouverte, extrémités gardées, sans
/// récursion (chaînes de plusieurs centaines de milliers de points).
pub fn simplify_open(pts: &[Vec2], tol: f64) -> Vec<Vec2> {
    let n = pts.len();
    if n <= 2 {
        return pts.to_vec();
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut stack = vec![(0usize, n - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let (mut far, mut idx) = (0.0, 0);
        for (k, &p) in pts.iter().enumerate().take(b).skip(a + 1) {
            let d = crate::geom::dist_point_segment(p, pts[a], pts[b]);
            if d > far {
                far = d;
                idx = k;
            }
        }
        if far > tol {
            keep[idx] = true;
            stack.push((a, idx));
            stack.push((idx, b));
        }
    }
    pts.iter()
        .zip(keep)
        .filter(|(_, k)| *k)
        .map(|(p, _)| *p)
        .collect()
}

/// Empreinte des traits au micromètre près (FNV-1a 64 bits), séparée de
/// celle des perforations.
pub fn fingerprint(strokes: &[Stroke]) -> String {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    let mut eat = |v: f64| {
        let q = (v * 1e3).round() as i64;
        for b in q.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
        }
    };
    eat(strokes.len() as f64);
    for s in strokes {
        eat(s.points.len() as f64);
        eat(if s.closed { 1.0 } else { 0.0 });
        for p in &s.points {
            eat(p.x);
            eat(p.y);
        }
    }
    format!("{h:016x}")
}

#[cfg(test)]
mod tests;
