// Groupe à une seule tabulation (« roving tabindex », R-042) :
// `use:roving` sur le conteneur d'un groupe de boutons (segmenté, grille de
// formes, matières, calques, outils, onglets).
// - Tab entre dans le groupe sur l'élément choisi (`aria-checked`,
//   `aria-selected` ou `aria-pressed` vrai), sinon le premier ;
// - les flèches déplacent le focus (voir `nextIndex`), sans choisir ;
// - Entrée ou Espace choisit (clic natif du bouton).
// Les colonnes d'une grille CSS sont lues sur le conteneur ; `cols` les impose ;
// `spatial` suit la place des éléments à l'écran (groupes de tailles
// différentes, sélecteur illustré, R-046).

import type { Action } from 'svelte/action';
import { nextIndex, spatialIndex } from './keyboard';

export type RovingOptions = {
  /** Sélecteur des éléments (défaut : les boutons enfants directs). */
  items?: string;
  /** Colonnes (défaut : celles de la grille CSS du conteneur, sinon une rangée). */
  cols?: number;
  /** ↑ ↓ vers l'élément le plus proche à l'écran (voir `spatialIndex`). */
  spatial?: boolean;
};

const CURRENT = '[aria-checked="true"], [aria-selected="true"], [aria-pressed="true"]';

export const roving: Action<HTMLElement, RovingOptions | undefined> = (node, options) => {
  let opts = options ?? {};
  const list = () => [...node.querySelectorAll<HTMLElement>(opts.items ?? ':scope > button')];
  const off = (el: HTMLElement) => el.matches(':disabled');

  /** Un seul arrêt : l'élément focalisé, sinon le choisi, sinon le premier actif. */
  function sync() {
    const items = list();
    const active = document.activeElement;
    const stop =
      items.find((el) => el === active) ??
      items.find((el) => el.matches(CURRENT) && !off(el)) ??
      items.find((el) => !off(el)) ??
      items.find((el) => el.matches(CURRENT)) ??
      items[0];
    for (const el of items) el.tabIndex = el === stop ? 0 : -1;
  }

  function cols(n: number): number {
    if (opts.cols) return opts.cols;
    const tpl = getComputedStyle(node).gridTemplateColumns;
    if (!tpl || tpl === 'none') return n;
    return Math.max(1, tpl.split(' ').filter(Boolean).length);
  }

  function keydown(e: KeyboardEvent) {
    if (e.altKey || e.metaKey || e.ctrlKey || e.shiftKey) return;
    const items = list();
    const i = items.findIndex((el) => el === e.target || el.contains(e.target as Node));
    if (i < 0) return;
    const j = opts.spatial
      ? spatialIndex(
          e.key,
          i,
          items.map((el) => {
            const r = el.getBoundingClientRect();
            return { x: r.left, y: r.top, w: r.width, h: r.height };
          }),
          (k) => off(items[k]),
        )
      : nextIndex(e.key, i, items.length, cols(items.length), (k) => off(items[k]));
    if (j == null) return;
    e.preventDefault();
    if (j !== i) items[j].focus();
  }

  function focusin(e: FocusEvent) {
    const items = list();
    if (!items.includes(e.target as HTMLElement)) return;
    for (const el of items) el.tabIndex = el === e.target ? 0 : -1;
  }

  function focusout(e: FocusEvent) {
    if (!node.contains(e.relatedTarget as Node | null)) queueMicrotask(sync);
  }

  // Choix, ajout ou retrait d'un élément : l'arrêt suit (sauf focus dedans).
  const observer = new MutationObserver(() => {
    if (!node.contains(document.activeElement)) sync();
  });
  observer.observe(node, { subtree: true, childList: true, attributes: true, attributeFilter: ['aria-checked', 'aria-selected', 'aria-pressed', 'disabled'] });
  node.addEventListener('keydown', keydown);
  node.addEventListener('focusin', focusin);
  node.addEventListener('focusout', focusout);
  sync();

  return {
    update(o) {
      opts = o ?? {};
      sync();
    },
    destroy() {
      observer.disconnect();
      node.removeEventListener('keydown', keydown);
      node.removeEventListener('focusin', focusin);
      node.removeEventListener('focusout', focusout);
    },
  };
};
