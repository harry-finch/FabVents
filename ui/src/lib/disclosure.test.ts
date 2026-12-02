// Replis du panneau Motif (R-043) : mémoire par poste, résumés, et aucun
// réglage perdu en route. `npm test`.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
  advancedSummary,
  disclosureKey,
  joinSummary,
  pitchModeNeutral,
  pitchModeSummary,
  readOpen,
  scatterSummary,
  showTargets,
  stepSummary,
  variationsSummary,
  writeOpen,
  zoneSummary,
  type KeyStore,
  type SummaryPart,
} from './disclosure.ts';
import fr from './locales/fr.ts';
import en from './locales/en.ts';

/** Traduction minimale (même interpolation que `t`). */
const tr = (dict: unknown) => (key: string, params?: Record<string, string | number>) => {
  const text = key.split('.').reduce<unknown>((o, p) => (o as Record<string, unknown>)?.[p], dict);
  assert.equal(typeof text, 'string', `clé absente : ${key}`);
  return (text as string).replace(/\{(\w+)\}/g, (_, k: string) => String(params?.[k] ?? `{${k}}`));
};
const frText = (parts: SummaryPart[]) => joinSummary(parts, tr(fr));

function memory(): KeyStore & { data: Map<string, string> } {
  const data = new Map<string, string>();
  return { data, getItem: (k) => data.get(k) ?? null, setItem: (k, v) => void data.set(k, v) };
}

test('un repli est mémorisé par poste, sous fabvents.disclosure.<id>', () => {
  const s = memory();
  assert.equal(disclosureKey('fab.step'), 'fabvents.disclosure.fab.step');
  assert.equal(readOpen(s, 'fab.step', false), false, 'jamais touché : état par défaut');
  assert.equal(readOpen(s, 'fab.step', true), true);
  writeOpen(s, 'fab.step', true);
  assert.equal(s.data.get('fabvents.disclosure.fab.step'), '1');
  assert.equal(readOpen(s, 'fab.step', false), true);
  writeOpen(s, 'fab.step', false);
  assert.equal(readOpen(s, 'fab.step', true), false, 'fermé à la main : reste fermé');
  assert.equal(readOpen(s, 'layout.variations', false), false, 'chaque repli a sa mémoire');
});

test('stockage indisponible : état par défaut, sans erreur', () => {
  const broken: KeyStore = {
    getItem: () => {
      throw new Error('refusé');
    },
    setItem: () => {
      throw new Error('plein');
    },
  };
  assert.equal(readOpen(broken, 'x', true), true);
  assert.doesNotThrow(() => writeOpen(broken, 'x', true));
  assert.equal(readOpen(undefined, 'x', false), false);
});

test('Variations : rien quand la grille est droite, sinon l’alternance puis l’ondulation', () => {
  assert.deepEqual(variationsSummary({}), []);
  assert.deepEqual(variationsSummary({ alternate: null, wave: null }), []);
  assert.equal(frText(variationsSummary({ alternate: { mode: 'checker' }, wave: { axis: 'rows' } })), 'damier, ondulation');
  assert.equal(frText(variationsSummary({ alternate: { mode: 'rows' } })), 'rangées alternées');
  assert.equal(frText(variationsSummary({ wave: { axis: 'columns' } })), 'ondulation');
});

test('Export STEP : rien sans dépouille ni dalles, sinon les deux', () => {
  assert.deepEqual(stepSummary({}), []);
  assert.deepEqual(stepSummary({ draft: 0, tiles: [1, 1] }), []);
  assert.equal(frText(stepSummary({ draft: 2, tiles: [1, 1] })), 'dépouille 2°');
  assert.equal(frText(stepSummary({ draft: 0, tiles: [2, 3] })), '2 × 3 dalles');
  assert.equal(frText(stepSummary({ draft: -1, tiles: [1, 2] })), 'dépouille -1°, 1 × 2 dalles');
});

test('mode de pas : neutre en pas libre (replié sans résumé), ouvert et résumé sinon', () => {
  assert.equal(pitchModeNeutral(undefined), true);
  assert.equal(pitchModeNeutral({ mode: 'free' }), true);
  assert.equal(pitchModeNeutral({ mode: 'gap' }), false);
  assert.deepEqual(pitchModeSummary({ mode: 'free' }), []);
  assert.equal(frText(pitchModeSummary({ mode: 'proportional' })), 'proportionnel');
  assert.equal(frText(pitchModeSummary({ mode: 'gap' })), 'écart constant');
});

test('zone, dispersion, avancé : résumés seulement hors des valeurs neutres', () => {
  assert.deepEqual(zoneSummary({ type: 'plate' }), []);
  assert.equal(frText(zoneSummary({ type: 'circle' })), 'disque');
  assert.deepEqual(scatterSummary({ size: 0, angle: 0, position: 0 }), []);
  assert.equal(frText(scatterSummary({ size: 0.2, angle: 0, position: 1 })), 'taille, position');
  assert.deepEqual(advancedSummary({ offset_x: 0, offset_y: 0, row_twist: 0, col_twist: 0 }), []);
  assert.equal(frText(advancedSummary({ offset_x: 0, offset_y: 2, row_twist: 5 })), 'décalage, torsion');
});

test('forme cible : montrée si le canal Morphing est piloté ou une cible choisie', () => {
  assert.equal(showTargets(null, false), false);
  assert.equal(showTargets('none', false), false);
  assert.equal(showTargets('none', true), true);
  assert.equal(showTargets('star', false), true);
});

test('les textes des résumés existent en français et en anglais', () => {
  const all: SummaryPart[] = [
    ...variationsSummary({ alternate: { mode: 'checker' }, wave: { axis: 'rows' } }),
    ...variationsSummary({ alternate: { mode: 'rows' }, wave: { axis: 'columns' } }),
    ...variationsSummary({ alternate: { mode: 'columns' } }),
    ...stepSummary({ draft: 1, tiles: [2, 2] }),
    ...pitchModeSummary({ mode: 'proportional' }),
    ...pitchModeSummary({ mode: 'gap' }),
    ...zoneSummary({ type: 'circle' }),
    ...zoneSummary({ type: 'rectangle' }),
    ...scatterSummary({ size: 1, angle: 1, position: 1 }),
    ...advancedSummary({ offset_x: 1, row_twist: 1 }),
    { key: 'summary.sep' },
  ];
  for (const dict of [fr, en]) for (const p of all) assert.doesNotMatch(tr(dict)(p.key, p.params), /\{/);
});

// Aucun réglage n'a disparu (R-043) : chaque champ du panneau Motif d'avant
// les replis (attributs `field` de PatternPanel.svelte en v1.5, avant R-043)
// y est toujours ; les réglages déplacés dans un repli gardent leur libellé.
const FIELDS_BEFORE_R043 = [
  'fabrication.draft', 'fabrication.min_bridge', 'fabrication.min_size', 'layout.acute',
  'layout.alternate.offset_x', 'layout.alternate.offset_y', 'layout.alternate.rotation', 'layout.angle',
  'layout.bias', 'layout.bridge', 'layout.col_twist', 'layout.coverage', 'layout.cross', 'layout.depth',
  'layout.divergence', 'layout.fillet', 'layout.growth', 'layout.offset_x', 'layout.offset_y', 'layout.open',
  'layout.phase', 'layout.pitch', 'layout.polygon.rotation', 'layout.polygon.sides', 'layout.proportion',
  'layout.relax', 'layout.rib', 'layout.row_twist', 'layout.rows', 'layout.scale', 'layout.side',
  'layout.smoothing', 'layout.source.center', 'layout.source.mask.inner', 'layout.source.mask.outer',
  'layout.spacing', 'layout.spokes', 'layout.start', 'layout.stretch_angle', 'layout.stretch',
  'layout.swirl.inward', 'layout.tip', 'layout.trunk', 'layout.turbulence.amplitude',
  'layout.turbulence.scale', 'layout.twist', 'layout.wave.amplitude', 'layout.wave.phase',
  'layout.wave.wavelength', 'layout.width', 'plate.corner_radius', 'plate.height', 'plate.margin',
  'plate.thickness', 'plate.width', 'plate.zone.corner', 'plate.zone.diameter', 'plate.zone.height',
  'plate.zone.width', 'shape.arm', 'shape.aspect', 'shape.bridge', 'shape.bridges', 'shape.corner',
  'shape.inner', 'shape.opening', 'shape.points', 'shape.rotation', 'shape.scatter.angle',
  'shape.scatter.position', 'shape.scatter.size', 'shape.sides', 'shape.size', 'shape.thickness',
  'shape.tip', 'shape.width', 'layout.${field}', 'layout.params.${sl.name}', 'layout.pitch_link.${key}',
  'fabrication.tiles_x', 'fabrication.tiles_y',
];
const MOVED_LABELS = [
  'layout.alternate.title', 'layout.wave.title', 'layout.link.title', 'shape.target', 'fab.step', 'fab.draft',
  'fab.tilesX', 'fab.tilesY', 'zone.title', 'plate.import', 'layout.perforate', 'engrave.add',
];

test('panneau Motif : aucun champ ni libellé d’avant les replis n’a disparu', () => {
  const panel = readFileSync(new URL('../components/PatternPanel.svelte', import.meta.url), 'utf8');
  const engraving = readFileSync(new URL('../components/EngravingSection.svelte', import.meta.url), 'utf8');
  for (const f of FIELDS_BEFORE_R043) assert.ok(panel.includes(f), `champ disparu : ${f}`);
  for (const k of MOVED_LABELS) assert.ok((panel + engraving).includes(`'${k}'`), `libellé disparu : ${k}`);
  // Les réglages repliés le sont sous les replis prévus.
  for (const id of ['layout.variations', 'layout.pitchMode', 'fab.step', 'plate.zone']) assert.ok(panel.includes(`id="${id}"`), `repli absent : ${id}`);
});
