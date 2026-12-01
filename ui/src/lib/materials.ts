// Aspects de matière de l'aperçu en situation (R-032) : bois clair, bois
// foncé, acier brossé, acrylique blanc, acrylique noir. Ce sont des données
// (la couleur de la pièce rendue sur la photo), pas des couleurs
// d'interface : elles ne passent donc pas par les jetons du thème, comme la
// couleur unie choisie par l'utilisateur.
//
// Chaque aspect est une texture procédurale simple, déterministe (bruit de
// valeur haché, sans aléatoire), calculée dans le repère de la plaque à
// l'échelle réelle (le fil du bois suit la largeur de la plaque, quelques mm
// entre deux veines) ; le rendu la pose en perspective.

import type { Vec2 } from './types';

export type FinishId = 'wood-light' | 'wood-dark' | 'steel' | 'acrylic-white' | 'acrylic-black';

type Rgb = [number, number, number];

interface Finish {
  id: FinishId;
  /** Dessin : veines du bois, acier brossé, plaque lisse et brillante. */
  kind: 'wood' | 'brushed' | 'gloss';
  light: Rgb;
  dark: Rgb;
}

export const FINISHES: readonly Finish[] = [
  { id: 'wood-light', kind: 'wood', light: [226, 196, 150], dark: [176, 132, 84] },
  { id: 'wood-dark', kind: 'wood', light: [116, 76, 48], dark: [58, 35, 21] },
  { id: 'steel', kind: 'brushed', light: [204, 208, 212], dark: [132, 137, 143] },
  { id: 'acrylic-white', kind: 'gloss', light: [252, 252, 250], dark: [222, 223, 222] },
  { id: 'acrylic-black', kind: 'gloss', light: [70, 71, 75], dark: [12, 12, 14] },
];

const css = (c: Rgb) => `rgb(${c[0]} ${c[1]} ${c[2]})`;

/** Pastille d'un aspect dans le panneau (fond CSS : dégradé de ses deux tons). */
export function finishSwatch(id: FinishId): string {
  const f = FINISHES.find((x) => x.id === id)!;
  return `linear-gradient(135deg, ${css(f.light)}, ${css(f.dark)})`;
}

// ---- Bruit de valeur (déterministe)

function hash(ix: number, iy: number, seed: number): number {
  let h = Math.imul(ix, 374761393) + Math.imul(iy, 668265263) + Math.imul(seed, 1442695041);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h ^= h >>> 16;
  return (h >>> 0) / 4294967296;
}

function noise(x: number, y: number, seed: number): number {
  const ix = Math.floor(x);
  const iy = Math.floor(y);
  const fx = x - ix;
  const fy = y - iy;
  const sx = fx * fx * (3 - 2 * fx);
  const sy = fy * fy * (3 - 2 * fy);
  const a = hash(ix, iy, seed);
  const b = hash(ix + 1, iy, seed);
  const c = hash(ix, iy + 1, seed);
  const d = hash(ix + 1, iy + 1, seed);
  return a + (b - a) * sx + (c - a) * sy + (a - b - c + d) * sx * sy;
}

function fbm(x: number, y: number, seed: number, octaves = 3): number {
  let s = 0;
  let amp = 0.5;
  let norm = 0;
  for (let o = 0; o < octaves; o++) {
    s += amp * noise(x, y, seed + o * 17);
    norm += amp;
    x *= 2.03;
    y *= 2.03;
    amp *= 0.5;
  }
  return s / norm;
}

const clamp01 = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v);
const smooth = (a: number, b: number, v: number) => {
  const t = clamp01((v - a) / (b - a));
  return t * t * (3 - 2 * t);
};

/** Marge de la texture (px) autour de la plaque : le rendu en perspective
 *  échantillonne la texture sans voir son bord transparent. */
export const TEXTURE_PAD = 4;

export interface Texture {
  canvas: HTMLCanvasElement;
  /** Pixels de texture par mm, en x et en y. */
  kx: number;
  ky: number;
}

/** Texture d'un aspect sur la plaque (`extent` en mm), plus grand côté
 *  `maxSide` px au plus (8 px par mm au plus), ligne du haut = haut de la
 *  plaque, avec une marge de `TEXTURE_PAD` px. */
export function finishTexture(id: FinishId, extent: Vec2, maxSide: number): Texture {
  const f = FINISHES.find((x) => x.id === id)!;
  const ex = Math.max(extent.x, 1);
  const ey = Math.max(extent.y, 1);
  const k = Math.min(8, maxSide / Math.max(ex, ey));
  const w = Math.max(2, Math.round(ex * k));
  const h = Math.max(2, Math.round(ey * k));
  const kx = w / ex;
  const ky = h / ey;
  const W = w + 2 * TEXTURE_PAD;
  const H = h + 2 * TEXTURE_PAD;
  const canvas = document.createElement('canvas');
  canvas.width = W;
  canvas.height = H;
  const ctx = canvas.getContext('2d')!;
  const img = ctx.createImageData(W, H);
  const d = img.data;
  // Détails plus fins qu'un pixel de texture : omis (pas de crénelage).
  const fine = Math.min(kx, ky) >= 2;
  for (let j = 0; j < H; j++) {
    const v = ey - (j - TEXTURE_PAD + 0.5) / ky; // mm, Y vers le haut
    for (let i = 0; i < W; i++) {
      const u = (i - TEXTURE_PAD + 0.5) / kx;
      let t: number;
      let lift = 0;
      if (f.kind === 'wood') {
        // Veines le long de X : cernes déformés par un bruit lent.
        const warp = (fbm(u / 90, v / 16, 3) - 0.5) * 14 + (noise(u / 400, v / 400, 9) - 0.5) * 30;
        const g = (v + warp) / 5.5;
        const ring = g - Math.floor(g);
        t = 0.18 + 0.62 * smooth(0.55, 0.97, ring) + (fbm(u / 220, v / 70, 21, 2) - 0.5) * 0.35;
        if (fine) t += (noise(u / 1.6, v / 0.3, 33) - 0.5) * 0.16;
      } else if (f.kind === 'brushed') {
        // Stries fines le long de X, reflet large en diagonale.
        t = 0.4 + (noise(u / 60, v / 0.35, 5) - 0.5) * 0.3 + (fbm(u / 300, v / 30, 7, 2) - 0.5) * 0.25;
        if (fine) t += (noise(u / 12, v / 0.08, 11) - 0.5) * 0.18;
        const diag = u / ex * 0.65 + (1 - v / ey) * 0.35;
        lift = Math.exp(-((diag - 0.42) ** 2) / 0.03) * 0.35;
      } else {
        // Plaque lisse : dégradé doux et un reflet.
        const diag = u / ex * 0.45 + (1 - v / ey) * 0.55;
        t = 0.15 + 0.7 * diag;
        lift = Math.exp(-((diag - 0.3) ** 2) / 0.012) * 0.22;
      }
      t = clamp01(t - lift);
      const o = 4 * (j * W + i);
      d[o] = f.light[0] + (f.dark[0] - f.light[0]) * t;
      d[o + 1] = f.light[1] + (f.dark[1] - f.light[1]) * t;
      d[o + 2] = f.light[2] + (f.dark[2] - f.light[2]) * t;
      d[o + 3] = 255;
    }
  }
  ctx.putImageData(img, 0, 0);
  return { canvas, kx, ky };
}
