// Vignettes des sélecteurs (R-046) : une par disposition (projet de
// démonstration sur une petite plaque) et une par générateur de gravure
// (traits sur un petit cadran), calculées par le moteur dans le Web Worker,
// une à une pour que le calcul du canevas passe entre deux, puis gardées
// pour la session — comme celles de la galerie (`gallery.svelte.ts`). Le
// calcul commence peu après le lancement, et au plus tard à l'ouverture
// d'un sélecteur.

import type { EngineClient } from './engine';
import type { Thumb } from './gallery.svelte';
import { GENERATOR_TYPES, LAYOUT_MODES } from './types';

type Family = 'layouts' | 'generators';

class SelectorThumbs {
  /** Vignette de chaque disposition ; `null` si le calcul a échoué. */
  layouts = $state<Record<string, Thumb | null>>({});
  /** Vignette de chaque générateur de gravure (traits) ; `null` : échec. */
  generators = $state<Record<string, Thumb | null>>({});
  /** Durée du calcul de chaque famille (ms), du premier envoi à la
   *  dernière vignette reçue. */
  ms = $state<Partial<Record<Family, number>>>({});
  #loading: Partial<Record<Family, Promise<void>>> = {};

  /** Calcule les vignettes de `family` (une seule fois par session). */
  load(engine: EngineClient, family: Family): Promise<void> {
    this.#loading[family] ??= (async () => {
      const t0 = performance.now();
      const ids: readonly string[] = family === 'layouts' ? LAYOUT_MODES : GENERATOR_TYPES;
      const into = family === 'layouts' ? this.layouts : this.generators;
      // Une à une : un calcul du canevas demandé entre-temps passe entre
      // deux vignettes au lieu d'attendre toute la famille.
      for (const id of ids) {
        if (id in into) continue;
        try {
          const json = await (family === 'layouts' ? engine.layoutThumbnail(id) : engine.engraveThumbnail(id));
          into[id] = JSON.parse(json) as Thumb;
        } catch {
          into[id] = null;
        }
      }
      this.ms[family] = Math.round(performance.now() - t0);
    })();
    return this.#loading[family];
  }

  /** Les deux familles, dispositions d'abord. */
  async loadAll(engine: EngineClient): Promise<void> {
    await this.load(engine, 'layouts');
    await this.load(engine, 'generators');
  }
}

export const thumbs = new SelectorThumbs();
