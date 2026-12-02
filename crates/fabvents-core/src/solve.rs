//! Solveur de taux d'ouverture : cherche par dichotomie la taille de base
//! (taille de la forme, nervure de Voronoï ou du maillage, largeur des
//! rubans) ou l'espacement de base (pas du maillage) qui donne le taux
//! d'ouverture visé, sans
//! chevauchement ni nervure plus fine que le minimum demandé. Si le taux
//! n'est pas atteignable dans ces limites, le meilleur réglage possible est
//! rendu et signalé (`reached: false`).
//!
//! Labyrinthe de Turing (R-021) : le réglage est le taux d'ouverture visé
//! de la disposition, corrigé par la sécante sans relancer la simulation.
//!
//! Pas lié à la taille (R-031) : l'espacement devient le facteur (mode
//! Proportionnel) ou l'écart (mode Écart constant). En mode Proportionnel,
//! le taux ne dépend pas de la taille (aux bords près) : régler la taille
//! est refusé (`solve.size_proportional`).
//!
//! Plaque sans perforation (R-038) : rien à régler, refusé
//! (`solve.no_perforation`).

use crate::pipeline::Pipeline;
use crate::project::{Layout, PitchMode, Project};
use crate::shape::PreparedShape;
use serde::{Deserialize, Serialize};

/// Réglage que fait varier le solveur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolveParam {
    /// Valeur de base du canal Taille.
    Size,
    /// Pas de la grille, espacement des autres dispositions.
    Spacing,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Solution {
    pub param: SolveParam,
    /// Valeur retenue (mm).
    pub value: f64,
    /// Taux d'ouverture obtenu (%).
    pub open_ratio: f64,
    /// Le taux visé est atteint (à `tolerance` près).
    pub reached: bool,
    pub bridge_min: Option<f64>,
    /// Calculs du motif effectués.
    pub evaluations: usize,
    /// La valeur est un facteur (pas proportionnel à la taille), pas une
    /// longueur.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub factor: bool,
}

/// Écart toléré sur le taux d'ouverture (points de %) : le nombre de
/// perforations varie par paliers avec l'espacement, le taux aussi.
pub const TOLERANCE: f64 = 0.25;
const ITERATIONS: usize = 40;

/// Valeur du réglage dans le projet.
pub fn get(p: &Project, param: SolveParam) -> Option<f64> {
    match param {
        SolveParam::Size => Some(p.layout.base_size(&p.shape)),
        SolveParam::Spacing if p.layout.linked_pitch().is_some() => {
            let l = p.layout.linked_pitch()?;
            Some(match l.mode {
                PitchMode::Proportional => l.factor,
                _ => l.gap,
            })
        }
        SolveParam::Spacing => match &p.layout {
            Layout::Grid(g) => Some(g.pitch_x),
            Layout::CrossHatch(c) => Some(c.step),
            Layout::Mesh(m) => Some(m.pitch),
            Layout::Truchet(t) => Some(t.side),
            l => l.base_spacing(),
        },
    }
}

/// Pas lié : le facteur ou l'écart « le long » devient `v`, celui « entre
/// les lignes » suit dans la même proportion (ou prend `v` si l'ancien est
/// nul) ; l'ondulation et le décalage alterné de la grille suivent le pas
/// obtenu.
fn set_linked(p: &mut Project, v: f64) {
    let d = PreparedShape::new(&p.shape).reference_diameter(p.shape.size, 0.0);
    let Some(link) = p.layout.pitch_link_mut() else {
        return;
    };
    let before = link.along(d);
    let (along, across) = match link.mode {
        PitchMode::Proportional => (&mut link.factor, &mut link.factor_across),
        _ => (&mut link.gap, &mut link.gap_across),
    };
    *across = if *along > 0.0 {
        *across * v / *along
    } else {
        v
    };
    *along = v;
    let after = link.along(d);
    if let Layout::Grid(g) = &mut p.layout {
        if before > 0.0 {
            scale_grid_extras(g, after / before);
        }
    }
}

/// L'ondulation et le décalage alterné (pavage de triangles) suivent le pas
/// de la grille : le motif garde ses proportions.
fn scale_grid_extras(g: &mut crate::project::Grid, s: f64) {
    if let Some(a) = &mut g.alternate {
        a.offset_x *= s;
        a.offset_y *= s;
    }
    if let Some(w) = &mut g.wave {
        w.amplitude *= s;
        w.wavelength *= s;
    }
}

/// Fixe le réglage. Grille : le pas vertical suit dans la même proportion.
pub fn set(p: &mut Project, param: SolveParam, v: f64) {
    if param == SolveParam::Spacing && p.layout.linked_pitch().is_some() {
        set_linked(p, v);
        return;
    }
    match param {
        SolveParam::Size => match &mut p.layout {
            Layout::Voronoi(l) => l.rib = v,
            Layout::Mesh(l) => l.rib = v,
            Layout::Flow(l) => l.width = v,
            Layout::Turing(l) => l.open = v,
            Layout::Truchet(l) => l.width = v,
            Layout::Veins(l) => {
                // Largeurs au tronc et aux pointes dans la même proportion.
                if l.trunk > 0.0 {
                    l.tip *= v / l.trunk;
                }
                l.trunk = v;
            }
            _ => p.shape.size = v,
        },
        SolveParam::Spacing => match &mut p.layout {
            Layout::Grid(g) => {
                let k = if g.pitch_x > 0.0 {
                    g.pitch_y / g.pitch_x
                } else {
                    1.0
                };
                if g.pitch_x > 0.0 {
                    scale_grid_extras(g, v / g.pitch_x);
                }
                g.pitch_x = v;
                g.pitch_y = v * k;
            }
            Layout::CrossHatch(c) => {
                let k = if c.step > 0.0 {
                    c.line_spacing / c.step
                } else {
                    1.0
                };
                c.step = v;
                c.line_spacing = v * k;
            }
            Layout::Random(l) => l.spacing = v,
            Layout::Spiral(l) => {
                let k = if l.spacing > 0.0 {
                    l.pitch / l.spacing
                } else {
                    1.0
                };
                l.spacing = v;
                l.pitch = v * k;
            }
            Layout::Concentric(l) => {
                let k = if l.spacing > 0.0 {
                    l.pitch / l.spacing
                } else {
                    1.0
                };
                l.spacing = v;
                l.pitch = v * k;
            }
            Layout::Contour(l) => {
                // Le pas entre rangées suit dans la même proportion (un
                // retrait réglé reste tel quel).
                let k = if l.spacing > 0.0 {
                    l.pitch / l.spacing
                } else {
                    1.0
                };
                l.spacing = v;
                l.pitch = v * k;
            }
            Layout::Fibonacci(l) => l.spacing = v,
            Layout::Path(l) => l.spacing = v,
            Layout::Voronoi(l) => l.spacing = v,
            Layout::Flow(l) => l.spacing = v,
            Layout::Mesh(l) => l.pitch = v,
            Layout::Polar(l) => l.pitch = v,
            Layout::Turing(l) => l.scale = v,
            Layout::Veins(l) => l.spacing = v,
            Layout::Truchet(l) => l.side = v,
            Layout::Script(_) => {}
        },
    }
}

/// Mesure d'un réglage : taux d'ouverture et respect des nervures.
struct Probe {
    ratio: f64,
    ok: bool,
    bridge: Option<f64>,
}

/// Projet réglé pour viser `target` % d'ouverture, et le bilan.
pub fn solve_open_ratio(
    p: &Project,
    target: f64,
    param: SolveParam,
) -> Result<(Project, Solution), &'static str> {
    if !p.perforate {
        return Err("solve.no_perforation");
    }
    if matches!(p.layout, Layout::Turing(_)) {
        return solve_turing(p, target, param);
    }
    // Nervures : chaque essai refait toute la croissance, et l'élagage rend
    // le taux irrégulier ; pas de solveur (ADR-0016).
    if matches!(p.layout, Layout::Veins(_)) {
        return Err("solve.unsupported");
    }
    let link = p.layout.linked_pitch().map(|l| l.mode);
    if param == SolveParam::Size && link == Some(PitchMode::Proportional) {
        return Err("solve.size_proportional");
    }
    let start = get(p, param).ok_or("solve.unsupported")?;
    if !(target.is_finite() && target > 0.0 && target < 100.0) {
        return Err("solve.target_range");
    }
    let mut pipeline = Pipeline::new();
    // Le taux d'ouverture ne dépend pas de la gravure.
    pipeline.skip_engraving = true;
    let mut evaluations = 0usize;
    let mut work = p.clone();
    let min_bridge = p.fabrication.min_bridge;
    let mut probe = |v: f64| -> Option<Probe> {
        set(&mut work, param, v);
        evaluations += 1;
        let f = pipeline.compute(&work);
        if f.has_errors() || f.holes.is_empty() {
            return None;
        }
        let m = &f.metrics;
        Some(Probe {
            ratio: m.open_ratio,
            ok: m.overlaps == 0
                && m.thin_bridges == 0
                && m.bridge_min.is_none_or(|b| b >= min_bridge - 1e-9),
            bridge: m.bridge_min,
        })
    };
    // Sens : la taille ouvre (sauf une nervure), l'espacement ferme (sauf le
    // pas du maillage, dont la nervure ne change pas).
    let rib = matches!(p.layout, Layout::Voronoi(_) | Layout::Mesh(_));
    let opens = match param {
        SolveParam::Size => !rib,
        SolveParam::Spacing => matches!(p.layout, Layout::Mesh(_)),
    };
    let (lo_limit, hi_limit) = match (param, &p.layout) {
        (SolveParam::Size, _) if rib => (min_bridge.max(0.05), start.max(1.0) * 8.0),
        (SolveParam::Size, _) => (p.fabrication.min_size.max(0.05), start.max(1.0) * 8.0),
        // Pas lié : un facteur (> 0) ou un écart (≥ 0).
        (SolveParam::Spacing, _) if link == Some(PitchMode::Proportional) => {
            (0.05, start.max(1.0) * 8.0)
        }
        (SolveParam::Spacing, _) if link == Some(PitchMode::Gap) => (0.0, start.max(1.0) * 8.0),
        (SolveParam::Spacing, _) => (0.2, start.max(1.0) * 8.0),
    };
    // Valeur la plus ouvrante qui respecte encore les nervures : on part de
    // la valeur actuelle et on avance vers l'ouverture tant que c'est permis.
    let more_open = |a: f64, b: f64| if opens { a.max(b) } else { a.min(b) };
    // Maillage (pas) et écart constant (taille) : la nervure ne dépend pas
    // du réglage, toute valeur la respecte. Le plus ouvert est la valeur au
    // plus grand taux (au-delà, les perforations perdues au bord
    // l'emportent), cherchée par échantillons.
    let sampled = match (param, &p.layout) {
        (SolveParam::Spacing, Layout::Mesh(m)) => {
            let lo = (1.05 * m.rib).max(lo_limit);
            Some((lo, (4.0 * start).max(2.0 * lo)))
        }
        (SolveParam::Size, _) if link == Some(PitchMode::Gap) => Some((lo_limit, hi_limit)),
        _ => None,
    };
    let limit = if let Some((lo, hi)) = sampled {
        let mut best: Option<(f64, f64)> = None;
        for k in 0..=24 {
            let v = lo * (hi / lo).powf(k as f64 / 24.0);
            if let Some(pr) = probe(v).filter(|pr| pr.ok) {
                if best.is_none_or(|b| pr.ratio > b.1) {
                    best = Some((v, pr.ratio));
                }
            }
        }
        best.ok_or("solve.no_feasible")?.0
    } else {
        let (mut safe, mut unsafe_) = match probe(start) {
            Some(pr) if pr.ok => (start, if opens { hi_limit } else { lo_limit }),
            _ => (if opens { lo_limit } else { hi_limit }, start),
        };
        if !probe(safe).is_some_and(|pr| pr.ok) {
            return Err("solve.no_feasible");
        }
        for _ in 0..ITERATIONS {
            let mid = 0.5 * (safe + unsafe_);
            match probe(mid) {
                Some(pr) if pr.ok => safe = mid,
                _ => unsafe_ = mid,
            }
            if (safe - unsafe_).abs() < 1e-4 {
                break;
            }
        }
        safe
    };
    let at_limit = probe(limit).ok_or("solve.no_feasible")?;
    // Valeur la moins ouvrante du domaine (pour encadrer la cible).
    let closed_end = if opens { lo_limit } else { hi_limit };
    let finish = |v: f64, probe: &mut dyn FnMut(f64) -> Option<Probe>| -> (Project, Solution) {
        let pr = probe(v);
        let mut out = p.clone();
        set(&mut out, param, v);
        let ratio = pr.as_ref().map_or(0.0, |x| x.ratio);
        (
            out,
            Solution {
                param,
                value: v,
                open_ratio: ratio,
                reached: (ratio - target).abs() <= TOLERANCE,
                bridge_min: pr.and_then(|x| x.bridge),
                evaluations: 0,
                factor: param == SolveParam::Spacing && link == Some(PitchMode::Proportional),
            },
        )
    };
    if at_limit.ratio < target {
        // Taux visé trop élevé : le plus ouvert possible, signalé.
        let (proj, mut sol) = finish(limit, &mut probe);
        sol.reached = false;
        sol.evaluations = evaluations;
        return Ok((proj, sol));
    }
    // Dichotomie entre la limite et l'extrémité fermée.
    let (mut open_v, mut closed_v) = (limit, closed_end);
    for _ in 0..ITERATIONS {
        let mid = 0.5 * (open_v + closed_v);
        match probe(mid) {
            Some(pr) if pr.ratio >= target => open_v = mid,
            _ => closed_v = mid,
        }
        if (open_v - closed_v).abs() < 1e-4 {
            break;
        }
    }
    // La valeur la plus proche de la cible, arrondie au centième.
    let candidates = [open_v, closed_v, (open_v * 100.0).round() / 100.0];
    let mut best: Option<(f64, f64)> = None;
    for v in candidates {
        let v = more_open(v.min(hi_limit).max(lo_limit), v);
        if let Some(pr) = probe(v).filter(|pr| pr.ok) {
            if best.is_none_or(|b| (pr.ratio - target).abs() < (b.1 - target).abs()) {
                best = Some((v, pr.ratio));
            }
        }
    }
    let v = best.map_or(open_v, |b| b.0);
    let (proj, mut sol) = finish(v, &mut probe);
    sol.evaluations = evaluations;
    Ok((proj, sol))
}

/// Labyrinthe de Turing : le taux visé de la disposition règle déjà le
/// seuil ; quelques pas de la sécante sur ce taux corrigent l'écart dû au
/// bord et aux petites perforations retirées. Un seul pipeline : la
/// simulation est faite une fois, chaque essai ne refait que les contours.
/// Si les nervures deviennent trop fines, le taux le plus haut qui les
/// respecte est cherché par dichotomie (`reached: false`). L'échelle ne
/// règle pas le taux : `solve.unsupported`.
fn solve_turing(
    p: &Project,
    target: f64,
    param: SolveParam,
) -> Result<(Project, Solution), &'static str> {
    if param != SolveParam::Size {
        return Err("solve.unsupported");
    }
    if !(target.is_finite() && target > 0.0 && target < 100.0) {
        return Err("solve.target_range");
    }
    let mut pipeline = Pipeline::new();
    // Le taux d'ouverture ne dépend pas de la gravure.
    pipeline.skip_engraving = true;
    let mut evaluations = 0usize;
    let mut work = p.clone();
    let min_bridge = p.fabrication.min_bridge;
    let mut probe = |v: f64| -> Option<Probe> {
        set(&mut work, SolveParam::Size, v);
        evaluations += 1;
        let f = pipeline.compute(&work);
        if f.has_errors() {
            return None;
        }
        let m = &f.metrics;
        Some(Probe {
            ratio: m.open_ratio,
            ok: m.overlaps == 0
                && m.thin_bridges == 0
                && m.bridge_min.is_none_or(|b| b >= min_bridge - 1e-9),
            bridge: m.bridge_min,
        })
    };
    let bounded = |v: f64| v.clamp(0.5, 99.5);
    let mut v = bounded(target);
    let mut pr = probe(v).ok_or("solve.no_feasible")?;
    for _ in 0..6 {
        if (pr.ratio - target).abs() <= TOLERANCE / 2.0 {
            break;
        }
        let next = bounded(v + (target - pr.ratio));
        if next == v {
            break;
        }
        v = next;
        pr = probe(v).ok_or("solve.no_feasible")?;
    }
    let mut reached = (pr.ratio - target).abs() <= TOLERANCE;
    if !pr.ok {
        let (mut lo, mut hi) = (0.5, v);
        if !probe(lo).is_some_and(|x| x.ok) {
            return Err("solve.no_feasible");
        }
        for _ in 0..12 {
            let mid = 0.5 * (lo + hi);
            if probe(mid).is_some_and(|x| x.ok) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        v = lo;
        pr = probe(v).ok_or("solve.no_feasible")?;
        reached = false;
    }
    let mut out = p.clone();
    set(&mut out, SolveParam::Size, v);
    Ok((
        out,
        Solution {
            param,
            value: v,
            open_ratio: pr.ratio,
            reached,
            bridge_min: pr.bridge,
            evaluations,
            factor: false,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{Grid, GridPattern, Plate};

    fn grid() -> Project {
        Project {
            layout: Layout::Grid(Grid {
                pattern: GridPattern::Hexagonal,
                pitch_x: 6.0,
                pitch_y: 6.0,
                ..Grid::default()
            }),
            plate: Plate {
                width: 120.0,
                height: 80.0,
                margin: 5.0,
                ..Plate::default()
            },
            ..Project::default()
        }
    }

    #[test]
    fn size_hits_the_target() {
        let p = grid();
        let (q, s) = solve_open_ratio(&p, 40.0, SolveParam::Size).unwrap();
        assert!(s.reached, "{s:?}");
        assert!((s.open_ratio - 40.0).abs() <= TOLERANCE);
        assert_eq!(get(&q, SolveParam::Size), Some(s.value));
        assert!(s.bridge_min.unwrap() >= p.fabrication.min_bridge);
    }

    #[test]
    fn spacing_hits_the_target() {
        let (_, s) = solve_open_ratio(&grid(), 25.0, SolveParam::Spacing).unwrap();
        assert!(s.reached, "{s:?}");
    }

    #[test]
    fn wave_follows_the_solved_pitch() {
        let mut p = grid();
        if let Layout::Grid(g) = &mut p.layout {
            g.wave = Some(crate::project::GridWave {
                amplitude: 1.5,
                wavelength: 30.0,
                ..Default::default()
            });
        }
        set(&mut p, SolveParam::Spacing, 9.0);
        let Layout::Grid(g) = &p.layout else {
            unreachable!()
        };
        let w = g.wave.as_ref().unwrap();
        assert!((w.amplitude - 2.25).abs() < 1e-12 && (w.wavelength - 45.0).abs() < 1e-12);
    }

    #[test]
    fn contour_rows_follow_the_solved_spacing() {
        let mut p = grid();
        p.layout = Layout::Contour(crate::project::ContourLayout {
            pitch: 6.0,
            spacing: 5.0,
            ..Default::default()
        });
        assert_eq!(get(&p, SolveParam::Spacing), Some(5.0));
        set(&mut p, SolveParam::Spacing, 7.5);
        let Layout::Contour(c) = &p.layout else {
            unreachable!()
        };
        assert_eq!((c.spacing, c.pitch), (7.5, 9.0));
        let (_, s) = solve_open_ratio(&p, 12.0, SolveParam::Size).unwrap();
        assert!(s.reached, "{s:?}");
    }

    #[test]
    fn unreachable_target_gives_the_best_possible() {
        // 95 % d'ouverture avec des nervures d'au moins 1 mm : impossible.
        let (_, s) = solve_open_ratio(&grid(), 95.0, SolveParam::Size).unwrap();
        assert!(!s.reached);
        // Pas de 6 mm, nervure 1 mm, marge 5 mm : environ 46 % au plus.
        assert!(s.open_ratio > 40.0 && s.open_ratio < 95.0, "{s:?}");
        assert!(s.bridge_min.unwrap() >= 1.0 - 1e-6);
    }

    fn linked(mode: crate::project::PitchMode) -> Project {
        let mut p = grid();
        if let Some(l) = p.layout.pitch_link_mut() {
            l.mode = mode;
        }
        p.shape.size = 4.0;
        p.fabrication.min_bridge = 0.5;
        p
    }

    #[test]
    fn linked_pitch_solves_the_gap_or_the_factor() {
        use crate::project::PitchMode;
        // Écart constant : le solveur règle l'écart (« entre » suit).
        let p = linked(PitchMode::Gap);
        assert_eq!(get(&p, SolveParam::Spacing), Some(1.5));
        let (q, s) = solve_open_ratio(&p, 30.0, SolveParam::Spacing).unwrap();
        assert!(s.reached && !s.factor, "{s:?}");
        let l = q.layout.linked_pitch().unwrap();
        assert_eq!((l.gap, l.gap_across), (s.value, s.value));
        assert!(s.bridge_min.unwrap() >= 0.5 - 1e-9);
        // … ou la taille, à nervure constante.
        let (q, s) = solve_open_ratio(&p, 42.0, SolveParam::Size).unwrap();
        assert!(s.reached, "{s:?}");
        assert_eq!(q.layout.linked_pitch().unwrap().gap, 1.5);
        // Proportionnel : le facteur.
        let p = linked(PitchMode::Proportional);
        let (q, s) = solve_open_ratio(&p, 30.0, SolveParam::Spacing).unwrap();
        assert!(s.reached && s.factor, "{s:?}");
        assert_eq!(q.layout.linked_pitch().unwrap().factor, s.value);
        assert_eq!(q.shape.size, 4.0);
        // La taille n'y change pas le taux : refusé.
        assert_eq!(
            solve_open_ratio(&p, 30.0, SolveParam::Size).unwrap_err(),
            "solve.size_proportional"
        );
    }

    #[test]
    fn voronoi_rib_closes_when_it_grows() {
        let mut p = grid();
        p.layout = Layout::Voronoi(crate::project::Voronoi::default());
        let (_, s) = solve_open_ratio(&p, 50.0, SolveParam::Size).unwrap();
        assert!(s.reached, "{s:?}");
    }
}
