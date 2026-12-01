// Mire de l'aperçu en situation (R-032) : photo synthétique de 4 000 ×
// 3 000 px d'un mur sur lequel un damier de 600 × 400 mm (cases de 50 mm,
// cadre noir de 6 mm) est vu en perspective. Ses coins sont connus
// (`CORNERS`, px, dans l'ordre bas gauche, bas droit, haut droit, haut
// gauche) : en y posant les quatre coins d'une plaque de 600 × 400 mm, les
// perforations d'une grille au pas de 50 mm doivent tomber sur les cases et
// suivre les bords du damier (contrôle à l'œil, docs/validation).
//
//   node test/mire.mjs            → test/mire-situation.png
//
// Aucune dépendance : PNG écrit avec zlib.

import { deflateSync } from 'node:zlib';
import { writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

export const W = 4000;
export const H = 3000;
export const PLATE = { x: 600, y: 400 };
export const CORNERS = [
  { x: 1012.5, y: 2310 },
  { x: 2987, y: 2105.25 },
  { x: 2851, y: 905 },
  { x: 1180.75, y: 702 },
];

// Homographie photo → plaque (inverse de plaque → photo), par résolution 8 × 8.
function homography(src, dst) {
  const A = [];
  const b = [];
  for (let i = 0; i < 4; i++) {
    const { x, y } = src[i];
    const { x: u, y: v } = dst[i];
    A.push([x, y, 1, 0, 0, 0, -x * u, -y * u]);
    b.push(u);
    A.push([0, 0, 0, x, y, 1, -x * v, -y * v]);
    b.push(v);
  }
  const n = 8;
  const M = A.map((r, i) => [...r, b[i]]);
  for (let c = 0; c < n; c++) {
    let p = c;
    for (let r = c + 1; r < n; r++) if (Math.abs(M[r][c]) > Math.abs(M[p][c])) p = r;
    [M[p], M[c]] = [M[c], M[p]];
    for (let r = c + 1; r < n; r++) {
      const k = M[r][c] / M[c][c];
      for (let j = c; j <= n; j++) M[r][j] -= k * M[c][j];
    }
  }
  const h = new Array(n).fill(0);
  for (let r = n - 1; r >= 0; r--) {
    let s = M[r][n];
    for (let j = r + 1; j < n; j++) s -= M[r][j] * h[j];
    h[r] = s / M[r][r];
  }
  return [...h, 1];
}

const toPlate = homography(CORNERS, [
  { x: 0, y: 0 },
  { x: PLATE.x, y: 0 },
  { x: PLATE.x, y: PLATE.y },
  { x: 0, y: PLATE.y },
]);

function wall(y) {
  // Mur clair, un peu plus sombre vers le bas ; plinthe et sol sous 2 700 px.
  if (y > 2760) return [120, 104, 88];
  if (y > 2700) return [236, 234, 228];
  const t = y / 2700;
  return [214 - 30 * t, 208 - 30 * t, 196 - 28 * t];
}

function sample(px, py) {
  const [a, b, c, d, e, f, g, h, i] = toPlate;
  const w = g * px + h * py + i;
  const u = (a * px + b * py + c) / w;
  const v = (d * px + e * py + f) / w;
  if (u < 0 || v < 0 || u > PLATE.x || v > PLATE.y) return null;
  if (u < 6 || v < 6 || u > PLATE.x - 6 || v > PLATE.y - 6) return [20, 20, 22];
  const odd = (Math.floor(u / 50) + Math.floor(v / 50)) % 2;
  return odd ? [70, 110, 160] : [245, 245, 240];
}

export function render() {
  const stride = 1 + W * 3;
  const raw = Buffer.alloc(H * stride);
  const x0 = Math.floor(Math.min(...CORNERS.map((p) => p.x))) - 2;
  const x1 = Math.ceil(Math.max(...CORNERS.map((p) => p.x))) + 2;
  const y0 = Math.floor(Math.min(...CORNERS.map((p) => p.y))) - 2;
  const y1 = Math.ceil(Math.max(...CORNERS.map((p) => p.y))) + 2;
  const S = [0.25, 0.75];
  for (let y = 0; y < H; y++) {
    const o = y * stride;
    raw[o] = 0;
    const bg = wall(y);
    for (let x = 0; x < W; x++) {
      let r = bg[0];
      let g = bg[1];
      let b = bg[2];
      if (x >= x0 && x <= x1 && y >= y0 && y <= y1) {
        // 2 × 2 échantillons : bords lissés.
        r = g = b = 0;
        for (const sy of S)
          for (const sx of S) {
            const c = sample(x + sx, y + sy) ?? wall(y + sy);
            r += c[0];
            g += c[1];
            b += c[2];
          }
        r /= 4;
        g /= 4;
        b /= 4;
      }
      const k = o + 1 + 3 * x;
      raw[k] = r;
      raw[k + 1] = g;
      raw[k + 2] = b;
    }
  }
  return raw;
}

function crc32(buf) {
  let c = ~0;
  for (let i = 0; i < buf.length; i++) {
    c ^= buf[i];
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
  }
  return ~c >>> 0;
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length);
  const td = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(td));
  return Buffer.concat([len, td, crc]);
}

export function png(raw) {
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(W, 0);
  ihdr.writeUInt32BE(H, 4);
  ihdr[8] = 8; // 8 bits
  ihdr[9] = 2; // RVB
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', ihdr),
    chunk('IDAT', deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const out = new URL('./mire-situation.png', import.meta.url);
  writeFileSync(out, png(render()));
  console.log(fileURLToPath(out));
}
