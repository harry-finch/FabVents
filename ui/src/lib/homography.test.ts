// Tests de l'homographie de l'aperçu en situation : `npm test` (node:test,
// TypeScript lu directement par Node ≥ 22.18, sans dépendance).

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { affineFromTriangles, apply, circleSegments, homography, invert, isConvexQuad, multiply, scaleTranslate, type Pt } from './homography.ts';

const close = (a: Pt, b: Pt, eps = 1e-6) => assert.ok(Math.hypot(a.x - b.x, a.y - b.y) < eps, `${JSON.stringify(a)} ≠ ${JSON.stringify(b)}`);

// Plaque de 600 × 400 mm (repère du moteur, Y vers le haut) posée sur un
// quadrilatère en perspective d'une photo de 4000 × 3000 px (Y vers le bas),
// coins dans l'ordre bas gauche, bas droit, haut droit, haut gauche.
const plate: Pt[] = [
  { x: 0, y: 0 },
  { x: 600, y: 0 },
  { x: 600, y: 400 },
  { x: 0, y: 400 },
];
const quad: Pt[] = [
  { x: 1012.5, y: 2310 },
  { x: 2987, y: 2105.25 },
  { x: 2851, y: 905 },
  { x: 1180.75, y: 702 },
];

test('les quatre coins sont envoyés sur le quadrilatère', () => {
  const H = homography(plate, quad)!;
  assert.ok(H);
  for (let i = 0; i < 4; i++) close(apply(H, plate[i]), quad[i], 1e-6);
});

test('l’inverse ramène chaque point de la photo sur la plaque', () => {
  const H = homography(plate, quad)!;
  const Hi = invert(H)!;
  for (const p of [{ x: 13, y: 17 }, { x: 300, y: 200 }, { x: 599, y: 1 }, { x: 42.5, y: 377 }]) close(apply(Hi, apply(H, p)), p, 1e-7);
  const I = multiply(Hi, H);
  const k = I[8];
  [1, 0, 0, 0, 1, 0, 0, 0, 1].forEach((v, i) => assert.ok(Math.abs(I[i] / k - v) < 1e-9));
});

test('une droite de la plaque reste une droite sur la photo (perforations alignées sur les bords)', () => {
  const H = homography(plate, quad)!;
  // Une rangée de trous le long du bord bas (y = 0), et une rangée parallèle.
  for (const y of [0, 37.5, 400]) {
    const a = apply(H, { x: 0, y });
    const b = apply(H, { x: 600, y });
    for (let x = 0; x <= 600; x += 25) {
      const p = apply(H, { x, y });
      const cross = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
      assert.ok(Math.abs(cross) / Math.hypot(b.x - a.x, b.y - a.y) < 1e-6, `écart à la droite en x = ${x}`);
    }
  }
  // Les points du bord bas tombent sur le côté bas du quadrilatère.
  const p = apply(H, { x: 250, y: 0 });
  const cross = (quad[1].x - quad[0].x) * (p.y - quad[0].y) - (quad[1].y - quad[0].y) * (p.x - quad[0].x);
  assert.ok(Math.abs(cross) < 1e-6);
});

test('un rectangle sur un rectangle donne une transformation affine (pas de perspective)', () => {
  const H = homography(plate, [
    { x: 100, y: 900 },
    { x: 1300, y: 900 },
    { x: 1300, y: 100 },
    { x: 100, y: 100 },
  ])!;
  assert.ok(Math.abs(H[6]) < 1e-12 && Math.abs(H[7]) < 1e-12);
  close(apply(H, { x: 300, y: 200 }), { x: 700, y: 500 });
});

test('perspective : le centre de la plaque va à l’intersection des diagonales', () => {
  const H = homography(plate, quad)!;
  const c = apply(H, { x: 300, y: 200 });
  // Intersection des diagonales quad[0]–quad[2] et quad[1]–quad[3].
  const [p, r] = [quad[0], { x: quad[2].x - quad[0].x, y: quad[2].y - quad[0].y }];
  const [q, s] = [quad[1], { x: quad[3].x - quad[1].x, y: quad[3].y - quad[1].y }];
  const t = ((q.x - p.x) * s.y - (q.y - p.y) * s.x) / (r.x * s.y - r.y * s.x);
  close(c, { x: p.x + t * r.x, y: p.y + t * r.y }, 1e-6);
});

test('composition avec la vue (échelle et décalage du canevas)', () => {
  const H = homography(plate, quad)!;
  const V = scaleTranslate(0.25, 12, -8);
  const p = apply(multiply(V, H), { x: 120, y: 80 });
  const q = apply(H, { x: 120, y: 80 });
  close(p, { x: q.x * 0.25 + 12, y: q.y * 0.25 - 8 });
});

test('trois points alignés : pas d’homographie', () => {
  assert.equal(homography(plate, [{ x: 0, y: 0 }, { x: 1, y: 1 }, { x: 2, y: 2 }, { x: 0, y: 5 }]), null);
  assert.equal(homography(plate, [quad[0], quad[0], quad[2], quad[3]]), null);
});

test('transformation affine d’un triangle', () => {
  const s: [Pt, Pt, Pt] = [{ x: 0, y: 0 }, { x: 10, y: 0 }, { x: 0, y: 10 }];
  const d: [Pt, Pt, Pt] = [{ x: 5, y: 7 }, { x: 25, y: 9 }, { x: 3, y: 30 }];
  const [a, b, c, dd, e, f] = affineFromTriangles(s, d)!;
  for (let i = 0; i < 3; i++) close({ x: a * s[i].x + c * s[i].y + e, y: b * s[i].x + dd * s[i].y + f }, d[i], 1e-9);
  assert.equal(affineFromTriangles([s[0], s[1], { x: 20, y: 0 }], d), null);
});

test('quadrilatère convexe ou croisé', () => {
  assert.ok(isConvexQuad(quad));
  assert.ok(isConvexQuad([...quad].reverse()));
  assert.ok(!isConvexQuad([quad[0], quad[2], quad[1], quad[3]]));
  assert.ok(!isConvexQuad([quad[0], quad[1], { x: 2000, y: 2000 }, quad[3]]));
  assert.ok(!isConvexQuad([quad[0], quad[0], quad[2], quad[3]]));
});

test('cercles : nombre de côtés selon la flèche', () => {
  assert.equal(circleSegments(0.1), 8);
  assert.ok(circleSegments(2) >= 8);
  const n = circleSegments(100);
  assert.ok(100 * (1 - Math.cos(Math.PI / n)) <= 0.25);
  assert.ok(circleSegments(1e9) <= 256);
});
