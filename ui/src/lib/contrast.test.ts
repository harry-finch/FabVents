// Contrastes des jetons d'app.css (R-039) : `npm test`.
// Texte (sauf --text-disabled) ≥ 4,5:1 sur les panneaux, la barre et les
// champs ; texte du bouton principal ≥ 4,5:1 ; bords des contrôles ≥ 3:1 ;
// dans les deux thèmes.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { contrast, failures, parseColor, parseTokens, requirements, tokenContrast } from './contrast.ts';

const css = readFileSync(new URL('../app.css', import.meta.url), 'utf8');
const themes = parseTokens(css);

test('calcul du contraste : valeurs de référence WCAG', () => {
  assert.equal(contrast(parseColor('#fff'), parseColor('#000')).toFixed(2), '21.00');
  assert.equal(contrast(parseColor('#777'), parseColor('#fff')).toFixed(2), '4.48');
  // Mesures de l'audit du 02/12/2026.
  assert.equal(contrast(parseColor('#7d7d7d'), parseColor('#232323')).toFixed(2), '3.82');
  assert.equal(contrast(parseColor('#fff'), parseColor('#4b9cf5')).toFixed(2), '2.85');
  // Couleur translucide posée sur son fond.
  const half = parseColor('rgb(255 255 255 / 0.5)');
  assert.ok(Math.abs(contrast(half, parseColor('#000')) - contrast(parseColor('#808080'), parseColor('#000'))) < 0.05);
});

test('les deux thèmes sont lus, le clair redéfinit les jetons', () => {
  assert.equal(themes.dark['--bg-panel'], '#232323');
  assert.equal(themes.light['--bg-panel'], '#f8f8f8');
  for (const t of [themes.dark, themes.light]) for (const r of requirements()) {
    assert.ok(t[r.fg], `jeton absent : ${r.fg}`);
    assert.ok(t[r.bg], `jeton absent : ${r.bg}`);
  }
});

for (const name of ['dark', 'light'] as const) {
  test(`thème ${name} : texte ≥ 4,5:1, bouton principal ≥ 4,5:1, bords de contrôle ≥ 3:1`, () => {
    const bad = failures(themes[name]).map((f) => `${f.fg} sur ${f.bg} : ${f.ratio.toFixed(2)} < ${f.min}`);
    assert.deepEqual(bad, []);
  });
}

test('valeurs demandées par R-039 en thème sombre', () => {
  const d = themes.dark;
  assert.equal(d['--text-muted'], '#8c8c8c');
  assert.equal(d['--accent-strong'], '#2b74c9');
  assert.ok(tokenContrast(d, '--text-muted', '--bg-panel') >= 4.67 - 0.005);
  assert.ok(tokenContrast(d, '--on-accent', '--accent-strong') >= 4.73 - 0.005);
  // L'accent garde sa valeur (focus, sélection, poignées du canevas).
  assert.equal(d['--accent'], '#4b9cf5');
});

test('les bords des contrôles restent plus visibles que les séparateurs', () => {
  for (const t of [themes.dark, themes.light]) {
    assert.ok(tokenContrast(t, '--border-control', '--bg-panel') > tokenContrast(t, '--border', '--bg-panel'));
    assert.ok(tokenContrast(t, '--border-control-hover', '--bg-panel') > tokenContrast(t, '--border-control', '--bg-panel'));
  }
});
