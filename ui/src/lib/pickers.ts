// Sélecteurs illustrés (R-046) : familles des dispositions et des
// générateurs de gravure, sans Svelte ni DOM (testé par `pickers.test.ts`).
//
// Répartition des dispositions (docs/adr/0025-selecteurs-illustres.md) :
// - Grilles et réseaux : un motif qui se répète sur un réseau régulier
//   (grille, maillage, hachures croisées, tuiles de Truchet) ;
// - Rayonnantes : un motif organisé autour d'un centre (spirale,
//   concentrique, rayons, Fibonacci) ;
// - Organiques : un motif né d'un tirage ou d'une croissance (aléatoire,
//   Voronoï, Turing, nervures) ;
// - Tracés : des perforations qui suivent une ligne (chemin, contour,
//   lignes fluides) ;
// - Avancé : le placement écrit (script).
// Générateurs : selon la nature de leurs traits (`generatorNature`) :
// lignes, anneaux, rayons et figures, pavages (Truchet gravé, R-051).

import type { GeneratorType, LayoutMode } from './types';

export type PickerGroup<T extends string> = { id: string; items: readonly T[] };

export const LAYOUT_GROUPS: readonly PickerGroup<LayoutMode>[] = [
  { id: 'grids', items: ['grid', 'mesh', 'cross_hatch', 'truchet'] },
  { id: 'radial', items: ['spiral', 'concentric', 'polar', 'fibonacci'] },
  { id: 'organic', items: ['random', 'voronoi', 'turing', 'veins'] },
  { id: 'traced', items: ['path', 'contour', 'flow'] },
  { id: 'advanced', items: ['script'] },
];

export const GENERATOR_GROUPS: readonly PickerGroup<GeneratorType>[] = [
  { id: 'lines', items: ['waves', 'hobnail'] },
  { id: 'rings', items: ['rosette', 'barleycorn', 'moire', 'compass'] },
  { id: 'rays', items: ['sunburst', 'spirals', 'spirograph'] },
  { id: 'tiles', items: ['truchet'] },
];

/** Groupes réduits aux options proposées (`offered`), sans groupe vide
 *  (second générateur d'un mélange : ceux de même nature seulement). */
export function offeredGroups<T extends string>(groups: readonly PickerGroup<T>[], offered: readonly T[]): PickerGroup<T>[] {
  return groups.map((g) => ({ id: g.id, items: g.items.filter((x) => offered.includes(x)) })).filter((g) => g.items.length > 0);
}

/** Tuile survolée et tuile focalisée d'une grille de pictogrammes. */
export type Peek<T extends string> = { hover: T | null; focus: T | null };

/** Option dont le nom s'écrit sous une grille de pictogrammes (formes,
 *  forme cible) : la tuile survolée, sinon celle qui a le focus, sinon
 *  l'option choisie — le nom de la forme choisie reste lisible sans survol. */
export function peeked<T extends string>(peek: Peek<T>, chosen: T): T {
  return peek.hover ?? peek.focus ?? chosen;
}
