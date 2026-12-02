// Aide (R-049) : chaque clé existe dans les deux langues, et l'aide couvre
// la galerie, la gravure, la plaque sans perforation, le bruit et le canal
// Morphing, ainsi que les raccourcis de R-042 et R-047. `npm test`.

import { test } from 'node:test';
import assert from 'node:assert/strict';
import { DOCS_URL, HELP_STEPS, SHORTCUT_GROUPS } from './help.ts';
import fr from './locales/fr.ts';
import en from './locales/en.ts';

const at = (d: unknown, key: string) => key.split('.').reduce<unknown>((o, p) => (o as Record<string, unknown>)?.[p], d);

for (const [lang, d] of [['fr', fr], ['en', en]] as const) {
  const text = HELP_STEPS.map((s) => `${d.help.steps[s].title} ${d.help.steps[s].text}`).join('\n');

  test(`${lang} : chaque étape et chaque raccourci a son texte`, () => {
    for (const s of HELP_STEPS) assert.equal(typeof at(d, `help.steps.${s}.text`), 'string', s);
    for (const g of SHORTCUT_GROUPS) {
      assert.equal(typeof at(d, `help.sections.${g.id}`), 'string', g.id);
      for (const [k, label] of g.keys) {
        assert.equal(typeof at(d, label), 'string', label);
        if (k.startsWith('help.')) assert.equal(typeof at(d, k), 'string', k);
      }
    }
  });

  test(`${lang} : l'aide mentionne la galerie, la gravure, la plaque sans perforation, le bruit et le canal Morphing`, () => {
    const words =
      lang === 'fr'
        ? [/Galerie/, /Gravure/, /sans perforation/, /bruit/, /Morphing/, /En situation/, /Exporter/]
        : [/Gallery/, /Engraving/, /without perforations/, /noise/, /Morphing/, /In context/, /Export/];
    for (const w of words) assert.match(text, w);
  });
}

test('raccourcis complets : F6, Tab dans le canevas, ⌘E, ?, Échap', () => {
  const keys = SHORTCUT_GROUPS.flatMap((g) => g.keys.map(([k]) => k as string));
  for (const k of ['F6 / ⇧F6', 'Tab / ⇧Tab', '⌘E', '?', 'help.escape', 'N', '1 – 7']) assert.ok(keys.includes(k), k);
});

test('lien vers la documentation : le README du dépôt (R-013 non livrée)', () => {
  assert.match(DOCS_URL, /^https:\/\/github\.com\/harry-finch\/FabVents#readme$/);
});
