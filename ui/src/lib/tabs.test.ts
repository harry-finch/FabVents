// Onglets du canevas (R-044) : noms sans collision avec les sections du
// panneau, ordre et raccourcis stables, onglets sans objet expliqués,
// défilement vers la section liée. `npm test`.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { availableTabs, countKey, revealScroll, TAB_KEYS, TAB_ORDER, TAB_SECTION, tabForKey, tabOff, tabTipText, type TabFacts, type TabId } from './tabs.ts';
import fr from './locales/fr.ts';
import en from './locales/en.ts';

type Dict = typeof fr;
const at = (d: unknown, key: string) => key.split('.').reduce<unknown>((o, p) => (o as Record<string, unknown>)?.[p], d);

/** Titres des sections du panneau Motif (① à ⑥). */
const sections = (d: Dict) => [d.plate.title, d.layout.title, d.shape.title, d.edge.title, d.fab.title, d.engrave.title];
/** Noms affichés des onglets (Chemin devient Racines pour les Nervures). */
const tabNames = (d: Dict) => [...TAB_ORDER.map((t) => d.channels[t]), d.channels.roots];

for (const [lang, d] of [['fr', fr], ['en', en]] as const) {
  test(`${lang} : aucun onglet ne porte le nom d'une section, sauf Gravure, qui la pilote`, () => {
    const shared = tabNames(d).filter((n) => sections(d).includes(n));
    assert.deepEqual(shared, [d.engrave.title]);
    assert.equal(d.channels.engrave, d.engrave.title);
    assert.equal(TAB_SECTION.engrave, 'engraving');
    assert.deepEqual(Object.keys(TAB_SECTION), ['engrave']);
  });

  test(`${lang} : Plaque devient Fixations, Forme devient Morphing`, () => {
    assert.notEqual(d.channels.plate, d.plate.title);
    assert.notEqual(d.channels.morph, d.shape.title);
    assert.equal(d.channels.morph, 'Morphing');
    assert.equal(d.channels.plate, lang === 'fr' ? 'Fixations' : 'Mounting');
  });

  test(`${lang} : raisons et nombres d'éléments traduits`, () => {
    const offs = ['spacing', 'angle', 'angleTuring', 'morphLayout', 'morphRing', 'path', 'pathSource', 'roots'];
    for (const o of offs) assert.equal(typeof at(d, `channels.off.${o}`), 'string', o);
    for (const k of ['ctrl', 'path', 'roots', 'features', 'layers']) {
      assert.equal(typeof at(d, `channels.count.${k}.one`), 'string');
      assert.match(at(d, `channels.count.${k}.other`) as string, /\{n\}/);
    }
  });
}

test('raccourcis 1 à 7 inchangés depuis la v1.0, ordre affiché = ordre des raccourcis', () => {
  // Table de App.svelte avant R-044.
  const before: Record<string, TabId> = { '1': 'size', '2': 'spacing', '3': 'angle', '4': 'path', '5': 'plate', '6': 'morph', '7': 'engrave' };
  for (const [k, tab] of Object.entries(before)) {
    assert.equal(tabForKey(k), tab);
    assert.equal(TAB_KEYS[tab], k);
  }
  assert.deepEqual(TAB_ORDER.map((t) => TAB_KEYS[t]), ['1', '2', '3', '4', '5', '6', '7']);
  assert.equal(tabForKey('8'), undefined);
  assert.equal(tabForKey('a'), undefined);
});

const facts = (over: Partial<TabFacts>): TabFacts => ({
  mode: 'grid',
  spacing: false,
  angle: true,
  shapesHoles: false,
  ring: false,
  pathDrawn: false,
  rootsPlaced: false,
  ...over,
});

test('onglets sans objet : toujours les sept, une raison pour chaque absent', () => {
  const grid = facts({});
  assert.deepEqual(availableTabs(grid), ['size', 'angle', 'plate', 'morph', 'engrave']);
  assert.equal(tabOff('spacing', grid), 'spacing');
  assert.equal(tabOff('path', grid), 'path');

  const turing = facts({ mode: 'turing', spacing: true, angle: false, shapesHoles: true });
  assert.deepEqual(availableTabs(turing), ['size', 'spacing', 'plate', 'engrave']);
  assert.equal(tabOff('angle', turing), 'angleTuring');
  assert.equal(tabOff('morph', turing), 'morphLayout');

  const path = facts({ mode: 'path', spacing: true, pathDrawn: true });
  assert.deepEqual(availableTabs(path), [...TAB_ORDER]);
  assert.equal(tabOff('path', facts({ mode: 'path', spacing: true })), 'pathSource');

  // Maillage et Truchet gardent le Morphing (congé, orientation des tuiles).
  for (const mode of ['mesh', 'truchet']) assert.equal(tabOff('morph', facts({ mode, angle: false, shapesHoles: true })), null);
  assert.equal(tabOff('angle', facts({ mode: 'mesh', angle: false })), 'angle');
  assert.equal(tabOff('morph', facts({ ring: true })), 'morphRing');
  assert.equal(tabOff('path', facts({ mode: 'veins', shapesHoles: true })), 'roots');
  assert.equal(tabOff('path', facts({ mode: 'veins', shapesHoles: true, rootsPlaced: true })), null);

  // Taille, Fixations et Gravure ne sont jamais sans objet.
  for (const f of [grid, turing, path]) for (const t of ['size', 'plate', 'engrave'] as const) assert.equal(tabOff(t, f), null);
});

test('nombre d’éléments de l’onglet et infobulle', () => {
  assert.equal(countKey('size', 'grid'), 'ctrl');
  assert.equal(countKey('morph', 'grid'), 'ctrl');
  assert.equal(countKey('path', 'path'), 'path');
  assert.equal(countKey('path', 'veins'), 'roots');
  assert.equal(countKey('plate', 'grid'), 'features');
  assert.equal(countKey('engrave', 'grid'), 'layers');
  assert.equal(tabTipText('Taille', '1', 'Les contrôleurs font varier la taille.', '2 contrôleurs'), 'Taille (1)\nLes contrôleurs font varier la taille.\n2 contrôleurs');
  assert.equal(tabTipText('Angle', '3', 'Sans objet.', null), 'Angle (3)\nSans objet.');
});

test('défilement vers la section ouverte par son onglet', () => {
  // Titre visible avec de la place dessous : rien.
  assert.equal(revealScroll(0, 800, 100, 400), null);
  // Section courte entièrement visible en bas de la vue : rien.
  assert.equal(revealScroll(0, 800, 690, 100), null);
  // Titre trop bas (moins de 120 px dessous) : il remonte en haut de la vue.
  assert.equal(revealScroll(50, 800, 750, 600), 800);
  // Section sous la vue : idem.
  assert.equal(revealScroll(0, 800, 1200, 300), 1200);
  // Section au-dessus de la vue : on remonte jusqu'à son titre.
  assert.equal(revealScroll(900, 800, -600, 300), 300);
  // Vue déjà dans la section (bouton de la section) : rien.
  assert.equal(revealScroll(900, 800, -200, 900), null);
});
