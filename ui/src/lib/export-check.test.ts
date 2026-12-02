// Menu Exporter (R-047) : ligne de contrôle, formats disponibles, ⌘E. `npm test`.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { dirOf, EXPORT_FORMATS, exportCheck, formatEnabled, formatShown, isTyping, parseLastExport, quickExport, type CheckIssue, type ExportFacts, type KeyLike } from './export-check.ts';
import fr from './locales/fr.ts';
import en from './locales/en.ts';

const facts = (over: Partial<ExportFacts> = {}): ExportFacts => ({ blocked: false, stepBlocked: false, engraved: false, tiles: 1, frame: true, photo: false, placed: false, busy: false, ...over });
const key = (k: string, over: Partial<KeyLike> = {}): KeyLike => ({ key: k, metaKey: true, ctrlKey: false, altKey: false, shiftKey: false, ...over });

/** Rapport du projet d'exemple (labyrinthe de Turing) : des îlots, une
 *  remarque d'information. */
const turing: CheckIssue[] = [
  { code: 'holes.merged', severity: 'info', count: 3 },
  { code: 'holes.islands', severity: 'warning', count: 12 },
];

test('sans avertissement : « Prêt à découper » (les informations ne comptent pas)', () => {
  assert.deepEqual(exportCheck([]), { state: 'ready' });
  assert.deepEqual(exportCheck([{ code: 'holes.merged', severity: 'info', count: 2 }]), { state: 'ready' });
});

test('avertissements : leur nombre et le plus grave (îlots avant nervures, puis ordre du rapport)', () => {
  const c = exportCheck(turing);
  assert.equal(c.state, 'warnings');
  assert.ok(c.state === 'warnings' && c.count === 1 && c.top.code === 'holes.islands' && c.top.count === 12);
  const mixed: CheckIssue[] = [
    { code: 'plate.corner_limited', severity: 'warning' },
    { code: 'bridge.thin', severity: 'warning', count: 4 },
    { code: 'holes.islands', severity: 'warning', count: 2 },
  ];
  const m = exportCheck(mixed);
  assert.ok(m.state === 'warnings' && m.count === 3 && m.top.code === 'holes.islands');
  const unranked = exportCheck([{ code: 'shape.corner_limited', severity: 'warning' }, { code: 'plate.corner_limited', severity: 'warning' }]);
  assert.ok(unranked.state === 'warnings' && unranked.top.code === 'shape.corner_limited');
});

test('une erreur l’emporte : état bloqué, première erreur résumée', () => {
  const c = exportCheck([...turing, { code: 'value.must_be_positive', severity: 'error' }]);
  assert.ok(c.state === 'errors' && c.count === 1 && c.top.code === 'value.must_be_positive');
});

test('les avertissements ne bloquent pas l’export ; une erreur bloque tout sauf rien', () => {
  const warn = facts();
  for (const f of ['svg', 'dxf', 'step', 'png'] as const) assert.equal(formatEnabled(f, warn), true, f);
  const err = facts({ blocked: true, stepBlocked: true });
  for (const f of ['svg', 'dxf', 'step', 'png'] as const) assert.equal(formatEnabled(f, err), false, f);
  assert.equal(formatEnabled('step', facts({ stepBlocked: true })), false);
  assert.equal(formatEnabled('svg', facts({ stepBlocked: true })), true);
});

test('formats sans objet absents du menu', () => {
  assert.equal(formatShown('engrave-svg', facts()), false);
  assert.equal(formatShown('engrave-svg', facts({ engraved: true })), true);
  assert.equal(formatShown('step-zip', facts({ tiles: 4 })), true);
  assert.equal(formatShown('situation-png', facts()), false);
  assert.equal(formatEnabled('situation-png', facts({ photo: true, placed: false })), false);
  assert.equal(formatEnabled('situation-png', facts({ photo: true, placed: true })), true);
});

test('le projet n’est plus un format du menu Exporter (Fichier → Enregistrer le projet)', () => {
  assert.ok(!(EXPORT_FORMATS as readonly string[]).includes('project'));
  assert.equal(parseLastExport('project'), null);
});

test('⌘E après un export SVG : réexporte le SVG sans ouvrir le menu', () => {
  assert.deepEqual(quickExport(key('e'), false, 'svg', facts()), { kind: 'export', format: 'svg' });
  assert.deepEqual(quickExport(key('E', { metaKey: false, ctrlKey: true }), false, 'dxf', facts()), { kind: 'export', format: 'dxf' });
});

test('⌘E sans export précédent, ou dernier format indisponible : ouvre le menu', () => {
  assert.deepEqual(quickExport(key('e'), false, null, facts()), { kind: 'menu' });
  assert.deepEqual(quickExport(key('e'), false, 'svg', facts({ blocked: true })), { kind: 'menu' });
  assert.deepEqual(quickExport(key('e'), false, 'engrave-dxf', facts()), { kind: 'menu' });
  assert.deepEqual(quickExport(key('e'), false, 'step', facts({ stepBlocked: true })), { kind: 'menu' });
});

test('⌘E ne se déclenche pas pendant la saisie dans un champ', () => {
  assert.equal(quickExport(key('e'), true, 'svg', facts()), null);
  assert.equal(quickExport(key('e'), true, null, facts()), null);
  assert.equal(isTyping({ tagName: 'INPUT' }), true);
  assert.equal(isTyping({ tagName: 'TEXTAREA' }), true);
  assert.equal(isTyping({ tagName: 'SELECT' }), true);
  assert.equal(isTyping({ tagName: 'DIV', isContentEditable: true }), true);
  assert.equal(isTyping({ tagName: 'BUTTON' }), false);
  assert.equal(isTyping(null), false);
});

test('autres touches : sans effet', () => {
  assert.equal(quickExport(key('e', { metaKey: false }), false, 'svg', facts()), null);
  assert.equal(quickExport(key('e', { shiftKey: true }), false, 'svg', facts()), null);
  assert.equal(quickExport(key('e', { altKey: true }), false, 'svg', facts()), null);
  assert.equal(quickExport(key('s'), false, 'svg', facts()), null);
});

test('dernier format mémorisé : valeurs inconnues ignorées', () => {
  for (const f of EXPORT_FORMATS) assert.equal(parseLastExport(f), f);
  assert.equal(parseLastExport(null), null);
  assert.equal(parseLastExport('pdf'), null);
});

test('dossier du dernier export (bureau)', () => {
  assert.equal(dirOf('/Users/a/Découpe/plaque.svg'), '/Users/a/Découpe/');
  assert.equal(dirOf('C:\\atelier\\plaque.dxf'), 'C:\\atelier\\');
  assert.equal(dirOf('plaque.svg'), null);
});

for (const [lang, d] of [['fr', fr], ['en', en]] as const) {
  test(`${lang} : textes de la ligne de contrôle et du réexport`, () => {
    const c = d.export.check;
    for (const k of ['ready', 'warningOne', 'warnings', 'errorOne', 'errors', 'see', 'islandOne', 'islands', 'thinOne', 'thin'] as const) assert.ok(c[k].length > 0, k);
    assert.match(c.islands, /\{count\}/);
    assert.match(c.warnings, /\{n\}/);
    assert.match(d.export.lastHint, /⌘E/);
    assert.ok(!('project' in d.export), 'plus de ligne « Projet FabVents » dans le menu Exporter');
  });
}
