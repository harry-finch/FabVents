// Formes dessinées (atelier de formes) : calques des primitives cotées et
// conversion d'une forme simple en forme dessinée. Repère de la forme :
// 1 = la taille de la forme, centré sur le pivot, Y vers le haut.

import type { CustomShape, ShapeKind, ShapeLayer, ShapeNode, Vec2 } from './types';

export type Primitive = 'rectangle' | 'disc' | 'polygon' | 'star' | 'slot';
export const PRIMITIVES: Primitive[] = ['rectangle', 'disc', 'polygon', 'star', 'slot'];

const node = (x: number, y: number, fillet = 0): ShapeNode => (fillet > 0 ? { at: { x, y }, fillet } : { at: { x, y } });

const layerOf = (nodes: ShapeNode[]): ShapeLayer => ({ nodes, role: 'union', response: 1 });

/** Rectangle `w × h` centré, coins arrondis de `corner`. */
export function rectangleLayer(w: number, h: number, corner = 0): ShapeLayer {
  const c = Math.min(corner, w / 2, h / 2);
  return layerOf([node(-w / 2, -h / 2, c), node(w / 2, -h / 2, c), node(w / 2, h / 2, c), node(-w / 2, h / 2, c)]);
}

/** Disque exact : carré dont les congés valent la moitié du côté. */
export const discLayer = (d: number) => rectangleLayer(d, d, d / 2);

/** Polygone régulier inscrit dans le cercle de diamètre `d`, base à plat. */
export function polygonLayer(sides: number, d: number): ShapeLayer {
  const start = -Math.PI / 2 + Math.PI / sides;
  return layerOf(
    Array.from({ length: sides }, (_, i) => {
      const a = start + (2 * Math.PI * i) / sides;
      return node((d / 2) * Math.cos(a), (d / 2) * Math.sin(a));
    }),
  );
}

/** Étoile à `points` branches, rayon intérieur `inner` × rayon extérieur. */
export function starLayer(points: number, inner: number, d: number): ShapeLayer {
  return layerOf(
    Array.from({ length: 2 * points }, (_, i) => {
      const a = Math.PI / 2 + (Math.PI * i) / points;
      const r = (d / 2) * (i % 2 === 0 ? 1 : inner);
      return node(r * Math.cos(a), r * Math.sin(a));
    }),
  );
}

/** Fente : longueur 1, largeur `aspect`, bouts ronds. */
export const slotLayer = (aspect: number) => rectangleLayer(1, aspect, aspect / 2);

export function primitiveLayer(p: Primitive): ShapeLayer {
  switch (p) {
    case 'rectangle':
      return rectangleLayer(0.8, 0.5, 0.05);
    case 'disc':
      return discLayer(0.5);
    case 'polygon':
      return polygonLayer(6, 0.6);
    case 'star':
      return starLayer(5, 0.45, 0.8);
    case 'slot':
      return slotLayer(0.3);
  }
}

/** Polygone à congés (`fillets` par nœud), taille 1. */
const polyLayer = (pts: [number, number][], fillets: number[]): ShapeLayer => layerOf(pts.map(([x, y], i) => node(x, y, fillets[i] ?? 0)));

/** Croix d'envergure 1, bras `arm`, congé `c` aux coins extérieurs. */
function crossLayer(arm: number, c: number): ShapeLayer {
  const t = arm / 2;
  const s = 0.5;
  const pts: [number, number][] = [
    [s, -t], [s, t], [t, t], [t, s], [-t, s], [-t, t],
    [-s, t], [-s, -t], [-t, -t], [-t, -s], [t, -s], [t, -t],
  ];
  return polyLayer(pts, pts.map((_, i) => (i % 3 === 2 ? 0 : c)));
}

/** Chevron d'envergure 1 pointé vers +X (même construction que le moteur). */
function chevronLayer(opening: number, thickness: number, c: number): ShapeLayer {
  const phi = (Math.min(Math.max(opening / 2, 0.01), 89.99) * Math.PI) / 180;
  const s = 0.5;
  const h = s / Math.tan(phi);
  const inner = Math.max(s - thickness / Math.cos(phi), 0);
  const notch = h / 2 - Math.min(thickness / Math.sin(phi), h);
  const up: [number, number][] = [[0, h / 2], [-s, -h / 2], [-inner, -h / 2], [0, notch], [inner, -h / 2], [s, -h / 2]];
  return polyLayer(up.map(([x, y]) => [y, -x]), [c, c, c, 0, c, c]);
}

/** Courbe de Bézier d'un arc de cercle : longueur des poignées. */
const arcHandle = (radius: number, angle: number) => (4 / 3) * Math.tan(angle / 4) * radius;

/** Ellipse de largeur 1 et de hauteur `aspect` (4 nœuds lissés). */
function ellipseLayer(aspect: number): ShapeLayer {
  const k = 0.5523 * 0.5;
  const ky = k * aspect;
  const n = (x: number, y: number, hx: number, hy: number): ShapeNode => ({ at: { x, y }, handle_in: { x: -hx, y: -hy }, handle_out: { x: hx, y: hy } });
  return layerOf([n(0.5, 0, 0, ky), n(0, aspect / 2, -k, 0), n(-0.5, 0, 0, -ky), n(0, -aspect / 2, k, 0)]);
}

/** Feuille de longueur 1 et de largeur `aspect` (arcs en Bézier, pointes vives). */
function leafLayer(aspect: number): ShapeLayer {
  const a = 0.5;
  const b = aspect / 2;
  // Arc du haut : centre (0, b − r), de la pointe droite au sommet.
  const r = (a * a + b * b) / (2 * b);
  const half = Math.asin(Math.min(a / r, 1));
  const l = arcHandle(r, half);
  // Tangente en quittant la pointe droite vers le haut.
  const tx = (b - r) / r;
  const ty = a / r;
  return layerOf([
    { at: { x: a, y: 0 }, handle_in: { x: tx * l, y: -ty * l }, handle_out: { x: tx * l, y: ty * l } },
    { at: { x: 0, y: b }, handle_in: { x: l, y: 0 }, handle_out: { x: -l, y: 0 } },
    { at: { x: -a, y: 0 }, handle_in: { x: -tx * l, y: ty * l }, handle_out: { x: -tx * l, y: -ty * l } },
    { at: { x: 0, y: -b }, handle_in: { x: -l, y: 0 }, handle_out: { x: l, y: 0 } },
  ]);
}

/** Forme dessinée équivalente à une forme simple (même aspect à la taille 1). */
export function toCustom(kind: ShapeKind, size: number): CustomShape {
  const k = size > 0 ? 1 / size : 1;
  const layer = (() => {
    switch (kind.type) {
      case 'custom':
        return null;
      case 'circle':
        return discLayer(1);
      case 'rectangle':
        return rectangleLayer(1, kind.aspect, kind.corner * k);
      case 'polygon':
        return polygonLayer(kind.sides, 1);
      case 'star':
        return starLayer(kind.points, kind.inner, 1);
      case 'slot':
        return slotLayer(kind.aspect);
      case 'bridged_ring':
        // Plusieurs pièces : la forme dessinée part du disque extérieur.
        return discLayer(1);
      case 'diamond': {
        const b = kind.aspect / 2;
        const c = kind.corner * k;
        return polyLayer([[0.5, 0], [0, b], [-0.5, 0], [0, -b]], [c, c, c, c]);
      }
      case 'cross':
        return crossLayer(kind.arm, kind.corner * k);
      case 'chevron':
        return chevronLayer(kind.opening, kind.thickness, kind.corner * k);
      case 'ellipse':
        return ellipseLayer(kind.aspect);
      case 'leaf':
        return leafLayer(kind.aspect);
    }
  })();
  if (kind.type === 'custom') return structuredClone({ layers: kind.layers, pivot: kind.pivot });
  return { layers: [layer!], pivot: { x: 0, y: 0 } };
}

/** Segment le plus proche de `p` dans un calque (indice du nœud de départ). */
export function nearestSegment(layer: ShapeLayer, p: Vec2): { index: number; at: Vec2; dist: number } {
  let best = { index: 0, at: p, dist: Infinity };
  const n = layer.nodes.length;
  for (let i = 0; i < n; i++) {
    const a = layer.nodes[i].at;
    const b = layer.nodes[(i + 1) % n].at;
    const ex = b.x - a.x;
    const ey = b.y - a.y;
    const len2 = ex * ex + ey * ey;
    const t = len2 > 0 ? Math.max(0, Math.min(1, ((p.x - a.x) * ex + (p.y - a.y) * ey) / len2)) : 0;
    const q = { x: a.x + t * ex, y: a.y + t * ey };
    const d = Math.hypot(p.x - q.x, p.y - q.y);
    if (d < best.dist) best = { index: i, at: q, dist: d };
  }
  return best;
}

/** Poignées symétriques d'un nœud lissé, le long de la direction voisin → voisin. */
export function smoothHandles(layer: ShapeLayer, i: number): { handle_in: Vec2; handle_out: Vec2 } {
  const n = layer.nodes.length;
  const prev = layer.nodes[(i + n - 1) % n].at;
  const next = layer.nodes[(i + 1) % n].at;
  const dx = next.x - prev.x;
  const dy = next.y - prev.y;
  const k = 1 / 6;
  return { handle_in: { x: -dx * k, y: -dy * k }, handle_out: { x: dx * k, y: dy * k } };
}
