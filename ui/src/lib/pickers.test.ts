// Sélecteurs illustrés (R-046) : `npm test`.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { GENERATOR_GROUPS, LAYOUT_GROUPS, offeredGroups } from './pickers.ts';
import { GENERATOR_TYPES, LAYOUT_MODES, generatorNature } from './types.ts';
import fr from './locales/fr.ts';
import en from './locales/en.ts';

const flat = <T extends string>(g: readonly { items: readonly T[] }[]) => g.flatMap((x) => [...x.items]);

test('chaque disposition est dans un seul groupe, cinq groupes', () => {
  const all = flat(LAYOUT_GROUPS);
  assert.equal(all.length, LAYOUT_MODES.length);
  assert.deepEqual([...all].sort(), [...LAYOUT_MODES].sort());
  assert.deepEqual(
    LAYOUT_GROUPS.map((g) => g.id),
    ['grids', 'radial', 'organic', 'traced', 'advanced'],
  );
  assert.deepEqual(LAYOUT_GROUPS.at(-1)!.items, ['script']);
});

test('chaque générateur est dans un seul groupe, de même nature de traits', () => {
  const all = flat(GENERATOR_GROUPS);
  assert.deepEqual([...all].sort(), [...GENERATOR_TYPES].sort());
  for (const g of GENERATOR_GROUPS.filter((g) => g.id !== 'rays')) {
    assert.equal(new Set(g.items.map(generatorNature)).size, 1, g.id);
  }
});

test('groupes réduits aux options proposées, sans groupe vide', () => {
  const rings = GENERATOR_TYPES.filter((g) => generatorNature(g) === 'rings');
  const g = offeredGroups(GENERATOR_GROUPS, rings);
  assert.deepEqual(g, [{ id: 'rings', items: ['rosette', 'barleycorn', 'moire', 'compass'] }]);
});

test('textes des groupes et descriptions courtes dans les deux langues', () => {
  for (const loc of [fr, en] as any[]) {
    for (const g of LAYOUT_GROUPS) assert.ok(loc.layout.groups[g.id], g.id);
    for (const g of GENERATOR_GROUPS) assert.ok(loc.engrave.generatorGroups[g.id], g.id);
    for (const m of LAYOUT_MODES) {
      const line: string = loc.layout.modeLines[m];
      assert.ok(line, m);
      // Une ligne de description : tient sur deux lignes de la carte.
      assert.ok(line.length <= 52, `${m}: ${line.length}`);
    }
  }
});

test('nom sous la grille des formes : survol, puis focus, puis forme choisie', async () => {
  const { peeked } = await import('./pickers.ts');
  assert.equal(peeked({ hover: null, focus: null }, 'leaf'), 'leaf');
  assert.equal(peeked({ hover: null, focus: 'slot' }, 'leaf'), 'slot');
  assert.equal(peeked({ hover: 'ellipse', focus: 'slot' }, 'leaf'), 'ellipse');
});

test('Truchet gravé (R-051) : groupe des pavages, ne suit que la Forme', async () => {
  const { generatorFollows } = await import('./types.ts');
  assert.deepEqual(GENERATOR_GROUPS.at(-1), { id: 'tiles', items: ['truchet'] });
  assert.equal(generatorNature('truchet'), 'tiles');
  assert.deepEqual(
    (['size', 'spacing', 'angle', 'morph'] as const).filter((ch) => generatorFollows('truchet', ch)),
    ['morph'],
  );
  // Second générateur d'un mélange : aucun autre pavage, groupe absent.
  assert.deepEqual(offeredGroups(GENERATOR_GROUPS, ['waves']), [{ id: 'lines', items: ['waves'] }]);
});
