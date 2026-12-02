// Premier lancement guidé (R-049) : trois bulles discrètes, l'une après
// l'autre (galerie, contrôleur, export), à passer ou fermer, jamais remontrées
// une fois fermées, rejouables depuis l'aide. Module pur, sans DOM ni Svelte :
// testé par `tour.test.ts`.

/** Stockage minimal (localStorage, ou un double dans les tests). */
export interface KeyStore {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

/** Projet mémorisé sur le poste (voir `store.svelte.ts`). */
export const PROJECT_KEY = 'fabvents.project.v1';
/** Visite fermée ou terminée sur ce poste. */
export const TOUR_KEY = 'fabvents.tour.v1';

/** Bulles, dans l'ordre ; chacune est ancrée sur l'élément `[data-tour=…]`. */
export const TOUR_STEPS = ['gallery', 'controller', 'export'] as const;
export type TourStep = (typeof TOUR_STEPS)[number];

/** Élément sur lequel chaque bulle est ancrée (`data-tour`) : le menu
 *  Fichier, les outils du canevas, le bouton Exporter. */
export const TOUR_ANCHOR: Record<TourStep, string> = { gallery: 'file', controller: 'tools', export: 'export' };

/** Montrer la visite au lancement ? Seulement sur un poste vierge : aucun
 *  projet mémorisé et visite jamais fermée. Stockage indisponible : non
 *  (sa fermeture ne pourrait pas être retenue, elle reviendrait à chaque
 *  lancement). */
export function shouldTour(store: KeyStore | undefined): boolean {
  if (!store) return false;
  try {
    return store.getItem(PROJECT_KEY) == null && store.getItem(TOUR_KEY) == null;
  } catch {
    return false;
  }
}

/** Retient que la visite a été fermée (ou terminée) : elle ne revient plus
 *  d'elle-même. */
export function markToured(store: KeyStore | undefined) {
  try {
    store?.setItem(TOUR_KEY, 'done');
  } catch {
    /* stockage indisponible */
  }
}

/** Bulle suivante ; `null` après la dernière (fin de la visite). */
export const nextStep = (i: number): number | null => (i + 1 < TOUR_STEPS.length ? i + 1 : null);

/** Boîte à l'écran (px). */
export type Rect = { x: number; y: number; w: number; h: number };

/** Place d'une bulle de taille `size` ancrée sur `anchor` dans une fenêtre
 *  `view` : sous l'ancre (au-dessus s'il manque la place), centrée sur elle
 *  puis ramenée dans la fenêtre à `margin` près ; `arrow` : abscisse de la
 *  pointe dans la bulle, face au centre de l'ancre (gardée à 12 px des
 *  bords arrondis). */
export function placeBubble(anchor: Rect, size: { w: number; h: number }, view: { w: number; h: number }, gap = 10, margin = 8): { top: number; left: number; arrow: number; below: boolean } {
  const cx = anchor.x + anchor.w / 2;
  const left = Math.round(Math.max(margin, Math.min(cx - size.w / 2, view.w - margin - size.w)));
  const belowTop = anchor.y + anchor.h + gap;
  const below = belowTop + size.h <= view.h - margin || anchor.y - gap - size.h < margin;
  const top = Math.round(below ? belowTop : anchor.y - gap - size.h);
  const arrow = Math.round(Math.max(12, Math.min(cx - left, size.w - 12)));
  return { top, left, arrow, below };
}
