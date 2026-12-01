//! Lignes fluides : lignes de courant d'un champ de directions (angle de
//! base + canal Angle), semées le long d'une droite transverse au pas du
//! canal Espacement et arrêtées avant le bord, un trou de fixation ou une
//! ligne voisine trop proche ; puis rubans d'épaisseur variable (canal
//! Taille), nettoyés de leurs auto-intersections.

use crate::boolean::cut;
use crate::field::ChannelField;
use crate::geom::{signed_area, Vec2, DEG};
use crate::noise::Noise;
use crate::project::{Flow, FlowEnds};
use crate::region::Region;
use crate::turing::cos_sin_deg;
use std::collections::HashMap;
use std::f64::consts::{FRAC_PI_2, PI};

/// Lignes au plus.
pub const MAX_LINES: usize = 2_000;
/// Points au plus par ligne.
const MAX_STEPS: usize = 20_000;

/// Ce que doit éviter un ruban : bord de la plaque (moins la marge), zone
/// perforée, trous de fixation et zones réservées (avec leur garde).
pub struct Bounds<'a> {
    pub plate: &'a Region,
    pub margin: f64,
    pub zone: Option<&'a Region>,
    pub keepouts: &'a [(Region, f64)],
}

impl Bounds<'_> {
    /// Un disque de rayon `r` centré en `p` tient-il dans la zone utile ?
    pub fn free(&self, p: Vec2, r: f64) -> bool {
        self.plate.sdf(p) <= -(self.margin + r)
            && self.zone.is_none_or(|z| z.sdf(p) <= -r)
            && self.keepouts.iter().all(|(k, c)| k.sdf(p) >= r + c)
    }
}

/// Réglages communs du tracé des lignes.
pub struct Setup<'a> {
    /// Centre de la plaque (transverse des germes, phase de l'ondulation).
    pub center: Vec2,
    /// Demi-diagonale de l'emprise de la plaque.
    pub half_diag: f64,
    pub bounds: &'a Bounds<'a>,
    /// Écart local entre lignes (canal Espacement) et sa borne basse.
    pub spacing: &'a dyn Fn(Vec2) -> f64,
    pub spacing_lo: f64,
    /// Canal Angle.
    pub angle: &'a ChannelField<'a>,
    /// Largeur locale des rubans (canal Taille).
    pub width: &'a dyn Fn(Vec2) -> f64,
    /// Nervure minimale de la fabrication : écart garanti entre deux rubans
    /// (règles de la v1.3).
    pub min_bridge: f64,
}

/// Lignes de courant : règles d'origine pour un projet sans réglage de la
/// v1.3 ([`Flow::legacy`]), sinon [`streamlines_v13`].
pub fn lines(f: &Flow, s: &Setup) -> Result<Vec<Vec<Vec2>>, usize> {
    if f.legacy() {
        streamlines(
            f,
            s.center,
            s.half_diag,
            s.bounds,
            s.spacing,
            s.angle,
            s.width,
        )
    } else {
        streamlines_v13(f, s)
    }
}

/// Champ de directions des lignes (degrés) : angle de base et canal Angle,
/// ou tangente autour d'un centre ; turbulence et ondulation ajoutées.
pub struct Directions<'a> {
    flow: &'a Flow,
    angle: &'a ChannelField<'a>,
    center: Vec2,
    noise: Option<(Noise, f64)>,
    /// Ondulation : amplitude (degrés), et nombre d'onde (rad/mm) le long
    /// de la direction de base ou nombre d'ondes par tour autour du centre.
    wave: Option<(f64, f64)>,
}

/// Octaves du bruit de la turbulence.
const TURBULENCE_OCTAVES: u32 = 2;

impl<'a> Directions<'a> {
    /// `center` : centre de la plaque (phase de l'ondulation) ;
    /// `half_diag` : demi-diagonale de la plaque (longueur d'onde autour
    /// d'un centre, mesurée à sa moitié).
    pub fn new(f: &'a Flow, angle: &'a ChannelField<'a>, center: Vec2, half_diag: f64) -> Self {
        let noise = f.turbulence.as_ref().map(|t| {
            (
                Noise {
                    scale: t.scale,
                    octaves: TURBULENCE_OCTAVES,
                    seed: t.seed,
                    offset: Vec2::ZERO,
                },
                t.amplitude,
            )
        });
        let wave = f.wave.as_ref().map(|w| {
            let k = if f.swirl.is_some() {
                // Nombre entier d'ondes par tour (champ continu), la
                // longueur d'onde étant mesurée au quart de la diagonale.
                (2.0 * PI * 0.5 * half_diag / w.wavelength).round().max(1.0)
            } else {
                2.0 * PI / w.wavelength
            };
            (w.amplitude, k)
        });
        Self {
            flow: f,
            angle,
            center,
            noise,
            wave,
        }
    }

    /// Direction au point `p` (degrés).
    pub fn degrees(&self, p: Vec2) -> f64 {
        let f = self.flow;
        let mut a = match &f.swirl {
            // Tangente au cercle (sens trigonométrique), tournée vers le
            // centre ; le canal Angle ajoute son écart à l'angle de base.
            Some(s) => {
                let r = p - s.center;
                let phi = atan2_deg(r.y, r.x);
                let mut a = phi + 90.0 + s.inward + (self.angle.value(f.angle, p) - f.angle);
                if let Some((amp, n)) = self.wave {
                    a += amp * cos_sin_deg(n * phi).1;
                }
                a
            }
            None => {
                let mut a = self.angle.value(f.angle, p);
                if let Some((amp, k)) = self.wave {
                    let (c, sn) = cos_sin_deg(f.angle);
                    let along = (p - self.center).dot(Vec2::new(c, sn));
                    a += amp * cos_sin_deg(k * along / DEG).1;
                }
                a
            }
        };
        if let Some((n, amp)) = &self.noise {
            a += amp * (2.0 * n.value(p) - 1.0);
        }
        a
    }

    pub fn unit(&self, p: Vec2) -> Vec2 {
        let (c, s) = cos_sin_deg(self.degrees(p));
        Vec2::new(c, s)
    }
}

/// Points des lignes tracées (et largeur du ruban), par case de grille.
type Grid = HashMap<(i64, i64), Vec<(Vec2, f64)>>;
/// Points de la ligne en cours : largeur et abscisse curviligne.
type OwnGrid = HashMap<(i64, i64), Vec<(Vec2, f64, f64)>>;
/// Essai d'un germe (lignes, points tracés, plus grande largeur).
type SeedFn<'a> =
    dyn FnMut(Vec2, f64, &mut Vec<Vec<Vec2>>, &mut Grid, &mut f64) -> Result<bool, usize> + 'a;

/// Distance par la racine carrée (correctement arrondie partout, contrairement
/// à `hypot`).
fn dist(a: Vec2, b: Vec2) -> f64 {
    (a - b).length_sq().sqrt()
}

/// Vecteur unitaire (racine carrée seulement).
fn unit(v: Vec2) -> Vec2 {
    let l = v.length_sq().sqrt();
    if l > 0.0 {
        v * (1.0 / l)
    } else {
        Vec2::ZERO
    }
}

/// Arc tangente de `y / x` en degrés, dans `]−180, 180]`, sans fonction
/// transcendante (racines carrées et polynôme) : identique en natif et en
/// WebAssembly, comme [`cos_sin_deg`]. Erreur < 1e-12 degré.
pub fn atan2_deg(y: f64, x: f64) -> f64 {
    let (ax, ay) = (x.abs(), y.abs());
    if ax == 0.0 && ay == 0.0 {
        return 0.0;
    }
    // Rapport dans [0, 1], puis réduction autour de tan(22,5°) et
    // demi-angle : |t| ≤ 0,2.
    let (a, swap) = if ay > ax {
        (ax / ay, true)
    } else {
        (ay / ax, false)
    };
    let (t, base) = if a > 0.414_213_562_373_095_1 {
        ((a - 1.0) / (a + 1.0), 45.0)
    } else {
        (a, 0.0)
    };
    let h = t / (1.0 + (1.0 + t * t).sqrt());
    let h2 = h * h;
    // atan(h) = h − h³/3 + h⁵/5 − … (|h| ≤ 0,1 : 8 termes suffisent).
    let mut sum = 0.0;
    for k in (0..10).rev() {
        let c = if k % 2 == 0 { 1.0 } else { -1.0 } / (2 * k + 1) as f64;
        sum = c + h2 * sum;
    }
    let at = 2.0 * h * sum / DEG;
    let mut deg = base + at;
    if swap {
        deg = 90.0 - deg;
    }
    if x < 0.0 {
        deg = 180.0 - deg;
    }
    if y < 0.0 {
        deg = -deg;
    }
    deg
}

/// Lignes de courant selon les règles de la v1.3 : directions de
/// [`Directions`] ; deux rubans (et deux passages d'une même ligne) restent
/// séparés d'au moins la nervure minimale ; avec `fill`, semis complet à la
/// manière de Jobard et Lefer (germes à un écart de chaque ligne de part et
/// d'autre, puis dans les zones restées vides) jusqu'à ce qu'il n'y ait plus
/// de place pour un germe à un écart des lignes tracées.
pub fn streamlines_v13(f: &Flow, su: &Setup) -> Result<Vec<Vec<Vec2>>, usize> {
    let field = Directions::new(f, su.angle, su.center, su.half_diag);
    let spacing = su.spacing;
    let width = su.width;
    let s_lo = su.spacing_lo.max(0.2);
    // Pas d'intégration : un quart d'écart, et assez fin pour suivre
    // l'ondulation et la turbulence.
    let mut step = (s_lo / 4.0).clamp(0.1, 1.0);
    if let Some(w) = &f.wave {
        step = step.min(w.wavelength / 16.0);
    }
    if let Some(t) = &f.turbulence {
        step = step.min(t.scale / 16.0);
    }
    let step = step.max(0.1);
    // Marge de la discrétisation : un point de l'axe voisin peut être plus
    // proche entre deux échantillons.
    let slack = 0.02 + step * step / 4.0;
    let bridge = su.min_bridge.max(0.0);
    let gap = |p: Vec2, wp: f64, wq: f64| (0.5 * spacing(p)).max(0.5 * (wp + wq) + bridge + slack);

    let cell = s_lo.max(0.5);
    let key = |p: Vec2| ((p.x / cell).floor() as i64, (p.y / cell).floor() as i64);
    let mut taken: Grid = HashMap::new();
    let mut w_max = 0.0f64;
    // Point trop proche d'une ligne déjà tracée ?
    let crowded = |p: Vec2, wp: f64, taken: &Grid, w_max: f64| {
        let reach = gap(p, wp, w_max);
        let (gx, gy) = key(p);
        let r = (reach / cell).ceil() as i64;
        for dy in -r..=r {
            for dx in -r..=r {
                if let Some(v) = taken.get(&(gx + dx, gy + dy)) {
                    if v.iter().any(|&(q, wq)| dist(q, p) < gap(p, wp, wq)) {
                        return true;
                    }
                }
            }
        }
        false
    };
    // Distance au point de ligne le plus proche, au-delà de `limit` : `limit`.
    let nearest = |p: Vec2, limit: f64, taken: &Grid| {
        let (gx, gy) = key(p);
        let r = (limit / cell).ceil() as i64;
        let mut d = limit;
        for dy in -r..=r {
            for dx in -r..=r {
                if let Some(v) = taken.get(&(gx + dx, gy + dy)) {
                    for &(q, _) in v {
                        d = d.min(dist(q, p));
                    }
                }
            }
        }
        d
    };
    // Autour du centre d'un tourbillon, un disque sans ligne : une ligne
    // plus serrée ne ferait pas un tour sans se recouper.
    let hub = f.swirl.as_ref().map(|sw| {
        let wc = width(sw.center);
        (sw.center, 0.5 * (gap(sw.center, wc, wc) + wc))
    });
    let ok =
        |p: Vec2| su.bounds.free(p, width(p) / 2.0) && hub.is_none_or(|(c, r)| dist(p, c) >= r);

    // Une ligne depuis le germe `s`, dans les deux sens ; elle ne s'approche
    // pas d'elle-même à moins de l'écart (hors de son voisinage le long de
    // la ligne). `None` si elle est trop courte pour un ruban.
    let trace = |s: Vec2, taken: &Grid, w_max: f64| -> Option<Vec<Vec2>> {
        let ws = width(s);
        // Points de la ligne en cours et leur abscisse curviligne.
        let mut own: OwnGrid = HashMap::new();
        own.entry(key(s)).or_default().push((s, ws, 0.0));
        let near_self = |p: Vec2, wp: f64, t: f64, own: &OwnGrid| {
            let reach = gap(p, wp, wp.max(w_max).max(ws));
            let (gx, gy) = key(p);
            let r = (reach / cell).ceil() as i64;
            for dy in -r..=r {
                for dx in -r..=r {
                    if let Some(v) = own.get(&(gx + dx, gy + dy)) {
                        for &(q, wq, tq) in v {
                            // Point de la ligne qui a tourné d'un demi-tour
                            // ou plus depuis `q` (arc plus long que π/2 fois
                            // la corde) : un retour sur elle-même.
                            let d = dist(q, p);
                            if d < gap(p, wp, wq) && (t - tq).abs() > FRAC_PI_2 * d {
                                return true;
                            }
                        }
                    }
                }
            }
            false
        };
        let mut halves = [Vec::new(), Vec::new()];
        for (half, sign) in halves.iter_mut().zip([1.0, -1.0]) {
            let mut p = s;
            let mut t = 0.0;
            for _ in 0..MAX_STEPS {
                // Point milieu (Runge-Kutta 2).
                let mid = p + field.unit(p) * (sign * step / 2.0);
                let q = p + field.unit(mid) * (sign * step);
                let wq = width(q);
                let tq = t + sign * dist(q, p);
                if !ok(q) || crowded(q, wq, taken, w_max) || near_self(q, wq, tq, &own) {
                    break;
                }
                own.entry(key(q)).or_default().push((q, wq, tq));
                half.push(q);
                p = q;
                t = tq;
            }
        }
        let [fwd, mut back] = halves;
        back.reverse();
        back.push(s);
        back.extend(fwd);
        // Ligne trop courte pour un ruban : abandonnée.
        let len: f64 = back.windows(2).map(|w| dist(w[0], w[1])).sum();
        (len >= 2.0 * ws).then_some(back)
    };

    let mut lines: Vec<Vec<Vec2>> = Vec::new();
    // Germe accepté : dans la zone utile, à au moins un écart (avec une
    // tolérance) de toute ligne, et ligne assez longue.
    let mut seed = |s: Vec2,
                    need: f64,
                    lines: &mut Vec<Vec<Vec2>>,
                    taken: &mut Grid,
                    w_max: &mut f64|
     -> Result<bool, usize> {
        if nearest(s, need, taken) < need || !ok(s) || crowded(s, width(s), taken, *w_max) {
            return Ok(false);
        }
        let Some(line) = trace(s, taken, *w_max) else {
            return Ok(false);
        };
        for &q in &line {
            let wq = width(q);
            *w_max = w_max.max(wq);
            taken.entry(key(q)).or_default().push((q, wq));
        }
        lines.push(line);
        if lines.len() > MAX_LINES {
            return Err(lines.len());
        }
        Ok(true)
    };

    // Germes le long d'une transverse : perpendiculaire à la direction de
    // base par le centre de la plaque, ou droite du centre du tourbillon
    // vers celui de la plaque.
    let (origin, across, reach) = match &f.swirl {
        Some(sw) => {
            let to = su.center - sw.center;
            let l = to.length_sq().sqrt();
            let dir = if l > 1e-9 {
                to * (1.0 / l)
            } else {
                Vec2::new(1.0, 0.0)
            };
            (sw.center, dir, su.half_diag + l)
        }
        None => {
            let (c, sn) = cos_sin_deg(f.angle);
            (su.center, Vec2::new(c, sn).left(), su.half_diag)
        }
    };
    let mut starts = Vec::new();
    let mut t = 0.0;
    while t <= reach {
        starts.push(origin + across * t);
        if t > 0.0 {
            starts.push(origin - across * t);
        }
        t += spacing(origin + across * t).max(0.2);
        if starts.len() > 2 * MAX_LINES {
            return Err(starts.len());
        }
    }
    starts.sort_by(|a, b| dist(*a, origin).total_cmp(&dist(*b, origin)));
    for s in starts {
        // Sur la transverse, l'écart des germes est déjà celui du canal.
        let need = 0.5 * spacing(s);
        seed(s, need, &mut lines, &mut taken, &mut w_max)?;
    }
    if !f.fill {
        return Ok(lines);
    }

    // Semis complet : germes à un écart de part et d'autre de chaque ligne
    // (dans l'ordre des lignes), puis, quand il n'y en a plus, au premier
    // point resté vide d'une grille au demi-écart.
    let mut done = 0;
    let spread = |lines: &mut Vec<Vec<Vec2>>,
                  done: &mut usize,
                  taken: &mut Grid,
                  w_max: &mut f64,
                  seed: &mut SeedFn|
     -> Result<(), usize> {
        while *done < lines.len() {
            let line = lines[*done].clone();
            *done += 1;
            let mut since = f64::INFINITY;
            for i in 0..line.len() {
                if i > 0 {
                    since += dist(line[i], line[i - 1]);
                }
                let q = line[i];
                let sq = spacing(q);
                if since < 0.5 * sq {
                    continue;
                }
                since = 0.0;
                let a = line[i.saturating_sub(1)];
                let b = line[(i + 1).min(line.len() - 1)];
                let n = unit(b - a).left();
                for side in [1.0, -1.0] {
                    let c = q + n * (side * sq);
                    seed(c, 0.99 * spacing(c), lines, taken, w_max)?;
                }
            }
        }
        Ok(())
    };
    spread(&mut lines, &mut done, &mut taken, &mut w_max, &mut seed)?;
    let pl = su.bounds.plate;
    let mut b = (pl.core[0], pl.core[0]);
    for &q in &pl.core {
        b.0 = Vec2::new(b.0.x.min(q.x), b.0.y.min(q.y));
        b.1 = Vec2::new(b.1.x.max(q.x), b.1.y.max(q.y));
    }
    let b = (
        b.0 - Vec2::new(pl.round, pl.round),
        b.1 + Vec2::new(pl.round, pl.round),
    );
    let h = 0.5 * s_lo;
    let (nx, ny) = (
        ((b.1.x - b.0.x) / h).ceil() as i64 + 1,
        ((b.1.y - b.0.y) / h).ceil() as i64 + 1,
    );
    if (nx as f64) * (ny as f64) > 4.0e6 {
        return Err(lines.len().max(MAX_LINES + 1));
    }
    for j in 0..ny {
        for i in 0..nx {
            let c = b.0 + Vec2::new(i as f64 * h, j as f64 * h);
            if seed(c, 0.99 * spacing(c), &mut lines, &mut taken, &mut w_max)? {
                spread(&mut lines, &mut done, &mut taken, &mut w_max, &mut seed)?;
            }
        }
    }
    Ok(lines)
}

/// Lignes de courant selon les règles d'origine (v0.5 à v1.2), pas
/// d'intégration `step` : germes sur la transverse seulement, écart entre
/// axes d'une demi-largeur d'écart et 1,25 largeur.
pub fn streamlines(
    f: &Flow,
    center: Vec2,
    half_diag: f64,
    bounds: &Bounds,
    spacing: &dyn Fn(Vec2) -> f64,
    angle: &ChannelField,
    width: &dyn Fn(Vec2) -> f64,
) -> Result<Vec<Vec<Vec2>>, usize> {
    let dir = |p: Vec2| Vec2::from_angle(angle.value(f.angle, p) * DEG);
    let s_min = spacing(center).min(f.spacing).max(0.2);
    let step = (s_min / 4.0).clamp(0.1, 1.0);
    // Points des lignes déjà tracées, pour l'écart minimal entre lignes.
    let cell = s_min.max(0.5);
    let key = |p: Vec2| ((p.x / cell).floor() as i64, (p.y / cell).floor() as i64);
    let mut taken: HashMap<(i64, i64), Vec<Vec2>> = HashMap::new();
    let crowded = |p: Vec2, taken: &HashMap<(i64, i64), Vec<Vec2>>| {
        // Axes à au moins une demi-largeur d'écart, et assez loin pour
        // que deux rubans ne se touchent pas.
        let d = (0.5 * spacing(p)).max(1.25 * width(p));
        let (gx, gy) = key(p);
        let reach = (d / cell).ceil() as i64;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                if let Some(v) = taken.get(&(gx + dx, gy + dy)) {
                    if v.iter().any(|q| q.distance(p) < d) {
                        return true;
                    }
                }
            }
        }
        false
    };
    let ok = |p: Vec2| bounds.free(p, width(p) / 2.0);

    // Germes le long de la droite transverse passant par le centre.
    let across = Vec2::from_angle(f.angle * DEG).left();
    let mut starts = Vec::new();
    let mut t = 0.0;
    while t <= half_diag {
        starts.push(center + across * t);
        if t > 0.0 {
            starts.push(center - across * t);
        }
        t += spacing(center + across * t).max(0.2);
        if starts.len() > 2 * MAX_LINES {
            return Err(starts.len());
        }
    }
    starts.sort_by(|a, b| a.distance(center).total_cmp(&b.distance(center)));

    let mut lines = Vec::new();
    for s in starts {
        if !ok(s) || crowded(s, &taken) {
            continue;
        }
        let trace = |sign: f64| {
            let mut out = Vec::new();
            let mut p = s;
            for _ in 0..MAX_STEPS {
                // Point milieu (Runge-Kutta 2).
                let mid = p + dir(p) * (sign * step / 2.0);
                let q = p + dir(mid) * (sign * step);
                if !ok(q) || crowded(q, &taken) {
                    break;
                }
                out.push(q);
                p = q;
            }
            out
        };
        let mut back = trace(-1.0);
        back.reverse();
        back.push(s);
        back.extend(trace(1.0));
        // Ligne trop courte pour un ruban : abandonnée.
        let len: f64 = back.windows(2).map(|w| w[0].distance(w[1])).sum();
        if len < 2.0 * width(s) {
            continue;
        }
        for &q in &back {
            taken.entry(key(q)).or_default().push(q);
        }
        lines.push(back);
        if lines.len() > MAX_LINES {
            return Err(lines.len());
        }
    }
    Ok(lines)
}

/// Contour du ruban d'une ligne : largeur `width` en chaque point,
/// extrémités rondes ou plates, auto-intersections fondues, sommets alignés
/// retirés (écart 0,005 mm). Sens trigonométrique.
pub fn ribbon(line: &[Vec2], width: &dyn Fn(Vec2) -> f64, ends: FlowEnds) -> Option<Vec<Vec2>> {
    let widths: Vec<f64> = line.iter().map(|&p| width(p)).collect();
    ribbon_widths(line, &widths, ends)
}

/// Comme [`ribbon`], avec la largeur donnée en chaque sommet de la ligne
/// (branches des nervures).
pub fn ribbon_widths(line: &[Vec2], widths: &[f64], ends: FlowEnds) -> Option<Vec<Vec2>> {
    let n = line.len();
    if n < 2 || widths.len() != n {
        return None;
    }
    let tangent = |i: usize| {
        let a = line[i.saturating_sub(1)];
        let b = line[(i + 1).min(n - 1)];
        (b - a).normalized()
    };
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for (i, &p) in line.iter().enumerate() {
        let nrm = tangent(i).left() * (widths[i] / 2.0);
        left.push(p + nrm);
        right.push(p - nrm);
    }
    let cap = |p: Vec2, from: Vec2, out: &mut Vec<Vec2>| {
        if ends == FlowEnds::Round {
            // Demi-cercle de `from` (sur le ruban) autour de `p`, côté extérieur.
            let r = from.distance(p);
            let a0 = (from - p).angle();
            let k = ((PI * r / 0.05).ceil() as usize).clamp(6, 48);
            for j in 1..k {
                out.push(p + Vec2::from_angle(a0 - PI * j as f64 / k as f64) * r);
            }
        }
    };
    let mut poly = Vec::with_capacity(2 * n + 64);
    poly.extend(left.iter().copied());
    cap(line[n - 1], left[n - 1], &mut poly);
    poly.extend(right.iter().rev().copied());
    cap(line[0], right[0], &mut poly);
    // Fusion des boucles (virage plus serré que la demi-largeur).
    let (mut lo, mut hi) = (poly[0], poly[0]);
    for &q in &poly {
        lo = Vec2::new(lo.x.min(q.x), lo.y.min(q.y));
        hi = Vec2::new(hi.x.max(q.x), hi.y.max(q.y));
    }
    let frame = vec![
        lo - Vec2::new(1.0, 1.0),
        Vec2::new(hi.x + 1.0, lo.y - 1.0),
        hi + Vec2::new(1.0, 1.0),
        Vec2::new(lo.x - 1.0, hi.y + 1.0),
    ];
    let shapes = cut(&[poly], &[frame], &[]);
    let outer = shapes
        .into_iter()
        .map(|c| c.outer)
        .max_by(|a, b| signed_area(a).abs().total_cmp(&signed_area(b).abs()))?;
    let mut closed = outer.clone();
    closed.push(outer[0]);
    let mut out = crate::fit::simplify(&closed, 0.005);
    if signed_area(&out) < 0.0 {
        out.reverse();
    }
    (out.len() >= 3).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::Field;
    use crate::project::{Channel, Plate};

    #[test]
    fn polynomial_arc_tangent_matches() {
        for i in 0..2000 {
            let a = i as f64 * 0.1871 - 180.0;
            for r in [1e-3, 1.0, 250.0] {
                let (x, y) = (r * (a * DEG).cos(), r * (a * DEG).sin());
                let d = atan2_deg(y, x) - y.atan2(x) / DEG;
                let d = d - 360.0 * (d / 360.0).round();
                assert!(d.abs() < 1e-9, "{a} {r} {d}");
            }
        }
        assert_eq!(atan2_deg(0.0, 0.0), 0.0);
        assert!((atan2_deg(0.0, -1.0) - 180.0).abs() < 1e-12);
        assert!((atan2_deg(1.0, 0.0) - 90.0).abs() < 1e-12);
    }

    #[test]
    fn straight_ribbon_has_the_exact_area() {
        let line: Vec<Vec2> = (0..=20).map(|i| Vec2::new(i as f64, 0.0)).collect();
        let flat = ribbon(&line, &|_| 2.0, FlowEnds::Flat).unwrap();
        assert!((signed_area(&flat) - 40.0).abs() < 1e-6);
        assert!(flat.len() <= 6, "{}", flat.len());
        let round = ribbon(&line, &|_| 2.0, FlowEnds::Round).unwrap();
        // Bouts ronds facettisés puis simplifiés à 0,005 mm près.
        assert!(
            (signed_area(&round) - (40.0 + PI)).abs() < 0.1,
            "{}",
            signed_area(&round)
        );
    }

    #[test]
    fn lines_fill_the_plate_and_keep_apart() {
        let plate = Plate {
            width: 100.0,
            height: 60.0,
            margin: 5.0,
            ..Plate::default()
        };
        let region = plate.region();
        let bounds = Bounds {
            plate: &region,
            margin: plate.margin,
            zone: None,
            keepouts: &[],
        };
        let f = Flow::default();
        let field = Field::new(&[]);
        let lines = streamlines(
            &f,
            plate.center(),
            60.0,
            &bounds,
            &|_| f.spacing,
            &field.channel(Channel::Angle),
            &|_| f.width,
        )
        .unwrap();
        // Axes possibles entre y = 6,5 et 53,5 (marge + demi-ruban), tous
        // les 8 mm depuis le centre (y = 30) : 14, 22, 30, 38, 46.
        assert_eq!(lines.len(), 5, "{}", lines.len());
        for l in &lines {
            assert!(l.iter().all(|p| (p.y - l[0].y).abs() < 1e-9));
            let len = l.last().unwrap().x - l[0].x;
            assert!(len > 85.0, "{len}");
        }
    }
}
