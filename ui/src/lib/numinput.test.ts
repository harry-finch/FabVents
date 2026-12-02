// Saisie non bridée des champs numériques (R-041) : `npm test`.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { MAX_COUNT, parseNumber, readEntry, roundTo, stepValue } from './numinput.ts';

test('lecture selon la langue', () => {
  assert.equal(parseNumber('12,5', 'fr'), 12.5);
  assert.equal(parseNumber(' 1 250,5 ', 'fr'), 1250.5);
  assert.equal(parseNumber('1,250.5', 'en'), 1250.5);
  assert.equal(parseNumber('−20', 'fr'), -20);
  assert.equal(parseNumber('', 'fr'), null);
  assert.ok(Number.isNaN(parseNumber('abc', 'fr')));
});

test('une valeur tapée hors bornes part telle quelle', () => {
  // Largeur −20 : envoyée au moteur, qui la signale (value.must_be_positive).
  assert.deepEqual(readEntry('-20', { locale: 'fr' }), { kind: 'send', shown: -20 });
  assert.deepEqual(readEntry('0', { locale: 'fr' }), { kind: 'send', shown: 0 });
  assert.deepEqual(readEntry('1e6', { locale: 'en' }), { kind: 'send', shown: 1e6 });
});

test('champ vidé ou illisible : rien n’est envoyé', () => {
  assert.deepEqual(readEntry('  ', { locale: 'fr' }), { kind: 'empty' });
  assert.deepEqual(readEntry('12 mm', { locale: 'fr' }), { kind: 'reject', reason: 'unreadable', shown: null });
});

test('compte : arrondi affiché, entier négatif ou trop grand refusé', () => {
  assert.deepEqual(readEntry('6,6', { locale: 'fr', count: true }), { kind: 'send', shown: 7 });
  // Hors des bornes du champ (2 à 360 rayons) mais représentable : au moteur.
  assert.deepEqual(readEntry('1', { locale: 'fr', count: true }), { kind: 'send', shown: 1 });
  assert.deepEqual(readEntry('0', { locale: 'fr', count: true }), { kind: 'send', shown: 0 });
  assert.deepEqual(readEntry('-3', { locale: 'fr', count: true }), { kind: 'reject', reason: 'count', shown: -3 });
  assert.equal(readEntry(String(MAX_COUNT + 1), { locale: 'en', count: true }).kind, 'reject');
});

test('réglage strict (hors moteur) : refusé hors bornes', () => {
  assert.deepEqual(readEntry('120', { locale: 'fr', strict: [0, 100] }), { kind: 'reject', reason: 'range', shown: 120 });
  assert.deepEqual(readEntry('70', { locale: 'fr', strict: [0, 100] }), { kind: 'send', shown: 70 });
});

test('flèches et défilement : bornés au domaine du champ', () => {
  const opts = { step: 1, dec: 2, min: 0, max: Infinity, toModel: (v: number) => v };
  // Flèche bas à 0 mm : reste à 0 (comportement inchangé).
  assert.equal(stepValue(0, -1, opts), 0);
  assert.equal(stepValue(0.4, -1, opts), 0);
  assert.equal(stepValue(5, -1, opts), 4);
  assert.equal(stepValue(5, 10, { ...opts, max: 12 }), 12);
  // Pouces → mm.
  assert.equal(stepValue(1, 1, { ...opts, toModel: (v) => v * 25.4 }), 50.8);
  assert.equal(roundTo(0.1 + 0.2, 2), 0.3);
});
