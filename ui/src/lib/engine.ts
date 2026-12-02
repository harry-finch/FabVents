// Client du moteur (Web Worker). Calcul « le dernier gagne » : un seul
// calcul en cours ; si le projet change pendant ce temps, seul le plus
// récent est envoyé ensuite. Les exports et lectures passent par des promesses.

import type { FrameData, GeneratorType } from './types';

type Pending = { resolve: (v: any) => void; reject: (e: Error) => void };

/** Date de l'en-tête STEP (le moteur n'a pas d'horloge) : ISO 8601 à la seconde. */
const stamp = () => new Date().toISOString().slice(0, 19);

export class EngineClient {
  #worker: Worker;
  #busy = false;
  #queued: string | null = null;
  #seq = 0;
  #pending = new Map<number, Pending>();

  onReady: (version: string, example: string, blank: string) => void = () => {};
  /** Script de départ d'une disposition scriptée (fourni par le moteur). */
  scriptExample = '';
  /** Identifiants des motifs de la galerie, dans l'ordre d'affichage. */
  galleryIds: string[] = [];
  /** Préréglages de gravure (identifiant, générateur), dans l'ordre d'affichage. */
  engravePresets: { id: string; kind: GeneratorType }[] = [];
  onFailed: (error: string) => void = () => {};
  onFrame: (frame: FrameData) => void = () => {};
  onFrameError: (code: string) => void = () => {};
  /** Un calcul est en cours (vrai à l'envoi, faux quand le dernier revient). */
  onBusy: (busy: boolean) => void = () => {};

  constructor() {
    this.#worker = new Worker(new URL('./engine.worker.ts', import.meta.url), { type: 'module' });
    this.#worker.onmessage = (ev) => this.#receive(ev.data);
    this.#worker.onerror = (ev) => this.onFailed(ev.message);
  }

  #receive(msg: any) {
    switch (msg.kind) {
      case 'ready':
        this.scriptExample = msg.script ?? '';
        this.galleryIds = msg.gallery ?? [];
        this.engravePresets = msg.engravePresets ?? [];
        this.onReady(msg.version, msg.example, msg.blank);
        break;
      case 'failed':
        this.onFailed(msg.error);
        break;
      case 'frame':
      case 'frame-error':
        if (msg.kind === 'frame') this.onFrame(msg.frame as FrameData);
        else this.onFrameError(msg.error);
        this.#busy = false;
        if (this.#queued) {
          const next = this.#queued;
          this.#queued = null;
          this.compute(next);
        } else this.onBusy(false);
        break;
      case 'result': {
        const p = this.#pending.get(msg.id);
        this.#pending.delete(msg.id);
        if (msg.ok) p?.resolve(msg.value);
        else p?.reject(new Error(msg.error));
        break;
      }
    }
  }

  compute(project: string) {
    if (this.#busy) {
      this.#queued = project;
      return;
    }
    this.#busy = true;
    this.onBusy(true);
    this.#worker.postMessage({ kind: 'compute', id: ++this.#seq, project });
  }

  #call<T = string>(msg: Record<string, unknown>): Promise<T> {
    const id = ++this.#seq;
    return new Promise((resolve, reject) => {
      this.#pending.set(id, { resolve, reject });
      this.#worker.postMessage({ ...msg, id });
    });
  }

  /** Export texte ; `engrave-svg` et `engrave-dxf` : gravure seule. */
  export(format: 'svg' | 'dxf' | 'step' | 'engrave-svg' | 'engrave-dxf', project: string): Promise<string> {
    return this.#call({ kind: 'export', format, project, timestamp: stamp() });
  }

  /** Archive ZIP d'un STEP par dalle. */
  exportStepZip(project: string): Promise<Uint8Array> {
    return this.#call<Uint8Array>({ kind: 'export-zip', project, timestamp: stamp() });
  }

  /** Contour de plaque depuis un SVG ou un DXF (JSON `ImportedOutline`). */
  importOutline(text: string): Promise<string> {
    return this.#call({ kind: 'import', text });
  }

  /** Forme dessinée depuis un SVG ou un DXF (JSON `CustomShape`). */
  importShape(text: string): Promise<string> {
    return this.#call({ kind: 'import-shape', text });
  }

  /** Solveur de taux d'ouverture (JSON `{ project, solution }`). */
  solve(project: string, target: number, param: 'size' | 'spacing'): Promise<string> {
    return this.#call({ kind: 'solve', project, target, param });
  }

  /** Aperçu de l'atelier de formes (JSON `ShapePreview`). */
  shapePreview(shape: string): Promise<string> {
    return this.#call({ kind: 'preview', shape });
  }

  /** Aperçu d'un contrôleur sans portée (niveaux 0 à 1, ligne du haut d'abord) sur la plaque. */
  controllerPreview(controller: string, channel: string, x: number, y: number, width: number, height: number, cols: number, rows: number): Promise<Float32Array> {
    return this.#call<Float32Array>({ kind: 'controller-preview', controller, channel, x, y, width, height, cols, rows });
  }

  /** Crêtes de la répétition d'un contrôleur sur la plaque (`x, y…`, polylignes séparées par NaN). */
  controllerCrests(controller: string, channel: string, width: number, height: number, cols: number, rows: number): Promise<Float64Array> {
    return this.#call<Float64Array>({ kind: 'controller-crests', controller, channel, width, height, cols, rows });
  }

  /** Motif de la galerie appliqué au projet (JSON du projet). */
  galleryApply(project: string, motif: string): Promise<string> {
    return this.#call({ kind: 'gallery-apply', project, motif });
  }

  /** Vignette d'un motif de la galerie (JSON `{ width, height, path }`). */
  galleryThumbnail(motif: string): Promise<string> {
    return this.#call({ kind: 'gallery-thumbnail', motif });
  }

  /** Vignette d'une disposition (JSON `{ width, height, path }`, R-046). */
  layoutThumbnail(mode: string): Promise<string> {
    return this.#call({ kind: 'layout-thumbnail', mode });
  }

  /** Vignette d'un générateur de gravure : traits sur un petit cadran
   *  (JSON `{ width, height, path }`, chemin à tracer, R-046). */
  engraveThumbnail(generator: string): Promise<string> {
    return this.#call({ kind: 'engrave-thumbnail', generator });
  }

  /** Générateur de gravure pour le calque `layer`, adapté à son masque
   *  (JSON du générateur) : préréglage, tirage au hasard (graine), ou
   *  générateur à ses réglages de départ ; `center` : centre du masque
   *  (JSON `{x, y}`). */
  engraveGenerator(project: string, layer: number, how: 'preset' | 'random' | 'kind' | 'center', value = ''): Promise<string> {
    return this.#call({ kind: 'engrave-generator', project, layer, how, value });
  }

  /** Portrait guilloché (R-035) sur le calque `layer` avec l'image `image`
   *  (0 : la première image) : projet modifié (JSON). */
  engravePortrait(project: string, layer: number, image = 0): Promise<string> {
    return this.#call({ kind: 'engrave-portrait', project, layer, image });
  }

  /** « Convertir en tracés » (R-036) : courbes de la source guillochée du
   *  Chemin (JSON `{ paths, nodes }`). */
  pathCurves(project: string): Promise<string> {
    return this.#call({ kind: 'path-curves', project });
  }

  /** Projet d'un gabarit de grille de ventilateur. */
  fanTemplate(size: number): Promise<string> {
    return this.#call({ kind: 'template', size });
  }

  /** Projet normalisé depuis un fichier `.fabvents.json` ou un SVG FabVents. */
  read(text: string): Promise<string> {
    return this.#call({ kind: 'read', text });
  }
}
