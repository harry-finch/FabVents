//! Bruit du contrôleur Bruit : bruit de gradient (Perlin 2D) fractal,
//! continu et lissé, reproductible par sa graine (R-015, ADR-0004).
//!
//! Le gradient de chaque nœud de la grille du bruit est tiré d'un hachage
//! entier de ses coordonnées et de la graine ; l'interpolation est
//! polynomiale (lissage d'ordre 5). Le calcul n'emploie que des additions,
//! des multiplications, des divisions et des arrondis IEEE 754, sans
//! fonction transcendante : la valeur est identique en natif et en
//! WebAssembly, et ne dépend que du point (pas de l'ordre d'évaluation).
//!
//! ```text
//! q      = (p − décalage) / échelle
//! fbm(q) = Σₖ 0,5ᵏ · perlin(graineₖ, 2ᵏ·q + δₖ)      k < octaves
//! valeur = 0,5 + 0,5 · borne(GAIN · fbm / √Σ 0,25ᵏ)   dans [0, 1]
//! ```
//!
//! L'échelle est la taille des motifs du bruit (mm) : la valeur en
//! (x, y) à l'échelle s est celle en (2x, 2y) à l'échelle 2s.

use crate::geom::Vec2;
use crate::rng::mix;

/// Octaves au plus d'un bruit.
pub const MAX_OCTAVES: u32 = 6;

/// Gain appliqué au bruit normalisé (écart type d'une octave ramené à 1) :
/// les maxima du bruit atteignent la valeur 1 (et la cible du contrôleur),
/// ses minima la valeur 0 ; les rares extrêmes au-delà sont bornés.
const GAIN: f64 = 0.42;

/// Écart type d'une octave de `perlin` (mesuré sur 10⁶ points).
const SIGMA: f64 = 0.2158;

const R: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// cos 22,5° et sin 22,5°.
const C: f64 = 0.923_879_532_511_286_7;
const S: f64 = 0.382_683_432_365_089_8;

/// Seize directions unitaires, tous les 22,5°.
const GRADIENTS: [(f64, f64); 16] = [
    (1.0, 0.0),
    (C, S),
    (R, R),
    (S, C),
    (0.0, 1.0),
    (-S, C),
    (-R, R),
    (-C, S),
    (-1.0, 0.0),
    (-C, -S),
    (-R, -R),
    (-S, -C),
    (0.0, -1.0),
    (S, -C),
    (R, -R),
    (C, -S),
];

/// Décalage de chaque octave dans le repère du bruit : les nœuds des
/// octaves ne tombent pas les uns sur les autres (le bruit de gradient est
/// nul sur ses nœuds).
const SHIFTS: [(f64, f64); MAX_OCTAVES as usize] = [
    (0.0, 0.0),
    (0.371_7, 0.618_0),
    (0.729_3, 0.142_1),
    (0.163_9, 0.857_3),
    (0.534_1, 0.405_7),
    (0.911_3, 0.276_9),
];

/// Bruit réglé (géométrie d'un contrôleur Bruit).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Noise {
    /// Taille des motifs (mm), > 0.
    pub scale: f64,
    /// Nombre d'octaves, 1 à `MAX_OCTAVES` (borné ici par sécurité ; la
    /// validation refuse une valeur hors domaine avant le calcul).
    pub octaves: u32,
    pub seed: u64,
    /// Décalage du bruit sur la plaque (mm).
    pub offset: Vec2,
}

impl Noise {
    /// Valeur du bruit au point `p` de la plaque, dans `[0, 1]`.
    pub fn value(&self, p: Vec2) -> f64 {
        let q = Vec2::new(
            (p.x - self.offset.x) / self.scale,
            (p.y - self.offset.y) / self.scale,
        );
        let n = fbm(self.seed, self.octaves, q);
        if !n.is_finite() {
            return 0.5;
        }
        0.5 + 0.5 * (GAIN * n).clamp(-1.0, 1.0)
    }
}

/// Somme fractale des octaves, normalisée pour que son écart type ne
/// dépende pas du nombre d'octaves (≈ 1).
pub fn fbm(seed: u64, octaves: u32, q: Vec2) -> f64 {
    let n = octaves.clamp(1, MAX_OCTAVES) as usize;
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for (k, (dx, dy)) in SHIFTS.iter().enumerate().take(n) {
        let s = mix(seed ^ (k as u64).wrapping_mul(0xA24B_AED4_963E_E407));
        sum += amp * perlin(s, q.x * freq + dx, q.y * freq + dy);
        norm += amp * amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / (SIGMA * sqrt_norm(norm))
}

/// Racine carrée des sommes possibles de `Σ 0,25ᵏ` (tabulée : aucune
/// fonction de bibliothèque dans le calcul du bruit).
fn sqrt_norm(norm: f64) -> f64 {
    // Σ 0,25ᵏ pour 1 à 6 octaves, et leurs racines.
    const TABLE: [(f64, f64); 6] = [
        (1.0, 1.0),
        (1.25, 1.118_033_988_749_895),
        (1.3125, 1.145_643_923_738_960_2),
        (1.328_125, 1.152_443_057_161_611),
        (1.332_031_25, 1.154_136_582_521_870_4),
        (1.333_007_812_5, 1.154_559_573_015_484_3),
    ];
    TABLE
        .iter()
        .find(|(n, _)| *n == norm)
        .map(|(_, r)| *r)
        .unwrap_or(1.0)
}

/// Lissage d'ordre 5 : 6t⁵ − 15t⁴ + 10t³.
fn fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn gradient(seed: u64, ix: i64, iy: i64) -> (f64, f64) {
    let h = mix(mix(seed ^ (ix as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        ^ (iy as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F));
    GRADIENTS[(h >> 60) as usize]
}

/// Bruit de gradient d'une octave, dans `[−√2/2, √2/2]`.
pub fn perlin(seed: u64, x: f64, y: f64) -> f64 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (ix, iy) = (x0 as i64, y0 as i64);
    let dot = |gx: i64, gy: i64, dx: f64, dy: f64| {
        let (a, b) = gradient(seed, gx, gy);
        a * dx + b * dy
    };
    let n00 = dot(ix, iy, fx, fy);
    let n10 = dot(ix.wrapping_add(1), iy, fx - 1.0, fy);
    let n01 = dot(ix, iy.wrapping_add(1), fx, fy - 1.0);
    let n11 = dot(ix.wrapping_add(1), iy.wrapping_add(1), fx - 1.0, fy - 1.0);
    let (u, v) = (fade(fx), fade(fy));
    let a = n00 + u * (n10 - n00);
    let b = n01 + u * (n11 - n01);
    a + v * (b - a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(scale: f64, octaves: u32, seed: u64) -> Noise {
        Noise {
            scale,
            octaves,
            seed,
            offset: Vec2::ZERO,
        }
    }

    /// Points pseudo-aléatoires d'une plaque de 300 × 300 mm.
    fn points(n: usize) -> Vec<Vec2> {
        let mut r = crate::rng::Rng::new(5);
        (0..n)
            .map(|_| Vec2::new(r.range(-50.0, 250.0), r.range(-50.0, 250.0)))
            .collect()
    }

    #[test]
    fn value_stays_in_unit_range_and_uses_it() {
        for octaves in 1..=MAX_OCTAVES {
            let nz = noise(13.0, octaves, 7);
            let vs: Vec<f64> = points(10_000).into_iter().map(|p| nz.value(p)).collect();
            assert!(vs.iter().all(|v| (0.0..=1.0).contains(v)));
            let lo = vs.iter().cloned().fold(1.0, f64::min);
            let hi = vs.iter().cloned().fold(0.0, f64::max);
            // Les maxima atteignent (presque) 1 et les minima 0, quel que soit le nombre d'octaves.
            assert!(lo < 0.1 && hi > 0.9, "{octaves} octaves : {lo} – {hi}");
            let mean = vs.iter().sum::<f64>() / vs.len() as f64;
            assert!(
                (mean - 0.5).abs() < 0.05,
                "{octaves} octaves : moyenne {mean}"
            );
            let clipped = vs.iter().filter(|v| **v == 0.0 || **v == 1.0).count();
            assert!(
                clipped < 300,
                "{octaves} octaves : {clipped} valeurs bornées"
            );
        }
    }

    #[test]
    fn single_octave_is_bounded() {
        let bound = R + 1e-12;
        for p in points(10_000) {
            assert!(perlin(3, p.x / 7.0, p.y / 7.0).abs() <= bound);
        }
    }

    #[test]
    fn scale_invariance_is_exact() {
        for octaves in [1, 4, 6] {
            let a = noise(10.0, octaves, 3);
            let b = noise(20.0, octaves, 3);
            for p in points(1000) {
                assert_eq!(a.value(p), b.value(p * 2.0));
            }
        }
    }

    #[test]
    fn seed_changes_the_noise_and_offset_slides_it() {
        let a = noise(15.0, 3, 1);
        let b = noise(15.0, 3, 2);
        let pts = points(500);
        let differ = pts.iter().filter(|&&p| a.value(p) != b.value(p)).count();
        assert!(differ > 490, "{differ}");
        let shift = Vec2::new(12.5, -4.0);
        let slid = Noise { offset: shift, ..a };
        for p in pts {
            assert_eq!(slid.value(p + shift), a.value(p));
        }
    }

    #[test]
    fn noise_is_continuous() {
        let nz = noise(10.0, 4, 9);
        for p in points(1000) {
            let d = (nz.value(p) - nz.value(p + Vec2::new(0.01, 0.0))).abs();
            assert!(d < 0.02, "{d}");
        }
    }

    #[test]
    fn fixed_values_do_not_drift() {
        // Valeurs de référence : un changement de l'algorithme changerait
        // les motifs des projets existants.
        let nz = noise(10.0, 4, 1);
        let got = [
            nz.value(Vec2::new(0.0, 0.0)),
            nz.value(Vec2::new(12.34, 56.78)),
            nz.value(Vec2::new(-3.5, 101.25)),
        ];
        // Au bit près : mêmes opérations IEEE 754 en natif et en WebAssembly.
        assert_eq!(
            got.map(f64::to_bits),
            [
                4602735909353784692,
                4606215735308653876,
                4604560988951532193
            ]
        );
    }
}
