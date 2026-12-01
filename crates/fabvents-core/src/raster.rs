//! Image en niveaux de gris d'un contrôleur Image : décodage (base64),
//! lecture de la luminance en un point de la plaque (interpolation
//! bilinéaire), réglages (niveaux, gamma, seuil) et force des contours.
//!
//! Ordre des réglages d'une influence (ADR-0006), luminance `l ∈ [0, 1]` :
//!
//! ```text
//! niveaux : l ← (l − noir) / (blanc − noir), borné à [0, 1]
//! gamma   : l ← l^(1/γ)
//! (Contours : flou binomial 3 × 3, gradient de Sobel, norme rapportée au
//!  maximum de l'image, étendue sur l'épaisseur ; calculé une fois)
//! seuil   : l ← 1 si l ≥ seuil / 255, sinon 0 (seuil > 0)
//! ```
//!
//! puis, dans `field`, inversion, contraste et seuil franc. Les réglages au
//! neutre (noir 0, blanc 255, gamma 1, seuil 0) ne font aucun calcul : la
//! luminance reste exactement celle de la v1.0.

use crate::geom::Vec2;
use crate::project::Raster;

/// Taille maximale d'une image de contrôleur (pixels).
pub const MAX_PIXELS: u64 = 512 * 512;

pub struct Luma {
    w: usize,
    h: usize,
    /// Luminance 0 à 1, ligne du haut d'abord.
    px: Vec<f32>,
}

impl Luma {
    /// `None` si les données ne correspondent pas aux dimensions.
    pub fn decode(r: &Raster) -> Option<Luma> {
        let (w, h) = (r.width as usize, r.height as usize);
        if w == 0 || h == 0 || (w as u64) * (h as u64) > MAX_PIXELS {
            return None;
        }
        let bytes = base64_decode(&r.luma)?;
        if bytes.len() != w * h {
            return None;
        }
        Some(Luma {
            w,
            h,
            px: bytes.into_iter().map(|b| b as f32 / 255.0).collect(),
        })
    }

    /// Dimensions (pixels).
    pub fn size(&self) -> (usize, usize) {
        (self.w, self.h)
    }

    /// Luminance au point `p` d'une image posée en `at` (coin bas gauche),
    /// de `width` × `height` mm ; `None` hors de l'image.
    pub fn sample(&self, at: Vec2, width: f64, height: f64, p: Vec2) -> Option<f64> {
        let u = (p.x - at.x) / width;
        let v = 1.0 - (p.y - at.y) / height;
        if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
            return None;
        }
        let x = (u * self.w as f64 - 0.5).clamp(0.0, (self.w - 1) as f64);
        let y = (v * self.h as f64 - 0.5).clamp(0.0, (self.h - 1) as f64);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f64, y - y0 as f64);
        let at = |xx: usize, yy: usize| self.px[yy * self.w + xx] as f64;
        let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
        let bottom = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
        Some(top * (1.0 - fy) + bottom * fy)
    }
}

impl Luma {
    /// Force des contours de l'image (0 à 1, ligne du haut d'abord) posée
    /// sur `width` × `height` mm : luminance réglée (niveaux, gamma), léger
    /// flou binomial 3 × 3, norme du gradient de Sobel (en mm, pixels non
    /// carrés compris) rapportée à son maximum, puis étendue sur `spread` mm
    /// (épaisseur) : `max_q (g(q) − d(p, q) / (spread / 2))`, distance de
    /// chanfrein 5 × 5. Image uniforme : partout 0. À calculer une fois par
    /// influence (préparation du contrôleur), pas à chaque trou.
    pub fn edges(&self, tone: &Tone, width: f64, height: f64, spread: f64) -> Luma {
        let (w, h) = (self.w, self.h);
        let at = |v: &[f64], x: isize, y: isize| {
            let xx = x.clamp(0, w as isize - 1) as usize;
            let yy = y.clamp(0, h as isize - 1) as usize;
            v[yy * w + xx]
        };
        let adjusted: Vec<f64> = self.px.iter().map(|&v| tone.adjust(v as f64)).collect();
        // Flou binomial [1 2 1] ⊗ [1 2 1] / 16, bords prolongés.
        let mut blur = vec![0.0; w * h];
        for y in 0..h as isize {
            for x in 0..w as isize {
                let mut acc = 0.0;
                for (dy, ky) in [(-1, 1.0), (0, 2.0), (1, 1.0)] {
                    for (dx, kx) in [(-1, 1.0), (0, 2.0), (1, 1.0)] {
                        acc += kx * ky * at(&adjusted, x + dx, y + dy);
                    }
                }
                blur[y as usize * w + x as usize] = acc / 16.0;
            }
        }
        // Sobel, en luminance par mm (y vers le bas : le signe est sans effet
        // sur la norme).
        let (px, py) = (width / w as f64, height / h as f64);
        let mut g = vec![0.0f64; w * h];
        let mut max = 0.0f64;
        for y in 0..h as isize {
            for x in 0..w as isize {
                let v = |dx: isize, dy: isize| at(&blur, x + dx, y + dy);
                let gx =
                    (v(1, -1) + 2.0 * v(1, 0) + v(1, 1)) - (v(-1, -1) + 2.0 * v(-1, 0) + v(-1, 1));
                let gy =
                    (v(-1, 1) + 2.0 * v(0, 1) + v(1, 1)) - (v(-1, -1) + 2.0 * v(0, -1) + v(1, -1));
                let m = (gx / (8.0 * px)).hypot(gy / (8.0 * py));
                g[y as usize * w + x as usize] = m;
                max = max.max(m);
            }
        }
        if !(max.is_finite() && max > 1e-12) {
            return Luma {
                w,
                h,
                px: vec![0.0; w * h],
            };
        }
        for v in &mut g {
            *v /= max;
        }
        // Étendue : chaque pixel prend le plus fort contour voisin, diminué
        // de la distance rapportée à la demi-épaisseur (deux passes de
        // chanfrein, voisinage 5 × 5).
        let r = spread / 2.0;
        if r.is_finite() && r > 0.0 {
            let fwd: [(isize, isize); 8] = [
                (-1, 0),
                (-1, -1),
                (0, -1),
                (1, -1),
                (-2, -1),
                (2, -1),
                (-1, -2),
                (1, -2),
            ];
            let cost: Vec<f64> = fwd
                .iter()
                .map(|&(dx, dy)| (dx as f64 * px).hypot(dy as f64 * py) / r)
                .collect();
            let (wi, hi) = (w as isize, h as isize);
            for y in 0..hi {
                for x in 0..wi {
                    let i = (y * wi + x) as usize;
                    for (k, &(dx, dy)) in fwd.iter().enumerate() {
                        let (nx, ny) = (x + dx, y + dy);
                        if (0..wi).contains(&nx) && (0..hi).contains(&ny) {
                            g[i] = g[i].max(g[(ny * wi + nx) as usize] - cost[k]);
                        }
                    }
                }
            }
            for y in (0..hi).rev() {
                for x in (0..wi).rev() {
                    let i = (y * wi + x) as usize;
                    for (k, &(dx, dy)) in fwd.iter().enumerate() {
                        let (nx, ny) = (x - dx, y - dy);
                        if (0..wi).contains(&nx) && (0..hi).contains(&ny) {
                            g[i] = g[i].max(g[(ny * wi + nx) as usize] - cost[k]);
                        }
                    }
                }
            }
        }
        Luma {
            w,
            h,
            px: g.into_iter().map(|v| v.max(0.0) as f32).collect(),
        }
    }
}

/// Réglages de la luminance d'une influence : niveaux (noir, blanc, 0 à 255)
/// et gamma ; le seuil est appliqué après l'échantillonnage (`threshold`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub black: f64,
    pub white: f64,
    pub gamma: f64,
}

impl Tone {
    pub fn of(inf: &crate::project::Influence) -> Self {
        Self {
            black: inf.black,
            white: inf.white,
            gamma: inf.gamma,
        }
    }

    /// Niveaux puis gamma, sur une luminance `l ∈ [0, 1]` ; au neutre, `l`
    /// tel quel (aucun calcul).
    pub fn adjust(&self, l: f64) -> f64 {
        let mut l = l;
        if self.black != 0.0 || self.white != 255.0 {
            let (b, w) = (self.black / 255.0, self.white / 255.0);
            l = if w > b {
                ((l - b) / (w - b)).clamp(0.0, 1.0)
            } else {
                // Niveaux inversés ou confondus (signalés par le contrôle) :
                // seuil sur le noir.
                f64::from(u8::from(l >= b))
            };
        }
        if self.gamma != 1.0 && self.gamma > 0.0 && l > 0.0 {
            l = crate::trig::powf(l, 1.0 / self.gamma);
        }
        l
    }
}

/// Seuil (0 à 255, 0 = désactivé) d'une valeur `v ∈ [0, 1]` : 1 au-dessus
/// (ou à égalité), 0 au-dessous.
pub fn threshold(v: f64, t: f64) -> f64 {
    if t > 0.0 {
        // Tolérance : un pixel de valeur `t` (stocké en `f32`) reste au-dessus.
        f64::from(u8::from(v * 255.0 + 1e-4 >= t))
    } else {
        v
    }
}

/// Encodage base64 standard (avec `=` final) : images construites par
/// programme (projets de référence, exemples).
pub fn base64_encode(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            if k <= c.len() {
                out.push(A[(n >> (18 - 6 * k) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Décodage base64 standard (avec ou sans `=` final, blancs ignorés).
pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let val = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for &c in s.as_bytes() {
        if c == b'=' {
            break;
        }
        if c.is_ascii_whitespace() {
            continue;
        }
        acc = (acc << 6) | val(c)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_base64() {
        assert_eq!(base64_decode("TWFu").unwrap(), b"Man");
        assert_eq!(base64_decode("TWE=").unwrap(), b"Ma");
        assert_eq!(base64_decode("TQ==").unwrap(), b"M");
        assert!(base64_decode("T*==").is_none());
        for s in [&b"Man"[..], b"Ma", b"M", b"", &[0, 255, 7, 128, 64]] {
            assert_eq!(base64_decode(&base64_encode(s)).unwrap(), s);
        }
        assert_eq!(base64_encode(b"Ma"), "TWE=");
    }

    #[test]
    fn samples_top_row_first() {
        // 2 × 2 : ligne du haut noire (0), ligne du bas blanche (255).
        let r = Raster {
            width: 2,
            height: 2,
            luma: "AAD//w==".into(),
        };
        let img = Luma::decode(&r).unwrap();
        let at = Vec2::ZERO;
        assert!(img.sample(at, 10.0, 10.0, Vec2::new(5.0, 9.9)).unwrap() < 0.05);
        assert!(img.sample(at, 10.0, 10.0, Vec2::new(5.0, 0.1)).unwrap() > 0.95);
        assert!(img.sample(at, 10.0, 10.0, Vec2::new(11.0, 5.0)).is_none());
        let bad = Raster {
            luma: "AAA=".into(),
            ..r
        };
        assert!(Luma::decode(&bad).is_none());
    }
}
