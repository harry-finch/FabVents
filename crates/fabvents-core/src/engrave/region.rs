//! Région où un calque grave : son masque dans la plaque réduite de la
//! marge, privé des obstacles (perforations, découpes, trous de fixation,
//! zones réservées) élargis de la garde. Contours en polygones (booléens
//! `i_overlay`), à lire en pair-impair.
//!
//! Les polygones des obstacles sont tracés **à l'extérieur** du contour
//! élargi exact (élargissement augmenté de la flèche) : un trait découpé
//! sur eux reste à la garde au moins.

use super::{Obstacles, TOL};
use crate::boolean::offset;
use crate::contour::Contour;
use crate::geom::{bulge_angle, bulge_arc, signed_area, Vec2};
use crate::project::{EngraveMask, Plate};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::overlay::FloatOverlay;

type P = [f64; 2];

fn to_p(pts: &[Vec2]) -> Vec<P> {
    pts.iter().map(|v| [v.x, v.y]).collect()
}

/// Booléen de deux ensembles de contours (règle non nulle) ; contours du
/// résultat, extérieurs et trous mêlés (lecture pair-impair).
fn overlay(subj: &[Vec<Vec2>], clip: &[Vec<Vec2>], rule: OverlayRule) -> Vec<Vec<Vec2>> {
    if subj.is_empty() {
        return Vec::new();
    }
    if clip.is_empty() {
        return match rule {
            OverlayRule::Intersect => Vec::new(),
            _ => subj.to_vec(),
        };
    }
    let s: Vec<Vec<P>> = subj.iter().map(|c| to_p(c)).collect();
    let c: Vec<Vec<P>> = clip.iter().map(|c| to_p(c)).collect();
    FloatOverlay::with_subj_and_clip(&s, &c)
        .overlay(rule, FillRule::NonZero)
        .into_iter()
        .flatten()
        .filter(|c| c.len() >= 3)
        .map(|c| c.iter().map(|p| Vec2::new(p[0], p[1])).collect())
        .collect()
}

/// Segments d'un arc de rayon `r` et d'angle `theta` (rad) pour une flèche
/// au plus `tol`, sans plafond.
fn arc_count(r: f64, theta: f64, tol: f64) -> usize {
    if r <= tol {
        return ((theta.abs() / (std::f64::consts::PI / 6.0)).ceil() as usize).max(1);
    }
    let step = 2.0 * (1.0 - tol / r).acos();
    ((theta.abs() / step).ceil() as usize).clamp(1, 100_000)
}

/// Polygone d'un disque : sommets sur le cercle (`outside` faux, polygone
/// inscrit), ou côtés tangents au cercle (polygone circonscrit).
fn disc(center: Vec2, radius: f64, outside: bool) -> Vec<Vec2> {
    let n = arc_count(radius, std::f64::consts::TAU, TOL).max(12);
    let half = std::f64::consts::PI / n as f64;
    let r = if outside { radius / half.cos() } else { radius };
    (0..n)
        .map(|k| center + Vec2::from_angle(2.0 * half * k as f64) * r)
        .collect()
}

/// Polygone inscrit d'un contour exact, flèche au plus `TOL` (arcs sans
/// plafond de segments).
fn fine(c: &Contour) -> Vec<Vec2> {
    match *c {
        Contour::Circle { center, radius } => disc(center, radius, false),
        Contour::Path(ref v) => {
            let n = v.len();
            let mut out = Vec::new();
            for i in 0..n {
                let a = v[i];
                out.push(a.p);
                if a.bulge != 0.0 {
                    let b = v[(i + 1) % n].p;
                    let (c, r) = bulge_arc(a.p, b, a.bulge);
                    let theta = bulge_angle(a.bulge);
                    let segs = arc_count(r, theta, TOL);
                    let start = (a.p - c).angle();
                    for k in 1..segs {
                        out.push(c + Vec2::from_angle(start + theta * k as f64 / segs as f64) * r);
                    }
                }
            }
            out
        }
    }
}

/// Plaque réduite de la marge.
pub fn plate_inset(plate: &Plate) -> Vec<Vec<Vec2>> {
    let c = fine(&plate.contour());
    offset(&[c], -plate.margin)
}

/// Région du masque dans la plaque réduite de la marge (avant les
/// obstacles).
pub fn mask(mask: &EngraveMask, plate: &Plate) -> Vec<Vec<Vec2>> {
    match mask {
        EngraveMask::Zone => plate.perforable(),
        EngraveMask::Dial {
            center,
            outer,
            inner,
        } => {
            let ring = overlay(
                &[disc(*center, *outer, false)],
                &plate_inset(plate),
                OverlayRule::Intersect,
            );
            if *inner > 0.0 {
                overlay(
                    &ring,
                    &[disc(*center, *inner, true)],
                    OverlayRule::Difference,
                )
            } else {
                ring
            }
        }
        EngraveMask::Curve(c) => {
            let poly = crate::curve::flatten(c, TOL);
            if poly.len() < 3 {
                return Vec::new();
            }
            overlay(&[poly], &plate_inset(plate), OverlayRule::Intersect)
        }
    }
}

/// Contours des obstacles élargis de `guard` (mm), orientés dans le sens
/// trigonométrique, tracés à l'extérieur du contour élargi exact.
pub fn obstacles(obs: &Obstacles, guard: f64) -> Vec<Vec<Vec2>> {
    let mut out = Vec::new();
    // Contours quelconques : polygones inscrits (flèche TOL), élargis par
    // i_overlay de la garde plus deux flèches (jonctions arrondies : flèche
    // relative 8·10⁻⁴, couverte par le millième ajouté).
    let mut free = Vec::new();
    for c in obs.cuts {
        match c {
            Contour::Circle { center, radius } => out.push(disc(*center, radius + guard, true)),
            c => {
                let pts = fine(c);
                if pts.len() >= 3 {
                    free.push(pts);
                }
            }
        }
    }
    for r in obs.reserved {
        if r.core.len() == 1 {
            out.push(disc(r.core[0], r.round + guard, true));
        } else {
            let pts = fine(&r.contour());
            if pts.len() >= 3 {
                free.push(pts);
            }
        }
    }
    if !free.is_empty() {
        // i_overlay lit un contour horaire comme un trou : tout dans le
        // sens trigonométrique.
        for c in &mut free {
            if signed_area(c) < 0.0 {
                c.reverse();
            }
        }
        out.extend(offset(&free, (guard + 2.0 * TOL) * 1.001));
    }
    for c in &mut out {
        if signed_area(c) < 0.0 {
            c.reverse();
        }
    }
    out
}

/// Région du masque privée des obstacles.
pub fn subtract(base: &[Vec<Vec2>], avoid: &[Vec<Vec2>]) -> Vec<Vec<Vec2>> {
    if avoid.is_empty() {
        return base.to_vec();
    }
    overlay(base, avoid, OverlayRule::Difference)
}
