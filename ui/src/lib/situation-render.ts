// Rendu de l'aperçu en situation (R-032) en Canvas 2D : la photo, puis la
// plaque posée en perspective sur ses quatre coins, avec sa matière et le
// fond vu à travers les perforations. Le même code dessine la vue (photo
// réduite, à l'échelle de l'écran) et l'image exportée (photo entière, à sa
// résolution).
//
// - Contours (plaque, perforations, découpes) : chaque point de la géométrie
//   du moteur passe par l'homographie (une droite reste une droite) ; un
//   cercle devient un polygone dont la flèche reste sous 0,25 px. Le bord des
//   perforations est donc net à toute résolution.
// - Matière : texture de l'aspect (repère de la plaque) posée par
//   subdivision en triangles, une transformation affine par triangle ; puis
//   découpée par le contour (`destination-in`) et percée par les
//   perforations (`destination-out`, pair-impair comme sur le canevas).
// - Fond : la photo (rien à dessiner), une couleur unie, ou un rétroéclairage
//   (lumière derrière la plaque et halo autour des trous).

import { affineFromTriangles, circleSegments, homography, isConvexQuad, multiply, scaleTranslate, type Mat3 } from './homography';
import { TEXTURE_PAD, type Texture } from './materials';
import type { FrameData, Vec2 } from './types';

export type Background = 'photo' | 'color' | 'light';

export interface SituationScene {
  /** Coins de la plaque sur la photo (px de photo) : bas gauche, bas droit,
   *  haut droit, haut gauche de la plaque. */
  corners: Vec2[];
  extent: Vec2;
  frame: FrameData | null;
  /** Texture de l'aspect, ou `null` pour une couleur unie. */
  texture: Texture | null;
  color: string;
  background: Background;
  backColor: string;
  lightColor: string;
  /** Intensité du rétroéclairage, de 0 à 1. */
  intensity: number;
  /** Subdivision de la texture (cases par côté). */
  grid: number;
}

/** Vue : px du canevas = `s` × px de photo + (`ox`, `oy`). */
export interface PhotoView {
  s: number;
  ox: number;
  oy: number;
}

/** Homographie plaque (mm, Y vers le haut) → photo (px, Y vers le bas) ;
 *  `null` si les coins ne forment pas un quadrilatère convexe. */
export function plateToPhoto(extent: Vec2, corners: readonly Vec2[]): Mat3 | null {
  if (corners.length !== 4 || !isConvexQuad(corners) || !(extent.x > 0 && extent.y > 0)) return null;
  return homography(
    [
      { x: 0, y: 0 },
      { x: extent.x, y: 0 },
      { x: extent.x, y: extent.y },
      { x: 0, y: extent.y },
    ],
    corners,
  );
}

/** Écart (px) toléré entre un cercle projeté exactement et son ellipse
 *  tangente (approximation affine locale de l'homographie). */
const ELLIPSE_TOL = 0.2;
/** Points d'un contour plus proches que cela (px) du précédent : omis. */
const MIN_STEP = 0.5;

/** Chemins de la plaque et des perforations, en px du canevas.
 *  - Contours (plaque, polygones du moteur) : chaque point par l'homographie,
 *    les points à moins de `MIN_STEP` px du précédent omis.
 *  - Cercles : ellipse tangente (un cercle unité transformé par la jacobienne
 *    de l'homographie en son centre : un seul appel par trou) quand elle
 *    s'écarte de moins de `ELLIPSE_TOL` px du cercle projeté exactement ;
 *    sinon polygone exact, flèche sous 0,25 px. */
function paths(f: FrameData, M: Mat3) {
  const [a, b, c, d, e, g, h, k, l] = M;
  const X = (x: number, y: number) => (a * x + b * y + c) / (h * x + k * y + l);
  const Y = (x: number, y: number) => (d * x + e * y + g) / (h * x + k * y + l);
  const loop = (path: Path2D, pts: ArrayLike<number>, from: number, to: number) => {
    let lx = X(pts[2 * from], pts[2 * from + 1]);
    let ly = Y(pts[2 * from], pts[2 * from + 1]);
    path.moveTo(lx, ly);
    for (let i = from + 1; i < to; i++) {
      const x = X(pts[2 * i], pts[2 * i + 1]);
      const y = Y(pts[2 * i], pts[2 * i + 1]);
      if (i < to - 1 && Math.abs(x - lx) < MIN_STEP && Math.abs(y - ly) < MIN_STEP) continue;
      path.lineTo(x, y);
      lx = x;
      ly = y;
    }
    path.closePath();
  };
  const outline = new Path2D();
  const o = f.outline;
  if (o.length >= 6) loop(outline, o, 0, o.length / 2);
  const holes = new Path2D();
  const unit = new Path2D();
  unit.arc(0, 0, 1, 0, 2 * Math.PI);
  const cs = f.circles;
  const D = Math.SQRT1_2;
  for (let i = 0; i < cs.length; i += 3) {
    const cx = cs[i];
    const cy = cs[i + 1];
    const r = cs[i + 2];
    const w = h * cx + k * cy + l;
    const px = (a * cx + b * cy + c) / w;
    const py = (d * cx + e * cy + g) / w;
    // Jacobienne au centre (colonnes : images des directions x et y), × r.
    const jxx = ((a - px * h) / w) * r;
    const jyx = ((d - py * h) / w) * r;
    const jxy = ((b - px * k) / w) * r;
    const jyy = ((e - py * k) / w) * r;
    // Écart de l'ellipse tangente sur deux diagonales opposées.
    let dev = 0;
    for (const s of [1, -1]) {
      const ex = X(cx + s * D * r, cy + s * D * r);
      const ey = Y(cx + s * D * r, cy + s * D * r);
      dev = Math.max(dev, Math.hypot(ex - (px + s * D * (jxx + jxy)), ey - (py + s * D * (jyx + jyy))));
    }
    if (dev < ELLIPSE_TOL) {
      holes.addPath(unit, new DOMMatrix([jxx, jyx, jxy, jyy, px, py]));
      continue;
    }
    const rp = Math.max(Math.hypot(jxx, jyx), Math.hypot(jxy, jyy));
    const n = circleSegments(rp);
    holes.moveTo(X(cx + r, cy), Y(cx + r, cy));
    for (let j = 1; j < n; j++) {
      const t = (j / n) * 2 * Math.PI;
      const x = cx + r * Math.cos(t);
      const y = cy + r * Math.sin(t);
      holes.lineTo(X(x, y), Y(x, y));
    }
    holes.closePath();
  }
  const pts = f.polyPoints;
  const off = f.polyOffsets;
  for (let j = 0; j + 1 < off.length; j++) {
    if (off[j + 1] - off[j] < 2) continue;
    loop(holes, pts, off[j], off[j + 1]);
  }
  return { outline, holes };
}

/** Pose la texture en perspective : `grid` × `grid` cases, deux triangles
 *  chacune, chaque triangle légèrement agrandi (pas de joint visible). */
function warp(ctx: CanvasRenderingContext2D, tex: Texture, M: Mat3, extent: Vec2, grid: number) {
  const n = Math.max(1, grid);
  const [a, b, c, d, e, g, h, k, l] = M;
  const scr: { x: number; y: number }[] = [];
  const uv: { x: number; y: number }[] = [];
  for (let j = 0; j <= n; j++) {
    for (let i = 0; i <= n; i++) {
      const x = (extent.x * i) / n;
      const y = (extent.y * j) / n;
      const w = h * x + k * y + l;
      scr.push({ x: (a * x + b * y + c) / w, y: (d * x + e * y + g) / w });
      uv.push({ x: TEXTURE_PAD + x * tex.kx, y: TEXTURE_PAD + (extent.y - y) * tex.ky });
    }
  }
  const at = (i: number, j: number) => j * (n + 1) + i;
  const tri = (p: number, q: number, r: number) => {
    const s0 = scr[p];
    const s1 = scr[q];
    const s2 = scr[r];
    const m = affineFromTriangles([uv[p], uv[q], uv[r]], [s0, s1, s2]);
    if (!m) return;
    // Agrandi d'environ 0,75 px autour de son centre.
    const cx = (s0.x + s1.x + s2.x) / 3;
    const cy = (s0.y + s1.y + s2.y) / 3;
    const grow = (p: { x: number; y: number }) => {
      const dx = p.x - cx;
      const dy = p.y - cy;
      const len = Math.hypot(dx, dy) || 1;
      return { x: p.x + (dx / len) * 0.75, y: p.y + (dy / len) * 0.75 };
    };
    const g0 = grow(s0);
    const g1 = grow(s1);
    const g2 = grow(s2);
    ctx.save();
    ctx.beginPath();
    ctx.moveTo(g0.x, g0.y);
    ctx.lineTo(g1.x, g1.y);
    ctx.lineTo(g2.x, g2.y);
    ctx.closePath();
    ctx.clip();
    ctx.setTransform(m[0], m[1], m[2], m[3], m[4], m[5]);
    ctx.drawImage(tex.canvas, 0, 0);
    ctx.restore();
  };
  for (let j = 0; j < n; j++) {
    for (let i = 0; i < n; i++) {
      tri(at(i, j), at(i + 1, j), at(i + 1, j + 1));
      tri(at(i, j), at(i + 1, j + 1), at(i, j + 1));
    }
  }
}

/** Dessine la photo (entière ou réduite, étendue sur `photoW × photoH` px
 *  de photo). La vue la garde en cache : glisser un coin ne la redessine pas. */
export function drawPhoto(ctx: CanvasRenderingContext2D, view: PhotoView, photo: CanvasImageSource, photoW: number, photoH: number) {
  ctx.save();
  ctx.setTransform(view.s, 0, 0, view.s, view.ox, view.oy);
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(photo, 0, 0, photoW, photoH);
  ctx.restore();
}

/** Halo du rétroéclairage, flouté à résolution réduite (le flou d'ombre du
 *  Canvas 2D coûte cher sur une grande image). */
const GLOW_REDUCTION = 4;

/** Dessine la plaque sur `ctx` (canevas de `w × h` px, photo déjà dessinée).
 *  `layer` et `glow` : canevas de travail réutilisés. Renvoie `false` si la
 *  plaque n'a pas pu être posée (coins croisés ou alignés). */
export function renderSituation(
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
  view: PhotoView,
  scene: SituationScene,
  layer: HTMLCanvasElement,
  glow: HTMLCanvasElement,
): boolean {
  const H = plateToPhoto(scene.extent, scene.corners);
  if (!H) return false;
  const f = scene.frame;
  if (!f || f.outline.length < 6) return true;
  const M = multiply(scaleTranslate(view.s, view.ox, view.oy), H);
  const { outline, holes } = paths(f, M);

  // Matière : texture ou couleur, découpée par le contour, percée.
  if (layer.width !== w || layer.height !== h) {
    layer.width = w;
    layer.height = h;
  }
  const l = layer.getContext('2d')!;
  l.setTransform(1, 0, 0, 1, 0, 0);
  l.globalCompositeOperation = 'source-over';
  l.clearRect(0, 0, w, h);
  if (scene.texture) {
    l.imageSmoothingEnabled = true;
    l.imageSmoothingQuality = 'high';
    warp(l, scene.texture, M, scene.extent, scene.grid);
    l.setTransform(1, 0, 0, 1, 0, 0);
    l.globalCompositeOperation = 'destination-in';
    l.fill(outline);
  } else {
    l.fillStyle = scene.color;
    l.fill(outline);
  }
  l.globalCompositeOperation = 'destination-out';
  l.fill(holes, 'evenodd');
  const i = Math.min(1, Math.max(0, scene.intensity));
  if (scene.background === 'light' && i > 0) {
    // Face avant en contre-jour : un peu assombrie (la matière multipliée
    // par elle-même), les trous ressortent.
    l.globalCompositeOperation = 'multiply';
    l.globalAlpha = 0.6 * i;
    l.drawImage(layer, 0, 0);
    l.globalAlpha = 1;
  }
  l.globalCompositeOperation = 'source-over';

  ctx.save();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  // Fond vu à travers les perforations.
  if (scene.background === 'color') {
    ctx.fillStyle = scene.backColor;
    ctx.fill(outline);
  } else if (scene.background === 'light') {
    ctx.globalAlpha = 0.3 + 0.7 * i;
    ctx.fillStyle = scene.lightColor;
    ctx.fill(outline);
    ctx.globalAlpha = 1;
  }
  ctx.drawImage(layer, 0, 0);
  // Rétroéclairage : halo de lumière autour des perforations.
  if (scene.background === 'light' && i > 0) {
    const [p0, p1, p2, p3] = scene.corners;
    const area = Math.abs((p2.x - p0.x) * (p3.y - p1.y) - (p3.x - p1.x) * (p2.y - p0.y)) / 2;
    const pxPerMm = (Math.sqrt(area / (scene.extent.x * scene.extent.y)) || 1) * view.s;
    const r = GLOW_REDUCTION;
    const gw = Math.max(1, Math.ceil(w / r));
    const gh = Math.max(1, Math.ceil(h / r));
    if (glow.width !== gw || glow.height !== gh) {
      glow.width = gw;
      glow.height = gh;
    }
    const g = glow.getContext('2d')!;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, gw, gh);
    g.setTransform(1 / r, 0, 0, 1 / r, 0, 0);
    g.shadowColor = scene.lightColor;
    g.shadowBlur = Math.min(120, Math.max(1, (pxPerMm * (0.4 + 1.6 * i)) / r));
    g.fillStyle = scene.lightColor;
    g.fill(holes, 'evenodd');
    g.shadowBlur = 0;
    ctx.globalCompositeOperation = 'screen';
    ctx.globalAlpha = 0.2 + 0.5 * i;
    ctx.imageSmoothingEnabled = true;
    ctx.drawImage(glow, 0, 0, w, h);
  }
  ctx.restore();
  return true;
}
