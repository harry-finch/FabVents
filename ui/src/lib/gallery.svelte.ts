// Galerie de motifs intégrée (R-028) : vignettes calculées par le moteur
// (dans le Web Worker) sur une petite plaque, une à une pour que le calcul
// du canevas passe entre deux, puis gardées pour la session. Le calcul
// commence peu après le lancement, pour que la galerie s'ouvre aussitôt.

import type { EngineClient } from './engine';

/** Vignette : silhouette de la plaque (chemin SVG en pair-impair, Y vers le bas). */
export interface Thumb {
  width: number;
  height: number;
  path: string;
}

class Gallery {
  /** Vignette de chaque motif ; `null` si le calcul a échoué. */
  thumbs = $state<Record<string, Thumb | null>>({});
  #loading: Promise<void> | null = null;

  /** Calcule les vignettes manquantes (une seule fois par session). */
  load(engine: EngineClient): Promise<void> {
    this.#loading ??= (async () => {
      for (const id of engine.galleryIds) {
        if (id in this.thumbs) continue;
        try {
          this.thumbs[id] = JSON.parse(await engine.galleryThumbnail(id)) as Thumb;
        } catch {
          this.thumbs[id] = null;
        }
      }
    })();
    return this.#loading;
  }
}

export const gallery = new Gallery();
