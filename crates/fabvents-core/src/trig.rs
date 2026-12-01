//! Fonctions transcendantes sans bibliothèque mathématique : seulement les
//! quatre opérations, la racine carrée, `floor` et `round`, exactes en IEEE
//! 754 sur toutes les cibles. Les résultats sont donc identiques au bit près
//! en natif et en WebAssembly (les `sin`, `cos`, `exp`, `ln` de la
//! bibliothèque standard peuvent différer au dernier bit d'une plateforme à
//! l'autre). Utilisées par les dispositions qui en dépendent (Turing,
//! lignes fluides, nervures) et par tous les générateurs de gravure.

use crate::geom::DEG;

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

/// Exponentielle, sans fonction transcendante : réduction `x = k·ln 2 + r`
/// (|r| ≤ ln 2 / 2, constante en deux parties de Cody et Waite), série de
/// Taylor de `e^r` jusqu'au degré 16, puis multiplication exacte par `2^k`.
/// Erreur relative < 1e-15.
pub fn exp(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    if x > 709.78 {
        return f64::INFINITY;
    }
    if x < -745.2 {
        return 0.0;
    }
    const LN2_HI: f64 = 6.931_471_803_691_238e-1;
    const LN2_LO: f64 = 1.908_214_929_270_587_7e-10;
    let k = (x / std::f64::consts::LN_2).round();
    let r = (x - k * LN2_HI) - k * LN2_LO;
    let mut sum = 1.0;
    for i in (1..=16).rev() {
        sum = 1.0 + r * sum / i as f64;
    }
    scale2(sum, k as i64)
}

/// `v · 2^k` exact (deux étapes pour les exposants extrêmes).
fn scale2(v: f64, k: i64) -> f64 {
    let pow2 = |e: i64| f64::from_bits(((e + 1023) as u64) << 52);
    if k > 1023 {
        v * pow2(1023) * pow2(k - 1023)
    } else if k < -1022 {
        v * pow2(-1022) * pow2((k + 1022).max(-1022))
    } else {
        v * pow2(k)
    }
}

/// Logarithme népérien, sans fonction transcendante : `x = m·2^e` lu dans
/// les bits (m dans [√½, √2]), puis `ln m = 2·artanh((m − 1) / (m + 1))` en
/// série. Erreur relative < 1e-15 ; `−∞` en 0, NaN pour x < 0.
pub fn ln(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x.is_infinite() {
        return x;
    }
    // Sous-normaux : ramenés dans les normaux par 2^54.
    let (x, shift) = if x < f64::MIN_POSITIVE {
        (x * f64::from_bits((54 + 1023) << 52), -54)
    } else {
        (x, 0)
    };
    let bits = x.to_bits();
    let mut e = ((bits >> 52) & 0x7FF) as i64 - 1023 + shift;
    let mut m = f64::from_bits((bits & 0x000F_FFFF_FFFF_FFFF) | (1023 << 52));
    if m > std::f64::consts::SQRT_2 {
        m /= 2.0;
        e += 1;
    }
    let s = (m - 1.0) / (m + 1.0);
    let s2 = s * s;
    let mut sum = 0.0;
    for k in (0..14).rev() {
        sum = 1.0 / (2 * k + 1) as f64 + s2 * sum;
    }
    e as f64 * std::f64::consts::LN_2 + 2.0 * s * sum
}

/// `x^p` pour x ≥ 0 (`exp(p·ln x)`) ; 0 pour x = 0 et p > 0.
pub fn powf(x: f64, p: f64) -> f64 {
    if x == 0.0 {
        return if p > 0.0 {
            0.0
        } else if p == 0.0 {
            1.0
        } else {
            f64::INFINITY
        };
    }
    exp(p * ln(x))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polynomial_exponential_and_logarithm_match() {
        for i in -400..=400 {
            let x = i as f64 * 0.731;
            let (a, b) = (exp(x), x.exp());
            assert!(((a - b) / b).abs() < 2e-15, "exp {x} {a} {b}");
        }
        for i in 1..=600 {
            let x = 1.37f64.powi(i - 300);
            let (a, b) = (ln(x), x.ln());
            assert!((a - b).abs() <= 2e-15 * b.abs().max(1.0), "ln {x} {a} {b}");
        }
        assert_eq!(exp(0.0), 1.0);
        assert_eq!(ln(1.0), 0.0);
        assert!((ln(5e-324) - 5e-324f64.ln()).abs() < 1e-12);
        assert!((powf(2.0, 10.0) - 1024.0).abs() < 1e-11);
        assert_eq!(powf(0.0, 3.0), 0.0);
        let phi = (1.0 + 5f64.sqrt()) / 2.0;
        assert!((exp(ln(phi) * 4.0) - phi.powi(4)).abs() < 1e-14);
    }
}
