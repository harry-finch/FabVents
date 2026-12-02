// Premier lancement guidé (R-049) : quand montrer la visite, mémoire de sa
// fermeture, enchaînement et placement des bulles. `npm test`.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { markToured, nextStep, placeBubble, PROJECT_KEY, shouldTour, TOUR_ANCHOR, TOUR_KEY, TOUR_STEPS, type KeyStore } from './tour.ts';
import fr from './locales/fr.ts';
import en from './locales/en.ts';

const mem = (init: Record<string, string> = {}): KeyStore & { data: Record<string, string> } => {
  const data = { ...init };
  return { data, getItem: (k) => (k in data ? data[k] : null), setItem: (k, v) => void (data[k] = v) };
};

test('profil vierge : la visite s’affiche', () => {
  assert.equal(shouldTour(mem()), true);
});

test('un projet mémorisé sur le poste la désactive (captures, utilisateur existant)', () => {
  assert.equal(shouldTour(mem({ [PROJECT_KEY]: '{"format":"fabvents.project"}' })), false);
});

test('fermée puis rechargée : elle ne revient pas', () => {
  const s = mem();
  assert.equal(shouldTour(s), true);
  markToured(s);
  assert.equal(s.data[TOUR_KEY], 'done');
  assert.equal(shouldTour(s), false);
});

test('stockage indisponible : pas de visite (sa fermeture ne serait pas retenue)', () => {
  const broken: KeyStore = {
    getItem: () => {
      throw new Error('SecurityError');
    },
    setItem: () => {
      throw new Error('SecurityError');
    },
  };
  assert.equal(shouldTour(broken), false);
  assert.equal(shouldTour(undefined), false);
  assert.doesNotThrow(() => markToured(broken));
});

test('trois bulles, l’une après l’autre : galerie, contrôleur, export', () => {
  assert.deepEqual([...TOUR_STEPS], ['gallery', 'controller', 'export']);
  assert.equal(nextStep(0), 1);
  assert.equal(nextStep(1), 2);
  assert.equal(nextStep(2), null);
  assert.deepEqual(TOUR_ANCHOR, { gallery: 'file', controller: 'tools', export: 'export' });
});

test('bulle sous son ancre, pointe face à elle, gardée dans la fenêtre', () => {
  const view = { w: 1100, h: 800 };
  const size = { w: 280, h: 120 };
  // Bouton Exporter, contre le bord droit.
  const p = placeBubble({ x: 1000, y: 7, w: 92, h: 28 }, size, view);
  assert.equal(p.below, true);
  assert.equal(p.top, 45);
  assert.equal(p.left, 1100 - 8 - 280);
  assert.equal(p.arrow, Math.round(1046 - p.left));
  // Menu Fichier, à gauche : la bulle ne sort pas à gauche, la pointe reste sur l'arrondi.
  const q = placeBubble({ x: 10, y: 7, w: 40, h: 28 }, size, view);
  assert.equal(q.left, 8);
  assert.ok(q.arrow >= 12 && q.arrow <= 280 - 12);
  // Ancre en bas de la fenêtre : au-dessus.
  const r = placeBubble({ x: 500, y: 760, w: 40, h: 28 }, size, view);
  assert.equal(r.below, false);
  assert.equal(r.top, 760 - 10 - 120);
});

for (const [lang, d] of [['fr', fr], ['en', en]] as const) {
  test(`${lang} : textes des trois bulles`, () => {
    for (const s of TOUR_STEPS) {
      assert.ok(d.tour[s].title.length > 0 && d.tour[s].body.length > 0, s);
      assert.ok(d.tour[s].body.length <= 130, `${s} : bulle discrète, texte court`);
    }
    assert.match(d.tour.gallery.body, lang === 'fr' ? /Galerie/ : /Gallery/);
    assert.match(d.tour.export.title, /DXF/);
    assert.match(d.tour.export.title, /SVG/);
    assert.match(d.tour.count, /\{i\}.*\{n\}/);
  });
}
