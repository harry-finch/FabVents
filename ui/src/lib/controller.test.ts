// Inspecteur d'un contrôleur épuré (R-048) : sections des canaux actifs,
// ligne « Agir aussi sur », nom. `npm test`.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { activeChannels, addableChannels, controllerName, normalizeName, tabAfterRemoval } from './controller.ts';
import { tabOff, type TabFacts } from './tabs.ts';
import fr from './locales/fr.ts';
import en from './locales/en.ts';

const inf = { reach: 10, target: 5, hard_edge: false };
const facts = (over: Partial<TabFacts> = {}): TabFacts => ({ mode: 'grid', spacing: true, angle: true, shapesHoles: false, ring: false, pathDrawn: false, rootsPlaced: false, ...over });
const offOf = (f: TabFacts) => (ch: 'size' | 'spacing' | 'angle' | 'morph') => tabOff(ch, f);

test('un contrôleur sur la Taille seule : une section, trois puces', () => {
  const c = { size: inf };
  assert.deepEqual(activeChannels(c), ['size']);
  assert.deepEqual(
    addableChannels(c, offOf(facts())).map((x) => x.ch),
    ['spacing', 'angle', 'morph'],
  );
});

test('sections dans l’ordre des onglets, quel que soit l’ordre d’activation', () => {
  assert.deepEqual(activeChannels({ morph: inf, size: inf, angle: inf }), ['size', 'angle', 'morph']);
  assert.deepEqual(addableChannels({ size: inf, spacing: inf, angle: inf, morph: inf }, offOf(facts())), []);
});

test('un canal sans objet pour la disposition est atténué avec la raison des onglets', () => {
  // Maillage : ni espacement de base, ni angle ; le Morphing (congé) agit.
  const mesh = facts({ mode: 'mesh', spacing: false, angle: false, shapesHoles: true });
  const chips = addableChannels({ size: inf }, offOf(mesh));
  assert.deepEqual(chips, [
    { ch: 'spacing', off: 'spacing' },
    { ch: 'angle', off: 'angle' },
    { ch: 'morph', off: null },
  ]);
  // Voronoï : Morphing sans objet (la disposition pose la forme).
  const vor = facts({ mode: 'voronoi', shapesHoles: true, angle: false });
  assert.equal(addableChannels({ size: inf }, offOf(vor)).find((x) => x.ch === 'morph')?.off, 'morphLayout');
});

test('retirer le canal affiché : onglet du canal suivant encore actif, sinon aucun', () => {
  const f = offOf(facts());
  assert.equal(tabAfterRemoval('size', 'size', { size: inf, angle: inf }, f), 'angle');
  assert.equal(tabAfterRemoval('size', 'size', { size: inf }, f), null);
  assert.equal(tabAfterRemoval('angle', 'size', { size: inf, angle: inf }, f), 'angle');
  // Un canal restant sans objet n'est pas proposé.
  const mesh = offOf(facts({ mode: 'mesh', spacing: false, angle: false, shapesHoles: true }));
  assert.equal(tabAfterRemoval('size', 'size', { size: inf, angle: inf }, mesh), null);
});

test('nom : facultatif, espaces retirés, nom par défaut sinon', () => {
  assert.equal(normalizeName('  Centre  '), 'Centre');
  assert.equal(normalizeName('Bord   gauche'), 'Bord gauche');
  assert.equal(normalizeName('   '), undefined);
  assert.equal(controllerName({ id: 1 }, 'Point'), 'Point 1');
  assert.equal(controllerName({ id: 1, name: 'Centre' }, 'Point'), 'Centre');
  assert.equal(controllerName({ id: 4, name: ' ' }, 'Image'), 'Image 4');
});

for (const [lang, d] of [['fr', fr], ['en', en]] as const) {
  test(`${lang} : textes de l’inspecteur du contrôleur`, () => {
    for (const k of ['alsoActOn', 'addChannel', 'removeChannel', 'name', 'nameHint', 'channelRemoved'] as const) assert.ok(d.ctrl[k], k);
    assert.match(d.ctrl.removeChannel, /\{channel\}/);
  });
}
