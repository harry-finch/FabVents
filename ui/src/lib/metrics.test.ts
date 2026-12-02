// Mesures adaptées à la disposition et nervure de la barre d'état (R-045).
// `npm test`.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { bridgeState, bridgeWarns, sizeRow } from './metrics.ts';
import fr from './locales/fr.ts';
import en from './locales/en.ts';

test('Turing, Nervures, Voronoï, Maillage et lignes fluides : pas de ligne Taille', () => {
  for (const mode of ['turing', 'veins', 'voronoi', 'mesh', 'flow']) assert.equal(sizeRow(mode), null, mode);
});

test('Truchet : la ligne de taille devient la largeur des fentes', () => {
  assert.equal(sizeRow('truchet'), 'slot');
});

test('dispositions de formes : la taille des perforations reste', () => {
  for (const mode of ['grid', 'random', 'spiral', 'concentric', 'contour', 'polar', 'fibonacci', 'cross_hatch', 'path', 'script']) assert.equal(sizeRow(mode), 'size', mode);
});

test('nervure mini : sous le minimum, chevauchement, sans voisin proche, sans trou', () => {
  const m = { holes: 10, bridge_min: 1.04, bridge_search: 5, overlaps: 0 };
  assert.equal(bridgeState(m, 1), 'ok');
  assert.equal(bridgeState(m, 1.2), 'thin');
  assert.equal(bridgeState({ ...m, overlaps: 2 }, 1), 'overlap');
  assert.equal(bridgeState({ ...m, bridge_min: null }, 1), 'far');
  assert.equal(bridgeState({ ...m, holes: 0, bridge_min: null }, 1), 'none');
  assert.deepEqual(
    (['ok', 'thin', 'overlap', 'far', 'none'] as const).map(bridgeWarns),
    [false, true, true, false, false],
  );
});

for (const [lang, d] of [['fr', fr], ['en', en]] as const) {
  test(`${lang} : libellés des mesures et de la barre d'état`, () => {
    assert.ok(d.metrics.slot && d.metrics.slot.length <= 18);
    assert.match(d.status.bridge, /\{v\}/);
    assert.ok(d.status.bridgeOverlap && d.status.bridgeThin && d.status.bridgeFar);
  });
}
