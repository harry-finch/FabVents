// Onglets du canevas (R-044) : ordre stable, raccourcis, raison d'un onglet
// sans objet, nombre d'éléments, et défilement du panneau vers la section
// liée. Module pur (sans Svelte), testé par `tabs.test.ts`.
//
// Règles (skill fab-design-system) :
// - les onglets sont toujours tous là, dans l'ordre de leurs raccourcis
//   (1 à 7) ; un onglet sans objet pour la disposition reste à sa place,
//   atténué, non activable, et son infobulle dit pourquoi ;
// - un onglet ne porte pas le nom d'une section du panneau, sauf s'il en est
//   le prolongement et les lie (Gravure ↔ section ⑥ Gravure).

/** Onglet du canevas (même liste que `Tab` de `types.ts`). */
export type TabId = 'size' | 'spacing' | 'angle' | 'path' | 'plate' | 'morph' | 'engrave';

/** Ordre affiché, celui des raccourcis 1 à 7 (inchangés depuis la v1.0). */
export const TAB_ORDER: readonly TabId[] = ['size', 'spacing', 'angle', 'path', 'plate', 'morph', 'engrave'];

/** Raccourci clavier de chaque onglet. */
export const TAB_KEYS: Readonly<Record<TabId, string>> = { size: '1', spacing: '2', angle: '3', path: '4', plate: '5', morph: '6', engrave: '7' };

/** Onglet d'un raccourci (`'7'` → Gravure). */
export const tabForKey = (key: string): TabId | undefined => TAB_ORDER.find((t) => TAB_KEYS[t] === key);

/** Section du panneau Motif liée à un onglet : la choisir l'ouvre et la
 *  fait défiler à l'écran. Seule la Gravure : l'onglet Fixations édite des
 *  éléments listés dans l'inspecteur, pas dans la section Plaque. */
export const TAB_SECTION: Readonly<Partial<Record<TabId, string>>> = { engrave: 'engraving' };

/** Ce que la disposition permet, calculé par le magasin (`types.ts`). */
export interface TabFacts {
  /** Disposition (`grid`, `turing`…). */
  mode: string;
  /** La disposition a un espacement de base (canal Espacement). */
  spacing: boolean;
  /** Le canal Angle agit. */
  angle: boolean;
  /** La disposition pose elle-même la forme des perforations. */
  shapesHoles: boolean;
  /** La forme de perforation est l'anneau à ponts, sans forme cible. */
  ring: boolean;
  /** Chemin : tracés dessinés (sinon générateur ou calque suivi). */
  pathDrawn: boolean;
  /** Nervures : racines posées sur le canevas. */
  rootsPlaced: boolean;
}

/** Raison d'un onglet sans objet (suffixe de la clé `channels.off.*`). */
export type TabOff = 'spacing' | 'angle' | 'angleTuring' | 'morphLayout' | 'morphRing' | 'path' | 'pathSource' | 'roots';

/** Raison pour laquelle l'onglet est sans objet, ou null s'il est disponible. */
export function tabOff(tab: TabId, f: TabFacts): TabOff | null {
  switch (tab) {
    case 'spacing':
      return f.spacing ? null : 'spacing';
    case 'angle':
      return f.angle ? null : f.mode === 'turing' ? 'angleTuring' : 'angle';
    case 'morph':
      // Le maillage (congé) et le Truchet (orientation) gardent le canal.
      if (f.mode === 'mesh' || f.mode === 'truchet') return null;
      if (f.shapesHoles) return 'morphLayout';
      return f.ring ? 'morphRing' : null;
    case 'path':
      if (f.mode === 'path') return f.pathDrawn ? null : 'pathSource';
      if (f.mode === 'veins') return f.rootsPlaced ? null : 'roots';
      return 'path';
    default:
      return null;
  }
}

/** Onglets disponibles, dans l'ordre affiché. */
export const availableTabs = (f: TabFacts): TabId[] => TAB_ORDER.filter((t) => tabOff(t, f) == null);

/** Clé du nombre d'éléments d'un onglet dans son infobulle
 *  (`channels.count.<clé>.one|other`). */
export function countKey(tab: TabId, mode: string): 'ctrl' | 'path' | 'roots' | 'features' | 'layers' {
  if (tab === 'path') return mode === 'veins' ? 'roots' : 'path';
  if (tab === 'plate') return 'features';
  if (tab === 'engrave') return 'layers';
  return 'ctrl';
}

/** Infobulle d'un onglet : nom et raccourci, puis l'effet (ou la raison
 *  quand il est sans objet), puis le nombre d'éléments s'il y en a. */
export function tabTipText(name: string, key: string, body: string, count: string | null): string {
  return [`${name} (${key})`, body, count].filter(Boolean).join('\n');
}

/** Défilement d'un conteneur pour montrer une section qu'on vient d'ouvrir :
 *  rien si son titre est visible avec au moins `room` px dessous, ou si la
 *  vue est déjà dans la section (on vient d'un bouton de la section) ;
 *  sinon la nouvelle valeur de `scrollTop`, titre en haut de la vue.
 *  Positions en px relatives au haut visible du conteneur. */
export function revealScroll(scrollTop: number, viewHeight: number, top: number, height: number, room = 120): number | null {
  const bottom = top + height;
  const headerShown = top >= 0 && top <= viewHeight - Math.min(room, height);
  const inside = top < 0 && bottom > Math.min(room, viewHeight);
  if (headerShown || inside) return null;
  return Math.max(0, scrollTop + top);
}
