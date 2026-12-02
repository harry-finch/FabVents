// Aperçu en situation (R-032) : photo, placement de la plaque (quatre coins)
// et rendu choisi (matière, fond). Rien de tout cela n'entre dans le fichier
// de projet :
// - la photo et le placement sont gardés sur le poste, dans IndexedDB (une
//   photo de 4 000 × 3 000 px dépasse souvent le quota de localStorage), et
//   repris au lancement ; ils sont effacés à l'ouverture d'un autre projet
//   (`store.projectSeq`, voir App.svelte) ;
// - la matière et le fond sont une préférence du poste (localStorage).
//
// L'affichage travaille sur une copie réduite de la photo ; la photo
// entière n'est décodée que pour l'export, à sa résolution.

import { store } from './store.svelte';
import { t } from './i18n.svelte';
import { baseName, deliver } from './files';
import { finishTexture, type FinishId } from './materials';
import { isConvexQuad } from './homography';
import { drawPhoto, renderSituation, type Background } from './situation-render';
import type { Vec2 } from './types';

export type FinishChoice = 'color' | FinishId;

export interface Look {
  finish: FinishChoice;
  /** Couleur unie de la matière. */
  color: string;
  background: Background;
  /** Couleur unie du fond. */
  backColor: string;
  lightColor: string;
  /** Intensité du rétroéclairage, de 0 à 1. */
  intensity: number;
}

export interface Photo {
  name: string;
  /** Dimensions de la photo entière (orientation EXIF appliquée). */
  width: number;
  height: number;
  blob: Blob;
  /** Copie réduite pour l'affichage. */
  view: HTMLCanvasElement;
}

const LOOK_KEY = 'fabvents.situation.v1';
/** Valeurs de départ : des données de rendu, pas des couleurs d'interface. */
const DEFAULT_LOOK: Look = {
  finish: 'wood-light',
  color: '#2f5d50',
  background: 'photo',
  backColor: '#141414',
  lightColor: '#ffd59a',
  intensity: 0.7,
};
/** Plus grand côté de la copie d'affichage (px). */
const VIEW_SIDE = 2560;
/** Plus grand côté de la texture de matière (vue, export). */
export const TEXTURE_VIEW = 1024;
const TEXTURE_EXPORT = 2048;
export const PHOTO_TYPES = ['image/jpeg', 'image/png'];

const DB_NAME = 'fabvents';
const DB_STORE = 'situation';

function db(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, 1);
    req.onupgradeneeded = () => req.result.createObjectStore(DB_STORE);
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

async function idb<T>(mode: IDBTransactionMode, fn: (s: IDBObjectStore) => IDBRequest): Promise<T> {
  const d = await db();
  try {
    return await new Promise<T>((resolve, reject) => {
      const tx = d.transaction(DB_STORE, mode);
      const req = fn(tx.objectStore(DB_STORE));
      tx.oncomplete = () => resolve(req.result as T);
      tx.onerror = () => reject(tx.error);
      tx.onabort = () => reject(tx.error);
    });
  } finally {
    d.close();
  }
}

function readLook(): Look {
  try {
    const v = JSON.parse(localStorage.getItem(LOOK_KEY) ?? 'null');
    return { ...DEFAULT_LOOK, ...(v ?? {}) };
  } catch {
    return { ...DEFAULT_LOOK };
  }
}

/** Décode une photo, orientation EXIF appliquée. Repli par une image du
 *  DOM pour un moteur qui refuse l'option (WebKit ancien). */
async function decode(blob: Blob): Promise<ImageBitmap> {
  try {
    return await createImageBitmap(blob, { imageOrientation: 'from-image' });
  } catch {
    const url = URL.createObjectURL(blob);
    try {
      const img = new Image();
      img.src = url;
      await img.decode();
      return await createImageBitmap(img);
    } finally {
      URL.revokeObjectURL(url);
    }
  }
}

async function makePhoto(blob: Blob, name: string): Promise<Photo> {
  const full = await decode(blob);
  try {
    const k = Math.min(1, VIEW_SIDE / Math.max(full.width, full.height));
    const view = document.createElement('canvas');
    view.width = Math.max(1, Math.round(full.width * k));
    view.height = Math.max(1, Math.round(full.height * k));
    const ctx = view.getContext('2d')!;
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = 'high';
    ctx.drawImage(full, 0, 0, view.width, view.height);
    return { name, width: full.width, height: full.height, blob, view };
  } finally {
    full.close();
  }
}

/** Placement de départ : la plaque à ses proportions, au centre de la
 *  photo, sur la moitié de sa largeur (ou de sa hauteur). Ordre des coins :
 *  bas gauche, bas droit, haut droit, haut gauche de la plaque. */
export function initialCorners(width: number, height: number, extent: Vec2): Vec2[] {
  const ratio = extent.x > 0 && extent.y > 0 ? extent.x / extent.y : 1;
  let w = width * 0.5;
  let h = w / ratio;
  if (h > height * 0.6) {
    h = height * 0.6;
    w = h * ratio;
  }
  const cx = width / 2;
  const cy = height / 2;
  return [
    { x: cx - w / 2, y: cy + h / 2 },
    { x: cx + w / 2, y: cy + h / 2 },
    { x: cx + w / 2, y: cy - h / 2 },
    { x: cx - w / 2, y: cy - h / 2 },
  ];
}

const validCorners = (c: unknown): c is Vec2[] =>
  Array.isArray(c) && c.length === 4 && c.every((p) => p && Number.isFinite(p.x) && Number.isFinite(p.y));

class Situation {
  photo = $state.raw<Photo | null>(null);
  /** Coins de la plaque sur la photo (px de la photo entière). */
  corners = $state.raw<Vec2[] | null>(null);
  look = $state<Look>(readLook());
  /** Décodage d'une photo ou export en cours. */
  busy = $state(false);
  /** Incrémenté pour demander à la vue de recadrer la photo. */
  fitSeq = $state(0);
  #saveTimer: ReturnType<typeof setTimeout> | undefined;
  #generation = 0;

  constructor() {
    if (typeof indexedDB !== 'undefined') void this.#restore();
  }

  async #restore() {
    const gen = this.#generation;
    try {
      const rec = await idb<{ blob: Blob; name: string } | undefined>('readonly', (s) => s.get('photo'));
      if (!rec?.blob) return;
      const placement = await idb<{ corners: Vec2[] } | undefined>('readonly', (s) => s.get('placement'));
      const photo = await makePhoto(rec.blob, rec.name);
      if (gen !== this.#generation) return;
      this.photo = photo;
      this.corners = validCorners(placement?.corners) ? placement.corners : initialCorners(photo.width, photo.height, this.#extent());
      this.fitSeq++;
    } catch {
      /* stockage indisponible : pas de photo reprise */
    }
  }

  #extent(): Vec2 {
    return store.project ? store.plateExtent() : { x: 1, y: 1 };
  }

  /** Les coins forment un quadrilatère convexe : la plaque peut être posée. */
  get placed(): boolean {
    return !!this.corners && isConvexQuad(this.corners);
  }

  /** Importe une photo (JPEG, PNG) : la plaque est posée au centre. */
  async load(file: File) {
    if (!PHOTO_TYPES.includes(file.type)) {
      store.toast(t('situation.badType', { name: file.name }));
      return;
    }
    this.busy = true;
    const gen = ++this.#generation;
    try {
      const photo = await makePhoto(file, file.name);
      if (gen !== this.#generation) return;
      this.photo = photo;
      this.corners = initialCorners(photo.width, photo.height, this.#extent());
      this.fitSeq++;
      try {
        await idb('readwrite', (s) => s.put({ blob: file, name: file.name }, 'photo'));
        await this.#savePlacement();
      } catch {
        store.toast(t('situation.notKept'));
      }
    } catch {
      store.toast(t('situation.unreadable', { name: file.name }));
    } finally {
      this.busy = false;
    }
  }

  /** Choisit une photo par le sélecteur de fichiers (navigateur et bureau). */
  pick() {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = PHOTO_TYPES.join(',');
    input.onchange = () => {
      const f = input.files?.[0];
      if (f) void this.load(f);
    };
    input.click();
  }

  setCorners(c: Vec2[]) {
    this.corners = c;
    clearTimeout(this.#saveTimer);
    this.#saveTimer = setTimeout(() => void this.#savePlacement().catch(() => {}), 300);
  }

  async #savePlacement() {
    if (!this.corners) return;
    const corners = this.corners.map((p) => ({ x: p.x, y: p.y }));
    await idb('readwrite', (s) => s.put({ corners }, 'placement'));
  }

  /** Replace la plaque au centre de la photo, à ses proportions. */
  resetPlacement() {
    if (this.photo) this.setCorners(initialCorners(this.photo.width, this.photo.height, this.#extent()));
  }

  /** Oublie la photo et le placement (ouverture d'un autre projet, ou à la demande). */
  clear() {
    this.#generation++;
    clearTimeout(this.#saveTimer);
    this.photo = null;
    this.corners = null;
    if (typeof indexedDB !== 'undefined') {
      void idb('readwrite', (s) => s.delete('photo')).catch(() => {});
      void idb('readwrite', (s) => s.delete('placement')).catch(() => {});
    }
  }

  setLook(patch: Partial<Look>) {
    this.look = { ...this.look, ...patch };
    try {
      localStorage.setItem(LOOK_KEY, JSON.stringify(this.look));
    } catch {
      /* stockage indisponible */
    }
  }

  /** Image PNG à la résolution de la photo. */
  async exportPng(quick = false) {
    const photo = this.photo;
    const corners = this.corners;
    const frame = store.frame;
    if (!photo || !corners || !frame || !store.project || this.busy) return;
    this.busy = true;
    let full: ImageBitmap | null = null;
    try {
      full = await decode(photo.blob);
      const c = document.createElement('canvas');
      c.width = full.width;
      c.height = full.height;
      const ctx = c.getContext('2d');
      if (!ctx) throw new Error('canvas');
      const look = this.look;
      const extent = store.plateExtent();
      drawPhoto(ctx, { s: 1, ox: 0, oy: 0 }, full, full.width, full.height);
      const ok = renderSituation(
        ctx,
        c.width,
        c.height,
        { s: 1, ox: 0, oy: 0 },
        {
          corners,
          extent,
          frame,
          texture: look.finish === 'color' ? null : finishTexture(look.finish, extent, TEXTURE_EXPORT),
          color: look.color,
          background: look.background,
          backColor: look.backColor,
          lightColor: look.lightColor,
          intensity: look.intensity,
          grid: 40,
        },
        document.createElement('canvas'),
        document.createElement('canvas'),
      );
      if (!ok) {
        store.toast(t('situation.crossed'));
        return;
      }
      const blob = await new Promise<Blob | null>((r) => c.toBlob(r, 'image/png'));
      if (!blob) throw new Error('png');
      const name = `${baseName(store.p.name)}-en-situation.png`;
      const path = await deliver(new Uint8Array(await blob.arrayBuffer()), name, 'image/png', { format: 'situation-png', quick });
      if (path == null) return;
      store.toast(t('situation.exported', { name: quick && path ? path : name, w: c.width, h: c.height }));
    } catch {
      store.toast(t('situation.exportFailed'));
    } finally {
      full?.close();
      this.busy = false;
    }
  }
}

export const situation = new Situation();
