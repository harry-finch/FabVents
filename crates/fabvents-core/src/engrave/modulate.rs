//! Gravure modulée par les contrôleurs (R-035, ADR-0023).
//!
//! Un calque choisit, canal par canal, de suivre les contrôleurs du projet
//! (ceux de la perforation, mélangés selon ADR-0004) :
//!
//! ```text
//! Taille      → amplitude des traits (mm), valeur de base : l'amplitude du calque
//! Espacement  → écart entre traits voisins (mm), base : l'écart du calque
//! Angle       → déphasage ajouté (degrés), base : 0
//! Forme       → mélange w ∈ [0, 1] avec le second générateur, base : 0
//! ```
//!
//! Les familles ordonnées (lignes : vagues, clous de Paris ; anneaux :
//! rosette, grain d'orge, moiré, rose des vents) sont calculées ici, sur une
//! grille de colonnes commune à tous les traits d'une famille (abscisse x
//! dans le repère tourné, ou angle θ autour du centre) :
//!
//! 1. ligne de base de chaque trait : k·d (écart non suivi), ou écart
//!    **intégré le long de la normale**, de proche en proche depuis le trait
//!    0 (b_k = b_{k−1} + d(point de b_{k−1})) : les lignes de base sont
//!    strictement ordonnées dans chaque colonne, quel que soit le champ ;
//! 2. ondulation U = (1 − w)·U₁ + w·U₂ : U₁ celle du générateur du calque
//!    (amplitude et déphasage modulés), U₂ celle du second générateur, au
//!    même trait k et au même paramètre (même nature de traits) ;
//! 3. **borne** : dans chaque colonne, deux traits voisins restent séparés
//!    d'une marge μ (trois tolérances, élargies selon la pente). Quand ils ne
//!    le seraient pas, l'ondulation des deux traits est ramenée sous la
//!    moitié de leur plus petit écart de base moins la marge ; un trait ainsi
//!    borné peut en contraindre un autre, jusqu'à ce que la colonne soit
//!    ordonnée (au pire, toute la colonne bornée : ordonnée par
//!    construction). Les points bornés sont comptés
//!    (`engraving.amplitude_bounded`).
//!
//! Deux colonnes voisines ordonnées donnent des segments qui ne se croisent
//! pas (droites : même abscisse ; anneaux : cordes d'un même secteur de
//! moins d'un demi-tour) ; la marge couvre la simplification.
//!
//! Le soleil, les spirales et le spirographe n'ont pas d'écart : leur
//! amplitude et leur déphasage passent par [`super::generate::Modulation`]
//! (implémentée par [`Controls`]).

use super::generate::{sine_step, GenFrame, Modulation};
use super::{Polyline, MAX_POINTS};
use crate::field::{ChannelField, Field};
use crate::geom::Vec2;
use crate::project::{Channel, EngraveLayer, Generator, Nature};
use crate::trig::{cos_sin_deg, powf};

/// Canaux qu'un calque suit effectivement : suivis, compris par son
/// générateur et pilotés par au moins un contrôleur.
pub struct Controls<'a> {
    pub size: Option<ChannelField<'a>>,
    pub spacing: Option<ChannelField<'a>>,
    pub angle: Option<ChannelField<'a>>,
    pub morph: Option<ChannelField<'a>>,
    /// Second générateur (avec le canal Forme seulement).
    pub blend: Option<&'a Generator>,
}

impl<'a> Controls<'a> {
    /// Canaux actifs du calque. Le second générateur doit être de même
    /// nature (vérifié par [`super::validate_layer`]).
    pub fn of(layer: &'a EngraveLayer, field: &'a Field<'a>) -> Controls<'a> {
        let g = &layer.generator;
        let take = |ch: Channel| {
            if !layer.follow.channel(ch) || !g.follows(ch) {
                return None;
            }
            let c = field.channel(ch);
            (!c.is_empty()).then_some(c)
        };
        let morph = take(Channel::Morph).filter(|_| layer.blend.is_some());
        Controls {
            size: take(Channel::Size),
            spacing: take(Channel::Spacing),
            angle: take(Channel::Angle),
            blend: morph.as_ref().and(layer.blend.as_ref()),
            morph,
        }
    }

    /// Aucun canal actif : le calque se calcule comme sans contrôleur.
    pub fn is_empty(&self) -> bool {
        self.size.is_none()
            && self.spacing.is_none()
            && self.angle.is_none()
            && self.morph.is_none()
    }

    /// Plus petit écart possible (mm) pour un écart de base `d`.
    pub fn spacing_min(&self, d: f64) -> f64 {
        match &self.spacing {
            Some(c) => c.bounds(d).0,
            None => d,
        }
    }

    fn spacing_at(&self, d: f64, p: Vec2) -> f64 {
        match &self.spacing {
            Some(c) => c.value(d, p),
            None => d,
        }
    }

    fn blend_at(&self, p: Vec2) -> f64 {
        match &self.morph {
            Some(c) => c.value(0.0, p).clamp(0.0, 1.0),
            None => 0.0,
        }
    }
}

impl Modulation for Controls<'_> {
    fn amplitude(&self, base: f64, at: Vec2) -> f64 {
        match &self.size {
            Some(c) => c.value(base, at),
            None => base,
        }
    }

    fn amplitude_max(&self, base: f64) -> f64 {
        match &self.size {
            Some(c) => {
                let (lo, hi) = c.bounds(base);
                lo.abs().max(hi.abs())
            }
            None => base,
        }
    }

    fn phase(&self, at: Vec2) -> f64 {
        match &self.angle {
            Some(c) => c.value(0.0, at),
            None => 0.0,
        }
    }
}

/// Familles d'un générateur de lignes ou d'anneaux (grain d'orge, moiré :
/// deux familles ; clous de Paris : deux directions).
pub fn family_count(g: &Generator) -> usize {
    match g {
        Generator::Barleycorn(_) | Generator::Moire(_) | Generator::Hobnail(_) => 2,
        _ => 1,
    }
}

/// Écart de base d'un générateur de lignes ou d'anneaux (mm ; 0 sinon).
pub fn base_spacing(g: &Generator) -> f64 {
    match g {
        Generator::Waves(w) => w.spacing,
        Generator::Hobnail(h) => h.spacing,
        Generator::Rosette(r) => r.spacing,
        Generator::Barleycorn(b) => b.spacing,
        Generator::Moire(o) => o.spacing,
        Generator::Compass(c) => c.spacing,
        _ => 0.0,
    }
}

/// Amplitude principale d'un générateur (mm ; 0 sans ondulation).
pub fn base_amplitude(g: &Generator) -> f64 {
    match g {
        Generator::Waves(w) => w.amplitude,
        Generator::Rosette(r) => r.amplitude,
        Generator::Barleycorn(b) => b.amplitude,
        Generator::Moire(o) => o.amplitude,
        Generator::Compass(c) => c.amplitude,
        Generator::Sunburst(b) => b.amplitude,
        Generator::Spirals(s) => s.amplitude,
        Generator::Spirograph(_) | Generator::Hobnail(_) => 0.0,
    }
}

/// Ondulation et enveloppe (plus grande valeur absolue sur un tour ou une
/// période) du trait k de la famille `family`, au paramètre `t` (x en mm,
/// θ en degrés). `amp` : amplitude principale modulée (sinon celle du
/// générateur) ; la seconde harmonique d'une rosette garde son rapport à
/// l'amplitude. `ratio` : rayon nominal / rayon extérieur (amortissement).
fn undulation(
    g: &Generator,
    family: usize,
    k: f64,
    t: f64,
    ratio: f64,
    amp: Option<f64>,
    phase: f64,
) -> (f64, f64) {
    match g {
        Generator::Waves(w) => {
            let a = amp.unwrap_or(w.amplitude);
            if a == 0.0 {
                return (0.0, 0.0);
            }
            let u = a * cos_sin_deg(360.0 * t / w.wavelength + k * w.phase + phase).1;
            (u, a.abs())
        }
        Generator::Rosette(r) => {
            let a = amp.unwrap_or(r.amplitude);
            let a2 = if r.amplitude > 0.0 {
                r.harmonic * a / r.amplitude
            } else {
                r.harmonic
            };
            let damp = 1.0 - r.damping + r.damping * ratio.min(1.0);
            let arg = r.lobes as f64 * t + k * r.phase + phase;
            let mut u = 0.0;
            if a != 0.0 {
                u += a * cos_sin_deg(arg).1;
            }
            if a2 != 0.0 {
                u += a2 * cos_sin_deg(r.rank as f64 * arg).1;
            }
            (damp * u, damp * (a.abs() + a2.abs()))
        }
        Generator::Barleycorn(b) => {
            let a = amp.unwrap_or(b.amplitude);
            let sign = if family == 0 { 1.0 } else { -1.0 };
            let arg = b.lobes as f64 * t + k * b.phase + phase;
            (sign * a * cos_sin_deg(arg).1, a.abs())
        }
        Generator::Moire(o) => {
            let a = amp.unwrap_or(o.amplitude);
            let n = if family == 0 {
                o.lobes
            } else {
                o.lobes + o.symmetry
            } as f64;
            (a * cos_sin_deg(n * t + k * o.phase + phase).1, a.abs())
        }
        Generator::Compass(c) => {
            let a = amp.unwrap_or(c.amplitude);
            let co = cos_sin_deg(c.lobes as f64 * (t - c.rotation) + phase)
                .0
                .abs();
            (a * powf(co, c.sharpness), a.abs())
        }
        _ => (0.0, 0.0),
    }
}

/// Plus fine ondulation à suivre : (amplitude, longueur d'onde en mm)
/// pour les lignes, (amplitude, coefficient de courbure n² en tours) pour
/// les anneaux.
fn finest(g: &Generator, amax: f64) -> (f64, f64) {
    match g {
        Generator::Waves(w) => (amax, w.wavelength),
        Generator::Rosette(r) => {
            let n = r.lobes as f64;
            let f = if r.harmonic > 0.0 {
                n * (r.rank as f64).max(1.0)
            } else {
                n
            };
            (amax, f * f)
        }
        Generator::Barleycorn(b) => (amax, (b.lobes as f64).powi(2)),
        Generator::Moire(o) => (amax, ((o.lobes + o.symmetry) as f64).powi(2)),
        Generator::Compass(c) => {
            let n = c.lobes as f64;
            (amax, n * n * c.sharpness.max(2.0).powi(2))
        }
        _ => (0.0, 1.0),
    }
}

/// Ce qu'une famille modulée produit : ses traits, et les points dont
/// l'ondulation a été bornée.
#[derive(Default)]
pub struct Families {
    pub lines: Vec<Polyline>,
    pub bounded: usize,
}

/// Traits modulés d'un générateur de lignes ou d'anneaux. `Err(n)` : `n`
/// points (au moins) seraient calculés, plus que [`MAX_POINTS`].
pub fn families(
    g: &Generator,
    frame: &GenFrame,
    tol: f64,
    c: &Controls,
) -> Result<Families, usize> {
    let mut out = Families::default();
    match g.nature() {
        Nature::Lines => {
            let (d, angles) = match g {
                Generator::Waves(w) => (w.spacing, vec![w.angle]),
                Generator::Hobnail(h) => {
                    let cross = match h.cell {
                        crate::project::HobnailCell::Square => 90.0,
                        crate::project::HobnailCell::Diamond => h.angle,
                    };
                    (h.spacing, vec![h.rotation, h.rotation + cross])
                }
                _ => unreachable!(),
            };
            for (j, angle) in angles.into_iter().enumerate() {
                let used: usize = out.lines.iter().map(|l| l.points.len()).sum();
                lines(g, j, angle, d, frame, tol, c, used, &mut out)?;
            }
        }
        Nature::Rings => {
            let (r0, d) = match g {
                Generator::Rosette(r) => (r.radius, r.spacing),
                Generator::Barleycorn(b) => (b.radius, b.spacing),
                Generator::Moire(o) => (o.radius, o.spacing),
                Generator::Compass(k) => (k.radius, k.spacing),
                _ => unreachable!(),
            };
            for j in 0..family_count(g) {
                let used: usize = out.lines.iter().map(|l| l.points.len()).sum();
                rings(g, j, r0, d, frame, tol, c, used, &mut out)?;
            }
        }
        _ => unreachable!("familles : lignes et anneaux seulement"),
    }
    Ok(out)
}

/// Plus grande enveloppe d'ondulation de la famille (génération et second
/// générateur).
fn envelope_max(g: &Generator, c: &Controls) -> f64 {
    let a = c.amplitude_max(base_amplitude(g));
    let mut e = undulation(g, 0, 0.0, 0.0, 1.0, Some(a), 0.0).1;
    if let Some(b) = c.blend {
        e = e.max(undulation(b, 0, 0.0, 0.0, 1.0, None, 0.0).1);
    }
    e
}

/// Ondulation modulée du trait k de la famille `family` au point nominal
/// `at`, paramètre `t` ; (U, enveloppe).
fn modulated(
    g: &Generator,
    family: usize,
    k: f64,
    t: f64,
    ratio: f64,
    at: Vec2,
    c: &Controls,
) -> (f64, f64) {
    let amp = c.size.as_ref().map(|s| s.value(base_amplitude(g), at));
    let phase = c.phase(at);
    let (u1, e1) = undulation(g, family, k, t, ratio, amp, phase);
    match c.blend {
        Some(b) => {
            let w = c.blend_at(at);
            if w <= 0.0 {
                return (u1, e1);
            }
            let fam = family.min(family_count(b) - 1);
            let (u2, e2) = undulation(b, fam, k, t, ratio, None, phase);
            ((1.0 - w) * u1 + w * u2, (1.0 - w) * e1 + w * e2)
        }
        None => (u1, e1),
    }
}

/// Refuse d'avance `n` points de plus si le total dépasse le plafond.
fn reserve(used: usize, n: f64) -> Result<(), usize> {
    let total = used as f64 + n;
    if !total.is_finite() || total > MAX_POINTS as f64 {
        return Err(if total.is_finite() {
            total as usize
        } else {
            usize::MAX
        });
    }
    Ok(())
}

/// Une famille, colonne par colonne : lignes de base `base[k][j]`,
/// ondulations `u[k][j]` et enveloppes `e[k][j]`.
struct Grid {
    base: Vec<Vec<f64>>,
    u: Vec<Vec<f64>>,
    e: Vec<Vec<f64>>,
}

impl Grid {
    /// Borne les ondulations de chaque colonne pour que deux traits voisins
    /// restent à `margin(k, j)` au moins (paire k − 1, k) ; rend le nombre
    /// de points dont l'ondulation a été réduite.
    fn bound(&mut self, margin: &dyn Fn(&Grid, usize, usize) -> f64) -> usize {
        let n = self.base.len();
        if n < 2 {
            return 0;
        }
        let cols = self.base[0].len();
        let mut count = 0;
        let mut mu = vec![0.0; n];
        let mut done = vec![false; n];
        for j in 0..cols {
            // Marges des paires (k − 1, k), sur les positions avant borne.
            for (k, m) in mu.iter_mut().enumerate().skip(1) {
                *m = margin(self, k, j);
            }
            done.iter_mut().for_each(|d| *d = false);
            loop {
                let mut changed = false;
                for k in 1..n {
                    let y0 = self.base[k - 1][j] + self.u[k - 1][j];
                    let y1 = self.base[k][j] + self.u[k][j];
                    if y1 - y0 >= mu[k] {
                        continue;
                    }
                    for i in [k - 1, k] {
                        if done[i] {
                            continue;
                        }
                        done[i] = true;
                        changed = true;
                        let mut gap = f64::INFINITY;
                        let mut m: f64 = 0.0;
                        if i > 0 {
                            gap = gap.min(self.base[i][j] - self.base[i - 1][j]);
                            m = m.max(mu[i]);
                        }
                        if i + 1 < n {
                            gap = gap.min(self.base[i + 1][j] - self.base[i][j]);
                            m = m.max(mu[i + 1]);
                        }
                        let lim = (0.5 * (gap - m)).max(0.0);
                        let e = self.e[i][j];
                        if e > lim {
                            self.u[i][j] *= if e > 0.0 { lim / e } else { 0.0 };
                            self.e[i][j] = lim;
                            count += 1;
                        }
                    }
                }
                if !changed {
                    break;
                }
            }
        }
        count
    }
}

/// Marge entre deux traits voisins (mm) : trois tolérances, élargies selon
/// la pente `s` (la simplification déplace un trait d'une tolérance au
/// plus, mesurée en travers du trait).
fn margin_for(tol: f64, s: f64) -> f64 {
    tol * (1.0 + 2.0 * (1.0 + s * s).sqrt())
}

/// Une famille de lignes y = b_k(x) + U_k(x) dans le repère tourné de
/// `angle` autour du centre.
#[allow(clippy::too_many_arguments)]
fn lines(
    g: &Generator,
    family: usize,
    angle: f64,
    d: f64,
    f: &GenFrame,
    tol: f64,
    c: &Controls,
    used: usize,
    out: &mut Families,
) -> Result<(), usize> {
    let (lo, hi) = f.local_box(angle);
    let amax = envelope_max(g, c);
    let mut step = f64::INFINITY;
    let (a1, l1) = finest(g, c.amplitude_max(base_amplitude(g)));
    step = step.min(sine_step(a1, l1, tol));
    if let Some(b) = c.blend {
        let (a2, l2) = finest(b, base_amplitude(b));
        step = step.min(sine_step(a2, l2, tol));
    }
    let d_lo = c.spacing_min(d);
    if c.spacing.is_some() {
        // Résolution du champ de l'écart : un écart au plus.
        step = step.min(d_lo);
    }
    let span = hi.x - lo.x;
    let segs = if step.is_finite() {
        (span / step).ceil().max(1.0)
    } else {
        1.0
    };
    // Nombre de traits au plus, de part et d'autre du trait 0.
    let up = ((hi.y + amax) / d_lo).ceil().max(0.0) + 1.0;
    let down = ((amax - lo.y) / d_lo).ceil().max(0.0) + 1.0;
    reserve(used, (up + down + 1.0) * (segs + 1.0))?;
    let segs = segs as usize;
    let (cos_a, sin_a) = cos_sin_deg(angle);
    let to_world =
        |x: f64, y: f64| f.center + Vec2::new(x * cos_a - y * sin_a, x * sin_a + y * cos_a);
    let xs: Vec<f64> = (0..=segs)
        .map(|j| lo.x + span * j as f64 / segs as f64)
        .collect();
    // Lignes de base, du bas vers le haut : (k, b[j]).
    let (k0, base): (f64, Vec<Vec<f64>>) = if c.spacing.is_none() {
        let k0 = ((lo.y - amax) / d).floor();
        let k1 = ((hi.y + amax) / d).ceil();
        let rows = (k0 as i64..=k1 as i64)
            .map(|k| vec![k as f64 * d; xs.len()])
            .collect();
        (k0, rows)
    } else {
        let top = hi.y + amax;
        let bottom = lo.y - amax;
        let mut above: Vec<Vec<f64>> = Vec::new();
        let mut below: Vec<Vec<f64>> = Vec::new();
        let mut cur = vec![0.0; xs.len()];
        // Vers le haut tant qu'une colonne n'a pas dépassé le haut.
        while cur.iter().any(|&y| y <= top) {
            cur = xs
                .iter()
                .zip(&cur)
                .map(|(&x, &y)| y + c.spacing_at(d, to_world(x, y)))
                .collect();
            above.push(cur.clone());
        }
        cur = vec![0.0; xs.len()];
        while cur.iter().any(|&y| y >= bottom) {
            cur = xs
                .iter()
                .zip(&cur)
                .map(|(&x, &y)| y - c.spacing_at(d, to_world(x, y)))
                .collect();
            below.push(cur.clone());
        }
        let k0 = -(below.len() as f64);
        let mut rows: Vec<Vec<f64>> = below.into_iter().rev().collect();
        rows.push(vec![0.0; xs.len()]);
        rows.extend(above);
        (k0, rows)
    };
    let mut grid = Grid {
        u: Vec::with_capacity(base.len()),
        e: Vec::with_capacity(base.len()),
        base,
    };
    for (i, row) in grid.base.iter().enumerate() {
        let k = k0 + i as f64;
        let (mut u, mut e) = (Vec::with_capacity(xs.len()), Vec::with_capacity(xs.len()));
        for (&x, &b) in xs.iter().zip(row) {
            let (uu, ee) = modulated(g, family, k, x, 1.0, to_world(x, b), c);
            u.push(uu);
            e.push(ee);
        }
        grid.u.push(u);
        grid.e.push(e);
    }
    let slope = |gr: &Grid, k: usize, j: usize| {
        let (a, b) = (j.saturating_sub(1), (j + 1).min(xs.len() - 1));
        if a == b {
            return 0.0;
        }
        let y = |i: usize| gr.base[k][i] + gr.u[k][i];
        ((y(b) - y(a)) / (xs[b] - xs[a])).abs()
    };
    out.bounded +=
        grid.bound(&|gr, k, j| margin_for(tol, slope(gr, k, j).max(slope(gr, k - 1, j))));
    for (row, u) in grid.base.iter().zip(&grid.u) {
        let pts = xs
            .iter()
            .zip(row.iter().zip(u))
            .map(|(&x, (&b, &uu))| to_world(x, b + uu))
            .collect();
        out.lines.push(Polyline::open(pts));
    }
    Ok(())
}

/// Une famille d'anneaux r = ρ_k(θ) + U_k(θ) autour du centre (k ≥ 0,
/// ρ_0 = R₀) ; un anneau de rayon nominal nul est omis.
#[allow(clippy::too_many_arguments)]
fn rings(
    g: &Generator,
    family: usize,
    r0: f64,
    d: f64,
    f: &GenFrame,
    tol: f64,
    c: &Controls,
    used: usize,
    out: &mut Families,
) -> Result<(), usize> {
    let amax = envelope_max(g, c);
    let outer = f.r_out + amax;
    let d_lo = c.spacing_min(d);
    // Colonnes : flèche du cercle extérieur, de l'ondulation la plus fine,
    // et un écart au plus au bord pour suivre les contrôleurs.
    let e = (tol / 4.0).max(1e-6);
    let mut dt = if outer > 0.0 {
        (8.0 * e / outer).sqrt()
    } else {
        1.0
    };
    let mut curv = |a: f64, n2: f64| {
        if a > 0.0 {
            dt = dt.min((8.0 * e / (a * n2)).sqrt());
        }
    };
    let (a1, n1) = finest(g, c.amplitude_max(base_amplitude(g)));
    curv(a1, n1);
    if let Some(b) = c.blend {
        let (a2, n2) = finest(b, base_amplitude(b));
        curv(a2, n2);
    }
    if outer > 0.0 {
        dt = dt.min(d_lo / outer);
    }
    let cols = (std::f64::consts::TAU / dt).ceil().max(32.0);
    let k_hi_bound = ((outer - r0) / d_lo).floor().max(-1.0) + 1.0;
    reserve(used, (k_hi_bound + 1.0) * cols)?;
    let cols = cols as usize;
    let dirs: Vec<(f64, Vec2)> = (0..cols)
        .map(|j| {
            let t = 360.0 * j as f64 / cols as f64;
            let (co, si) = cos_sin_deg(t);
            (t, Vec2::new(co, si))
        })
        .collect();
    let center = f.center;
    // Lignes de base de tous les anneaux k ≥ 0 qui rencontrent la région.
    let mut base: Vec<Vec<f64>> = Vec::new();
    let mut ks: Vec<f64> = Vec::new();
    let lowest = f.r_in - amax;
    if c.spacing.is_none() {
        let k_lo = ((lowest - r0) / d).ceil().max(0.0);
        let k_hi = ((outer - r0) / d).floor();
        if !(k_hi.is_nan() || k_lo.is_nan() || k_hi < k_lo) {
            for i in 0..=(k_hi - k_lo) as usize {
                let k = k_lo + i as f64;
                let nominal = r0 + k * d;
                if nominal > 0.0 {
                    base.push(vec![nominal; cols]);
                    ks.push(k);
                }
            }
        }
    } else {
        let mut cur = vec![r0; cols];
        let mut k = 0.0;
        loop {
            let min = cur.iter().copied().fold(f64::INFINITY, f64::min);
            let max = cur.iter().copied().fold(0.0, f64::max);
            if min > outer {
                break;
            }
            if max >= lowest && min > 0.0 {
                base.push(cur.clone());
                ks.push(k);
            }
            cur = dirs
                .iter()
                .zip(&cur)
                .map(|((_, u), &r)| r + c.spacing_at(d, center + *u * r))
                .collect();
            k += 1.0;
        }
    }
    let r_ext = f.r_out;
    let mut grid = Grid {
        u: Vec::with_capacity(base.len()),
        e: Vec::with_capacity(base.len()),
        base,
    };
    for (row, &k) in grid.base.iter().zip(&ks) {
        let (mut u, mut e) = (Vec::with_capacity(cols), Vec::with_capacity(cols));
        for ((t, dir), &rho) in dirs.iter().zip(row) {
            let ratio = if r_ext > 0.0 { rho / r_ext } else { 1.0 };
            let (uu, ee) = modulated(g, family, k, *t, ratio, center + *dir * rho, c);
            u.push(uu);
            e.push(ee);
        }
        grid.u.push(u);
        grid.e.push(e);
    }
    let rad = std::f64::consts::TAU / cols as f64;
    let slope = |gr: &Grid, k: usize, j: usize| {
        let (a, b) = ((j + cols - 1) % cols, (j + 1) % cols);
        let r = |i: usize| gr.base[k][i] + gr.u[k][i];
        let mid = r(j).abs().max(1e-9);
        ((r(b) - r(a)) / (2.0 * rad * mid)).abs()
    };
    out.bounded +=
        grid.bound(&|gr, k, j| margin_for(tol, slope(gr, k, j).max(slope(gr, k - 1, j))));
    for (row, u) in grid.base.iter().zip(&grid.u) {
        let pts: Vec<Vec2> = dirs
            .iter()
            .zip(row.iter().zip(u))
            .map(|((_, dir), (&b, &uu))| center + *dir * (b + uu))
            .collect();
        out.lines.push(Polyline {
            points: pts,
            closed: true,
        });
    }
    Ok(())
}
