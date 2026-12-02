// Messages du moteur (codes stables) rendus dans la langue de l'interface.

import { t, type Key } from './i18n.svelte';
import { fmtLen, numTrim } from './format';
import { store } from './store.svelte';
import { fieldText } from './field-text.svelte';
import type { Issue } from './types';

/** Libellé du champ d'un message (`controllers.3.size.reach` → « Portée (taille) »).
 *  Un groupe de libellés peut avoir le sien sous `any` (`fields.controllers.geometry.any`). */
export function fieldLabel(field: string | undefined): string {
  if (!field) return '';
  // Sans les identifiants (`controllers.3.`, `layout.paths.0`), du plus précis au plus général.
  const parts = field.replace(/^controllers\.\d+\./, 'controllers.').split('.').filter((x) => !/^\d+$/.test(x));
  for (let n = parts.length; n > 0; n--) {
    const base = `fields.${parts.slice(0, n).join('.')}`;
    for (const key of [base, `${base}.any`] as Key[]) {
      const text = t(key);
      if (text !== key && typeof text === 'string') return text;
    }
  }
  return field;
}

/** Champs exprimés en longueur (pour formater la valeur d'un message). */
const LENGTH_CODES = new Set(['plate.corner_limited', 'shape.corner_limited', 'plate.margin_too_large', 'holes.removed_small', 'bridge.thin', 'layout.fillet_limited', 'shape.bridges_too_wide', 'shape.bridge_thin', 'layout.tile_too_small', 'layout.bridge_thin', 'layout.slots_too_wide', 'engraving.dial_inverted', 'engraving.strokes_too_close', 'engraving.spacing_not_positive']);

/** Codes dont le message cite la valeur refusée telle que le champ
 *  l'affiche (R-041), avec la variante `…_value` de leur texte. */
const TYPED_CODES = new Set(['value.must_be_positive', 'value.must_be_non_negative', 'value.out_of_range', 'shape.sides_out_of_range', 'shape.ratio_out_of_range']);

export function issueText(i: Issue): string {
  const field = fieldLabel(i.field);
  const extra = { count: i.count ?? '', detail: i.detail ?? '' };
  // Valeur tapée, dans l'unité du champ qui l'affiche (« −20 mm »).
  const typed = TYPED_CODES.has(i.code) ? fieldText(i.field) : undefined;
  if (typed) {
    const key = `issues.${i.code}_value` as Key;
    const text = t(key, { field, value: typed, ...extra });
    if (text !== key) return text;
  }
  const value =
    i.value == null ? '' : LENGTH_CODES.has(i.code) ? fmtLen(i.value, store.units, 2) : numTrim(i.value, 2);
  const key = `issues.${i.code}` as Key;
  const text = t(key, { field, value, ...extra });
  return text === key ? i.code : text;
}
