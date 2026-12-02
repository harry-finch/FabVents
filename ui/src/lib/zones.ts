// Zones de la fenêtre (R-042) : F6 / Maj + F6 passe de l'une à l'autre
// (barre d'application, panneau Motif, barre d'outils, canevas,
// inspecteur), le lien d'évitement mène au canevas. Chaque zone porte
// `data-zone` ; l'ordre est celui des zones présentes à l'écran.

import { nextZone, type Zone } from './keyboard';

/** Dernier élément focalisé de chaque zone (on y revient). */
const last = new WeakMap<HTMLElement, HTMLElement>();

const zoneOf = (el: Element | null) => el?.closest<HTMLElement>('[data-zone]') ?? null;

function shown(el: HTMLElement): boolean {
  return el.getClientRects().length > 0 && !el.closest('[inert], [aria-hidden="true"]');
}

function tabbable(el: HTMLElement): boolean {
  return el.tabIndex >= 0 && !el.matches(':disabled') && shown(el);
}

/** Retient le dernier élément focalisé de sa zone (écouteur `focusin`). */
export function trackZoneFocus(e: FocusEvent) {
  const el = e.target as HTMLElement | null;
  const z = zoneOf(el);
  if (z && el) last.set(z, el);
}

/** Met le focus dans la zone : là où on l'avait laissé, sinon sur son
 *  premier élément atteignable à la tabulation, sinon sur la zone elle-même. */
export function focusZone(zone: Zone): boolean {
  const z = document.querySelector<HTMLElement>(`[data-zone="${zone}"]`);
  if (!z) return false;
  const back = last.get(z);
  const target =
    (back && z.contains(back) && tabbable(back) ? back : null) ??
    [...z.querySelectorAll<HTMLElement>('button, input, select, textarea, a[href], canvas, [tabindex]')].find(tabbable);
  if (target) target.focus();
  else {
    z.tabIndex = -1;
    z.focus();
  }
  return true;
}

/** F6 (Maj : en arrière). Sans zone focalisée : l'espace de travail
 *  d'abord (Maj : l'inspecteur). */
export function cycleZone(back: boolean) {
  const order = [...document.querySelectorAll<HTMLElement>('[data-zone]')]
    .filter(shown)
    .map((z) => z.dataset.zone as Zone);
  const current = (zoneOf(document.activeElement)?.dataset.zone as Zone | undefined) ?? null;
  const next = nextZone(order, current, back, 'canvas');
  if (next) focusZone(next);
}
