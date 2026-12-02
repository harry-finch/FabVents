//! Générateurs de traits : chacun couvre la région du masque de polylignes
//! échantillonnées assez finement pour que la simplification à la
//! tolérance du projet garde la forme exacte. La découpe par le masque et
//! l'évitement des perforations viennent après (`clip`).
//!
//! Formules : ADR-0021 (vagues) et ADR-0022 (générateurs guillochés). Toute
//! la trigonométrie passe par [`crate::trig`] (polynômes, mêmes résultats
//! au bit près en natif et en WebAssembly).
//!
//! Modulation par les contrôleurs (R-035, ADR-0023) : les familles de
//! lignes et d'anneaux modulées passent par [`super::modulate`] ; le soleil,
//! les spirales et le spirographe lisent leur amplitude et leur déphasage
//! par l'interface [`Modulation`], évaluée au point nominal de chaque
//! échantillon. Sans modulation ([`Unmodulated`]), les réglages du calque,
//! au bit près.

use super::{Polyline, MAX_POINTS};
use crate::geom::{dist_point_segment, point_in_polygon, Vec2};
use crate::project::{
    Barleycorn, Compass, EngraveMask, Generator, Hobnail, HobnailCell, Moire, Rosette, SpiralKind,
    Spirals, Spirograph, Sunburst, Trochoid, Waves,
};
use crate::trig::{cos_sin_deg, exp, ln, powf};

/// Repère d'un générateur : boîte du masque, centre du générateur, et
/// rayons entre lesquels la région se trouve vue de ce centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GenFrame {
    pub min: Vec2,
    pub max: Vec2,
    pub center: Vec2,
    /// Distance du centre à la région (0 si le centre est dedans ; rayon
    /// intérieur d'un cadran en anneau centré).
    pub r_in: f64,
    /// Distance du centre au point de la région le plus éloigné.
    pub r_out: f64,
}

impl GenFrame {
    /// Repère de la région du masque (`None` si elle est vide). `center` :
    /// centre choisi du générateur ; à défaut, centre du cadran, ou milieu
    /// de la boîte du masque.
    pub fn of(region: &[Vec<Vec2>], mask: &EngraveMask, center: Option<Vec2>) -> Option<GenFrame> {
        let mut pts = region.iter().flatten();
        let first = *pts.next()?;
        let (mut min, mut max) = (first, first);
        for p in pts {
            min = Vec2::new(min.x.min(p.x), min.y.min(p.y));
            max = Vec2::new(max.x.max(p.x), max.y.max(p.y));
        }
        let center = center.unwrap_or(match mask {
            EngraveMask::Dial { center, .. } => *center,
            _ => min.lerp(max, 0.5),
        });
        let r_out = region
            .iter()
            .flatten()
            .map(|p| p.distance(center))
            .fold(0.0, f64::max);
        let inside = region
            .iter()
            .filter(|c| point_in_polygon(center, c))
            .count()
            % 2
            == 1;
        let r_in = if inside {
            0.0
        } else {
            region
                .iter()
                .flat_map(|c| (0..c.len()).map(move |i| (c[i], c[(i + 1) % c.len()])))
                .map(|(a, b)| dist_point_segment(center, a, b))
                .fold(f64::INFINITY, f64::min)
        };
        Some(GenFrame {
            min,
            max,
            center,
            r_in,
            r_out,
        })
    }

    /// Boîte, dans le repère tourné de `angle` (degrés) autour du centre.
    pub(crate) fn local_box(&self, angle: f64) -> (Vec2, Vec2) {
        let corners = [
            self.min,
            Vec2::new(self.max.x, self.min.y),
            self.max,
            Vec2::new(self.min.x, self.max.y),
        ];
        let (c, s) = cos_sin_deg(angle);
        let mut lo = Vec2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in corners {
            let d = p - self.center;
            let q = Vec2::new(d.x * c + d.y * s, -d.x * s + d.y * c);
            lo = Vec2::new(lo.x.min(q.x), lo.y.min(q.y));
            hi = Vec2::new(hi.x.max(q.x), hi.y.max(q.y));
        }
        (lo, hi)
    }
}

/// Réglages évalués point par point (soleil, spirales, spirographe).
/// `at` : point nominal de l'échantillon (sur le rayon ou la spirale sans
/// ondulation, au centre de la roue), dans le repère de la plaque.
pub trait Modulation {
    /// Amplitude (mm) en `at` ; `base` : réglage du calque.
    fn amplitude(&self, base: f64, _at: Vec2) -> f64 {
        base
    }
    /// Plus grande amplitude (en valeur absolue) que [`Self::amplitude`]
    /// peut rendre : portée des traits et finesse de l'échantillonnage.
    fn amplitude_max(&self, base: f64) -> f64 {
        base
    }
    /// Déphasage ajouté (degrés).
    fn phase(&self, _at: Vec2) -> f64 {
        0.0
    }
    /// Canal Forme en `at` (0 à 1) quand il est suivi (orientation des
    /// tuiles d'un Truchet, R-051) ; `None` sinon.
    fn morph(&self, _at: Vec2) -> Option<f64> {
        None
    }
}

/// Aucune modulation : les réglages du calque partout.
pub struct Unmodulated;

impl Modulation for Unmodulated {}

/// Réglages modulés en un point.
#[derive(Clone, Copy)]
struct Local {
    amp: f64,
    phase: f64,
}

impl Local {
    fn at(m: &dyn Modulation, base: f64, p: Vec2) -> Local {
        Local {
            amp: m.amplitude(base, p),
            phase: m.phase(p),
        }
    }
}

/// Champ du réglage qui fixe la densité des traits (message
/// `engraving.too_dense`, avertissement `engraving.strokes_too_close`).
pub fn density_field(g: &Generator) -> &'static str {
    match g {
        Generator::Sunburst(_) => "rays",
        Generator::Spirals(s) if s.kind == SpiralKind::Logarithmic => "growth",
        Generator::Spirals(_) => "pitch",
        Generator::Spirograph(_) => "copies",
        Generator::Truchet(_) => "side",
        _ => "spacing",
    }
}

/// Polylignes du générateur sur la région du repère, dans l'ordre de
/// génération. `Err(n)` : `n` points (au moins) seraient échantillonnés,
/// plus que [`MAX_POINTS`].
pub fn generate(g: &Generator, frame: &GenFrame, tol: f64) -> Result<Vec<Polyline>, usize> {
    generate_with(g, frame, tol, &Unmodulated)
}

/// [`generate`] avec une modulation de l'amplitude et du déphasage du
/// soleil, des spirales et du spirographe (les autres générateurs
/// l'ignorent : leurs familles modulées passent par
/// [`super::modulate::families`]).
pub fn generate_with(
    g: &Generator,
    frame: &GenFrame,
    tol: f64,
    m: &dyn Modulation,
) -> Result<Vec<Polyline>, usize> {
    let mut s = Sampler {
        e: (tol / 4.0).max(1e-6),
        used: 0,
        out: Vec::new(),
    };
    match g {
        // Vagues distordues (R-050) : familles ordonnées, sans épaisseur
        // d'outil connue ici (`generate_lines` passe celle du calque).
        Generator::Waves(_) if super::modulate::distortion(g).is_some() => {
            return super::modulate::families(
                g,
                frame,
                tol,
                0.0,
                &super::modulate::Controls::none(),
            )
            .map(|f| f.lines)
        }
        Generator::Waves(w) => return waves(w, frame, tol),
        Generator::Rosette(r) => rosette(r, frame, &mut s)?,
        Generator::Barleycorn(b) => barleycorn(b, frame, &mut s)?,
        Generator::Moire(o) => moire(o, frame, &mut s)?,
        Generator::Compass(c) => compass(c, frame, &mut s)?,
        Generator::Sunburst(b) => sunburst(b, frame, m, &mut s)?,
        Generator::Spirals(p) => spirals(p, frame, m, &mut s)?,
        Generator::Spirograph(p) => spirograph(p, frame, m, &mut s)?,
        Generator::Hobnail(h) => return hobnail(h, frame),
        // Sans la région du masque (`generate_lines` la passe) : sa boîte.
        Generator::Truchet(t) => {
            let region = [vec![
                frame.min,
                Vec2::new(frame.max.x, frame.min.y),
                frame.max,
                Vec2::new(frame.min.x, frame.max.y),
            ]];
            return super::truchet::generate(t, frame, &region, tol, m);
        }
    }
    Ok(s.out)
}

/// Pas d'échantillonnage le long d'une sinusoïde d'amplitude `a` et de
/// longueur d'onde `l` : flèche des cordes au plus `tol / 4`.
pub fn sine_step(a: f64, l: f64, tol: f64) -> f64 {
    if a <= 0.0 {
        return f64::INFINITY;
    }
    let k = std::f64::consts::TAU / l;
    let curvature = a * k * k;
    let e = (tol / 4.0).max(1e-6);
    (8.0 * e / curvature).sqrt().min(l / 16.0)
}

/// Point à la distance `r` du centre, dans la direction `deg`.
fn polar(c: Vec2, r: f64, deg: f64) -> Vec2 {
    let (co, si) = cos_sin_deg(deg);
    Vec2::new(c.x + r * co, c.y + r * si)
}

fn sin_deg(deg: f64) -> f64 {
    cos_sin_deg(deg).1
}

/// Vagues : ligne k d'équation y = k·d + A·sin(360·x / λ + k·α) dans le
/// repère tourné de l'angle autour du centre ; lignes parcourues dans le
/// sens des x croissants, de bas en haut. Pas régulier ([`sine_step`]) :
/// une ligne droite n'a que ses deux extrémités.
fn waves(w: &Waves, f: &GenFrame, tol: f64) -> Result<Vec<Polyline>, usize> {
    let (lo, hi) = f.local_box(w.angle);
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
    let (cos_a, sin_a) = cos_sin_deg(w.angle);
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
                    a * sin_deg(360.0 * x / w.wavelength + k * w.phase)
                } else {
                    0.0
                };
            pts.push(to_world(x, y));
        }
        out.push(Polyline::open(pts));
    }
    Ok(out)
}

/// Clous de Paris : deux familles de vagues d'amplitude nulle.
fn hobnail(h: &Hobnail, f: &GenFrame) -> Result<Vec<Polyline>, usize> {
    let cross = match h.cell {
        HobnailCell::Square => 90.0,
        HobnailCell::Diamond => h.angle,
    };
    let family = |angle: f64| Waves {
        spacing: h.spacing,
        amplitude: 0.0,
        wavelength: 1.0,
        phase: 0.0,
        angle,
        distortion: None,
    };
    let mut out = waves(&family(h.rotation), f, 1.0)?;
    let second = waves(&family(h.rotation + cross), f, 1.0).map_err(|n| n + out.len() * 2)?;
    if (out.len() + second.len()) * 2 > MAX_POINTS {
        return Err((out.len() + second.len()) * 2);
    }
    out.extend(second);
    Ok(out)
}

/// Profondeur de subdivision au plus d'un segment initial.
const DEPTH: u32 = 22;

/// Échantillonneur adaptatif : chaque segment initial est coupé en deux
/// tant que son milieu ou ses quarts s'écartent de la corde de plus de
/// `e` ; le compte des points arrête un calque trop dense.
struct Sampler {
    e: f64,
    used: usize,
    out: Vec<Polyline>,
}

impl Sampler {
    /// Refuse d'avance `n` points de plus si le total dépasse le plafond.
    fn reserve(&self, n: f64) -> Result<(), usize> {
        let total = self.used as f64 + n;
        if !total.is_finite() || total > MAX_POINTS as f64 {
            return Err(if total.is_finite() {
                total as usize
            } else {
                usize::MAX
            });
        }
        Ok(())
    }

    /// Courbe `f` sur [t0, t1] en au moins `init` segments réguliers ;
    /// fermée : le dernier point (le premier) n'est pas répété.
    fn curve(
        &mut self,
        f: &dyn Fn(f64) -> Vec2,
        t0: f64,
        t1: f64,
        init: usize,
        closed: bool,
    ) -> Result<(), usize> {
        let init = init.max(1);
        let mut pts = Vec::with_capacity(2 * init + 1);
        let mut pa = f(t0);
        pts.push(pa);
        let dt = (t1 - t0) / init as f64;
        let mut stack: Vec<(f64, Vec2, f64, Vec2, Vec2, u32)> = Vec::new();
        for i in 0..init {
            let ta = t0 + dt * i as f64;
            let tb = if i + 1 == init {
                t1
            } else {
                t0 + dt * (i + 1) as f64
            };
            let pb = f(tb);
            stack.push((ta, pa, tb, pb, f(0.5 * (ta + tb)), 0));
            while let Some((a, qa, b, qb, qm, depth)) = stack.pop() {
                let m = 0.5 * (a + b);
                if depth < DEPTH {
                    let q1 = f(0.5 * (a + m));
                    let q3 = f(0.5 * (m + b));
                    let dev = dist_point_segment(qm, qa, qb)
                        .max(dist_point_segment(q1, qa, qb))
                        .max(dist_point_segment(q3, qa, qb));
                    if dev > self.e {
                        stack.push((m, qm, b, qb, q3, depth + 1));
                        stack.push((a, qa, m, qm, q1, depth + 1));
                        continue;
                    }
                }
                pts.push(qb);
                if self.used + pts.len() > MAX_POINTS {
                    return Err(self.used + pts.len());
                }
            }
            pa = pb;
        }
        if closed {
            pts.pop();
        }
        self.used += pts.len();
        if pts.len() >= if closed { 3 } else { 2 } {
            self.out.push(Polyline {
                points: pts,
                closed,
            });
        }
        Ok(())
    }

    /// Famille de courbes fermées r = R(k, θ) autour du centre, pour les
    /// k ≥ 0 dont le rayon nominal R₀ + k·d, élargi de `amax`, rencontre la
    /// région ; un rayon nominal nul ou négatif est omis. `radius` reçoit
    /// k, le rayon nominal et θ.
    #[allow(clippy::too_many_arguments)]
    fn rings(
        &mut self,
        f: &GenFrame,
        r0: f64,
        d: f64,
        amax: f64,
        init: usize,
        radius: &dyn Fn(f64, f64, f64) -> f64,
    ) -> Result<(), usize> {
        let k_lo = ((f.r_in - amax - r0) / d).ceil().max(0.0);
        let k_hi = ((f.r_out + amax - r0) / d).floor();
        if k_hi.is_nan() || k_lo.is_nan() || k_hi < k_lo {
            return Ok(());
        }
        let count = k_hi - k_lo + 1.0;
        self.reserve(count * (init + 1) as f64)?;
        let c = f.center;
        for i in 0..count as usize {
            let k = k_lo + i as f64;
            let nominal = r0 + k * d;
            if nominal <= 0.0 {
                continue;
            }
            let curve = |t: f64| {
                let (co, si) = cos_sin_deg(t);
                let u = Vec2::new(co, si);
                c + u * radius(k, nominal, t)
            };
            self.curve(&curve, 0.0, 360.0, init, true)?;
        }
        Ok(())
    }
}

/// Segments initiaux d'un tour pour `waves` ondulations.
fn per_turn(waves: f64) -> usize {
    (8.0 * waves).clamp(32.0, 1e6) as usize
}

/// Rosette : r = R₀ + k·d + A_k·sin(nθ + k·α) + A₂_k·sin(m(nθ + k·α)),
/// A_k = A·(1 − a + a·min(1, R / R_ext)) (amortissement a vers le centre).
fn rosette(r: &Rosette, f: &GenFrame, s: &mut Sampler) -> Result<(), usize> {
    let n = r.lobes as f64;
    let rank = r.rank as f64;
    let r_ext = f.r_out;
    let damping = r.damping;
    let (a1, a2, alpha) = (r.amplitude, r.harmonic, r.phase);
    let waves = n * if a2 > 0.0 { rank.max(1.0) } else { 1.0 };
    s.rings(
        f,
        r.radius,
        r.spacing,
        a1 + a2,
        per_turn(waves),
        &|k, base, t| {
            let ratio = if r_ext > 0.0 {
                (base / r_ext).min(1.0)
            } else {
                1.0
            };
            let damp = 1.0 - damping + damping * ratio;
            let arg = n * t + k * alpha;
            let mut v = base;
            if a1 > 0.0 {
                v += a1 * damp * sin_deg(arg);
            }
            if a2 > 0.0 {
                v += a2 * damp * sin_deg(rank * arg);
            }
            v
        },
    )
}

/// Grain d'orge : pour chaque k, r = R₀ + k·d + A·sin(nθ + k·α), puis
/// r = R₀ + k·d − A·sin(nθ + k·α).
fn barleycorn(b: &Barleycorn, f: &GenFrame, s: &mut Sampler) -> Result<(), usize> {
    let n = b.lobes as f64;
    let init = per_turn(n);
    for sign in [1.0, -1.0] {
        s.rings(f, b.radius, b.spacing, b.amplitude, init, &|k, base, t| {
            base + sign * b.amplitude * sin_deg(n * t + k * b.phase)
        })?;
    }
    Ok(())
}

/// Moiré : famille 1, r = R₀ + k·d + A·sin(nθ + k·α) ; famille 2, mêmes
/// rayons, n + s lobes.
fn moire(o: &Moire, f: &GenFrame, s: &mut Sampler) -> Result<(), usize> {
    for n in [o.lobes as f64, (o.lobes + o.symmetry) as f64] {
        s.rings(
            f,
            o.radius,
            o.spacing,
            o.amplitude,
            per_turn(n),
            &|k, base, t| base + o.amplitude * sin_deg(n * t + k * o.phase),
        )?;
    }
    Ok(())
}

/// Rose des vents : r = R₀ + k·d + A·|cos(n(θ − rotation))|^p.
fn compass(c: &Compass, f: &GenFrame, s: &mut Sampler) -> Result<(), usize> {
    let n = c.lobes as f64;
    s.rings(
        f,
        c.radius,
        c.spacing,
        c.amplitude,
        per_turn(4.0 * n),
        &|_, base, t| {
            let co = cos_sin_deg(n * (t - c.rotation)).0.abs();
            base + c.amplitude * powf(co, c.sharpness)
        },
    )
}

/// Soleil : rayon i, paramétré par r du rayon de départ au bord :
/// centre + r·u(φ) + w·u(φ + 90°), φ = rotation + 360·i / N + τ·r / R_ext,
/// w = A·sin(360·r / λ).
fn sunburst(b: &Sunburst, f: &GenFrame, m: &dyn Modulation, s: &mut Sampler) -> Result<(), usize> {
    let a = m.amplitude_max(b.amplitude);
    let ra = b.radius.max(f.r_in - a).max(0.0);
    let rb = f.r_out;
    if rb.is_nan() || ra.is_nan() || rb <= ra || b.rays == 0 {
        return Ok(());
    }
    let n = b.rays as f64;
    let r_ext = f.r_out;
    let mut init = 4.0 + (b.twist.abs() / 5.0).ceil();
    if a > 0.0 {
        init += 8.0 * (rb - ra) / b.wavelength;
    }
    let init = init.min(1e6) as usize;
    s.reserve(n * (init + 1) as f64)?;
    let c = f.center;
    for i in 0..b.rays {
        let base = b.rotation + 360.0 * i as f64 / n;
        let ray = |r: f64| {
            let phi = base + b.twist * r / r_ext;
            let at = polar(c, r, phi);
            if a > 0.0 {
                let l = Local::at(m, b.amplitude, at);
                let w = l.amp * sin_deg(360.0 * r / b.wavelength + l.phase);
                at + (polar(Vec2::ZERO, w, phi + 90.0))
            } else {
                at
            }
        };
        s.curve(&ray, ra, rb, init, false)?;
    }
    Ok(())
}

/// Nombre d'or φ.
pub fn golden_ratio() -> f64 {
    (1.0 + 5f64.sqrt()) / 2.0
}

/// Rayon nominal d'un bras de spirale après θ degrés (sans modulation) :
/// R₀ + pas·θ / 360 (Archimède) ou R₀·g^(θ / 360) (logarithmique ; g = φ⁴
/// pour le nombre d'or : rayon multiplié par φ à chaque quart de tour).
pub fn spiral_radius(p: &Spirals, theta: f64) -> f64 {
    match p.kind {
        SpiralKind::Archimedean => p.radius + p.pitch * theta / 360.0,
        SpiralKind::Logarithmic => p.radius * exp(spiral_rate(p) * theta),
    }
}

/// Spirale logarithmique : ln g par degré.
fn spiral_rate(p: &Spirals) -> f64 {
    if p.golden {
        4.0 * ln(golden_ratio()) / 360.0
    } else {
        ln(p.growth) / 360.0
    }
}

/// Angle (degrés) où le rayon nominal vaut `r` (≥ R₀).
fn spiral_angle(p: &Spirals, r: f64) -> f64 {
    match p.kind {
        SpiralKind::Archimedean => 360.0 * (r - p.radius) / p.pitch,
        SpiralKind::Logarithmic => ln(r / p.radius) / spiral_rate(p),
    }
}

/// Spirales : bras i, centre + ρ(θ)·u(rotation + 360·i / N ± θ), ρ = rayon
/// nominal (écart R − R₀ modulé) + A·sin(m·θ) ; bras en sens contraire en
/// option.
fn spirals(p: &Spirals, f: &GenFrame, m: &dyn Modulation, s: &mut Sampler) -> Result<(), usize> {
    let a = m.amplitude_max(p.amplitude);
    let r_start = p.radius.max(f.r_in - a);
    let r_end = f.r_out + a;
    if r_end.is_nan() || r_start.is_nan() || r_end <= r_start || p.arms == 0 {
        return Ok(());
    }
    let (ta, tb) = (spiral_angle(p, r_start), spiral_angle(p, r_end));
    if !ta.is_finite() || !tb.is_finite() || tb <= ta {
        return Ok(());
    }
    let turns = (tb - ta) / 360.0;
    let lobes = p.lobes as f64;
    let init = (turns * per_turn(if a > 0.0 { lobes } else { 1.0 }) as f64)
        .ceil()
        .max(8.0);
    let sets = if p.counter { 2.0 } else { 1.0 };
    let n = p.arms as f64;
    s.reserve(sets * n * (init + 1.0))?;
    let init = init as usize;
    let c = f.center;
    for sign in if p.counter {
        &[1.0, -1.0][..]
    } else {
        &[1.0][..]
    } {
        for i in 0..p.arms {
            let base = p.rotation + 360.0 * i as f64 / n;
            let arm = |t: f64| {
                let phi = base + sign * t;
                let nominal = spiral_radius(p, t);
                let mut r = p.radius + (nominal - p.radius);
                if a > 0.0 {
                    let l = Local::at(m, p.amplitude, polar(c, nominal, phi));
                    r += l.amp * sin_deg(lobes * t + l.phase);
                }
                polar(c, r, phi)
            };
            s.curve(&arm, ta, tb, init, false)?;
        }
    }
    Ok(())
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// Spirographe de rayon extérieur `radius`, autour de l'origine : point
/// au paramètre t (degrés de rotation de la roue autour de l'anneau), et
/// période (la courbe se referme en t = 360·Q / pgcd(P, Q)).
///
/// Anneau R, roue r = R·Q / P, stylo à h·r. Hypotrochoïde :
/// (R − r)·u(t) + h·r·u(−t·(P − Q) / Q) ; épitrochoïde :
/// (R + r)·u(t) − h·r·u(t·(P + Q) / Q). R est tel que le rayon extérieur
/// ((R ∓ r) + h·r) vaille `radius`.
pub fn trochoid(p: &Spirograph, radius: f64) -> (impl Fn(f64, f64) -> Vec2, f64, f64) {
    let (pp, qq) = (p.p as f64, p.q as f64);
    let q = qq / pp;
    let hypo = p.kind == Trochoid::Hypo;
    let big = if hypo {
        radius / (1.0 - q + p.pen * q)
    } else {
        radius / (1.0 + q + p.pen * q)
    };
    let small = big * q;
    let pen = p.pen * small;
    let g = gcd(p.p, p.q).max(1) as f64;
    let period = 360.0 * qq / g;
    // `h` : distance du stylo au centre de la roue (mm ; `pen` sans
    // modulation, 0 au centre de la roue).
    let point = move |t: f64, h: f64| {
        if hypo {
            polar(Vec2::ZERO, big - small, t) + polar(Vec2::ZERO, h, -t * (pp - qq) / qq)
        } else {
            polar(Vec2::ZERO, big + small, t) - polar(Vec2::ZERO, h, t * (pp + qq) / qq)
        }
    };
    (point, period, pen)
}

/// Spirographe : copie i de rayon `radius − i·réduction`, tournée de
/// `rotation + i·rotation par copie` ; courbes fermées. Amplitude : distance
/// du stylo au centre de la roue (mm), évaluée au centre de la roue.
fn spirograph(
    p: &Spirograph,
    f: &GenFrame,
    m: &dyn Modulation,
    s: &mut Sampler,
) -> Result<(), usize> {
    let g = gcd(p.p, p.q).max(1);
    let init = 16 * ((p.p + p.q) / g).max(4) as usize * (p.q / g).max(1) as usize;
    s.reserve(p.copies as f64 * (init + 1) as f64)?;
    let c = f.center;
    for i in 0..p.copies {
        let radius = p.radius - i as f64 * p.shrink;
        if radius <= 0.0 || radius + f.r_out < 0.0 {
            continue;
        }
        let (point, period, pen) = trochoid(p, radius);
        let (co, si) = cos_sin_deg(p.rotation + i as f64 * p.turn);
        let place = |v: Vec2| c + Vec2::new(v.x * co - v.y * si, v.x * si + v.y * co);
        let curve = |t: f64| {
            let at = place(point(t, 0.0));
            place(point(t, m.amplitude(pen, at)))
        };
        s.curve(&curve, 0.0, period, init, true)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disc_frame(r: f64) -> GenFrame {
        GenFrame {
            min: Vec2::new(-r, -r),
            max: Vec2::new(r, r),
            center: Vec2::ZERO,
            r_in: 0.0,
            r_out: r,
        }
    }

    #[test]
    fn rosette_without_amplitude_draws_concentric_circles() {
        let r = Rosette {
            lobes: 12,
            radius: 0.5,
            spacing: 0.7,
            amplitude: 0.0,
            harmonic: 0.0,
            ..Rosette::default()
        };
        let lines = generate(&Generator::Rosette(r), &disc_frame(10.0), 0.005).unwrap();
        assert_eq!(lines.len(), 14);
        for (k, l) in lines.iter().enumerate() {
            assert!(l.closed);
            let want = 0.5 + 0.7 * k as f64;
            for p in &l.points {
                assert!((p.length() - want).abs() <= 1e-9, "{k} {}", p.length());
            }
        }
    }

    #[test]
    fn compass_has_two_peaks_per_rank() {
        let c = Compass {
            lobes: 8,
            radius: 5.0,
            spacing: 100.0,
            amplitude: 2.0,
            sharpness: 3.0,
            rotation: 7.0,
        };
        let lines = generate(&Generator::Compass(c), &disc_frame(8.0), 0.005).unwrap();
        assert_eq!(lines.len(), 1);
        let r: Vec<f64> = lines[0].points.iter().map(|p| p.length()).collect();
        let n = r.len();
        let peaks = (0..n)
            .filter(|&i| r[i] > r[(i + n - 1) % n] && r[i] >= r[(i + 1) % n])
            .count();
        assert_eq!(peaks, 16);
        let top = r.iter().cloned().fold(0.0, f64::max);
        assert!((top - 7.0).abs() < 1e-3, "{top}");
    }

    #[test]
    fn golden_spiral_grows_by_phi_each_quarter_turn() {
        let p = Spirals {
            kind: SpiralKind::Logarithmic,
            golden: true,
            growth: 9.0,
            radius: 0.8,
            ..Spirals::default()
        };
        let phi = golden_ratio();
        for i in 0..40 {
            let t = i as f64 * 37.0;
            let q = spiral_radius(&p, t + 90.0) / spiral_radius(&p, t);
            assert!((q - phi).abs() < 1e-12, "{t} {q}");
        }
        // Les traits suivent ce rayon : premier point au départ, puis
        // chaque sommet sur la spirale.
        let lines = generate(
            &Generator::Spirals(Spirals {
                arms: 1,
                ..p.clone()
            }),
            &disc_frame(30.0),
            0.005,
        )
        .unwrap();
        assert_eq!(lines.len(), 1);
        let pts = &lines[0].points;
        assert!((pts[0].length() - 0.8).abs() < 1e-12);
        assert!((pts[pts.len() - 1].length() - 30.0).abs() < 1e-9);
        for q in pts {
            // r = R₀·φ^(θ / 90) : θ déroulé à partir du rayon.
            let turns = ln(q.length() / 0.8) / ln(phi) * 90.0;
            let a = crate::trig::atan2_deg(q.y, q.x);
            let d = (turns - a) / 360.0;
            assert!((d - d.round()).abs() < 1e-9, "{d}");
        }
    }

    #[test]
    fn spirograph_ten_three_closes() {
        let p = Spirograph {
            p: 10,
            q: 3,
            pen: 0.7,
            radius: 20.0,
            ..Spirograph::default()
        };
        let (point, period, pen) = trochoid(&p, p.radius);
        assert_eq!(period, 1080.0);
        let (a, b) = (point(0.0, pen), point(period, pen));
        assert!(a.distance(b) <= 0.001, "{a:?} {b:?}");
        assert!((a.length() - 20.0).abs() < 1e-9);
        // Pas refermée avant la période.
        assert!(point(360.0, pen).distance(a) > 1.0);
        let lines = generate(&Generator::Spirograph(p), &disc_frame(25.0), 0.005).unwrap();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].closed);
        let pts = &lines[0].points;
        assert!(pts[0].distance(pts[pts.len() - 1]) < 0.5);
        assert!(pts.iter().all(|q| q.length() <= 20.0 + 1e-9));
    }

    #[test]
    fn frame_radii_see_the_mask_from_the_center() {
        let ring: Vec<Vec2> = (0..64)
            .map(|i| polar(Vec2::new(5.0, 5.0), 10.0, i as f64 * 5.625))
            .collect();
        let hole: Vec<Vec2> = (0..64)
            .map(|i| polar(Vec2::new(5.0, 5.0), 4.0, i as f64 * 5.625))
            .collect();
        let mask = EngraveMask::Dial {
            center: Vec2::new(5.0, 5.0),
            outer: 10.0,
            inner: 4.0,
        };
        let f = GenFrame::of(&[ring.clone(), hole.clone()], &mask, None).unwrap();
        assert!((f.r_out - 10.0).abs() < 1e-9);
        assert!((f.r_in - 4.0).abs() < 0.01);
        let f = GenFrame::of(&[ring], &mask, Some(Vec2::new(30.0, 5.0))).unwrap();
        assert!((f.r_in - 15.0).abs() < 0.01 && (f.r_out - 35.0).abs() < 1e-9);
    }
}
