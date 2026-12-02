// Texte affiché par les champs numériques, par champ du moteur (R-041).
// Un message du moteur sur `plate.width` cite ainsi la valeur telle que
// l'utilisateur la voit et l'a tapée (« −20 mm »), dans son unité, plutôt
// que la valeur interne (mm, ou rapport à la taille pour une forme).

import { SvelteMap } from 'svelte/reactivity';

const shown = new SvelteMap<string, () => string>();

/** Déclare le texte d'un champ ; rend la fonction qui le retire. */
export function registerFieldText(field: string, text: () => string): () => void {
  shown.set(field, text);
  return () => {
    if (shown.get(field) === text) shown.delete(field);
  };
}

/** Texte affiché du champ (valeur et unité), si un champ le montre. */
export function fieldText(field: string | undefined): string | undefined {
  if (!field) return undefined;
  const v = shown.get(field)?.();
  return v ? v : undefined;
}
