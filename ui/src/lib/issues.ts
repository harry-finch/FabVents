// Messages du moteur (codes stables) rendus dans la langue de l'interface.

import { t, type Key } from './i18n.svelte';
import { fmtLen, numTrim } from './format';
import { store } from './store.svelte';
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

export function issueText(i: Issue): string {
  const value =
    i.value == null ? '' : LENGTH_CODES.has(i.code) ? fmtLen(i.value, store.units, 2) : numTrim(i.value, 2);
  const key = `issues.${i.code}` as Key;
  const text = t(key, { field: fieldLabel(i.field), value, count: i.count ?? '', detail: i.detail ?? '' });
  return text === key ? i.code : text;
}
