// Règles d'interface de R-040 : `npm test`.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { canSavePreset, ENGRAVE_HELP_KEY, engraveHelp } from './panel-rules.ts';
import fr from './locales/fr.ts';
import en from './locales/en.ts';

test('« Enregistrer le motif » : désactivé avec un nom vide, actif dès un caractère', () => {
  assert.equal(canSavePreset(''), false);
  assert.equal(canSavePreset('   '), false);
  assert.equal(canSavePreset('a'), true);
  assert.equal(canSavePreset(' Grille 120 '), true);
});

test('aide de l’onglet Gravure selon l’état des calques', () => {
  const zone = { mask: { type: 'zone' } };
  const dial = { mask: { type: 'dial' } };
  const curve = { mask: { type: 'curve' } };
  assert.equal(engraveHelp([]), 'none');
  assert.equal(engraveHelp([zone]), 'noMask');
  assert.equal(engraveHelp([zone, { ...dial, visible: false }]), 'noMask');
  assert.equal(engraveHelp([zone, dial]), 'editable');
  assert.equal(engraveHelp([curve]), 'editable');
});

test('les trois aides de l’onglet Gravure existent et diffèrent, en français et en anglais', () => {
  for (const dict of [fr, en]) {
    const texts = Object.values(ENGRAVE_HELP_KEY).map((k) => k.split('.').reduce<unknown>((o, p) => (o as Record<string, unknown>)?.[p], dict));
    for (const x of texts) assert.equal(typeof x, 'string');
    assert.equal(new Set(texts).size, 3);
  }
});

// Le canevas n'affiche plus l'aide d'un onglet vide : elle est dans
// l'inspecteur seulement (aucun texte répété entre les deux).
test('aucune aide d’onglet vide dans le canevas', () => {
  const canvas = readFileSync(new URL('../components/Canvas.svelte', import.meta.url), 'utf8');
  assert.ok(!canvas.includes('canvas.empty'));
});

// Les bascules « Suivre les contrôleurs » sont des cases à cocher natives
// (rôle checkbox, coche visible sans la couleur), et non des boutons.
test('« Suivre les contrôleurs » : cases à cocher', () => {
  const src = readFileSync(new URL('../components/EngravingSection.svelte', import.meta.url), 'utf8');
  const block = src.slice(src.indexOf('<div class="follow"'), src.indexOf('</div>', src.indexOf('<div class="follow"')));
  assert.ok(block.includes('type="checkbox"'));
  assert.ok(!block.includes('<button'));
  assert.ok(!block.includes('aria-pressed'));
});

// Sélecteurs à quatre options aux libellés longs : grille 2 × 2.
test('sélecteurs à quatre options en grille 2 × 2', () => {
  const pattern = readFileSync(new URL('../components/PatternPanel.svelte', import.meta.url), 'utf8');
  const inspector = readFileSync(new URL('../components/Inspector.svelte', import.meta.url), 'utf8');
  for (const [src, label] of [
    [pattern, 'layout.alternate.title'],
    [pattern, 'layout.mesh.cell'],
    [inspector, 'ctrl.repeat.wave'],
  ]) {
    const at = src.indexOf(`label={t('${label}')}`);
    const open = src.lastIndexOf('<Segmented', at);
    assert.ok(open >= 0 && at - open < 80, label);
    assert.match(src.slice(open, at), /\bgrid\b/, label);
  }
});
