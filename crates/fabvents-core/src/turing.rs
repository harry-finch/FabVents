//! Labyrinthe de Turing (R-021, ADR-0015) : réaction-diffusion de
//! Gray-Scott sur une grille qui couvre la zone perforable ; le champ est
//! seuillé au taux d'ouverture visé et ses contours (carrés marchants),
//! lissés puis simplifiés, deviennent les perforations.
//!
//! Deux étages, mis en cache séparément par le pipeline :
//!
//! - [`simulate`] : la simulation, coûteuse ; elle dépend du préréglage, de
//!   l'échelle, de la direction, de la graine, de la plaque et des canaux
//!   Espacement (échelle locale) et Angle (orientation locale) ;
//! - [`contours`] : flou, seuil, contours et lissage, rapides ; ils
//!   dépendent en plus du taux d'ouverture, du lissage, du canal Taille
//!   (taux local) et des éléments de plaque.
//!
//! Déterminisme : la boucle de simulation n'emploie que `+`, `−` et `×` en
//! `f32` (IEEE 754, sans contraction en FMA, sans parallélisme) ; ses
//! coefficients sont calculés en `f64` sans fonction transcendante (sinus
//! et cosinus par polynômes) puis arrondis en `f32`. Le bruit initial vient
//! de la graine (SplitMix64). Même projet → même géométrie, en natif comme
//! en WebAssembly.

use crate::field::ChannelField;
use crate::geom::{point_in_polygon, signed_area, Vec2};
use crate::issue::Issue;
use crate::project::{Feature, Plate, Turing, TuringPreset};
use crate::region::Region;
use crate::rng::Rng;

/// Coefficients d'un préréglage (ADR-0015). Diffusions en cellules² par
/// unité de temps, à l'échelle la plus fine de la grille.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coefficients {
    /// Alimentation `F` et retrait `k` de Gray-Scott.
    pub feed: f32,
    pub kill: f32,
    /// Diffusion du substrat `u` et de l'activateur `v` (rapport 2).
    pub du: f64,
    pub dv: f64,
    /// Diffusion du substrat en travers des bandes divisée par celle le
    /// long des bandes (1 : isotrope, le canal Angle est sans effet).
    pub anisotropy: f64,
    /// Période mesurée du motif (cellules) avec ces coefficients :
    /// deux fois la largeur moyenne d'une bande à 50 % (deux fois l'aire
    /// ouverte divisée par le demi-périmètre), ou le diamètre moyen d'une
    /// tache (quatre fois l'aire divisée par le périmètre).
    pub period: f64,
    /// Part des pavés de l'état initial ensemencés (des taches trop
    /// serrées au départ s'éteignent).
    pub seeded: f64,
}

/// Coefficients des préréglages.
pub fn coefficients(p: TuringPreset) -> Coefficients {
    match p {
        TuringPreset::Labyrinth => Coefficients {
            feed: 0.029,
            kill: 0.057,
            du: 0.12,
            dv: 0.06,
            anisotropy: 1.0,
            period: 10.0,
            seeded: 0.25,
        },
        TuringPreset::Fingerprint => Coefficients {
            feed: 0.029,
            kill: 0.057,
            du: 0.12,
            dv: 0.06,
            anisotropy: 1.5,
            period: 10.8,
            seeded: 0.25,
        },
        TuringPreset::Spots => Coefficients {
            feed: 0.03,
            kill: 0.062,
            du: 0.12,
            dv: 0.06,
            anisotropy: 1.0,
            period: 8.8,
            seeded: 0.1,
        },
        TuringPreset::Stripes => Coefficients {
            feed: 0.037,
            kill: 0.06,
            du: 0.12,
            dv: 0.06,
            anisotropy: 5.0,
            period: 10.6,
            seeded: 0.25,
        },
    }
}

/// Durée simulée (unités de temps de Gray-Scott) : le motif est formé et
/// presque immobile.
pub const DURATION: f64 = 3000.0;
/// Travail maximal d'une simulation (cellules × pas) : environ quinze fois
/// une plaque de 200 × 150 mm à l'échelle de 4 mm.
pub const MAX_WORK: f64 = 2.5e9;
/// Échelle locale minimale (mm).
pub const MIN_SCALE: f64 = 0.2;
/// Itérations de Chaikin sur les contours des carrés marchants (chaque
/// itération divise la longueur des côtés par deux).
const CHAIKIN: usize = 3;
/// Tolérance de la simplification des contours (mm) : moitié de la flèche
/// de facettisation des formes dessinées (0,004 mm).
const SIMPLIFY: f64 = 0.002;
/// Retrait des contours à l'intérieur de la zone perforable (mm), pour
/// qu'un contour qui longe la marge ne la touche pas.
const INSET: f64 = 1e-3;

/// Champ simulé : activateur `v` aux nœuds d'une grille de pas `h`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Simulation {
    /// Position du nœud (0, 0).
    pub origin: Vec2,
    /// Pas de la grille (mm).
    pub h: f64,
    pub nx: usize,
    pub ny: usize,
    /// Valeurs, rangée par rangée (`j * nx + i`).
    pub v: Vec<f32>,
    /// Période du motif à l'échelle la plus fine (cellules).
    pub period: f64,
    /// Pas de temps effectués.
    pub steps: usize,
}

/// Cosinus et sinus d'un angle en degrés, sans fonction transcendante :
/// réduction exacte au quart de tour, polynômes de Taylor sur [−π/4, π/4]
/// (erreur < 1e-12), identiques sur toutes les plateformes.
pub fn cos_sin_deg(deg: f64) -> (f64, f64) {
    if !deg.is_finite() {
        return (1.0, 0.0);
    }
    let r = deg - 360.0 * (deg / 360.0).floor();
    let q = (r / 90.0).floor();
    let mut x = (r - 90.0 * q) * (std::f64::consts::PI / 180.0);
    // x ∈ [0, π/2) : au-delà de π/4, par le complémentaire.
    let swap = x > std::f64::consts::FRAC_PI_4;
    if swap {
        x = std::f64::consts::FRAC_PI_2 - x;
    }
    let x2 = x * x;
    let s = x
        * (1.0
            - x2 / 6.0
                * (1.0
                    - x2 / 20.0
                        * (1.0
                            - x2 / 42.0
                                * (1.0 - x2 / 72.0 * (1.0 - x2 / 110.0 * (1.0 - x2 / 156.0))))));
    let c = 1.0
        - x2 / 2.0
            * (1.0
                - x2 / 12.0
                    * (1.0
                        - x2 / 30.0
                            * (1.0
                                - x2 / 56.0
                                    * (1.0
                                        - x2 / 90.0 * (1.0 - x2 / 132.0 * (1.0 - x2 / 182.0))))));
    let (c, s) = if swap { (s, c) } else { (c, s) };
    match q as i64 {
        0 => (c, s),
        1 => (-s, c),
        2 => (-c, -s),
        _ => (s, -c),
    }
}

/// Poids d'une grille 3 × 3 pour `D : ∇²` (tenseur `D` symétrique défini
/// positif), en somme de dérivées secondes le long de quatre directions
/// (axes et diagonales) à poids positifs : `α1 ∂xx + α2 ∂yy + α3 ∂d1d1 +
/// α4 ∂d2d2`. Renvoie (E/O, N/S, NE/SO, NO/SE, centre), sur une grille de
/// pas 1. Positifs tant que `|Dxy| ≤ min(Dxx, Dyy)` (anisotropie ≤ 5,8).
fn stencil(dxx: f64, dyy: f64, dxy: f64) -> [f64; 5] {
    let beta = ((dxx + dyy) / 6.0)
        .min(dxx - dxy.abs())
        .min(dyy - dxy.abs())
        .max(0.0);
    let a3 = 2.0 * dxy.max(0.0) + beta;
    let a4 = 2.0 * (-dxy).max(0.0) + beta;
    let a1 = dxx - (a3 + a4) / 2.0;
    let a2 = dyy - (a3 + a4) / 2.0;
    [a1, a2, a3 / 2.0, a4 / 2.0, 2.0 * a1 + 2.0 * a2 + a3 + a4]
}

/// Boîte des contours de la zone perforable.
fn zone_box(plate: &Plate) -> Option<(Vec2, Vec2)> {
    let mut lo = Vec2::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in plate.perforable().iter().flatten() {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    (lo.x < hi.x && lo.y < hi.y).then_some((lo, hi))
}

fn too_fine(cells: usize) -> Issue {
    Issue::error("layout.too_fine", "layout.scale").count(cells)
}

/// Simulation de Gray-Scott sur la zone perforable. `spacing` : canal
/// Espacement (échelle locale, base `t.scale`) ; `angle` : canal Angle
/// (direction locale des bandes, base `t.angle`).
pub fn simulate(
    t: &Turing,
    plate: &Plate,
    spacing: &ChannelField,
    angle: &ChannelField,
) -> Result<Simulation, Issue> {
    let co = coefficients(t.preset);
    let Some((lo, hi)) = zone_box(plate) else {
        return Ok(Simulation::default());
    };
    // Échelle la plus fine et la plus grossière, sur une grille d'essai.
    let scale_at = |p: Vec2| spacing.value(t.scale, p);
    let (mut s_min, mut s_max) = (t.scale, t.scale);
    if !spacing.is_empty() {
        let step = (t.scale / 2.0).max((hi - lo).length() / 400.0);
        let (mx, my) = (
            ((hi.x - lo.x) / step).ceil() as usize,
            ((hi.y - lo.y) / step).ceil() as usize,
        );
        for j in 0..=my {
            for i in 0..=mx {
                let s = scale_at(lo + Vec2::new(i as f64 * step, j as f64 * step));
                if s.is_nan() || s < MIN_SCALE {
                    return Err(too_fine(0));
                }
                s_min = s_min.min(s);
                s_max = s_max.max(s);
            }
        }
    }
    // Pas : une période = 2 × échelle la plus fine.
    let h = 2.0 * s_min / co.period;
    let pad = 2.0 * s_max;
    let origin = lo - Vec2::new(pad, pad);
    let nx = ((hi.x - lo.x + 2.0 * pad) / h).ceil() as usize + 1;
    let ny = ((hi.y - lo.y + 2.0 * pad) / h).ceil() as usize + 1;
    let cells = nx.saturating_mul(ny);
    let rough = cells as f64 * DURATION * (s_max / s_min).powi(2);
    if !(rough.is_finite() && rough <= 4.0 * MAX_WORK) {
        return Err(too_fine(cells));
    }

    // Coefficients par nœud (grille bordée d'une rangée fantôme), calculés
    // deux fois (pas de temps, puis valeurs) plutôt que gardés en f64.
    let w = nx + 2;
    let n = w * (ny + 2);
    let oriented = co.anisotropy != 1.0;
    let r = co.anisotropy;
    let coef = |i: usize, j: usize| -> Option<([f64; 5], f64)> {
        let p = origin + Vec2::new(i as f64 * h, j as f64 * h);
        let s = scale_at(p);
        if s.is_nan() || s < MIN_SCALE {
            return None;
        }
        let m = (s / s_min) * (s / s_min);
        // Substrat : diffusion `r` fois plus forte en travers des bandes
        // (normale n = (−sin θ, cos θ)) que le long.
        let (dxx, dyy, dxy) = if oriented {
            let (c2, s2) = cos_sin_deg(2.0 * angle.value(t.angle, p));
            (
                1.0 + (r - 1.0) * (1.0 - c2) / 2.0,
                1.0 + (r - 1.0) * (1.0 + c2) / 2.0,
                -(r - 1.0) * s2 / 2.0,
            )
        } else {
            (1.0, 1.0, 0.0)
        };
        let ku = co.du * m;
        Some((stencil(dxx, dyy, dxy).map(|x| x * ku), co.dv * m))
    };
    let mut max_c = 0.0f64;
    for j in 0..ny {
        for i in 0..nx {
            let (st, kv) = coef(i, j).ok_or_else(|| too_fine(cells))?;
            max_c = max_c.max(st[4]).max(kv * 10.0 / 3.0);
        }
    }
    let dt = (0.9 / max_c).min(1.0);
    let steps = (DURATION / dt).ceil() as usize;
    if cells as f64 * steps as f64 > MAX_WORK {
        return Err(too_fine(cells));
    }
    let mut k = [
        vec![0f32; n],
        vec![0f32; n],
        vec![0f32; n],
        vec![0f32; n],
        vec![0f32; n],
    ];
    let mut cv = vec![0f32; n];
    for j in 0..ny {
        for i in 0..nx {
            let (st, kv) = coef(i, j).ok_or_else(|| too_fine(cells))?;
            let at = (j + 1) * w + i + 1;
            for (q, x) in k.iter_mut().zip(st) {
                q[at] = (x * dt) as f32;
            }
            cv[at] = (kv * dt) as f32;
        }
    }
    let [k0, k1, k2, k3, k4] = k;

    // État initial : u = 1, v = 0, et des pavés tirés de la graine (une
    // part `seeded`, pavés d'un tiers de période) où u = 0,5 et v = 0,25,
    // avec un bruit par cellule.
    let mut u = vec![1f32; n];
    let mut v = vec![0f32; n];
    let mut rng = Rng::new(t.seed);
    let block = ((co.period / 3.0).round() as usize).max(2);
    let (bx, by) = (nx.div_ceil(block), ny.div_ceil(block));
    let blocks: Vec<bool> = (0..bx * by).map(|_| rng.unit() < co.seeded).collect();
    for j in 0..ny {
        for i in 0..nx {
            let jitter = rng.unit() as f32;
            if blocks[(j / block) * bx + i / block] {
                u[(j + 1) * w + i + 1] = 0.5 + 0.1 * jitter;
                v[(j + 1) * w + i + 1] = 0.25 + 0.1 * jitter;
            }
        }
    }

    let dt32 = dt as f32;
    let fdt = (dt * co.feed as f64) as f32;
    let fkdt = (dt * (co.feed as f64 + co.kill as f64)) as f32;
    // Laplacien isotrope à 9 points de l'activateur.
    const AX: f32 = 2.0 / 3.0;
    const DG: f32 = 1.0 / 6.0;
    const CT: f32 = 10.0 / 3.0;
    let mut u2 = u.clone();
    let mut v2 = v.clone();
    for _ in 0..steps {
        // Bords sans flux : rangées et colonnes fantômes recopiées.
        for g in [&mut u, &mut v] {
            for i in 1..=nx {
                g[i] = g[w + i];
                g[(ny + 1) * w + i] = g[ny * w + i];
            }
            for j in 0..ny + 2 {
                g[j * w] = g[j * w + 1];
                g[j * w + nx + 1] = g[j * w + nx];
            }
        }
        for j in 1..=ny {
            let row = j * w;
            let (dn, up) = (row - w, row + w);
            let m = nx;
            let ul = &u[row..row + m];
            let uc = &u[row + 1..row + 1 + m];
            let ur = &u[row + 2..row + 2 + m];
            let ud = &u[dn + 1..dn + 1 + m];
            let uu = &u[up + 1..up + 1 + m];
            let udl = &u[dn..dn + m];
            let udr = &u[dn + 2..dn + 2 + m];
            let uul = &u[up..up + m];
            let uur = &u[up + 2..up + 2 + m];
            let vl = &v[row..row + m];
            let vc = &v[row + 1..row + 1 + m];
            let vr = &v[row + 2..row + 2 + m];
            let vd = &v[dn + 1..dn + 1 + m];
            let vu = &v[up + 1..up + 1 + m];
            let vdl = &v[dn..dn + m];
            let vdr = &v[dn + 2..dn + 2 + m];
            let vul = &v[up..up + m];
            let vur = &v[up + 2..up + 2 + m];
            let a1 = &k0[row + 1..row + 1 + m];
            let a2 = &k1[row + 1..row + 1 + m];
            let a3 = &k2[row + 1..row + 1 + m];
            let a4 = &k3[row + 1..row + 1 + m];
            let ac = &k4[row + 1..row + 1 + m];
            let bv = &cv[row + 1..row + 1 + m];
            let uo = &mut u2[row + 1..row + 1 + m];
            let vo = &mut v2[row + 1..row + 1 + m];
            for x in 0..m {
                let lu = a1[x] * (ul[x] + ur[x])
                    + a2[x] * (ud[x] + uu[x])
                    + a3[x] * (uur[x] + udl[x])
                    + a4[x] * (uul[x] + udr[x])
                    - ac[x] * uc[x];
                let lv = bv[x]
                    * (AX * ((vl[x] + vr[x]) + (vd[x] + vu[x]))
                        + DG * ((vur[x] + vdl[x]) + (vul[x] + vdr[x]))
                        - CT * vc[x]);
                let (a, b) = (uc[x], vc[x]);
                let r = dt32 * (a * b * b);
                uo[x] = a + lu - r + fdt * (1.0 - a);
                vo[x] = b + lv + r - fkdt * b;
            }
        }
        std::mem::swap(&mut u, &mut u2);
        std::mem::swap(&mut v, &mut v2);
    }
    let mut out = Vec::with_capacity(nx * ny);
    for j in 0..ny {
        out.extend_from_slice(&v[(j + 1) * w + 1..(j + 1) * w + 1 + nx]);
    }
    Ok(Simulation {
        origin,
        h,
        nx,
        ny,
        v: out,
        period: co.period,
        steps,
    })
}

/// Perforations d'un labyrinthe : contours extérieurs (sens
/// trigonométrique) et, pour chacun, les îlots de matière qu'il entoure
/// (sens horaire).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contours {
    pub outers: Vec<Vec<Vec2>>,
    pub islands: Vec<Vec<Vec<Vec2>>>,
    /// Taux d'ouverture le plus haut que la zone perforable permet (%),
    /// quand le taux visé le dépasse.
    pub limit: Option<f64>,
}

/// Flou binomial séparable : `passes` passes de [1 2 1] / 4 dans chaque
/// direction (variance `passes / 2` cellules²), bords recopiés.
fn blur(f: &mut [f64], nx: usize, ny: usize, passes: usize) {
    let mut tmp = vec![0.0; f.len()];
    for _ in 0..passes {
        for j in 0..ny {
            let r = &f[j * nx..(j + 1) * nx];
            let o = &mut tmp[j * nx..(j + 1) * nx];
            for i in 0..nx {
                let a = r[i.saturating_sub(1)];
                let b = r[(i + 1).min(nx - 1)];
                o[i] = 0.25 * (a + b) + 0.5 * r[i];
            }
        }
        for j in 0..ny {
            let (dn, up) = (j.saturating_sub(1), (j + 1).min(ny - 1));
            for i in 0..nx {
                f[j * nx + i] =
                    0.25 * (tmp[dn * nx + i] + tmp[up * nx + i]) + 0.5 * tmp[j * nx + i];
            }
        }
    }
}

/// Carrés marchants sur `g` (nœuds `j * nx + i`) : contours fermés de
/// `{g > 0}`, intérieur à gauche (extérieurs dans le sens trigonométrique,
/// îlots dans le sens horaire), en coordonnées de grille. Les nœuds du bord
/// doivent être négatifs. Une case ambiguë suit la valeur de son centre.
pub fn march(g: &[f64], nx: usize, ny: usize) -> Vec<Vec<Vec2>> {
    if nx < 2 || ny < 2 {
        return Vec::new();
    }
    // Arête horizontale (i, j)–(i+1, j) : 2 (j nx + i) ; verticale
    // (i, j)–(i, j+1) : 2 (j nx + i) + 1.
    let h_edge = |i: usize, j: usize| 2 * (j * nx + i);
    let v_edge = |i: usize, j: usize| 2 * (j * nx + i) + 1;
    let point = |e: usize| -> Vec2 {
        let k = e / 2;
        let (i, j) = (k % nx, k / nx);
        let (a, b, d) = if e % 2 == 0 {
            (g[k], g[k + 1], Vec2::new(1.0, 0.0))
        } else {
            (g[k], g[k + nx], Vec2::new(0.0, 1.0))
        };
        let t = a / (a - b);
        Vec2::new(i as f64, j as f64) + d * t
    };
    let mut next = vec![u32::MAX; 2 * nx * ny];
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let c = [
                g[j * nx + i],
                g[j * nx + i + 1],
                g[(j + 1) * nx + i + 1],
                g[(j + 1) * nx + i],
            ];
            let inside = c.map(|x| x > 0.0);
            if inside.iter().all(|&b| b) || inside.iter().all(|&b| !b) {
                continue;
            }
            // Côtés dans l'ordre trigonométrique : bas, droite, haut, gauche.
            let edges = [
                h_edge(i, j),
                v_edge(i + 1, j),
                h_edge(i, j + 1),
                v_edge(i, j),
            ];
            // Sorties (intérieur → extérieur) et entrées, dans l'ordre.
            let mut exits = [usize::MAX; 2];
            let mut entries = [usize::MAX; 2];
            let (mut ne, mut nn) = (0, 0);
            let mut order = [(0usize, false); 4];
            let mut no = 0;
            for k in 0..4 {
                let (a, b) = (inside[k], inside[(k + 1) % 4]);
                if a != b {
                    order[no] = (k, a);
                    no += 1;
                    if a {
                        exits[ne] = k;
                        ne += 1;
                    } else {
                        entries[nn] = k;
                        nn += 1;
                    }
                }
            }
            if no == 2 {
                next[edges[exits[0]]] = edges[entries[0]] as u32;
            } else {
                // Case ambiguë : centre intérieur → chaque sortie rejoint
                // l'entrée suivante ; sinon la précédente.
                let center = (c[0] + c[1] + c[2] + c[3]) / 4.0 > 0.0;
                for q in 0..4 {
                    let (k, is_exit) = order[q];
                    if !is_exit {
                        continue;
                    }
                    let other = if center {
                        order[(q + 1) % 4]
                    } else {
                        order[(q + 3) % 4]
                    };
                    next[edges[k]] = edges[other.0] as u32;
                }
            }
        }
    }
    let mut loops = Vec::new();
    for start in 0..next.len() {
        if next[start] == u32::MAX {
            continue;
        }
        let mut pts = Vec::new();
        let mut e = start;
        while next[e] != u32::MAX {
            pts.push(point(e));
            let n = next[e] as usize;
            next[e] = u32::MAX;
            e = n;
        }
        if pts.len() >= 3 {
            loops.push(pts);
        }
    }
    loops
}

/// Une itération de Chaikin sur un contour fermé.
fn chaikin(p: &[Vec2]) -> Vec<Vec2> {
    let n = p.len();
    let mut out = Vec::with_capacity(2 * n);
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        out.push(a * 0.75 + b * 0.25);
        out.push(a * 0.25 + b * 0.75);
    }
    out
}

/// Distance signée à la zone utile : positive hors de la plaque réduite de
/// la marge, hors de la zone perforée ou dans la garde d'un élément.
struct Bound {
    plate: Region,
    margin: f64,
    zone: Option<Region>,
    features: Vec<(Region, f64)>,
}

impl Bound {
    fn new(plate: &Plate, features: &[Feature]) -> Self {
        Bound {
            plate: plate.region(),
            margin: plate.margin,
            zone: plate.zone_region(),
            features: features
                .iter()
                .map(|f| (crate::pipeline::feature_region(f), f.clearance))
                .collect(),
        }
    }

    fn at(&self, p: Vec2) -> f64 {
        let mut b = self.plate.sdf(p) + self.margin;
        if let Some(z) = &self.zone {
            b = b.max(z.sdf(p));
        }
        for (r, c) in &self.features {
            b = b.max(c - r.sdf(p));
        }
        b
    }
}

/// Contours du labyrinthe : champ flouté (lissage), seuil local tiré des
/// quantiles du champ dans la zone utile pour viser le taux d'ouverture
/// (canal Taille, rapporté à l'aire de la plaque), contours bornés par la
/// zone utile, lissés (Chaikin) puis simplifiés à 0,002 mm. Le seuil est
/// corrigé jusqu'à ce que l'aire ouverte vise l'aire voulue à 0,1 % de la
/// plaque près.
pub fn contours(
    sim: &Simulation,
    t: &Turing,
    plate: &Plate,
    features: &[Feature],
    size: &ChannelField,
) -> Contours {
    let (nx, ny, h) = (sim.nx, sim.ny, sim.h);
    if nx < 2 || ny < 2 {
        return Contours::default();
    }
    let node = |i: usize, j: usize| sim.origin + Vec2::new(i as f64 * h, j as f64 * h);
    let mut f: Vec<f64> = sim.v.iter().map(|&x| x as f64).collect();
    let sigma = t.smoothing * sim.period / 4.0;
    blur(&mut f, nx, ny, (2.0 * sigma * sigma).round() as usize);

    let bound = Bound::new(plate, features);
    let b: Vec<f64> = (0..nx * ny)
        .map(|k| bound.at(node(k % nx, k / nx)) + INSET)
        .collect();
    let mut sorted: Vec<f64> = (0..nx * ny).filter(|&k| b[k] < 0.0).map(|k| f[k]).collect();
    if sorted.is_empty() {
        return Contours::default();
    }
    sorted.sort_by(|a, c| a.total_cmp(c));
    let n = sorted.len();
    let plate_area = plate.area();
    let kappa = plate_area / (n as f64 * h * h);
    // Part locale visée de la zone utile (avant correction).
    let share: Vec<f64> = (0..nx * ny)
        .map(|k| {
            if b[k] >= 0.0 {
                return 0.0;
            }
            let phi = if size.is_empty() {
                t.open
            } else {
                size.value(t.open, node(k % nx, k / nx))
            };
            kappa * phi / 100.0
        })
        .collect();
    let target: f64 = share.iter().map(|q| q.clamp(0.0, 1.0)).sum::<f64>() * h * h;
    let limit = (kappa * t.open / 100.0 > 1.0).then(|| 100.0 / kappa);
    let quantile = |q: f64| -> f64 {
        if q >= 1.0 {
            return f64::NEG_INFINITY;
        }
        if q <= 0.0 {
            return f64::INFINITY;
        }
        let x = (1.0 - q) * (n - 1) as f64;
        let i = (x.floor() as usize).min(n - 1);
        let frac = x - i as f64;
        let hi = sorted[(i + 1).min(n - 1)];
        sorted[i] + frac * (hi - sorted[i])
    };
    // Échelle du terme de bord : amplitude du champ par demi-période.
    let alpha = (sorted[n - 1] - sorted[0]).max(1e-6) / (sim.period * h / 2.0);
    let to_world = |p: Vec2| sim.origin + p * h;

    let build = |corr: f64| -> (Vec<Vec<Vec2>>, f64) {
        let g: Vec<f64> = (0..nx * ny)
            .map(|k| {
                let edge = -alpha * b[k];
                if b[k] >= 0.0 {
                    return edge;
                }
                let thr = quantile(share[k] * corr);
                (f[k] - thr).min(edge)
            })
            .collect();
        let mut area = 0.0;
        let loops: Vec<Vec<Vec2>> = march(&g, nx, ny)
            .into_iter()
            .map(|l| {
                let mut p: Vec<Vec2> = l.into_iter().map(to_world).collect();
                for _ in 0..CHAIKIN {
                    p = chaikin(&p);
                }
                area += signed_area(&p);
                p
            })
            .collect();
        (loops, area)
    };
    let mut corr = 1.0;
    let (mut loops, mut area) = build(corr);
    for _ in 0..6 {
        if (area - target).abs() <= 1e-3 * plate_area || area <= 0.0 {
            break;
        }
        corr *= target / area;
        (loops, area) = build(corr);
    }

    // Simplification, puis extérieurs et îlots rangés dans leur extérieur.
    let mut outers: Vec<(Vec<Vec2>, f64, Vec2, Vec2)> = Vec::new();
    let mut holes: Vec<Vec<Vec2>> = Vec::new();
    for l in loops {
        let mut closed = l.clone();
        closed.push(l[0]);
        let s = crate::fit::simplify(&closed, SIMPLIFY);
        if s.len() < 3 {
            continue;
        }
        let a = signed_area(&s);
        if a > 0.0 {
            let (mut lo, mut hi) = (s[0], s[0]);
            for p in &s {
                lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
                hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
            }
            outers.push((s, a, lo, hi));
        } else if a < 0.0 {
            holes.push(s);
        }
    }
    let mut islands = vec![Vec::new(); outers.len()];
    for hole in holes {
        let p = hole[0];
        let owner = outers
            .iter()
            .enumerate()
            .filter(|(_, (o, _, lo, hi))| {
                p.x >= lo.x && p.x <= hi.x && p.y >= lo.y && p.y <= hi.y && point_in_polygon(p, o)
            })
            .min_by(|a, b| a.1 .1.total_cmp(&b.1 .1))
            .map(|(k, _)| k);
        if let Some(k) = owner {
            islands[k].push(hole);
        }
    }
    Contours {
        outers: outers.into_iter().map(|o| o.0).collect(),
        islands,
        limit,
    }
}

/// Centre de gravité d'un polygone.
pub fn centroid(p: &[Vec2]) -> Vec2 {
    let n = p.len();
    let (mut a, mut c) = (0.0, Vec2::ZERO);
    for i in 0..n {
        let (q, r) = (p[i], p[(i + 1) % n]);
        let k = q.cross(r);
        a += k;
        c += (q + r) * k;
    }
    if a.abs() < 1e-12 {
        return p.iter().fold(Vec2::ZERO, |s, &q| s + q) * (1.0 / n.max(1) as f64);
    }
    c * (1.0 / (3.0 * a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polynomial_sine_and_cosine_match() {
        for k in -40..=40 {
            let d = k as f64 * 17.3;
            let (c, s) = cos_sin_deg(d);
            let r = d.to_radians();
            assert!((c - r.cos()).abs() < 1e-11, "{d}");
            assert!((s - r.sin()).abs() < 1e-11, "{d}");
        }
    }

    /// Période mesurée d'un préréglage (cellules), pour régler
    /// `Coefficients::period` : `cargo test -p fabvents-core calibrate --
    /// --ignored --nocapture`.
    #[test]
    #[ignore]
    fn calibrate() {
        use crate::project::{Outline, Plate};
        for preset in [
            TuringPreset::Labyrinth,
            TuringPreset::Fingerprint,
            TuringPreset::Spots,
            TuringPreset::Stripes,
        ] {
            let co = coefficients(preset);
            let t = Turing {
                preset,
                scale: co.period / 2.0,
                angle: 30.0,
                ..Turing::default()
            };
            let plate = Plate {
                outline: Outline::Rectangle,
                width: 300.0,
                height: 300.0,
                margin: 0.0,
                corner_radius: 0.0,
                ..Plate::default()
            };
            let f = crate::field::Field::new(&[]);
            let sim = simulate(
                &t,
                &plate,
                &f.channel(crate::project::Channel::Spacing),
                &f.channel(crate::project::Channel::Angle),
            )
            .unwrap();
            assert!((sim.h - 1.0).abs() < 1e-12);
            // Seuil à 50 % au centre (loin des bords), croisements des
            // lignes et colonnes : périmètre ≈ croisements × π / 4.
            let (nx, ny) = (sim.nx, sim.ny);
            let (i0, i1, j0, j1) = (nx / 6, 5 * nx / 6, ny / 6, 5 * ny / 6);
            let mut vals: Vec<f32> = Vec::new();
            for j in j0..j1 {
                for i in i0..i1 {
                    vals.push(sim.v[j * nx + i]);
                }
            }
            let mut sorted = vals.clone();
            sorted.sort_by(|a, b| a.total_cmp(b));
            let thr = sorted[sorted.len() / 2];
            let at = |i: usize, j: usize| sim.v[j * nx + i] > thr;
            let mut cross = 0usize;
            for j in j0..j1 {
                for i in i0..i1 {
                    cross += usize::from(at(i, j) != at(i + 1, j));
                    cross += usize::from(at(i, j) != at(i, j + 1));
                }
            }
            let area = ((i1 - i0) * (j1 - j0)) as f64;
            let perimeter = cross as f64 * std::f64::consts::PI / 4.0;
            // Bandes : 2 × aire ouverte / demi-périmètre ; taches : diamètre.
            let open = area / 2.0;
            let band = 2.0 * open / (perimeter / 2.0) / 2.0;
            println!(
                "{preset:?}: période {:.2} (bande {:.2}), diamètre des taches {:.2}, pas {}",
                2.0 * band,
                band,
                4.0 * open / perimeter,
                sim.steps
            );
        }
    }

    #[test]
    fn stencil_is_the_tensor() {
        // Second ordre : f = x², y², xy donnent 2 Dxx, 2 Dyy, 2 Dxy.
        for (dxx, dyy, dxy) in [(1.0, 1.0, 0.0), (3.0, 1.5, 1.2), (2.0, 4.0, -1.5)] {
            let w = stencil(dxx, dyy, dxy);
            let apply = |f: &dyn Fn(f64, f64) -> f64| {
                w[0] * (f(1.0, 0.0) + f(-1.0, 0.0))
                    + w[1] * (f(0.0, 1.0) + f(0.0, -1.0))
                    + w[2] * (f(1.0, 1.0) + f(-1.0, -1.0))
                    + w[3] * (f(-1.0, 1.0) + f(1.0, -1.0))
                    - w[4] * f(0.0, 0.0)
            };
            assert!((apply(&|x, _| x * x) - 2.0 * dxx).abs() < 1e-12);
            assert!((apply(&|_, y| y * y) - 2.0 * dyy).abs() < 1e-12);
            assert!((apply(&|x, y| x * y) - 2.0 * dxy).abs() < 1e-12);
            assert!(w.iter().all(|&x| x >= 0.0), "{w:?}");
        }
    }

    #[test]
    fn marching_squares_orient_outer_and_islands() {
        // Anneau : intérieur ouvert entre les rayons 3 et 6.
        let (nx, ny) = (20, 20);
        let g: Vec<f64> = (0..nx * ny)
            .map(|k| {
                let p = Vec2::new((k % nx) as f64 - 9.5, (k / nx) as f64 - 9.5);
                let r = p.length();
                (r - 3.0).min(6.0 - r)
            })
            .collect();
        let loops = march(&g, nx, ny);
        assert_eq!(loops.len(), 2);
        let areas: Vec<f64> = loops.iter().map(|l| signed_area(l)).collect();
        assert!(areas.iter().any(|&a| a > 100.0), "{areas:?}");
        assert!(areas.iter().any(|&a| a < -20.0), "{areas:?}");
    }
}

/// Labyrinthe de Turing dans le pipeline (critères d'acceptation de R-021).
#[cfg(test)]
mod pipeline_tests {
    use super::*;
    use crate::pipeline::{Frame, Pipeline};
    use crate::project::{
        Controller, Feature, FeatureShape, Geometry, Influence, Layout, Outline, Plate, Project,
    };
    use crate::Severity;

    fn project(preset: TuringPreset, w: f64, h: f64) -> Project {
        Project {
            plate: Plate {
                outline: Outline::Rectangle,
                width: w,
                height: h,
                corner_radius: 0.0,
                margin: 5.0,
                ..Plate::default()
            },
            layout: Layout::Turing(Turing {
                preset,
                ..Turing::default()
            }),
            ..Project::default()
        }
    }

    fn turing(p: &mut Project) -> &mut Turing {
        match &mut p.layout {
            Layout::Turing(t) => t,
            _ => unreachable!(),
        }
    }

    fn codes(f: &Frame) -> Vec<&'static str> {
        f.issues.iter().map(|i| i.code).collect()
    }

    /// Contours de la découpe : trous simples et découpes (extérieurs et îlots).
    fn polygons(f: &Frame) -> Vec<Vec<Vec2>> {
        let mut out: Vec<Vec<Vec2>> = f
            .holes
            .iter()
            .zip(f.complex)
            .filter(|(_, c)| !**c)
            .map(|(h, _)| h.geom.core.clone())
            .collect();
        for c in f.cuts {
            out.push(c.outer.clone());
            out.extend(c.islands.iter().cloned());
        }
        out
    }

    const PRESETS: [TuringPreset; 4] = [
        TuringPreset::Labyrinth,
        TuringPreset::Fingerprint,
        TuringPreset::Spots,
        TuringPreset::Stripes,
    ];

    #[test]
    fn same_project_same_geometry() {
        let mut p = project(TuringPreset::Labyrinth, 80.0, 60.0);
        turing(&mut p).scale = 3.0;
        let a = Pipeline::new().compute(&p).fingerprint();
        let b = Pipeline::new().compute(&p).fingerprint();
        assert_eq!(a, b);
        turing(&mut p).seed = 2;
        assert_ne!(Pipeline::new().compute(&p).fingerprint(), a);
    }

    /// Empreintes figées : les mêmes en WebAssembly (vérifiées sous Node
    /// avec `fabvents_bg.wasm`, ADR-0015).
    #[test]
    fn fingerprints_are_stable() {
        for (json, fp) in [
            (
                r#"{"format":"fabvents.project","version":6,"plate":{"outline":"rectangle","width":80,"height":60,"margin":3},"layout":{"mode":"turing","preset":"labyrinth","scale":3,"open":40,"smoothing":0.3,"angle":0,"seed":1}}"#,
                "2dd8f77917b7c806",
            ),
            (
                r#"{"format":"fabvents.project","version":6,"plate":{"outline":"circle","width":80,"height":80,"margin":3},"layout":{"mode":"turing","preset":"fingerprint","scale":3,"open":45,"smoothing":0.5,"angle":30,"seed":7},"controllers":[{"id":1,"geometry":{"type":"point","at":{"x":40,"y":40}},"angle":{"reach":30,"target":120},"spacing":{"reach":25,"target":4.5}}]}"#,
                "ec599efeaf84c441",
            ),
        ] {
            let p = Project::from_json(json).unwrap();
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(!f.has_errors(), "{:?}", f.issues);
            assert_eq!(f.fingerprint(), fp, "{json}");
        }
    }

    #[test]
    fn open_ratio_is_reached_on_every_preset() {
        for preset in PRESETS {
            let p = project(preset, 200.0, 150.0);
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(!f.has_errors(), "{:?}", f.issues);
            let r = f.metrics.open_ratio;
            eprintln!("{preset:?} : {r:.2} %");
            assert!((r - 40.0).abs() <= 2.0, "{preset:?} : {r} %");
        }
    }

    #[test]
    fn fingerprint_follows_an_angle_line() {
        let mut p = project(TuringPreset::Fingerprint, 200.0, 150.0);
        p.controllers.push(Controller {
            extend: true,
            angle: Some(Influence::new(40.0, 45.0)),
            ..Controller::new(
                1,
                Geometry::Line {
                    a: Vec2::new(40.0, 75.0),
                    b: Vec2::new(160.0, 75.0),
                },
            )
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        // Tenseur de structure des contours près de la ligne : orientation
        // doublée, pondérée par la longueur des côtés.
        let (mut c, mut s) = (0.0, 0.0);
        for poly in polygons(&f) {
            for i in 0..poly.len() {
                let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                let m = (a + b) * 0.5;
                if !(m.x > 30.0 && m.x < 170.0 && (m.y - 75.0).abs() < 10.0) {
                    continue;
                }
                let d = b - a;
                let len = d.length();
                if len == 0.0 {
                    continue;
                }
                let (dc, ds) = (d.x / len, d.y / len);
                c += len * (dc * dc - ds * ds);
                s += len * 2.0 * dc * ds;
            }
        }
        let angle = s.atan2(c).to_degrees() / 2.0;
        eprintln!("orientation près de la ligne : {angle:.1}°");
        assert!((angle - 45.0).abs() <= 10.0, "{angle}°");
        // Loin de la ligne, la direction de base (0°).
        let base = project(TuringPreset::Fingerprint, 200.0, 150.0);
        let mut pl = Pipeline::new();
        let f = pl.compute(&base);
        let (mut c, mut s) = (0.0, 0.0);
        for poly in polygons(&f) {
            for i in 0..poly.len() {
                let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                let m = (a + b) * 0.5;
                if !(m.x > 20.0 && m.x < 180.0 && m.y > 20.0 && m.y < 130.0) {
                    continue;
                }
                let d = b - a;
                let len = d.length();
                if len > 0.0 {
                    c += (d.x * d.x - d.y * d.y) / len;
                    s += 2.0 * d.x * d.y / len;
                }
            }
        }
        let angle = s.atan2(c).to_degrees() / 2.0;
        eprintln!("orientation sans contrôleur : {angle:.1}°");
        assert!(angle.abs() <= 10.0, "{angle}°");
    }

    #[test]
    fn open_ratio_and_smoothing_do_not_rerun_the_simulation() {
        let mut p = project(TuringPreset::Labyrinth, 120.0, 90.0);
        let mut pl = Pipeline::new();
        let first = pl.compute(&p).metrics.open_ratio;
        assert!(pl.simulated);
        turing(&mut p).open = 55.0;
        let r = pl.compute(&p).metrics.open_ratio;
        assert!(!pl.simulated && pl.last_runs[0]);
        assert!((r - 55.0).abs() < 2.0 && r > first, "{r}");
        turing(&mut p).smoothing = 0.8;
        pl.compute(&p);
        assert!(!pl.simulated && pl.last_runs[0]);
        // Canal Taille (taux local) et éléments de plaque : contours seulement.
        p.controllers.push(Controller {
            size: Some(Influence::new(30.0, 70.0)),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(60.0, 45.0),
                },
            )
        });
        pl.compute(&p);
        assert!(!pl.simulated && pl.last_runs[0]);
        // L'échelle, la graine, le préréglage : nouvelle simulation.
        turing(&mut p).scale = 5.0;
        pl.compute(&p);
        assert!(pl.simulated);
        turing(&mut p).seed = 3;
        pl.compute(&p);
        assert!(pl.simulated);
    }

    #[test]
    fn size_channel_sets_the_local_open_ratio() {
        let mut p = project(TuringPreset::Labyrinth, 200.0, 150.0);
        turing(&mut p).open = 30.0;
        // Moitié droite à 60 %.
        p.controllers.push(Controller {
            fill: true,
            size: Some(Influence {
                hard_edge: true,
                ..Influence::new(1.0, 60.0)
            }),
            ..Controller::new(
                1,
                Geometry::Curve(crate::project::Curve {
                    points: vec![
                        Vec2::new(100.0, -10.0),
                        Vec2::new(210.0, -10.0),
                        Vec2::new(210.0, 160.0),
                        Vec2::new(100.0, 160.0),
                    ],
                    closed: true,
                    fillets: vec![],
                }),
            )
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(!f.has_errors(), "{:?}", f.issues);
        // Part ouverte de chaque moitié (échantillons dans la zone utile).
        let polys = polygons(&f);
        let inside = |q: Vec2| {
            polys
                .iter()
                .filter(|poly| point_in_polygon(q, poly))
                .count()
                % 2
                == 1
        };
        let share = |x0: f64| {
            let (mut n, mut k) = (0, 0);
            for i in 0..80 {
                for j in 0..120 {
                    let q = Vec2::new(x0 + 10.0 + i as f64, 10.0 + j as f64);
                    n += 1;
                    k += usize::from(inside(q));
                }
            }
            k as f64 / n as f64
        };
        let (left, right) = (share(0.0), share(100.0));
        assert!(left < 0.45 && right > 0.5, "{left} {right}");
    }

    #[test]
    fn spacing_channel_scales_the_pattern_locally() {
        let mut p = project(TuringPreset::Labyrinth, 200.0, 120.0);
        p.controllers.push(Controller {
            fill: true,
            spacing: Some(Influence {
                hard_edge: true,
                ..Influence::new(1.0, 8.0)
            }),
            ..Controller::new(
                1,
                Geometry::Curve(crate::project::Curve {
                    points: vec![
                        Vec2::new(100.0, -10.0),
                        Vec2::new(210.0, -10.0),
                        Vec2::new(210.0, 130.0),
                        Vec2::new(100.0, 130.0),
                    ],
                    closed: true,
                    fillets: vec![],
                }),
            )
        });
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(!f.has_errors(), "{:?}", f.issues);
        // Longueur de contour par moitié : deux fois moins à droite
        // (échelle 8 contre 4), à 25 % près.
        let mut len = [0.0, 0.0];
        for poly in polygons(&f) {
            for i in 0..poly.len() {
                let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
                let m = (a + b) * 0.5;
                if m.y < 15.0 || m.y > 105.0 {
                    continue;
                }
                if m.x > 15.0 && m.x < 85.0 {
                    len[0] += a.distance(b);
                } else if m.x > 115.0 && m.x < 185.0 {
                    len[1] += a.distance(b);
                }
            }
        }
        let ratio = len[0] / len[1];
        assert!((1.5..2.5).contains(&ratio), "{ratio}");
    }

    #[test]
    fn invalid_values_are_errors() {
        let base = project(TuringPreset::Labyrinth, 60.0, 40.0);
        type Case = (fn(&mut Turing), &'static str, &'static str);
        let cases: [Case; 6] = [
            (|t| t.scale = 0.0, "value.must_be_positive", "layout.scale"),
            (|t| t.scale = -2.0, "value.must_be_positive", "layout.scale"),
            (|t| t.open = 0.0, "value.out_of_range", "layout.open"),
            (|t| t.open = 100.0, "value.out_of_range", "layout.open"),
            (|t| t.open = f64::NAN, "value.out_of_range", "layout.open"),
            (
                |t| t.smoothing = 1.5,
                "value.out_of_range",
                "layout.smoothing",
            ),
        ];
        for (edit, code, field) in cases {
            let mut p = base.clone();
            edit(turing(&mut p));
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(f.holes.is_empty());
            assert!(
                f.issues.iter().any(|i| i.code == code
                    && i.severity == Severity::Error
                    && i.field.as_deref() == Some(field)),
                "{:?}",
                f.issues
            );
        }
        // Simulation trop lourde : erreur à code stable, sans calcul.
        let mut p = project(TuringPreset::Labyrinth, 600.0, 600.0);
        turing(&mut p).scale = 0.5;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(codes(&f).contains(&"layout.too_fine"), "{:?}", f.issues);
    }

    #[test]
    fn islands_are_counted_and_holes_stay_in_the_zone() {
        // Zone circulaire, un trou de fixation au centre.
        let mut p = project(TuringPreset::Labyrinth, 160.0, 120.0);
        p.plate.zone = crate::project::Zone::Circle {
            center: Vec2::new(80.0, 60.0),
            diameter: 100.0,
        };
        p.features.push(Feature {
            id: 1,
            shape: FeatureShape::Circle {
                center: Vec2::new(80.0, 60.0),
                diameter: 10.0,
            },
            cut: true,
            clearance: 3.0,
        });
        let mut found = false;
        for seed in 1..=6 {
            turing(&mut p).seed = seed;
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert_eq!(f.stats.removed_feature, 0);
            assert_eq!(f.stats.removed_edge, 0);
            // Aucune perforation hors de la zone ni dans la garde.
            for poly in polygons(&f) {
                for q in &poly {
                    assert!(q.distance(Vec2::new(80.0, 60.0)) <= 50.0 + 1e-2, "{q:?}");
                    assert!(q.distance(Vec2::new(80.0, 60.0)) >= 8.0 - 1e-2, "{q:?}");
                }
            }
            let islands: usize = f.cuts.iter().map(|c| c.islands.len()).sum();
            assert_eq!(f.metrics.islands, islands);
            if islands > 0 {
                assert!(codes(&f).contains(&"holes.islands"));
                found = true;
            }
            // L'aire ouverte compte les îlots retirés.
            let r = f.metrics.open_ratio;
            assert!((r - 40.0).abs() <= 2.0, "{r}");
        }
        assert!(found, "aucun îlot sur six graines");
    }

    #[test]
    fn unreachable_ratio_is_reported() {
        let mut p = project(TuringPreset::Labyrinth, 80.0, 60.0);
        p.plate.margin = 15.0;
        turing(&mut p).open = 60.0;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let i = f
            .issues
            .iter()
            .find(|i| i.code == "layout.open_limited")
            .expect("avertissement");
        // Zone 50 × 30 sur 80 × 60 : 31,25 % au plus.
        assert!((i.value.unwrap() - 31.25).abs() < 1.0, "{i:?}");
    }

    #[test]
    fn solver_targets_the_labyrinth_ratio() {
        let mut p = project(TuringPreset::Labyrinth, 120.0, 90.0);
        p.fabrication.min_bridge = 0.5;
        let (q, sol) =
            crate::solve::solve_open_ratio(&p, 30.0, crate::solve::SolveParam::Size).unwrap();
        assert!(sol.reached, "{sol:?}");
        assert!(sol.evaluations <= 8, "{sol:?}");
        let r = Pipeline::new().compute(&q).metrics.open_ratio;
        assert!((r - 30.0).abs() <= crate::solve::TOLERANCE, "{r}");
        assert_eq!(
            crate::solve::solve_open_ratio(&p, 30.0, crate::solve::SolveParam::Spacing)
                .unwrap_err(),
            "solve.unsupported"
        );
    }

    #[test]
    fn exports_carry_simplified_contours() {
        let mut p = project(TuringPreset::Spots, 60.0, 40.0);
        turing(&mut p).scale = 3.0;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let d = crate::export::Drawing::new(&p, &f);
        let dxf = crate::export::dxf::dxf(&d);
        assert!(dxf.contains("\nPOLYLINE\n"));
        let step = crate::export::step::step_file(&p, &f, "2026-11-30T00:00:00").unwrap();
        assert!(step.contains("ADVANCED_FACE"));
        // Contours simplifiés : côtés bien plus longs que la facettisation
        // de Chaikin, flèche respectée (sommets sur un contour lisse).
        let poly = &f.holes[0].geom.core;
        let per: f64 = (0..poly.len())
            .map(|i| poly[i].distance(poly[(i + 1) % poly.len()]))
            .sum();
        assert!(per / (poly.len() as f64) > 0.05, "{} sommets", poly.len());
    }
}
