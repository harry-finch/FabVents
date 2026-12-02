// Règles d'interface pures (sans Svelte), testées par `panel-rules.test.ts`
// (R-040).

/** Aide de l'onglet Gravure selon l'état des calques :
 *  - `none` : aucun calque ;
 *  - `noMask` : des calques, mais aucun masque à modifier sur le canevas
 *    (calques sur la zone utile, ou calques masqués) ;
 *  - `editable` : au moins un masque visible (cadran ou tracé) à modifier. */
export type EngraveHelp = 'none' | 'noMask' | 'editable';

export function engraveHelp(layers: readonly { mask: { type: string }; visible?: boolean }[]): EngraveHelp {
  if (!layers.length) return 'none';
  return layers.some((l) => l.visible !== false && l.mask.type !== 'zone') ? 'editable' : 'noMask';
}

/** Clé de traduction de l'aide de l'onglet Gravure. */
export const ENGRAVE_HELP_KEY = {
  none: 'canvas.empty.engrave',
  noMask: 'canvas.empty.engraveMasks',
  editable: 'canvas.empty.engraveEdit',
} as const satisfies Record<EngraveHelp, string>;

/** « Enregistrer le motif » : un nom d'au moins un caractère visible. */
export function canSavePreset(name: string): boolean {
  return name.trim().length > 0;
}
