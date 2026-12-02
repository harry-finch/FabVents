// Navigation au clavier (R-042) : `npm test`.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { announcement, nextIndex, nextItem, nextZone, ZONES } from './keyboard.ts';

test('grille de 12 formes sur 6 colonnes : flèches dans la grille', () => {
  const go = (key: string, i: number) => nextIndex(key, i, 12, 6);
  assert.equal(go('ArrowRight', 0), 1);
  assert.equal(go('ArrowRight', 11), 0); // boucle
  assert.equal(go('ArrowLeft', 0), 11);
  assert.equal(go('ArrowDown', 2), 8);
  assert.equal(go('ArrowDown', 8), 8); // pas de rangée en dessous : reste
  assert.equal(go('ArrowUp', 8), 2);
  assert.equal(go('ArrowUp', 2), 2);
  assert.equal(go('Home', 7), 0);
  assert.equal(go('End', 3), 11);
  // Entrée, Espace, Tab : laissés au bouton (choisir) et au navigateur (sortir).
  assert.equal(go('Enter', 3), null);
  assert.equal(go(' ', 3), null);
  assert.equal(go('Tab', 3), null);
});

test('rangée unique (segmenté) : ↑ ↓ comme ← →', () => {
  assert.equal(nextIndex('ArrowDown', 0, 3, 3), 1);
  assert.equal(nextIndex('ArrowUp', 0, 3, 3), 2);
  assert.equal(nextIndex('ArrowRight', 2, 3, 3), 0);
  // Segmenté en grille de 2 colonnes, 5 options.
  assert.equal(nextIndex('ArrowDown', 1, 5, 2), 3);
  assert.equal(nextIndex('ArrowDown', 3, 5, 2), 3);
  assert.equal(nextIndex('ArrowDown', 2, 5, 2), 4);
});

test('éléments désactivés sautés', () => {
  // Formes cibles d'un anneau à ponts : seule la cible choisie (5) et « aucune » (0) restent.
  const off = (k: number) => k !== 0 && k !== 5;
  assert.equal(nextIndex('ArrowRight', 0, 12, 6, off), 5);
  assert.equal(nextIndex('ArrowRight', 5, 12, 6, off), 0);
  assert.equal(nextIndex('ArrowDown', 0, 12, 6, off), 0);
  assert.equal(nextIndex('End', 0, 12, 6, off), 5);
});

test('F6 : barre, motif, outils, canevas, inspecteur', () => {
  const order = [...ZONES];
  assert.deepEqual(order, ['appbar', 'pattern', 'toolbar', 'canvas', 'inspector']);
  assert.equal(nextZone(order, 'appbar', false), 'pattern');
  assert.equal(nextZone(order, 'inspector', false), 'appbar');
  assert.equal(nextZone(order, 'appbar', true), 'inspector');
  // Depuis le chargement : F6 va à l'espace de travail, l'inspecteur suit.
  let z = nextZone(order, null, false, 'canvas');
  assert.equal(z, 'canvas');
  z = nextZone(order, z, false, 'canvas');
  assert.equal(z, 'inspector'); // 2 appuis (critère : au plus 3)
  assert.equal(nextZone(order, null, true, 'canvas'), 'inspector'); // Maj + F6 : 1 appui
  assert.equal(nextZone([], null, false), null);
});

test('Tab dans le canevas : éléments de l’onglet, puis sortie', () => {
  const same = (a: number, b: number) => a === b;
  const items = [3, 7, 9];
  assert.equal(nextItem(items, null, false, same), 3);
  assert.equal(nextItem(items, 3, false, same), 7);
  assert.equal(nextItem(items, 9, false, same), null);
  assert.equal(nextItem(items, null, true, same), 9);
  assert.equal(nextItem(items, 3, true, same), null);
  assert.equal(nextItem(items, 42, false, same), 3); // sélection d'un autre onglet
  assert.equal(nextItem([], null, false, same), null);
});

test('messages annoncés seulement quand ils changent', () => {
  const err = { text: 'Largeur : −20 mm n’est pas accepté.', severity: 'error' as const };
  const warn = { text: 'Rayon des coins limité.', severity: 'warning' as const };
  assert.deepEqual(announcement([], [err]), { assertive: err.text, polite: '', cleared: false });
  assert.deepEqual(announcement([err.text], [err]), { assertive: '', polite: '', cleared: false });
  assert.deepEqual(announcement([err.text], [err, warn]), { assertive: '', polite: warn.text, cleared: false });
  assert.deepEqual(announcement([err.text, warn.text], []), { assertive: '', polite: '', cleared: true });
  assert.deepEqual(announcement([], []), { assertive: '', polite: '', cleared: false });
  // Même message, texte reformulé (valeur citée ou non) : pas réannoncé.
  const keyed = { text: 'Largeur de la plaque : la valeur doit être supérieure à 0.', severity: 'error' as const, key: 'value.must_be_positive|plate.width|-20' };
  assert.deepEqual(announcement([keyed.key], [keyed]), { assertive: '', polite: '', cleared: false });
});

test('sélecteur illustré : ↑ ↓ vers la rangée voisine, au plus près en colonne', async () => {
  const { spatialIndex } = await import('./keyboard.ts');
  // Deux colonnes ; un groupe de 3 (rangées 0 et 1), puis un groupe de 1
  // (rangée 2, sous un titre), puis un groupe de 2 (rangée 3).
  const b = (col: number, y: number) => ({ x: col * 100, y, w: 96, h: 60 });
  const boxes = [b(0, 0), b(1, 0), b(0, 64), b(0, 160), b(0, 256), b(1, 256)];
  const go = (key: string, i: number) => spatialIndex(key, i, boxes);
  assert.equal(go('ArrowDown', 1), 2); // seule case de la rangée suivante
  assert.equal(go('ArrowDown', 0), 2);
  assert.equal(go('ArrowDown', 2), 3); // par-dessus le titre du groupe
  assert.equal(go('ArrowDown', 3), 4);
  assert.equal(go('ArrowUp', 5), 3);
  assert.equal(go('ArrowUp', 2), 0);
  assert.equal(go('ArrowUp', 0), 0); // première rangée : reste
  assert.equal(go('ArrowDown', 5), 5); // dernière rangée : reste
  assert.equal(go('ArrowRight', 1), 2); // ordre de lecture
  assert.equal(go('ArrowRight', 5), 0); // boucle
  assert.equal(go('End', 0), 5);
  assert.equal(go('Enter', 0), null);
  // Élément désactivé sauté.
  assert.equal(spatialIndex('ArrowDown', 0, boxes, (k) => k === 2), 3);
});
