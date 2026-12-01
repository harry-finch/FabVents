//! Champs d'influence : valeur d'un canal en un point (ADR-0004).
//!
//! Chaque contrôleur donne un poids `w ∈ [0, 1]` : 1 sur le contrôleur, 0 à
//! sa portée, transition *smoothstep* (ou seuil franc) ; pour une image, la
//! luminance réglée (niveaux, gamma, seuil, voir `raster`), sombre = 1,
//! ou en mode Contours la force des contours (contour le plus fort = 1,
//! calculée une fois à la préparation), puis inversion et contraste ; pour un bruit, sa
//! valeur (maxima = 1, avec inversion et contraste, voir `noise`). Les
//! contrôleurs d'un canal se mélangent ainsi :
//!
//! ```text
//! cible  = Σ wᵢ·tᵢ / Σ wᵢ        (moyenne des cibles, pondérée)
//! valeur = base + max(wᵢ) · (cible − base)
//! ```
//!
//! Loin de tout contrôleur la valeur reste la valeur de base ; sur un
//! contrôleur elle atteint sa cible ; deux contrôleurs qui se recouvrent
//! donnent une valeur intermédiaire, jamais au-delà de leurs cibles.
//!
//! Options : côté unique et prolongement (ligne, courbe ouverte), intérieur
//! rempli (tracé fermé), cible symétrique de l'autre côté du contrôleur,
//! valeur arrondie à un pas, disparition aléatoire (canal Taille). Un bruit
//! « symétrique » va de la cible (maxima) à son opposé (minima) en passant
//! par la valeur de base à mi-hauteur.
//!
//! Répétition (contrôleurs géométriques) : le poids devient
//! `onde(d / période + phase / 360°) × atténuation` (ADR-0006) ; l'onde vaut
//! 1 sur ses crêtes, 0 dans ses creux ; « partout » supprime l'atténuation.

use crate::curve::{flatten, Polyline};
use crate::geom::Vec2;
use crate::noise::Noise;
use crate::project::{Channel, Controller, CullMode, Geometry, Influence, Repeat, Side, Wave};
use crate::raster::{threshold, Luma, Tone};
use crate::rng::hash_unit;
use crate::trig::cos_sin_deg;

/// Flèche des congés et ellipses des contrôleurs (mm).
const CURVE_TOLERANCE: f64 = 0.05;

enum Form {
    Point(Vec2),
    Circle {
        c: Vec2,
        r: f64,
    },
    Path(Polyline),
    Image {
        at: Vec2,
        width: f64,
        height: f64,
        luma: Option<Luma>,
        /// Force des contours, une par réglage (niveaux, gamma, épaisseur)
        /// des influences en mode Contours, calculée à la préparation.
        edges: Vec<(EdgeKey, Luma)>,
    },
    Noise(Noise),
}

/// Réglages dont dépend la force des contours d'une image.
#[derive(Clone, Copy, PartialEq)]
struct EdgeKey {
    tone: Tone,
    spread: f64,
}

impl EdgeKey {
    fn of(inf: &Influence) -> Option<Self> {
        inf.edges.as_ref().map(|e| Self {
            tone: Tone::of(inf),
            spread: e.width,
        })
    }
}

/// Un contrôleur prêt à être évalué (tracés aplatis, image décodée).
pub struct Source<'a> {
    pub ctrl: &'a Controller,
    form: Form,
}

impl<'a> Source<'a> {
    pub fn new(ctrl: &'a Controller) -> Self {
        let form = match &ctrl.geometry {
            Geometry::Point { at } => Form::Point(*at),
            Geometry::Line { a, b } => Form::Path(Polyline::new(vec![*a, *b], false, ctrl.extend)),
            Geometry::Curve(c) => Form::Path(Polyline::new(
                flatten(c, CURVE_TOLERANCE),
                c.closed,
                ctrl.extend,
            )),
            Geometry::Circle { center, radius } => Form::Circle {
                c: *center,
                r: *radius,
            },
            Geometry::Ellipse {
                center,
                rx,
                ry,
                angle,
            } => {
                // Trigonométrie de `trig` : mêmes bits en natif et en
                // WebAssembly (la gravure modulée en dépend).
                let n = 96;
                let (ca, sa) = cos_sin_deg(*angle);
                let pts = (0..n)
                    .map(|k| {
                        let (c, s) = cos_sin_deg(360.0 * k as f64 / n as f64);
                        let (x, y) = (rx * c, ry * s);
                        *center + Vec2::new(x * ca - y * sa, x * sa + y * ca)
                    })
                    .collect();
                Form::Path(Polyline::new(pts, true, false))
            }
            Geometry::Polygon {
                center,
                radius,
                sides,
                angle,
            } => {
                let n = (*sides).max(3) as usize;
                let pts = (0..n)
                    .map(|k| {
                        let (c, s) = cos_sin_deg(angle + 360.0 * k as f64 / n as f64);
                        *center + Vec2::new(c, s) * *radius
                    })
                    .collect();
                Form::Path(Polyline::new(pts, true, false))
            }
            Geometry::Image {
                at,
                width,
                height,
                raster,
            } => {
                let luma = Luma::decode(raster);
                let mut edges: Vec<(EdgeKey, Luma)> = Vec::new();
                if let Some(l) = &luma {
                    for ch in [
                        Channel::Size,
                        Channel::Spacing,
                        Channel::Angle,
                        Channel::Morph,
                    ] {
                        let Some(key) = ctrl.influence(ch).and_then(EdgeKey::of) else {
                            continue;
                        };
                        if !edges.iter().any(|(k, _)| *k == key) {
                            edges.push((key, l.edges(&key.tone, *width, *height, key.spread)));
                        }
                    }
                }
                Form::Image {
                    at: *at,
                    width: *width,
                    height: *height,
                    luma,
                    edges,
                }
            }
            Geometry::Noise {
                scale,
                octaves,
                seed,
                offset,
            } => Form::Noise(Noise {
                scale: *scale,
                octaves: *octaves,
                seed: *seed,
                offset: *offset,
            }),
        };
        Self { ctrl, form }
    }

    /// Distance au contrôleur (0 à l'intérieur d'un tracé rempli) et côté
    /// (+1 / -1). Le côté d'un tracé fermé est l'intérieur (+1) ou
    /// l'extérieur ; celui d'un point, la droite (+1) ou la gauche.
    fn probe(&self, p: Vec2) -> (f64, f64) {
        match &self.form {
            Form::Point(at) => (p.distance(*at), if p.x >= at.x { 1.0 } else { -1.0 }),
            Form::Circle { c, r } => {
                let d = p.distance(*c);
                let inside = d < *r;
                let dist = if inside && self.ctrl.fill {
                    0.0
                } else {
                    (d - r).abs()
                };
                (dist, if inside { 1.0 } else { -1.0 })
            }
            Form::Path(pl) => {
                let (d, side) = pl.probe(p);
                if pl.closed {
                    let inside = pl.contains(p);
                    let dist = if inside && self.ctrl.fill { 0.0 } else { d };
                    (dist, if inside { 1.0 } else { -1.0 })
                } else {
                    (d, side)
                }
            }
            Form::Image { .. } | Form::Noise(_) => (0.0, 1.0),
        }
    }

    /// Poids et côté de l'influence `inf` au point `p`.
    pub fn weight(&self, inf: &Influence, p: Vec2) -> (f64, f64) {
        if let Form::Image {
            at,
            width,
            height,
            luma,
            edges,
        } = &self.form
        {
            let Some(img) = luma else {
                return (0.0, 1.0);
            };
            let tone = if let Some(key) = EdgeKey::of(inf) {
                // Mode Contours : force des contours (1 = le plus fort).
                let computed;
                let map = match edges.iter().find(|(k, _)| *k == key) {
                    Some((_, m)) => m,
                    None => {
                        computed = img.edges(&key.tone, *width, *height, key.spread);
                        &computed
                    }
                };
                let Some(e) = map.sample(*at, *width, *height, p) else {
                    return (0.0, 1.0);
                };
                let e = threshold(e, inf.threshold);
                if inf.invert {
                    1.0 - e
                } else {
                    e
                }
            } else {
                let Some(l) = img.sample(*at, *width, *height, p) else {
                    return (0.0, 1.0);
                };
                let l = threshold(Tone::of(inf).adjust(l), inf.threshold);
                if inf.invert {
                    l
                } else {
                    1.0 - l
                }
            };
            let dark = tone;
            let w = ((dark - 0.5) * inf.contrast + 0.5).clamp(0.0, 1.0);
            let w = if inf.hard_edge {
                f64::from(u8::from(w >= 0.5))
            } else {
                w
            };
            return (w, 1.0);
        }
        if let Form::Noise(noise) = &self.form {
            return noise_weight(inf, noise.value(p));
        }
        let (d, side) = self.probe(p);
        let wanted = match self.ctrl.side {
            Side::Both => 0.0,
            Side::Left => 1.0,
            Side::Right => -1.0,
        };
        if wanted != 0.0 && self.ctrl.geometry.is_open_path() && side != wanted {
            return (0.0, side);
        }
        let w = match &inf.repeat {
            None => falloff(inf, d),
            Some(r) if r.everywhere => wave(r, d),
            Some(r) => wave(r, d) * falloff(inf, d),
        };
        (w, side)
    }

    /// Proximité linéaire `1 − d / portée` dans la portée ; pour une image,
    /// un bruit ou une influence répétée, le poids lui-même (la disparition
    /// suit alors les bandes).
    fn proximity(&self, inf: &Influence, p: Vec2) -> Option<f64> {
        if matches!(self.form, Form::Image { .. } | Form::Noise(_)) || inf.repeat.is_some() {
            let (w, _) = self.weight(inf, p);
            return (w > 0.0).then_some(w);
        }
        let (w, _) = self.weight(inf, p);
        if w <= 0.0 {
            return None;
        }
        let (d, _) = self.probe(p);
        Some((1.0 - d / inf.reach).clamp(0.0, 1.0))
    }
}

/// Poids et côté d'un bruit de valeur `v ∈ [0, 1]`. Sans symétrie, comme
/// une image : `(v − ½)·contraste + ½`, borné à `[0, 1]`, seuil à ½. Avec
/// symétrie : l'écart à mi-hauteur `|2v − 1|·contraste` (borné), du côté
/// des maxima (+1) ou des minima (−1).
fn noise_weight(inf: &Influence, v: f64) -> (f64, f64) {
    let v = if inf.invert { 1.0 - v } else { v };
    if inf.symmetric {
        let d = (2.0 * v - 1.0) * inf.contrast;
        let side = if d >= 0.0 { 1.0 } else { -1.0 };
        let w = if inf.hard_edge {
            f64::from(u8::from(d != 0.0))
        } else {
            d.abs().min(1.0)
        };
        return (w, side);
    }
    let w = ((v - 0.5) * inf.contrast + 0.5).clamp(0.0, 1.0);
    let w = if inf.hard_edge {
        f64::from(u8::from(w >= 0.5))
    } else {
        w
    };
    (w, 1.0)
}

/// Aperçu du poids d'un contrôleur sur le canal `ch`, en `cols × rows`
/// échantillons (ligne du haut d'abord, au centre de chaque case) du
/// rectangle de coin bas gauche `at`, de `size` mm : niveau 0 (aucune
/// influence) à 1 (cible). Avec un angle symétrique, ½ est la valeur de
/// base, 0 et 1 les deux cibles opposées. Vide sans influence sur `ch`.
pub fn preview(
    ctrl: &Controller,
    ch: Channel,
    at: Vec2,
    size: Vec2,
    cols: usize,
    rows: usize,
) -> Vec<f32> {
    let Some(inf) = ctrl.influence(ch) else {
        return Vec::new();
    };
    let src = Source::new(ctrl);
    let mut out = Vec::with_capacity(cols * rows);
    for r in 0..rows {
        let y = at.y + size.y * (1.0 - (r as f64 + 0.5) / rows as f64);
        for c in 0..cols {
            let x = at.x + size.x * (c as f64 + 0.5) / cols as f64;
            let (w, side) = src.weight(inf, Vec2::new(x, y));
            let level = if inf.symmetric {
                0.5 + 0.5 * w * side
            } else {
                w
            };
            out.push(level as f32);
        }
    }
    out
}

/// Nombre maximal de crêtes tracées par l'aperçu.
const MAX_CRESTS: usize = 400;

/// Crêtes de la répétition d'un contrôleur sur le canal `ch` (aperçu) :
/// lignes de niveau de la distance au contrôleur où l'onde atteint sa crête
/// (`d / période + phase / 360°` entier, `d > 0`), dans la portée (ou
/// partout), en polylignes (une boucle fermée répète son premier point).
/// Distance échantillonnée sur `cols × rows` cases du rectangle de coin bas
/// gauche `at` et de `size` mm, puis carrés marchants ; le côté unique
/// d'une ligne ou d'une courbe ouverte est respecté. Vide sans répétition
/// sur `ch` ou pour une image, un bruit.
pub fn crests(
    ctrl: &Controller,
    ch: Channel,
    at: Vec2,
    size: Vec2,
    cols: usize,
    rows: usize,
) -> Vec<Vec<Vec2>> {
    let Some(inf) = ctrl.influence(ch) else {
        return Vec::new();
    };
    let Some(rep) = &inf.repeat else {
        return Vec::new();
    };
    if ctrl.geometry.is_field()
        || !(rep.period.is_finite() && rep.period > 0.0 && rep.phase.is_finite())
        || cols == 0
        || rows == 0
    {
        return Vec::new();
    }
    let src = Source::new(ctrl);
    let wanted = match ctrl.side {
        Side::Both => 0.0,
        Side::Left => 1.0,
        Side::Right => -1.0,
    };
    let one_sided = wanted != 0.0 && ctrl.geometry.is_open_path();
    let (nx, ny) = (cols + 1, rows + 1);
    let node = |i: usize, j: usize| {
        at + Vec2::new(
            size.x * i as f64 / cols as f64,
            size.y * j as f64 / rows as f64,
        )
    };
    let mut dist = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        for i in 0..nx {
            let (d, side) = src.probe(node(i, j));
            dist.push(if one_sided && side != wanted {
                f64::NAN
            } else {
                d
            });
        }
    }
    let limit = if rep.everywhere {
        f64::INFINITY
    } else {
        inf.reach
    };
    // Trop de crêtes (période minuscule devant la plaque) : pas d'aperçu.
    let far = dist
        .iter()
        .copied()
        .filter(|d| d.is_finite())
        .fold(0.0, f64::max)
        .min(limit);
    if far / rep.period > MAX_CRESTS as f64 {
        return Vec::new();
    }
    let shift = rep.phase / 360.0;
    // Crête k : d = (k − shift) · période.
    let level = |k: i64| (k as f64 - shift) * rep.period;

    // Segments : (crête, arête de départ, point, arête d'arrivée, point).
    let mut segs: Vec<(i64, usize, Vec2, usize, Vec2)> = Vec::new();
    let h_edge = |i: usize, j: usize| 2 * (j * nx + i);
    let v_edge = |i: usize, j: usize| 2 * (j * nx + i) + 1;
    for j in 0..rows {
        for i in 0..cols {
            let c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let v = c.map(|(a, b)| dist[b * nx + a]);
            if v.iter().any(|x| !x.is_finite()) {
                continue;
            }
            let lo = v.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = v.iter().copied().fold(0.0, f64::max).min(limit);
            let k0 = (lo / rep.period + shift).ceil() as i64;
            let k1 = (hi / rep.period + shift).floor() as i64;
            for k in k0..=k1 {
                let l = level(k);
                if l <= 1e-9 || l > limit {
                    continue;
                }
                // Arêtes bas, droite, haut, gauche : (coins, identifiant).
                let edges = [
                    (0, 1, h_edge(i, j)),
                    (1, 2, v_edge(i + 1, j)),
                    (3, 2, h_edge(i, j + 1)),
                    (0, 3, v_edge(i, j)),
                ];
                let mut cross: Vec<(usize, Vec2)> = Vec::with_capacity(4);
                for (a, b, e) in edges {
                    if (v[a] >= l) != (v[b] >= l) {
                        let t = (l - v[a]) / (v[b] - v[a]);
                        let pa = node(c[a].0, c[a].1);
                        let pb = node(c[b].0, c[b].1);
                        cross.push((e, pa + (pb - pa) * t));
                    }
                }
                match cross.len() {
                    2 => segs.push((k, cross[0].0, cross[0].1, cross[1].0, cross[1].1)),
                    4 => {
                        // Col : le centre décide quels coins sont reliés.
                        let centre_above = v.iter().sum::<f64>() / 4.0 >= l;
                        let a_above = v[0] >= l;
                        let pairs = if centre_above == a_above {
                            // Coins b et d isolés : (bas, droite), (haut, gauche).
                            [(0, 1), (2, 3)]
                        } else {
                            // Coins a et c isolés : (gauche, bas), (droite, haut).
                            [(3, 0), (1, 2)]
                        };
                        for (x, y) in pairs {
                            segs.push((k, cross[x].0, cross[x].1, cross[y].0, cross[y].1));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    chain(&segs)
}

/// Relie des segments qui partagent une arête (même crête) en polylignes.
fn chain(segs: &[(i64, usize, Vec2, usize, Vec2)]) -> Vec<Vec<Vec2>> {
    use std::collections::HashMap;
    let mut by_edge: HashMap<(i64, usize), Vec<usize>> = HashMap::new();
    for (n, s) in segs.iter().enumerate() {
        by_edge.entry((s.0, s.1)).or_default().push(n);
        by_edge.entry((s.0, s.3)).or_default().push(n);
    }
    let mut used = vec![false; segs.len()];
    let mut out = Vec::new();
    // Suit la chaîne depuis l'arête `e` du segment `n` ; renvoie les points.
    let walk = |start: usize, mut e: usize, used: &mut Vec<bool>| {
        let k = segs[start].0;
        let mut pts = Vec::new();
        let mut cur = start;
        loop {
            let next = by_edge
                .get(&(k, e))
                .and_then(|v| v.iter().copied().find(|&m| m != cur && !used[m]));
            let Some(m) = next else { break };
            used[m] = true;
            let s = &segs[m];
            let (pt, other) = if s.1 == e { (s.4, s.3) } else { (s.2, s.1) };
            pts.push(pt);
            e = other;
            cur = m;
        }
        pts
    };
    for n in 0..segs.len() {
        if used[n] {
            continue;
        }
        used[n] = true;
        let s = &segs[n];
        let fwd = walk(n, s.3, &mut used);
        let back = walk(n, s.1, &mut used);
        let mut pts: Vec<Vec2> = back.into_iter().rev().collect();
        pts.push(s.2);
        pts.push(s.4);
        pts.extend(fwd);
        out.push(pts);
    }
    out
}

/// Onde de la répétition à la distance `d` : 1 sur les crêtes
/// (`d / période + phase / 360°` entier), 0 dans les creux.
pub fn wave(r: &Repeat, d: f64) -> f64 {
    let u = d / r.period + r.phase / 360.0;
    let f = u - u.floor();
    match r.wave {
        Wave::Sine => 0.5 + 0.5 * cos_sin_deg(360.0 * f).0,
        Wave::Triangle => (1.0 - 2.0 * f).abs(),
        Wave::Square => f64::from(u8::from(!(0.25..0.75).contains(&f))),
        Wave::Saw => 1.0 - f,
    }
}

/// Atténuation avec la distance.
pub fn falloff(inf: &Influence, d: f64) -> f64 {
    if inf.hard_edge {
        return if d <= inf.reach { 1.0 } else { 0.0 };
    }
    if inf.reach <= 0.0 {
        return 0.0;
    }
    let t = (1.0 - d / inf.reach).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Tous les contrôleurs d'un projet, préparés une fois par calcul.
pub struct Field<'a> {
    sources: Vec<Source<'a>>,
}

impl<'a> Field<'a> {
    pub fn new(controllers: &'a [Controller]) -> Self {
        Self {
            sources: controllers.iter().map(Source::new).collect(),
        }
    }

    pub fn channel(&self, ch: Channel) -> ChannelField<'_> {
        ChannelField {
            items: self
                .sources
                .iter()
                .filter_map(|s| s.ctrl.influence(ch).map(|i| (s, i)))
                .collect(),
        }
    }
}

/// Contrôleurs d'un canal.
pub struct ChannelField<'a> {
    items: Vec<(&'a Source<'a>, &'a Influence)>,
}

impl ChannelField<'_> {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn value(&self, base: f64, p: Vec2) -> f64 {
        let (mut wmax, mut wsum, mut acc) = (0.0f64, 0.0, 0.0);
        let mut step = f64::INFINITY;
        for (src, inf) in &self.items {
            let (w, side) = src.weight(inf, p);
            if w > 0.0 {
                let target = if inf.symmetric {
                    base + side * (inf.target - base)
                } else {
                    inf.target
                };
                wmax = wmax.max(w);
                wsum += w;
                acc += w * target;
                if inf.step > 0.0 {
                    step = step.min(inf.step);
                }
            }
        }
        if wsum <= 0.0 {
            return base;
        }
        let v = base + wmax * (acc / wsum - base);
        if step.is_finite() {
            base + ((v - base) / step).round() * step
        } else {
            v
        }
    }

    /// Plus petite et plus grande valeur que le canal peut prendre.
    pub fn bounds(&self, base: f64) -> (f64, f64) {
        let mut lo = base;
        let mut hi = base;
        for (_, inf) in &self.items {
            for t in [
                inf.target,
                if inf.symmetric {
                    2.0 * base - inf.target
                } else {
                    inf.target
                },
            ] {
                lo = lo.min(t);
                hi = hi.max(t);
            }
        }
        (lo, hi)
    }

    /// Vrai si une disparition aléatoire retire la perforation centrée en `p`.
    pub fn culled(&self, p: Vec2) -> bool {
        for (src, inf) in &self.items {
            let Some(cull) = &inf.cull else { continue };
            let Some(t) = src.proximity(inf, p) else {
                continue;
            };
            let prob = cull.amount.clamp(0.0, 1.0)
                * match cull.mode {
                    CullMode::Center => t,
                    CullMode::Edge => 1.0 - t,
                    CullMode::Uniform => 1.0,
                };
            if hash_unit(cull.seed ^ ((src.ctrl.id as u64) << 32), p) < prob {
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Cull, Curve, Raster};
    use std::f64::consts::TAU;

    fn point(id: u32, x: f64, reach: f64, target: f64) -> Controller {
        Controller {
            size: Some(Influence::new(reach, target)),
            ..Controller::new(
                id,
                Geometry::Point {
                    at: Vec2::new(x, 0.0),
                },
            )
        }
    }

    fn value(cs: &[Controller], ch: Channel, base: f64, p: Vec2) -> f64 {
        Field::new(cs).channel(ch).value(base, p)
    }

    #[test]
    fn base_far_target_near() {
        let cs = [point(1, 0.0, 10.0, 8.0)];
        assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(0.0, 0.0)), 8.0);
        assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(10.0, 0.0)), 4.0);
        assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(5.0, 0.0)), 6.0);
    }

    #[test]
    fn overlapping_controllers_never_overshoot() {
        let cs = [point(1, 0.0, 20.0, 8.0), point(2, 10.0, 20.0, 2.0)];
        for i in 0..=40 {
            let v = value(&cs, Channel::Size, 5.0, Vec2::new(-10.0 + i as f64, 0.0));
            assert!((2.0..=8.0).contains(&v), "{v}");
        }
        assert!((value(&cs, Channel::Size, 5.0, Vec2::new(5.0, 0.0)) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn hard_edge_is_a_step() {
        let mut c = point(1, 0.0, 10.0, 8.0);
        c.size.as_mut().unwrap().hard_edge = true;
        let cs = [c];
        assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(9.9, 0.0)), 8.0);
        assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(10.1, 0.0)), 4.0);
    }

    #[test]
    fn channels_are_independent() {
        let cs = [point(1, 0.0, 10.0, 8.0)];
        assert!(Field::new(&cs).channel(Channel::Angle).is_empty());
    }

    fn line(side: Side, extend: bool) -> Controller {
        Controller {
            side,
            extend,
            size: Some(Influence::new(10.0, 8.0)),
            ..Controller::new(
                1,
                Geometry::Line {
                    a: Vec2::new(0.0, 0.0),
                    b: Vec2::new(10.0, 0.0),
                },
            )
        }
    }

    #[test]
    fn one_sided_line_acts_on_its_left_only() {
        let cs = [line(Side::Left, false)];
        assert!(value(&cs, Channel::Size, 4.0, Vec2::new(5.0, 2.0)) > 4.0);
        assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(5.0, -2.0)), 4.0);
    }

    #[test]
    fn extended_line_reaches_beyond_its_ends() {
        let short = [line(Side::Both, false)];
        let long = [line(Side::Both, true)];
        let p = Vec2::new(40.0, 1.0);
        assert_eq!(value(&short, Channel::Size, 4.0, p), 4.0);
        assert!(value(&long, Channel::Size, 4.0, p) > 7.0);
    }

    #[test]
    fn filled_closed_curve_targets_its_inside() {
        let square = Curve {
            points: vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(40.0, 0.0),
                Vec2::new(40.0, 40.0),
                Vec2::new(0.0, 40.0),
            ],
            closed: true,
            fillets: vec![],
        };
        let mut c = Controller {
            size: Some(Influence::new(5.0, 8.0)),
            ..Controller::new(1, Geometry::Curve(square))
        };
        let centre = Vec2::new(20.0, 20.0);
        assert_eq!(value(&[c.clone()], Channel::Size, 4.0, centre), 4.0);
        c.fill = true;
        assert_eq!(value(&[c], Channel::Size, 4.0, centre), 8.0);
    }

    #[test]
    fn symmetric_angle_and_steps() {
        let mut c = line(Side::Both, true);
        c.size = None;
        c.angle = Some(Influence {
            symmetric: true,
            ..Influence::new(10.0, 40.0)
        });
        let cs = [c.clone()];
        let up = value(&cs, Channel::Angle, 0.0, Vec2::new(5.0, 1.0));
        let down = value(&cs, Channel::Angle, 0.0, Vec2::new(5.0, -1.0));
        assert!(up > 30.0 && (up + down).abs() < 1e-9);
        c.angle.as_mut().unwrap().step = 15.0;
        let stepped = value(&[c], Channel::Angle, 0.0, Vec2::new(5.0, 3.0));
        assert_eq!(stepped % 15.0, 0.0);
    }

    #[test]
    fn image_darkness_drives_the_value() {
        // 2 × 1 : pixel gauche noir, droit blanc.
        let c = Controller {
            size: Some(Influence::new(1.0, 8.0)),
            ..Controller::new(
                1,
                Geometry::Image {
                    at: Vec2::ZERO,
                    width: 20.0,
                    height: 10.0,
                    raster: Raster {
                        width: 2,
                        height: 1,
                        luma: "AP8=".into(),
                    },
                },
            )
        };
        let cs = [c.clone()];
        assert!((value(&cs, Channel::Size, 4.0, Vec2::new(2.0, 5.0)) - 8.0).abs() < 1e-9);
        assert!((value(&cs, Channel::Size, 4.0, Vec2::new(18.0, 5.0)) - 4.0).abs() < 1e-9);
        assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(30.0, 5.0)), 4.0);
        let mut inv = c;
        inv.size.as_mut().unwrap().invert = true;
        assert!((value(&[inv], Channel::Size, 4.0, Vec2::new(18.0, 5.0)) - 8.0).abs() < 1e-9);
    }

    /// Image `n × n` px posée sur `n × n` mm, de luminance `f(x, y)` (mm,
    /// centre du pixel, y vers le haut) sur un canal Taille 4 → 8.
    fn image_of(n: usize, f: impl Fn(f64, f64) -> f64, inf: Influence) -> Controller {
        let mut px = Vec::with_capacity(n * n);
        for row in 0..n {
            for col in 0..n {
                let (x, y) = (col as f64 + 0.5, n as f64 - row as f64 - 0.5);
                px.push((f(x, y).clamp(0.0, 1.0) * 255.0).round() as u8);
            }
        }
        Controller {
            size: Some(inf),
            ..Controller::new(
                1,
                Geometry::Image {
                    at: Vec2::ZERO,
                    width: n as f64,
                    height: n as f64,
                    raster: Raster {
                        width: n as u32,
                        height: n as u32,
                        luma: crate::raster::base64_encode(&px),
                    },
                },
            )
        }
    }

    #[test]
    fn levels_and_gamma_reshape_the_luminance() {
        // Dégradé horizontal 0 → 1 sur 64 mm.
        let ramp = |x: f64, _| x / 64.0;
        let base = Influence::new(1.0, 8.0);
        let w = |inf: Influence, x: f64| {
            let c = image_of(64, ramp, inf);
            let src = Source::new(&c);
            src.weight(c.size.as_ref().unwrap(), Vec2::new(x, 10.0)).0
        };
        // Niveaux 64 → 192 : tout ce qui est plus sombre que 64 atteint la
        // cible, plus clair que 192 garde la base, le milieu reste au milieu.
        let lv = Influence {
            black: 64.0,
            white: 192.0,
            ..base.clone()
        };
        assert_eq!(w(lv.clone(), 8.0), 1.0);
        assert_eq!(w(lv.clone(), 56.0), 0.0);
        assert!((w(lv.clone(), 32.0) - 0.5).abs() < 0.02);
        assert!((w(base.clone(), 16.0) - 0.75).abs() < 0.02);
        // Gamma 2 : l^(1/2), les tons moyens s'éclaircissent.
        let g = Influence {
            gamma: 2.0,
            ..base.clone()
        };
        assert!((w(g, 16.0) - 0.5).abs() < 0.02);
    }

    /// Seuil 128 : deux valeurs seulement, de part et d'autre du gris moyen.
    #[test]
    fn threshold_gives_two_values() {
        let inf = Influence {
            threshold: 128.0,
            ..Influence::new(1.0, 8.0)
        };
        let c = image_of(64, |x, y| (x + y) / 128.0, inf);
        let cs = [c];
        let mut seen: Vec<f64> = Vec::new();
        for i in 0..80 {
            for j in 0..80 {
                let v = value(
                    &cs,
                    Channel::Size,
                    4.0,
                    Vec2::new(i as f64 - 8.0, j as f64 - 8.0),
                );
                if !seen.contains(&v) {
                    seen.push(v);
                }
            }
        }
        seen.sort_by(f64::total_cmp);
        assert_eq!(seen, [4.0, 8.0]);
        // Sombre (bas gauche) : la cible ; clair (haut droit) : la base.
        assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(5.0, 5.0)), 8.0);
        assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(60.0, 60.0)), 4.0);
    }

    /// Mode Contours sur un disque noir (rayon 20 mm) sur fond blanc : poids
    /// maximal sur le cercle, nul au centre et loin du disque.
    #[test]
    fn edges_peak_on_the_outline_of_a_disk() {
        let (c0, r0) = (Vec2::new(32.0, 32.0), 20.0);
        let disk = |x: f64, y: f64| (Vec2::new(x, y).distance(c0) - r0 + 0.5).clamp(0.0, 1.0);
        for width in [0.0, 2.0, 6.0] {
            let inf = Influence {
                edges: Some(crate::project::Edges { width }),
                ..Influence::new(1.0, 8.0)
            };
            let c = image_of(64, disk, inf.clone());
            let src = Source::new(&c);
            let w = |p: Vec2| src.weight(&inf, p).0;
            assert_eq!(w(c0), 0.0, "{width}");
            assert_eq!(w(Vec2::new(2.0, 2.0)), 0.0, "{width}");
            assert_eq!(
                w(c0 + Vec2::new(20.0 + width / 2.0 + 4.0, 0.0)),
                0.0,
                "{width}"
            );
            assert_eq!(
                w(c0 + Vec2::new(0.0, -(20.0 - width / 2.0 - 4.0))),
                0.0,
                "{width}"
            );
            // Le long de chaque rayon, le plus fort poids est sur le cercle.
            let mut top = 0.0f64;
            for k in 0..16 {
                let dir = Vec2::from_angle(TAU * k as f64 / 16.0);
                let (mut best, mut at) = (0.0, 0.0);
                for s in 0..=300 {
                    let r = s as f64 * 0.1;
                    let v = w(c0 + dir * r);
                    if v > best {
                        (best, at) = (v, r);
                    }
                }
                assert!((at - r0).abs() <= 1.0, "{width} {k} : {at}");
                assert!(best > 0.75, "{width} {k} : {best}");
                top = top.max(best);
            }
            assert!(top > 0.95, "{width} : {top}");
            // L'épaisseur élargit la bande : à 2 mm du cercle, presque rien
            // sans épaisseur (flou et Sobel seuls), bien plus avec 6 mm.
            let off = w(c0 + Vec2::new(r0 + 2.0, 0.0));
            if width == 0.0 {
                assert!(off < 0.2, "{off}");
            }
            if width == 6.0 {
                assert!(off > 0.4, "{off}");
            }
        }
    }

    /// Contours inversés : le fond et l'intérieur atteignent la cible, le
    /// contour garde la base ; le seuil s'applique à la force des contours.
    #[test]
    fn edges_can_be_inverted_and_thresholded() {
        let c0 = Vec2::new(32.0, 32.0);
        let disk = |x: f64, y: f64| (Vec2::new(x, y).distance(c0) - 20.0 + 0.5).clamp(0.0, 1.0);
        let inf = Influence {
            edges: Some(crate::project::Edges { width: 3.0 }),
            invert: true,
            threshold: 128.0,
            ..Influence::new(1.0, 8.0)
        };
        let cs = [image_of(64, disk, inf)];
        assert_eq!(value(&cs, Channel::Size, 4.0, c0), 8.0);
        assert_eq!(
            value(&cs, Channel::Size, 4.0, c0 + Vec2::new(20.0, 0.0)),
            4.0
        );
        for i in 0..64 {
            let v = value(&cs, Channel::Size, 4.0, Vec2::new(i as f64 + 0.3, 30.7));
            assert!(v == 4.0 || v == 8.0, "{v}");
        }
    }

    #[test]
    fn cull_is_reproducible_and_proportional() {
        let mut c = point(1, 0.0, 1000.0, 5.0);
        c.size.as_mut().unwrap().cull = Some(Cull {
            amount: 0.5,
            mode: CullMode::Uniform,
            seed: 3,
        });
        let cs = [c];
        let f = Field::new(&cs);
        let ch = f.channel(Channel::Size);
        let pts: Vec<Vec2> = (0..2000)
            .map(|i| Vec2::new((i % 50) as f64, (i / 50) as f64))
            .collect();
        let a: Vec<bool> = pts.iter().map(|&p| ch.culled(p)).collect();
        let b: Vec<bool> = pts.iter().map(|&p| ch.culled(p)).collect();
        assert_eq!(a, b);
        let n = a.iter().filter(|x| **x).count();
        assert!((800..1200).contains(&n), "{n}");
    }

    fn noise(inf: Influence, octaves: u32) -> Controller {
        Controller {
            size: Some(inf),
            ..Controller::new(
                1,
                Geometry::Noise {
                    scale: 17.0,
                    octaves,
                    seed: 2,
                    offset: Vec2::new(3.0, -1.0),
                },
            )
        }
    }

    #[test]
    fn noise_weight_stays_in_unit_range() {
        let mut r = crate::rng::Rng::new(1);
        let pts: Vec<Vec2> = (0..10_000)
            .map(|_| Vec2::new(r.range(-20.0, 320.0), r.range(-20.0, 320.0)))
            .collect();
        for octaves in 1..=6 {
            for contrast in [0.0, 0.3, 1.0, 2.5, 20.0] {
                for (invert, symmetric, hard_edge) in [
                    (false, false, false),
                    (true, false, false),
                    (false, true, false),
                    (false, false, true),
                    (true, true, true),
                ] {
                    let inf = Influence {
                        contrast,
                        invert,
                        symmetric,
                        hard_edge,
                        ..Influence::new(0.0, 8.0)
                    };
                    let c = noise(inf.clone(), octaves);
                    let src = Source::new(&c);
                    for &p in &pts {
                        let (w, side) = src.weight(&inf, p);
                        assert!((0.0..=1.0).contains(&w), "{w}");
                        assert!(side == 1.0 || side == -1.0);
                    }
                }
            }
        }
    }

    #[test]
    fn noise_drives_the_value_between_base_and_target() {
        let c = noise(Influence::new(0.0, 8.0), 3);
        let cs = [c.clone()];
        let vals: Vec<f64> = (0..2000)
            .map(|i| {
                value(
                    &cs,
                    Channel::Size,
                    4.0,
                    Vec2::new((i % 50) as f64 * 3.0, (i / 50) as f64 * 3.0),
                )
            })
            .collect();
        assert!(vals.iter().all(|v| (4.0..=8.0).contains(v)));
        assert!(vals.iter().any(|v| *v > 7.5) && vals.iter().any(|v| *v < 4.5));
        // Inversé : les minima du bruit atteignent la cible.
        let mut inv = c;
        inv.size.as_mut().unwrap().invert = true;
        let p = Vec2::new(10.0, 10.0);
        let a = value(&cs, Channel::Size, 4.0, p) - 4.0;
        let b = value(&[inv], Channel::Size, 4.0, p) - 4.0;
        assert!((a + b - 4.0).abs() < 1e-9, "{a} {b}");
    }

    fn repeated(wave: Wave, reach: f64, everywhere: bool) -> Controller {
        let mut c = point(1, 0.0, reach, 8.0);
        c.size.as_mut().unwrap().repeat = Some(Repeat {
            period: 20.0,
            wave,
            phase: 0.0,
            everywhere,
        });
        c
    }

    #[test]
    fn sine_repeat_everywhere_reaches_target_on_crests() {
        let cs = [repeated(Wave::Sine, 5.0, true)];
        let at = |d: f64| value(&cs, Channel::Size, 4.0, Vec2::new(d, 0.0));
        for d in [0.0, 20.0, 40.0] {
            assert!((at(d) - 8.0).abs() < 1e-3, "{d} : {}", at(d));
        }
        for d in [10.0, 30.0] {
            assert!((at(d) - 4.0).abs() < 1e-3, "{d} : {}", at(d));
        }
        // Partout : la portée (5 mm) n'atténue rien, même à 200 mm.
        assert!((at(200.0) - 8.0).abs() < 1e-3);
        // Phase de 180° : crêtes et creux échangés.
        let mut c = cs[0].clone();
        c.size.as_mut().unwrap().repeat.as_mut().unwrap().phase = 180.0;
        assert!((value(&[c], Channel::Size, 4.0, Vec2::new(10.0, 0.0)) - 8.0).abs() < 1e-3);
    }

    #[test]
    fn square_repeat_has_two_values_and_sharp_edges() {
        let cs = [repeated(Wave::Square, 5.0, true)];
        let at = |d: f64| value(&cs, Channel::Size, 4.0, Vec2::new(d, 0.0));
        let mut seen = Vec::new();
        for i in 0..=1000 {
            let v = at(i as f64 * 0.06);
            assert!(v == 8.0 || v == 4.0, "{v}");
            if !seen.contains(&v) {
                seen.push(v);
            }
        }
        assert_eq!(seen.len(), 2);
        // Transitions franches à chaque demi-période (5, 15, 25… mm).
        for k in 0..5 {
            let edge = 5.0 + 10.0 * k as f64;
            let (inside, outside) = if k % 2 == 0 { (8.0, 4.0) } else { (4.0, 8.0) };
            assert_eq!(at(edge - 1e-3), inside, "{edge}");
            assert_eq!(at(edge + 1e-3), outside, "{edge}");
        }
    }

    #[test]
    fn finite_reach_is_the_envelope_of_the_waves() {
        for wave in [Wave::Sine, Wave::Triangle, Wave::Square, Wave::Saw] {
            let c = repeated(wave, 50.0, false);
            let cs = [c.clone()];
            let inf = c.size.as_ref().unwrap();
            let mut prev = f64::INFINITY;
            for d in [0.0, 20.0, 40.0] {
                // Sur les crêtes, l'amplitude est l'atténuation habituelle.
                let amp = value(&cs, Channel::Size, 4.0, Vec2::new(d, 0.0)) - 4.0;
                assert!((amp - 4.0 * falloff(inf, d)).abs() < 1e-9, "{wave:?} {d}");
                assert!(amp < prev);
                prev = amp;
            }
            assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(60.0, 0.0)), 4.0);
        }
    }

    #[test]
    fn repeat_keeps_side_and_extension() {
        let mut c = line(Side::Left, true);
        c.size.as_mut().unwrap().repeat = Some(Repeat {
            period: 10.0,
            wave: Wave::Square,
            phase: 0.0,
            everywhere: true,
        });
        let cs = [c];
        // Bandes parallèles à la ligne prolongée, d'un seul côté.
        assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(-80.0, 1.0)), 8.0);
        assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(90.0, 5.0)), 4.0);
        assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(90.0, 10.0)), 8.0);
        assert_eq!(value(&cs, Channel::Size, 4.0, Vec2::new(90.0, -10.0)), 4.0);
    }

    #[test]
    fn square_repeat_on_angle_alternates_bands() {
        // Créneau sur le canal Angle : bandes de fentes à 0° et 90°.
        let mut c = line(Side::Both, true);
        c.size = None;
        c.angle = Some(Influence {
            repeat: Some(Repeat {
                period: 12.0,
                wave: Wave::Square,
                phase: 0.0,
                everywhere: true,
            }),
            ..Influence::new(1.0, 90.0)
        });
        let cs = [c];
        let at = |y: f64| value(&cs, Channel::Angle, 0.0, Vec2::new(5.0, y));
        assert_eq!(at(1.0), 90.0);
        assert_eq!(at(6.0), 0.0);
        assert_eq!(at(12.0), 90.0);
        assert_eq!(at(-18.0), 0.0);
    }

    #[test]
    fn crests_are_rings_around_a_point() {
        let mut c = repeated(Wave::Sine, 50.0, false);
        c.geometry = Geometry::Point {
            at: Vec2::new(50.0, 50.0),
        };
        let lines = crests(
            &c,
            Channel::Size,
            Vec2::ZERO,
            Vec2::new(100.0, 100.0),
            200,
            200,
        );
        // Deux anneaux fermés (20 et 40 mm), pas de crête à 0 ni au-delà de la portée.
        assert_eq!(lines.len(), 2);
        for l in &lines {
            assert_eq!(l.first(), l.last());
            let r = l[0].distance(Vec2::new(50.0, 50.0));
            assert!((r - 20.0).abs() < 0.1 || (r - 40.0).abs() < 0.1, "{r}");
            for p in l {
                assert!((p.distance(Vec2::new(50.0, 50.0)) - r).abs() < 0.1);
            }
        }
        // Sans répétition : rien.
        let plain = point(1, 0.0, 50.0, 8.0);
        assert!(crests(
            &plain,
            Channel::Size,
            Vec2::ZERO,
            Vec2::new(100.0, 100.0),
            50,
            50
        )
        .is_empty());
    }
}
