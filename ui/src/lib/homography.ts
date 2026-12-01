// Homographie plane (perspective) : calcul à partir de quatre paires de
// points, inversion, composition, application ; transformation affine d'un
// triangle (rendu d'une texture par subdivision) ; quadrilatère convexe.
//
// Module pur, sans DOM ni dépendance : il sert à l'aperçu en situation sur
// photo (la plaque, en mm, posée sur quatre coins de la photo, en px) et il
// est couvert par `homography.test.ts` (`npm test`).
//
// Matrice 3 × 3 rangée par lignes `[a, b, c, d, e, f, g, h, i]` :
// x' = (a x + b y + c) / (g x + h y + i), y' = (d x + e y + f) / (g x + h y + i).

export interface Pt {
  x: number;
  y: number;
}

export type Mat3 = [number, number, number, number, number, number, number, number, number];

export const IDENTITY: Mat3 = [1, 0, 0, 0, 1, 0, 0, 0, 1];

/** Résout `A x = b` (n × n, rangée par lignes) par élimination de Gauss à
 *  pivot partiel ; `null` si le système est singulier. */
function solve(A: number[][], b: number[]): number[] | null {
  const n = b.length;
  const M = A.map((row, i) => [...row, b[i]]);
  for (let col = 0; col < n; col++) {
    let piv = col;
    for (let r = col + 1; r < n; r++) if (Math.abs(M[r][col]) > Math.abs(M[piv][col])) piv = r;
    if (Math.abs(M[piv][col]) < 1e-12) return null;
    if (piv !== col) [M[piv], M[col]] = [M[col], M[piv]];
    for (let r = col + 1; r < n; r++) {
      const k = M[r][col] / M[col][col];
      if (k === 0) continue;
      for (let c = col; c <= n; c++) M[r][c] -= k * M[col][c];
    }
  }
  const x = new Array<number>(n).fill(0);
  for (let r = n - 1; r >= 0; r--) {
    let s = M[r][n];
    for (let c = r + 1; c < n; c++) s -= M[r][c] * x[c];
    x[r] = s / M[r][r];
  }
  return x.every(Number.isFinite) ? x : null;
}

/** Normalisation de Hartley : translation au centre et mise à l'échelle
 *  (distance moyenne √2), pour un système bien conditionné quelle que soit
 *  l'échelle des coordonnées (mm d'un côté, milliers de px de l'autre). */
function normalizer(pts: Pt[]): Mat3 {
  const cx = pts.reduce((s, p) => s + p.x, 0) / pts.length;
  const cy = pts.reduce((s, p) => s + p.y, 0) / pts.length;
  const d = pts.reduce((s, p) => s + Math.hypot(p.x - cx, p.y - cy), 0) / pts.length;
  const k = d > 0 ? Math.SQRT2 / d : 1;
  return [k, 0, -k * cx, 0, k, -k * cy, 0, 0, 1];
}

/** Homographie qui envoie `src[i]` sur `dst[i]` (quatre paires) ; `null` si
 *  trois points d'un côté ou de l'autre sont alignés (aucune solution). */
export function homography(src: readonly Pt[], dst: readonly Pt[]): Mat3 | null {
  if (src.length !== 4 || dst.length !== 4) return null;
  const Ns = normalizer([...src]);
  const Nd = normalizer([...dst]);
  const s = src.map((p) => apply(Ns, p));
  const d = dst.map((p) => apply(Nd, p));
  const A: number[][] = [];
  const b: number[] = [];
  for (let i = 0; i < 4; i++) {
    const { x, y } = s[i];
    const { x: u, y: v } = d[i];
    A.push([x, y, 1, 0, 0, 0, -x * u, -y * u]);
    b.push(u);
    A.push([0, 0, 0, x, y, 1, -x * v, -y * v]);
    b.push(v);
  }
  const h = solve(A, b);
  if (!h) return null;
  const Hn: Mat3 = [h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7], 1];
  // Trois points alignés : la matrice (en coordonnées normalisées, de
  // l'ordre de 1) est singulière.
  if (Math.abs(det(Hn)) < 1e-9) return null;
  const NdInv = invert(Nd);
  if (!NdInv) return null;
  return scaleTo1(multiply(NdInv, multiply(Hn, Ns)));
}

/** Même homographie, coefficient `i` ramené à 1 quand c'est possible. */
function scaleTo1(m: Mat3): Mat3 {
  const k = Math.abs(m[8]) > 1e-12 ? m[8] : 1;
  return m.map((v) => v / k) as Mat3;
}

export function det(m: Mat3): number {
  return m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6]) + m[2] * (m[3] * m[7] - m[4] * m[6]);
}

/** Produit `a · b` (appliquer `b`, puis `a`). */
export function multiply(a: Mat3, b: Mat3): Mat3 {
  const r = new Array<number>(9) as Mat3;
  for (let i = 0; i < 3; i++)
    for (let j = 0; j < 3; j++) r[3 * i + j] = a[3 * i] * b[j] + a[3 * i + 1] * b[3 + j] + a[3 * i + 2] * b[6 + j];
  return r;
}

/** Inverse ; `null` si la matrice est singulière. */
export function invert(m: Mat3): Mat3 | null {
  const D = det(m);
  if (!Number.isFinite(D) || Math.abs(D) < 1e-300) return null;
  const [a, b, c, d, e, f, g, h, i] = m;
  const r: Mat3 = [e * i - f * h, c * h - b * i, b * f - c * e, f * g - d * i, a * i - c * g, c * d - a * f, d * h - e * g, b * g - a * h, a * e - b * d];
  return r.map((v) => v / D) as Mat3;
}

/** Image d'un point (`NaN` à l'infini). */
export function apply(m: Mat3, p: Pt): Pt {
  const w = m[6] * p.x + m[7] * p.y + m[8];
  return { x: (m[0] * p.x + m[1] * p.y + m[2]) / w, y: (m[3] * p.x + m[4] * p.y + m[5]) / w };
}

/** Matrice d'une mise à l'échelle uniforme suivie d'une translation
 *  (repère de la photo → pixels d'un canevas). */
export function scaleTranslate(s: number, ox: number, oy: number): Mat3 {
  return [s, 0, ox, 0, s, oy, 0, 0, 1];
}

/** Transformation affine `[a, b, c, d, e, f]` (ordre de `setTransform` du
 *  Canvas 2D : X = a x + c y + e, Y = b x + d y + f) qui envoie le triangle
 *  `s` sur le triangle `d` ; `null` si `s` est plat. */
export function affineFromTriangles(s: readonly [Pt, Pt, Pt], d: readonly [Pt, Pt, Pt]): [number, number, number, number, number, number] | null {
  const x1 = s[1].x - s[0].x;
  const y1 = s[1].y - s[0].y;
  const x2 = s[2].x - s[0].x;
  const y2 = s[2].y - s[0].y;
  const D = x1 * y2 - x2 * y1;
  if (Math.abs(D) < 1e-12) return null;
  const u1 = d[1].x - d[0].x;
  const v1 = d[1].y - d[0].y;
  const u2 = d[2].x - d[0].x;
  const v2 = d[2].y - d[0].y;
  // [a c; b d] · [x1 x2; y1 y2] = [u1 u2; v1 v2]
  const a = (u1 * y2 - u2 * y1) / D;
  const c = (u2 * x1 - u1 * x2) / D;
  const b = (v1 * y2 - v2 * y1) / D;
  const dd = (v2 * x1 - v1 * x2) / D;
  const e = d[0].x - a * s[0].x - c * s[0].y;
  const f = d[0].y - b * s[0].x - dd * s[0].y;
  return [a, b, c, dd, e, f];
}

/** Quadrilatère convexe et non dégénéré (sommets dans l'ordre, sens
 *  quelconque) : condition pour poser la plaque sans repli. */
export function isConvexQuad(q: readonly Pt[]): boolean {
  if (q.length !== 4) return false;
  let sign = 0;
  for (let i = 0; i < 4; i++) {
    const a = q[i];
    const b = q[(i + 1) % 4];
    const c = q[(i + 2) % 4];
    const cross = (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x);
    if (!Number.isFinite(cross) || Math.abs(cross) < 1e-9) return false;
    const s = Math.sign(cross);
    if (sign === 0) sign = s;
    else if (s !== sign) return false;
  }
  return true;
}

/** Nombre de côtés d'un cercle de rayon `r` px tracé en polygone, pour une
 *  flèche (écart entre l'arc et la corde) d'au plus `tol` px. */
export function circleSegments(r: number, tol = 0.25): number {
  if (!(r > tol)) return 8;
  const n = Math.ceil(Math.PI / Math.acos(1 - tol / r));
  return Math.min(256, Math.max(8, n));
}
