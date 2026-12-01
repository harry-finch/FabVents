//! Générateurs de traits : chacun couvre la boîte du masque de polylignes
//! échantillonnées assez finement pour que la simplification à la
//! tolérance du projet garde la forme exacte. La découpe par le masque et
//! l'évitement des perforations viennent après (`clip`).

use super::{Polyline, MAX_POINTS};
use crate::geom::Vec2;
use crate::project::{EngraveMask, Generator, Waves};
use std::f64::consts::TAU;

/// Repère d'un générateur : boîte du masque et son centre (centre du
/// cadran, ou milieu de la boîte).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GenFrame {
    pub min: Vec2,
    pub max: Vec2,
    pub center: Vec2,
}

impl GenFrame {
    /// Repère de la région du masque (`None` si elle est vide).
    pub fn of(region: &[Vec<Vec2>], mask: &EngraveMask) -> Option<GenFrame> {
        let mut pts = region.iter().flatten();
        let first = *pts.next()?;
        let (mut min, mut max) = (first, first);
        for p in pts {
            min = Vec2::new(min.x.min(p.x), min.y.min(p.y));
            max = Vec2::new(max.x.max(p.x), max.y.max(p.y));
        }
        let center = match mask {
            EngraveMask::Dial { center, .. } => *center,
            _ => min.lerp(max, 0.5),
        };
        Some(GenFrame { min, max, center })
    }

    /// Boîte, dans le repère tourné de `angle` (radians) autour du centre.
    fn local_box(&self, angle: f64) -> (Vec2, Vec2) {
        let corners = [
            self.min,
            Vec2::new(self.max.x, self.min.y),
            self.max,
            Vec2::new(self.min.x, self.max.y),
        ];
        let mut lo = Vec2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for c in corners {
            let q = (c - self.center).rotated(-angle);
            lo = Vec2::new(lo.x.min(q.x), lo.y.min(q.y));
            hi = Vec2::new(hi.x.max(q.x), hi.y.max(q.y));
        }
        (lo, hi)
    }
}

/// Champ du réglage qui fixe la densité des traits (message
/// `engraving.too_dense`).
pub fn density_field(g: &Generator) -> &'static str {
    match g {
        Generator::Waves(_) => "spacing",
    }
}

/// Polylignes du générateur sur la boîte du repère, dans l'ordre de
/// génération. `Err(n)` : `n` points seraient échantillonnés, plus que
/// [`MAX_POINTS`].
pub fn generate(g: &Generator, frame: &GenFrame, tol: f64) -> Result<Vec<Polyline>, usize> {
    match g {
        Generator::Waves(w) => waves(w, frame, tol),
    }
}

/// Pas d'échantillonnage le long d'une sinusoïde d'amplitude `a` et de
/// longueur d'onde `l` : flèche des cordes au plus `tol / 4`.
pub fn sine_step(a: f64, l: f64, tol: f64) -> f64 {
    if a <= 0.0 {
        return f64::INFINITY;
    }
    let k = TAU / l;
    let curvature = a * k * k;
    let e = (tol / 4.0).max(1e-6);
    (8.0 * e / curvature).sqrt().min(l / 16.0)
}

/// Vagues : ligne k d'équation y = k·d + A·sin(2πx / λ + k·α) dans le repère
/// tourné de l'angle autour du centre ; lignes parcourues dans le sens des x
/// croissants, de bas en haut.
fn waves(w: &Waves, f: &GenFrame, tol: f64) -> Result<Vec<Polyline>, usize> {
    let angle = w.angle.to_radians();
    let (lo, hi) = f.local_box(angle);
    let d = w.spacing;
    let a = w.amplitude;
    let k0 = ((lo.y - a) / d).floor();
    let k1 = ((hi.y + a) / d).ceil();
    let lines = (k1 - k0 + 1.0).max(0.0);
    let span = hi.x - lo.x;
    let step = sine_step(a, w.wavelength, tol);
    let segs = if step.is_finite() {
        (span / step).ceil().max(1.0)
    } else {
        1.0
    };
    let total = lines * (segs + 1.0);
    if !total.is_finite() || total > MAX_POINTS as f64 {
        return Err(if total.is_finite() {
            total as usize
        } else {
            usize::MAX
        });
    }
    let (lines, segs) = (lines as i64, segs as usize);
    let phase = w.phase.to_radians();
    let k_wave = TAU / w.wavelength;
    let (sin_a, cos_a) = angle.sin_cos();
    let to_world =
        |x: f64, y: f64| f.center + Vec2::new(x * cos_a - y * sin_a, x * sin_a + y * cos_a);
    let mut out = Vec::with_capacity(lines as usize);
    for i in 0..lines {
        let k = k0 + i as f64;
        let mut pts = Vec::with_capacity(segs + 1);
        for j in 0..=segs {
            let x = lo.x + span * j as f64 / segs as f64;
            let y = k * d
                + if a > 0.0 {
                    a * (k_wave * x + k * phase).sin()
                } else {
                    0.0
                };
            pts.push(to_world(x, y));
        }
        out.push(Polyline::open(pts));
    }
    Ok(out)
}
