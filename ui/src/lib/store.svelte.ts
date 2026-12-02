// État de l'application : le projet (avec annuler / rétablir), le moteur,
// et l'état de l'interface (outil, onglet, sélection, vue, unités).
//
// Toute modification du projet passe par `edit()` (une étape d'historique,
// fusionnée si la même valeur est modifiée de suite) ou par un geste
// `begin()` … `end()` (glisser une poignée, faire défiler un libellé) : une
// seule étape quelle que soit la durée du geste. Le recalcul et la
// sauvegarde automatique suivent l'état (voir App.svelte).
//
// Le canevas édite des « éléments » : les contrôleurs du canal affiché, les
// tracés de la disposition Chemin dans l'onglet Chemin, les éléments de
// plaque dans l'onglet Fixations, les masques des calques de gravure (cadran,
// tracé) dans l'onglet Gravure.

import { gallery } from './gallery.svelte';
import { thumbs } from './thumbs.svelte';
import { EngineClient } from './engine';
import { t } from './i18n.svelte';
import { rasterFromFile } from './image';
import { isField, scaleGeometry, toCircle, toEllipse, toPolygon, translate } from './geometry';
import {
  pathDrawn,
  baseSpacing,
  CHANNELS,
  GOLDEN,
  type Channel,
  type Controller,
  type CtrlGeometry,
  type Curve,
  type EngraveGenerator,
  type EngraveLayer,
  type EngraveMask,
  type Engraving,
  type GuillocheSource,
  type PathSource,
  type PathSourceType,
  type Feature,
  type FeatureShape,
  type FrameData,
  type ImportedOutline,
  type Influence,
  type Layout,
  type LayoutMode,
  type Project,
  type Tab,
  type Tool,
  type Vec2,
  baseAngle,
  baseSize,
  ENGRAVING_DEFAULT,
  WAVES_DEFAULT,
  followsAngle,
  generatorFollows,
  generatorNature,
  type GeneratorType,
  isLinkable,
  shapesHoles,
} from './types';
import type { UnitSystem } from './format';
import { availableTabs, countKey, TAB_SECTION, tabOff, type TabFacts, type TabOff } from './tabs';
import { activeChannels, controllerName as nameOf, normalizeName, tabAfterRemoval } from './controller';
import { fmtLen, num, pct } from './format';

import { PROJECT_KEY, markToured, nextStep, shouldTour } from './tour';
import { LAST_DIR_KEY, LAST_EXPORT_KEY, dirOf, parseLastExport, type ExportFormat } from './export-check';

const PREFS_KEY = 'fabvents.prefs.v1';
const HISTORY_MAX = 200;
const MIN_SCALE = 0.05;
const MAX_SCALE = 400;
const MERGE_MS = 900;
/** Au-delà de ce temps de calcul (ms), le motif n'est recalculé qu'au relâchement. */
export const HEAVY_MS = 60;

/** Espace de travail : le plan (canevas) ou l'aperçu en situation sur photo. */
export type Workspace = 'plan' | 'situation';

interface Prefs {
  units: UnitSystem;
  tab: Tab;
  scalePattern: boolean;
  workspace: Workspace;
}

function readPrefs(): Prefs {
  const fallback: Prefs = { units: 'mm', tab: 'size', scalePattern: false, workspace: 'plan' };
  try {
    const v = JSON.parse(localStorage.getItem(PREFS_KEY) ?? 'null');
    return { ...fallback, ...(v ?? {}) };
  } catch {
    return fallback;
  }
}

function readKey(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function savedProject(): string | null {
  try {
    return localStorage.getItem(PROJECT_KEY);
  } catch {
    return null;
  }
}

export interface View {
  /** Pixels par millimètre. */
  scale: number;
  /** Position à l'écran (px CSS) de l'origine de la plaque. */
  ox: number;
  oy: number;
}

/** Élément éditable sur le canevas. `path` : élément de la disposition,
 *  tracé du Chemin ou racine des Nervures (rang dans `paths` ou `points`). */
export type ItemKey = { kind: 'ctrl'; id: number } | { kind: 'path'; index: number } | { kind: 'feature'; id: number } | { kind: 'engrave'; id: number };
export interface Item {
  key: ItemKey;
  geometry: CtrlGeometry;
  /** Influence sur le canal affiché (null pour un tracé de chemin). */
  influence: Influence | null;
  /** Tracé fermé dont l'intérieur reçoit la cible. */
  fill: boolean;
  /** Nom donné au contrôleur (R-048). */
  name?: string;
}

const keyNum = (k: ItemKey) => (k.kind === 'path' ? k.index : k.id);
export const sameKey = (a: ItemKey | null, b: ItemKey | null) => !!a && !!b && a.kind === b.kind && keyNum(a) === keyNum(b);

const curveGeometry = (c: Curve): CtrlGeometry => ({ type: 'curve', points: c.points, closed: c.closed, fillets: c.fillets });

/** Forme d'un élément de plaque, vue comme une géométrie du canevas. */
export function featureGeometry(f: FeatureShape): CtrlGeometry {
  if (f.type === 'circle') return { type: 'circle', center: f.center, radius: f.diameter / 2 };
  if (f.type === 'rectangle') return { type: 'rect', center: f.center, width: f.width, height: f.height, corner: f.corner };
  return curveGeometry(f);
}

/** Masque d'un calque de gravure vu comme une géométrie du canevas (la zone
 *  utile n'en a pas). */
export function maskGeometry(m: EngraveMask): CtrlGeometry | null {
  if (m.type === 'dial') return { type: 'ring', center: m.center, radius: m.outer, inner: m.inner };
  if (m.type === 'curve') return curveGeometry(m);
  return null;
}

function toMask(g: CtrlGeometry): EngraveMask | null {
  if (g.type === 'ring') return { type: 'dial', center: g.center, outer: g.radius, inner: g.inner };
  if (g.type === 'circle') return { type: 'dial', center: g.center, outer: g.radius, inner: 0 };
  if (g.type === 'curve' && g.closed) return { type: 'curve', points: g.points, closed: true, fillets: g.fillets?.length ? g.fillets : undefined };
  return null;
}

function toFeatureShape(g: CtrlGeometry): FeatureShape | null {
  if (g.type === 'circle') return { type: 'circle', center: g.center, diameter: g.radius * 2 };
  if (g.type === 'rect') return { type: 'rectangle', center: g.center, width: g.width, height: g.height, corner: g.corner };
  if (g.type === 'curve' && g.closed) return { type: 'curve', points: g.points, closed: true, fillets: g.fillets?.length ? g.fillets : undefined };
  return null;
}

class Store {
  // ---- Projet
  project = $state<Project | null>(null);
  #undo: string[] = [];
  #redo: string[] = [];
  canUndo = $state(false);
  canRedo = $state(false);
  #lastEdit = { key: '', at: 0 };
  #gesture: string | null = null;
  /** Un geste (glisser) est en cours. */
  gesturing = $state(false);
  /** Temps du premier calcul reçu pendant le geste en cours. */
  #gestureMs = $state<number | null>(null);

  // ---- Moteur
  engine = new EngineClient();
  engineState = $state<'loading' | 'ready' | 'failed'>('loading');
  engineVersion = $state('');
  frame = $state.raw<FrameData | null>(null);
  frameError = $state<string | null>(null);
  /** Calcul en cours depuis plus de 250 ms (labyrinthe de Turing, grands
   *  motifs) : la barre d'état l'indique. */
  computing = $state(false);
  #busyTimer: ReturnType<typeof setTimeout> | undefined;
  #example = '';
  #blank = '';

  // ---- Interface
  tool = $state<Tool>('select');
  tab = $state<Tab>(readPrefs().tab);
  units = $state<UnitSystem>(readPrefs().units);
  /** Redimensionner la plaque met aussi à l'échelle tailles, pas et portées. */
  scalePattern = $state(readPrefs().scalePattern);
  /** Plan (canevas) ou aperçu en situation sur photo. */
  workspace = $state<Workspace>(readPrefs().workspace === 'situation' ? 'situation' : 'plan');
  /** Incrémenté quand un autre projet remplace le projet courant (nouveau,
   *  exemple, gabarit, fichier ouvert) : l'aperçu en situation l'oublie. */
  projectSeq = $state(0);
  selection = $state<ItemKey | null>(null);
  /** Calque de gravure choisi dans le panneau (identifiant). */
  engraveSel = $state<number | null>(null);
  /** Nœud sélectionné d'un tracé. */
  node = $state<number | null>(null);
  view = $state<View>({ scale: 3, ox: 40, oy: 500 });
  /** Taille du canevas (px CSS), tenue à jour par le canevas. */
  viewport = $state({ w: 0, h: 0 });
  /** Incrémenté pour demander au canevas de recadrer la plaque. */
  fitSeq = $state(0);
  /** Espace maintenu : glisser déplace la vue. */
  spacePan = $state(false);
  /** Vrai dès que l'utilisateur zoome ou déplace la vue : le canevas cesse
   *  alors de recadrer la plaque quand sa taille change. */
  viewTouched = false;
  cursor = $state<Vec2 | null>(null);
  help = $state(false);
  /** Atelier de formes ouvert : sur la forme (`kind`) ou sur la cible du morphing. */
  workshop = $state<'kind' | 'morph' | null>(null);
  /** Fichier du projet ouvert (application de bureau), pour l'enregistrer sur place. */
  filePath = $state<string | null>(null);
  /** Bibliothèque de préréglages ouverte. */
  presetsOpen = $state(false);
  /** Galerie de motifs ouverte. */
  galleryOpen = $state(false);
  toasts = $state<{ id: number; text: string }[]>([]);
  #toastSeq = 0;

  // ---- Export (R-047)
  /** Dernier format exporté, mémorisé par poste : ⌘E le réexporte. */
  lastExport = $state<ExportFormat | null>(parseLastExport(readKey(LAST_EXPORT_KEY)));
  /** Dossier du dernier export (application de bureau) : ⌘E y réécrit le fichier. */
  lastExportDir: string | null = readKey(LAST_DIR_KEY);
  /** Incrémenté pour ouvrir le menu Exporter (⌘E sans export possible). */
  exportMenuSeq = $state(0);

  /** Retient un export réussi (`path` : chemin choisi sur le bureau, `''`
   *  dans le navigateur). */
  rememberExport(format: ExportFormat, path: string) {
    this.lastExport = format;
    const dir = path ? dirOf(path) : null;
    if (dir) this.lastExportDir = dir;
    try {
      localStorage.setItem(LAST_EXPORT_KEY, format);
      if (dir) localStorage.setItem(LAST_DIR_KEY, dir);
    } catch {
      /* stockage indisponible */
    }
  }

  // ---- Premier lancement (R-049)
  /** Poste vierge au chargement (lu avant la première sauvegarde automatique). */
  readonly firstRun = shouldTour(typeof localStorage === 'undefined' ? undefined : localStorage);
  /** Bulle affichée (rang dans `TOUR_STEPS`), `null` hors visite. */
  tour = $state<number | null>(null);
  startTour() {
    this.tour = 0;
  }
  nextTour() {
    if (this.tour == null) return;
    const n = nextStep(this.tour);
    if (n == null) this.endTour();
    else this.tour = n;
  }
  /** Ferme la visite (dernière bulle passée, X ou Échap) : elle ne revient plus. */
  endTour() {
    this.tour = null;
    markToured(typeof localStorage === 'undefined' ? undefined : localStorage);
  }

  constructor() {
    this.engine.onReady = (version, example, blank) => {
      this.engineVersion = version;
      this.engineState = 'ready';
      this.#example = example;
      this.#blank = blank;
      void this.#restore();
      // Vignettes des sélecteurs (R-046) et de la galerie calculées
      // d'avance, après le premier dessin.
      setTimeout(() => void thumbs.loadAll(this.engine).then(() => gallery.load(this.engine)), 1000);
    };
    this.engine.onFailed = () => (this.engineState = 'failed');
    this.engine.onFrame = (f) => {
      this.frame = f;
      this.frameError = null;
      if (this.gesturing && this.#gestureMs == null) this.#gestureMs = f.ms;
    };
    this.engine.onFrameError = (code) => (this.frameError = code);
    this.engine.onBusy = (busy) => {
      clearTimeout(this.#busyTimer);
      if (busy) this.#busyTimer = setTimeout(() => (this.computing = true), 250);
      else this.computing = false;
    };
  }

  async #restore() {
    const saved = savedProject();
    if (saved) {
      try {
        this.project = JSON.parse(await this.engine.read(saved));
        this.#checkTab();
        this.fitSeq++;
        return;
      } catch {
        this.toast(t('file.restoreFailed'));
      }
    }
    this.project = JSON.parse(this.#example);
    this.#checkTab();
    this.fitSeq++;
  }

  /** Projet courant (l'interface principale n'est montrée qu'une fois chargé). */
  get p(): Project {
    return this.project!;
  }

  // ---- Historique

  #snapshot(): string {
    return JSON.stringify(this.project);
  }

  #push(snapshot: string) {
    this.#undo.push(snapshot);
    if (this.#undo.length > HISTORY_MAX) this.#undo.shift();
    this.#redo = [];
    this.canUndo = true;
    this.canRedo = false;
  }

  /** Modifie le projet en une étape d'historique. `key` : des modifications
   *  successives de la même valeur sont fusionnées. */
  edit(fn: (p: Project) => void, key = '') {
    if (!this.project) return;
    const now = performance.now();
    const merge = key !== '' && key === this.#lastEdit.key && now - this.#lastEdit.at < MERGE_MS;
    const before = this.#snapshot();
    fn(this.project);
    if (this.#snapshot() === before) return;
    if (!merge && this.#gesture == null) this.#push(before);
    this.#lastEdit = { key, at: now };
  }

  /** Début d'un geste continu (glisser) : une seule étape d'historique. */
  begin() {
    if (this.project && this.#gesture == null) {
      this.#gesture = this.#snapshot();
      this.gesturing = true;
      this.#gestureMs = null;
    }
  }

  end() {
    if (this.#gesture == null) return;
    const before = this.#gesture;
    this.#gesture = null;
    this.gesturing = false;
    if (this.#snapshot() !== before) this.#push(before);
    this.#lastEdit = { key: '', at: 0 };
  }

  /** Motif lourd : si le premier calcul du geste a été lent, les suivants
   *  attendent le relâchement (les poignées restent fluides de toute façon). */
  get deferred(): boolean {
    return this.gesturing && this.#gestureMs != null && this.#gestureMs > HEAVY_MS;
  }

  #replace(json: string) {
    this.project = JSON.parse(json);
    if (this.selection && !this.itemExists(this.selection)) this.select(null);
    this.#checkTab();
    this.#followSelection();
  }

  /** Contrôleur sélectionné qui n'agit plus sur le canal affiché (annuler
   *  l'ajout d'un canal, R-048) : l'onglet passe à un canal où il agit
   *  encore, sinon la sélection est quittée. */
  #followSelection() {
    const c = this.selectedController;
    if (!c || !this.channel || c[this.channel]) return;
    const next = activeChannels(c).find((ch) => this.tabOff(ch) == null);
    if (next) this.tab = next;
    else this.select(null);
  }

  undo() {
    const prev = this.#undo.pop();
    if (prev == null) return;
    this.#redo.push(this.#snapshot());
    this.#replace(prev);
    this.canUndo = this.#undo.length > 0;
    this.canRedo = true;
  }

  redo() {
    const next = this.#redo.pop();
    if (next == null) return;
    this.#undo.push(this.#snapshot());
    this.#replace(next);
    this.canUndo = true;
    this.canRedo = this.#redo.length > 0;
  }

  // ---- Projet : nouveau, ouvrir, enregistrer

  newProject(example = false) {
    this.filePath = null;
    if (!this.project) return;
    this.#push(this.#snapshot());
    this.#replace(example ? this.#example : this.#blank);
    this.select(null);
    this.fitSeq++;
    this.projectSeq++;
  }

  /** Remplace le projet par le contenu d'un fichier (JSON ou SVG FabVents). */
  async openText(text: string, name: string) {
    try {
      const json = await this.engine.read(text);
      if (this.project) this.#push(this.#snapshot());
      this.#replace(json);
      this.select(null);
      this.fitSeq++;
      this.projectSeq++;
      this.toast(t('file.opened', { name }));
    } catch (e) {
      const code = e instanceof Error ? e.message : '';
      // Un SVG sans projet FabVents, ou un DXF : c'est un contour de plaque.
      if (code === 'project.svg_without_project' || /\.dxf$/i.test(name)) {
        await this.importOutlineText(text, name);
        return;
      }
      this.toast(t('file.openFailed', { name, reason: t(`errors.${code}` as never) }));
    }
  }

  persist() {
    if (!this.project) return;
    try {
      localStorage.setItem(PROJECT_KEY, this.#snapshot());
      localStorage.setItem(PREFS_KEY, JSON.stringify({ units: this.units, tab: this.tab, scalePattern: this.scalePattern, workspace: this.workspace }));
    } catch {
      /* stockage indisponible ou plein */
    }
  }

  // ---- Onglets

  /** Ce que la disposition permet, pour les onglets (R-044). */
  get tabFacts(): TabFacts {
    const l = this.p.layout;
    return {
      mode: l.mode,
      spacing: baseSpacing(l) != null,
      angle: followsAngle(l),
      shapesHoles: shapesHoles(l),
      // L'anneau à ponts ne se déforme pas ; une cible déjà choisie garde
      // l'onglet pour qu'on puisse la retirer.
      ring: this.p.shape.kind.type === 'bridged_ring' && !this.p.shape.morph,
      pathDrawn: l.mode === 'path' && pathDrawn(l),
      rootsPlaced: l.mode === 'veins' && l.roots === 'points',
    };
  }

  /** Onglets du canevas disponibles pour la disposition, dans l'ordre
   *  affiché (celui des raccourcis 1 à 7) : Taille, Espacement (si la
   *  disposition le suit), Angle (s'il agit), Chemin (tracés dessinés) ou
   *  Racines (Nervures à racines posées), Fixations (trous de fixation,
   *  zones réservées), Morphing (pour une forme de perforation, sauf
   *  l'anneau à ponts ; congé du maillage, orientation des tuiles de
   *  Truchet ; R-043 : même sans cible encore choisie), Gravure. Les autres
   *  restent affichés, atténués (`tabOff`). */
  get tabs(): Tab[] {
    if (!this.project) return ['size', 'angle'];
    return availableTabs(this.tabFacts);
  }

  /** Raison pour laquelle un onglet est sans objet (null : disponible). */
  tabOff(tab: Tab): TabOff | null {
    return this.project ? tabOff(tab, this.tabFacts) : null;
  }

  /** Nombre d'éléments d'un onglet (contrôleurs du canal, tracés, racines,
   *  fixations, calques de gravure). */
  tabCount(tab: Tab): number {
    const p = this.project;
    if (!p) return 0;
    if (tab === 'path') return p.layout.mode === 'path' ? p.layout.paths.length : p.layout.mode === 'veins' ? (p.layout.points?.length ?? 0) : 0;
    if (tab === 'plate') return p.features?.length ?? 0;
    if (tab === 'engrave') return p.engraving?.layers.length ?? 0;
    return p.controllers.filter((c) => c[tab]).length;
  }

  /** « 3 contrôleurs », « 1 trou ou zone réservée »… */
  countText(tab: Tab, n = this.tabCount(tab)): string {
    const k = countKey(tab, this.project?.layout.mode ?? '');
    return n === 1 ? t(`channels.count.${k}.one`) : t(`channels.count.${k}.other`, { n });
  }

  /** Raison d'un onglet sans objet, en clair (null : disponible). */
  tabOffText(tab: Tab): string | null {
    const off = this.tabOff(tab);
    return off ? t(`channels.off.${off}`, { layout: t(`layout.modes.${this.p.layout.mode}`) }) : null;
  }

  /** Choisit un onglet ; un onglet sans objet n'est pas choisi, un message
   *  dit pourquoi (raccourci 1 à 7). */
  chooseTab(tab: Tab): boolean {
    const why = this.tabOffText(tab);
    if (why) {
      this.toast(t('channels.offToast', { name: t(`channels.${this.tabName(tab)}`), reason: why }));
      return false;
    }
    this.setTab(tab);
    return true;
  }

  /** Nom de l'onglet des éléments de la disposition : Racines pour les
   *  Nervures, sinon Chemin. */
  tabName(tab: Tab): Tab | 'roots' {
    return tab === 'path' && this.project?.layout.mode === 'veins' ? 'roots' : tab;
  }

  /** Section du panneau à ouvrir et faire défiler (`revealSeq` change à
   *  chaque demande) : choisir l'onglet Gravure montre la section ⑥. */
  revealId = $state<string | null>(null);
  revealSeq = $state(0);
  revealSection(id: string) {
    this.revealId = id;
    this.revealSeq++;
  }

  /** Canal affiché (null dans les onglets Chemin, Fixations et Gravure). */
  get channel(): Channel | null {
    return this.tab === 'path' || this.tab === 'plate' || this.tab === 'engrave' ? null : this.tab;
  }

  setTab(tab: Tab) {
    this.tab = tab;
    const section = TAB_SECTION[tab];
    if (section) this.revealSection(section);
    if (this.selection && !this.items.some((i) => sameKey(i.key, this.selection))) this.select(null);
  }

  #checkTab() {
    if (this.project && !this.tabs.includes(this.tab)) this.tab = 'size';
  }

  // ---- Éléments du canevas et sélection

  get items(): Item[] {
    if (!this.project) return [];
    const ch = this.channel;
    if (this.tab === 'plate') {
      return (this.p.features ?? []).map((f) => ({ key: { kind: 'feature', id: f.id }, geometry: featureGeometry(f.shape), influence: null, fill: false }));
    }
    if (this.tab === 'engrave') {
      const out: Item[] = [];
      for (const l of this.engraveLayers) {
        const g = maskGeometry(l.mask);
        if (g && l.visible !== false) out.push({ key: { kind: 'engrave', id: l.id }, geometry: g, influence: null, fill: false });
      }
      return out;
    }
    if (!ch) {
      const l = this.p.layout;
      if (l.mode === 'veins') return (l.points ?? []).map((at, index) => ({ key: { kind: 'path', index }, geometry: { type: 'point', at }, influence: null, fill: false }));
      return l.mode === 'path' && pathDrawn(l)
        ? l.paths.map((c, index) => ({ key: { kind: 'path', index }, geometry: curveGeometry(c), influence: null, fill: false }))
        : [];
    }
    return this.p.controllers
      .filter((c) => c[ch])
      .map((c) => ({ key: { kind: 'ctrl', id: c.id }, geometry: c.geometry, influence: c[ch]!, fill: !!c.fill, name: c.name }));
  }

  itemExists(k: ItemKey): boolean {
    if (!this.project) return false;
    if (k.kind === 'ctrl') return this.p.controllers.some((c) => c.id === k.id);
    if (k.kind === 'feature') return (this.p.features ?? []).some((f) => f.id === k.id);
    if (k.kind === 'engrave') return this.engraveLayers.some((l) => l.id === k.id && l.mask.type !== 'zone');
    const l = this.p.layout;
    if (l.mode === 'veins') return k.index < (l.points ?? []).length;
    return l.mode === 'path' && k.index < l.paths.length;
  }

  isSelected(k: ItemKey): boolean {
    return sameKey(this.selection, k);
  }

  select(k: ItemKey | null, node: number | null = null) {
    this.selection = k;
    this.node = node;
    if (k?.kind === 'engrave') this.engraveSel = k.id;
  }

  get selectedController(): Controller | null {
    const s = this.selection;
    return s?.kind === 'ctrl' ? (this.project?.controllers.find((c) => c.id === s.id) ?? null) : null;
  }

  get selectedFeature(): Feature | null {
    const s = this.selection;
    return s?.kind === 'feature' ? ((this.project?.features ?? []).find((f) => f.id === s.id) ?? null) : null;
  }

  /** Géométrie de l'élément sélectionné (contrôleur, tracé ou élément de plaque). */
  get selectedGeometry(): CtrlGeometry | null {
    const s = this.selection;
    if (!s || !this.project) return null;
    if (s.kind === 'ctrl') return this.selectedController?.geometry ?? null;
    if (s.kind === 'feature') {
      const f = this.selectedFeature;
      return f ? featureGeometry(f.shape) : null;
    }
    if (s.kind === 'engrave') {
      const l = this.engraveLayers.find((x) => x.id === s.id);
      return l ? maskGeometry(l.mask) : null;
    }
    const l = this.p.layout;
    if (l.mode === 'veins') {
      const at = l.points?.[s.index];
      return at ? { type: 'point', at } : null;
    }
    return l.mode === 'path' && l.paths[s.index] ? curveGeometry(l.paths[s.index]) : null;
  }

  /** Remplace la géométrie d'un élément (dans un `edit` ou un geste). */
  setGeometry(k: ItemKey, g: CtrlGeometry, key = '') {
    this.edit((p) => {
      if (k.kind === 'ctrl') {
        const c = p.controllers.find((x) => x.id === k.id);
        if (c) c.geometry = g;
      } else if (k.kind === 'feature') {
        const f = (p.features ?? []).find((x) => x.id === k.id);
        const shape = toFeatureShape(g);
        if (f && shape) f.shape = shape;
      } else if (k.kind === 'engrave') {
        const l = p.engraving?.layers.find((x) => x.id === k.id);
        const mask = toMask(g);
        if (l && mask) l.mask = mask;
      } else if (p.layout.mode === 'veins' && g.type === 'point' && p.layout.points?.[k.index]) {
        p.layout.points[k.index] = g.at;
      } else if (p.layout.mode === 'path' && g.type === 'curve' && p.layout.paths[k.index]) {
        p.layout.paths[k.index] = { points: g.points, closed: g.closed, fillets: g.fillets?.length ? g.fillets : undefined };
      }
    }, key);
  }

  /** Ajoute un contrôleur sur le canal affiché, un tracé dans l'onglet
   *  Chemin, ou un élément dans l'onglet Fixations (point : trou de fixation ;
   *  tracé fermé : zone réservée). */
  addItem(geometry: CtrlGeometry) {
    const ch = this.channel;
    if (this.tab === 'engrave') {
      // Un tracé fermé devient le masque du calque choisi (ou d'un
      // nouveau calque).
      const mask = toMask(geometry);
      if (!mask || mask.type !== 'curve') {
        this.toast(t('engrave.closedOnly'));
        return;
      }
      let id = this.engraveLayer?.id ?? null;
      this.edit((p) => {
        const e = (p.engraving ??= structuredClone(ENGRAVING_DEFAULT));
        let l = e.layers.find((x) => x.id === id);
        if (!l) {
          id = e.layers.reduce((m, x) => Math.max(m, x.id), 0) + 1;
          l = { id, generator: { ...WAVES_DEFAULT }, mask, guard: 0.5, tool: 0.1 };
          e.layers.push(l);
        }
        l.mask = mask;
      });
      if (id != null) this.select({ kind: 'engrave', id });
      return;
    }
    if (this.tab === 'plate') {
      const shape: FeatureShape | null =
        geometry.type === 'point' ? { type: 'circle', center: geometry.at, diameter: 4 } : toFeatureShape(geometry);
      if (!shape) {
        this.toast(t('features.closedOnly'));
        return;
      }
      const cut = geometry.type === 'point';
      this.addFeature({ shape, cut, clearance: cut ? 2 : 1 });
      return;
    }
    if (!ch && this.p.layout.mode === 'veins') {
      // Onglet Racines : un point posé est une racine.
      if (geometry.type !== 'point') return;
      let index = 0;
      this.edit((p) => {
        if (p.layout.mode !== 'veins') return;
        p.layout.points ??= [];
        index = p.layout.points.length;
        p.layout.points.push(geometry.at);
      });
      this.select({ kind: 'path', index });
      return;
    }
    if (!ch) {
      if (geometry.type !== 'curve') return;
      let index = 0;
      this.edit((p) => {
        if (p.layout.mode !== 'path') return;
        index = p.layout.paths.length;
        p.layout.paths.push({ points: geometry.points, closed: geometry.closed });
      });
      this.select({ kind: 'path', index });
      return;
    }
    let id = 0;
    this.edit((p) => {
      id = p.controllers.reduce((m, c) => Math.max(m, c.id), 0) + 1;
      const c: Controller = { id, geometry };
      c[ch] = this.defaultInfluence(ch);
      if (isField(geometry)) c[ch]!.reach = 1;
      // Bruit sur l'angle : de la cible à son opposé, de part et d'autre de l'angle de base.
      if (geometry.type === 'noise' && ch === 'angle') c[ch]!.symmetric = true;
      p.controllers.push(c);
    });
    this.select({ kind: 'ctrl', id });
  }

  addFeature(f: Omit<Feature, 'id'>) {
    let id = 0;
    this.edit((p) => {
      p.features ??= [];
      id = p.features.reduce((m, x) => Math.max(m, x.id), 0) + 1;
      p.features.push({ ...f, id });
    });
    this.select({ kind: 'feature', id });
  }

  removeSelected() {
    const s = this.selection;
    if (!s) return;
    this.edit((p) => {
      if (s.kind === 'ctrl') p.controllers = p.controllers.filter((c) => c.id !== s.id);
      else if (s.kind === 'feature') p.features = (p.features ?? []).filter((f) => f.id !== s.id);
      else if (s.kind === 'engrave') {
        // Le masque retiré, le calque grave la zone utile.
        const l = p.engraving?.layers.find((x) => x.id === s.id);
        if (l) l.mask = { type: 'zone' };
      } else if (p.layout.mode === 'path') p.layout.paths.splice(s.index, 1);
      else if (p.layout.mode === 'veins') p.layout.points?.splice(s.index, 1);
    });
    this.select(null);
  }

  duplicateSelected() {
    const s = this.selection;
    const g = this.selectedGeometry;
    if (!s || !g) return;
    const off = (v: Vec2) => ({ x: v.x + 10, y: v.y - 10 });
    const moved: CtrlGeometry = JSON.parse(JSON.stringify(g));
    if ('at' in moved) moved.at = off(moved.at);
    if ('center' in moved) moved.center = off(moved.center);
    if (moved.type === 'line') {
      moved.a = off(moved.a);
      moved.b = off(moved.b);
    }
    if (moved.type === 'curve') moved.points = moved.points.map(off);
    if (s.kind === 'path') {
      this.addItem(moved);
      return;
    }
    if (s.kind === 'engrave') {
      this.duplicateEngraveLayer(s.id, toMask(moved) ?? undefined);
      return;
    }
    if (s.kind === 'feature') {
      const f = this.selectedFeature!;
      const shape = toFeatureShape(moved);
      if (shape) this.addFeature({ shape, cut: f.cut, clearance: f.clearance });
      return;
    }
    const src = this.selectedController!;
    let id = 0;
    this.edit((p) => {
      id = p.controllers.reduce((m, c) => Math.max(m, c.id), 0) + 1;
      // La copie reprend son nom par défaut (deux « Centre » se confondraient).
      const copy: Controller = { ...JSON.parse(JSON.stringify(src)), id, geometry: moved };
      delete copy.name;
      p.controllers.push(copy);
    });
    this.select({ kind: 'ctrl', id });
  }

  /** Convertit le tracé fermé sélectionné en cercle, ellipse ou polygone régulier. */
  convertSelected(to: 'circle' | 'ellipse' | 'polygon') {
    const g = this.selectedGeometry;
    const s = this.selection;
    if (!g || g.type !== 'curve' || !g.closed || s?.kind !== 'ctrl') return;
    const next = to === 'circle' ? toCircle(g) : to === 'ellipse' ? toEllipse(g) : toPolygon(g);
    this.setGeometry(s, next);
    this.node = null;
  }

  // ---- Gravure : calques

  /** Calques de gravure (aucun si le projet n'a pas de gravure). */
  get engraveLayers(): EngraveLayer[] {
    return this.project?.engraving?.layers ?? [];
  }

  /** Calque choisi dans le panneau (le premier à défaut). */
  get engraveLayer(): EngraveLayer | null {
    const ls = this.engraveLayers;
    return ls.find((l) => l.id === this.engraveSel) ?? ls[0] ?? null;
  }

  /** Modifie le calque `id` en une étape (`field` : fusion des saisies). */
  editEngraveLayer(id: number, fn: (l: EngraveLayer) => void, field = '') {
    this.edit((p) => {
      const l = p.engraving?.layers.find((x) => x.id === id);
      if (l) fn(l);
    }, field ? `e${id}.${field}` : '');
  }

  /** Réglages communs de la gravure (avance, tolérance). */
  editEngraving(fn: (e: Engraving) => void, field: string) {
    this.edit((p) => fn((p.engraving ??= structuredClone(ENGRAVING_DEFAULT))), `engraving.${field}`);
  }

  /** Nouveau calque de vagues sur la zone utile, choisi. */
  addEngraveLayer() {
    let id = 0;
    this.edit((p) => {
      const e = (p.engraving ??= structuredClone(ENGRAVING_DEFAULT));
      id = e.layers.reduce((m, x) => Math.max(m, x.id), 0) + 1;
      e.layers.push({ id, generator: { ...WAVES_DEFAULT }, mask: { type: 'zone' }, guard: 0.5, tool: 0.1 });
    });
    this.engraveSel = id;
  }

  /** Copie du calque `id`, juste après lui (avec un autre masque s'il est donné). */
  duplicateEngraveLayer(id: number, mask?: EngraveMask) {
    let nid = 0;
    this.edit((p) => {
      const e = p.engraving;
      const k = e?.layers.findIndex((x) => x.id === id) ?? -1;
      if (!e || k < 0) return;
      nid = e.layers.reduce((m, x) => Math.max(m, x.id), 0) + 1;
      const copy: EngraveLayer = { ...structuredClone($state.snapshot(e.layers[k])), id: nid };
      if (mask) copy.mask = mask;
      e.layers.splice(k + 1, 0, copy);
    });
    if (!nid) return;
    this.engraveSel = nid;
    if (this.selection?.kind === 'engrave') this.select(this.itemExists({ kind: 'engrave', id: nid }) ? { kind: 'engrave', id: nid } : null);
  }

  /** Retire le calque `id` ; sans calque, la gravure disparaît du projet. */
  removeEngraveLayer(id: number) {
    const ls = this.engraveLayers;
    const k = ls.findIndex((l) => l.id === id);
    if (k < 0) return;
    const next = ls[k + 1] ?? ls[k - 1] ?? null;
    let detached = false;
    this.edit((p) => {
      const e = p.engraving;
      if (!e) return;
      // Chemin lié à ce calque (R-036) : il en garde une copie (source
      // guillochée propre), ses trous ne bougent pas.
      const pl = p.layout;
      const gone = e.layers.find((l) => l.id === id);
      if (gone && pl.mode === 'path' && pl.source?.type === 'layer' && pl.source.layer === id) {
        const src: GuillocheSource = { type: 'guilloche', generator: gone.generator, mask: gone.mask };
        if (gone.center) src.center = gone.center;
        pl.source = src;
        detached = true;
      }
      e.layers = e.layers.filter((l) => l.id !== id);
      if (!e.layers.length && e.feed === ENGRAVING_DEFAULT.feed && e.tolerance === ENGRAVING_DEFAULT.tolerance) delete p.engraving;
    });
    this.engraveSel = next?.id ?? null;
    if (this.selection?.kind === 'engrave' && this.selection.id === id) this.select(null);
    if (detached) this.toast(t('layout.source.detached'));
  }

  /** Déplace le calque `id` d'un rang (−1 : plus tôt dans l'ordre de gravure). */
  moveEngraveLayer(id: number, by: -1 | 1) {
    this.edit((p) => {
      const ls = p.engraving?.layers;
      const k = ls?.findIndex((l) => l.id === id) ?? -1;
      if (!ls || k < 0 || k + by < 0 || k + by >= ls.length) return;
      const [l] = ls.splice(k, 1);
      ls.splice(k + by, 0, l);
    });
  }

  /** Montre ou masque le calque `id` (masqué : ni dessiné, ni exporté). */
  toggleEngraveLayer(id: number) {
    this.editEngraveLayer(id, (l) => {
      if (l.visible === false) delete l.visible;
      else l.visible = false;
    });
    if (this.selection?.kind === 'engrave' && !this.itemExists(this.selection)) this.select(null);
  }

  /** Graine du dernier tirage « Au hasard » de chaque calque (affichée pour
   *  le reproduire ; pas enregistrée dans le projet). */
  engraveSeeds = $state<Record<number, number>>({});

  /** Générateur du calque `id` calculé par le moteur et adapté à son
   *  masque : préréglage (`preset`), tirage au hasard de graine `value`
   *  (`random`), ou générateur `value` à ses réglages de départ (`kind`).
   *  Une étape d'annulation. */
  async applyEngraveGenerator(id: number, how: 'preset' | 'random' | 'kind', value: string) {
    if (!this.project) return;
    try {
      const json = await this.engine.engraveGenerator(this.#snapshot(), id, how, value);
      const g = JSON.parse(json) as EngraveGenerator;
      this.editEngraveLayer(id, (l) => {
        l.generator = g;
      });
      if (how === 'random') this.engraveSeeds[id] = Number(value);
      else delete this.engraveSeeds[id];
      if (how === 'preset') this.toast(t('engrave.presetApplied', { name: t(`engrave.presetItems.${value}.name` as never) }));
    } catch (e) {
      const code = e instanceof Error ? e.message : '';
      this.toast(t(`errors.${code}` as never));
    }
  }

  /** Nouveau tirage au hasard pour le calque `id` (graine au hasard). */
  rollEngraveLayer(id: number) {
    void this.applyEngraveGenerator(id, 'random', String(Math.floor(Math.random() * 100000)));
  }

  /** Le calque `id` suit (ou cesse de suivre) le canal `ch` des
   *  contrôleurs (R-035). Suivre la Forme sans second générateur en pose un
   *  de même nature (réglages de départ adaptés au masque). Une étape
   *  d'annulation. */
  async setEngraveFollow(id: number, ch: Channel, on: boolean) {
    const l = this.engraveLayers.find((x) => x.id === id);
    if (!l) return;
    let blend: EngraveGenerator | null = null;
    // Truchet (R-051) : la Forme oriente les tuiles, sans second générateur.
    if (on && ch === 'morph' && generatorNature(l.generator.type) !== 'tiles' && (!l.blend || generatorNature(l.blend.type) !== generatorNature(l.generator.type))) {
      blend = await this.#blendStarter(l, this.#defaultBlend(l.generator.type));
      if (!blend) return;
    }
    this.editEngraveLayer(id, (x) => {
      const f = { ...(x.follow ?? {}) };
      if (on) f[ch] = true;
      else delete f[ch];
      if (Object.keys(f).length) x.follow = f;
      else delete x.follow;
      if (blend) x.blend = blend;
    });
  }

  /** Second générateur proposé au mélange : une autre figure de même nature. */
  #defaultBlend(kind: GeneratorType): GeneratorType {
    if (generatorNature(kind) === 'lines') return 'waves';
    return kind === 'rosette' ? 'compass' : 'rosette';
  }

  /** Second générateur `kind` à ses réglages de départ pour le calque `l` ;
   *  des vagues mélangées à des vagues en prennent de deux fois plus serrées
   *  et plus amples (sinon le mélange ne se verrait pas). */
  async #blendStarter(l: EngraveLayer, kind: GeneratorType): Promise<EngraveGenerator | null> {
    try {
      const g = JSON.parse(await this.engine.engraveGenerator(this.#snapshot(), l.id, 'kind', kind)) as EngraveGenerator;
      if (g.type === 'waves' && l.generator.type === 'waves') {
        g.wavelength = Math.round(l.generator.wavelength * 50) / 100;
        g.amplitude = Math.round(Math.max(l.generator.amplitude * 2, l.generator.spacing * 0.4) * 100) / 100;
      }
      return g;
    } catch (e) {
      const code = e instanceof Error ? e.message : '';
      this.toast(t(`errors.${code}` as never));
      return null;
    }
  }

  /** Second générateur du mélange du calque `id` (même nature). */
  async setEngraveBlend(id: number, kind: GeneratorType) {
    const l = this.engraveLayers.find((x) => x.id === id);
    if (!l || l.blend?.type === kind) return;
    const g = await this.#blendStarter(l, kind);
    if (g) this.editEngraveLayer(id, (x) => (x.blend = g));
  }

  /** Réglage du second générateur du calque `id`. */
  setEngraveBlendField(id: number, field: string, v: number) {
    this.editEngraveLayer(
      id,
      (l) => {
        if (l.blend) (l.blend as unknown as Record<string, unknown>)[field] = v;
      },
      `blend.${field}`,
    );
  }

  /** Numéros (1, 2…) des calques visibles qui suivent le canal `ch`. */
  engraveFollowers(ch: Channel): number[] {
    return this.engraveLayers
      .map((l, k) => ({ l, n: k + 1 }))
      .filter(({ l }) => l.visible !== false && l.follow?.[ch] && generatorFollows(l.generator.type, ch))
      .map(({ n }) => n);
  }

  /** Images du projet (contrôleurs Image). */
  get images(): Controller[] {
    return this.p.controllers.filter((c) => c.geometry.type === 'image');
  }

  /** Portrait guilloché (R-035) sur le calque `id`, avec la première image
   *  du projet (calculé par le moteur). Une étape d'annulation. */
  async engravePortrait(id: number) {
    if (!this.project) return;
    await this.#portrait(this.#snapshot(), id);
  }

  /** Ajoute l'image `file` (ajustée à la plaque, sans autre canal) puis
   *  applique le portrait guilloché au calque `id` : une seule étape
   *  d'annulation. */
  async addPortraitImage(file: File, id: number) {
    if (!this.project) return;
    try {
      const raster = await rasterFromFile(file);
      const ext = this.plateExtent();
      const k = Math.min(ext.x / raster.width, ext.y / raster.height);
      const width = Math.round(raster.width * k * 10) / 10;
      const height = Math.round(raster.height * k * 10) / 10;
      const at = { x: Math.round(((ext.x - width) / 2) * 10) / 10, y: Math.round(((ext.y - height) / 2) * 10) / 10 };
      const p = JSON.parse(this.#snapshot()) as Project;
      const cid = p.controllers.reduce((m, c) => Math.max(m, c.id), 0) + 1;
      p.controllers.push({ id: cid, geometry: { type: 'image', at, width, height, raster } } as Controller);
      await this.#portrait(JSON.stringify(p), id, cid);
    } catch {
      this.toast(t('ctrl.imageFailed', { name: file.name }));
    }
  }

  async #portrait(project: string, id: number, image = 0) {
    try {
      const json = await this.engine.engravePortrait(project, id, image);
      this.#push(this.#snapshot());
      this.#replace(json);
      this.engraveSel = id;
      this.toast(t('engrave.portraitApplied'));
    } catch (e) {
      const code = e instanceof Error ? e.message : '';
      this.toast(t(`errors.${code}` as never));
    }
  }

  /** Centre du générateur du calque `id` : celui du masque (`mask`), ou un
   *  point déplaçable (`point`), posé au centre du masque. */
  async setEngraveCenter(id: number, mode: 'mask' | 'point') {
    const l = this.engraveLayers.find((x) => x.id === id);
    if (!l || (mode === 'point') === !!l.center) return;
    if (mode === 'mask') {
      this.editEngraveLayer(id, (x) => delete x.center);
      return;
    }
    try {
      const at = JSON.parse(await this.engine.engraveGenerator(this.#snapshot(), id, 'center')) as Vec2;
      this.editEngraveLayer(id, (x) => {
        x.center = { x: Math.round(at.x * 100) / 100, y: Math.round(at.y * 100) / 100 };
      });
    } catch (e) {
      const code = e instanceof Error ? e.message : '';
      this.toast(t(`errors.${code}` as never));
    }
  }

  /** Masque du calque `id` : zone utile, cadran (centré sur la plaque, aux
   *  deux tiers de son plus petit côté) ou tracé (rectangle au centre, à
   *  redessiner sur le canevas). */
  setEngraveMask(id: number, type: EngraveMask['type']) {
    const ext = this.plateExtent();
    const c = { x: Math.round(ext.x * 5) / 10, y: Math.round(ext.y * 5) / 10 };
    const r = Math.round(Math.min(ext.x, ext.y) / 3);
    this.editEngraveLayer(id, (l) => {
      if (l.mask.type === type) return;
      if (type === 'zone') l.mask = { type: 'zone' };
      else if (type === 'dial') l.mask = { type: 'dial', center: c, outer: r, inner: 0 };
      else {
        const hw = Math.round(ext.x / 4);
        const hh = Math.round(ext.y / 4);
        l.mask = {
          type: 'curve',
          closed: true,
          points: [
            { x: c.x - hw, y: c.y - hh },
            { x: c.x + hw, y: c.y - hh },
            { x: c.x + hw, y: c.y + hh },
            { x: c.x - hw, y: c.y + hh },
          ],
        };
      }
    }, 'mask');
    if (this.tab === 'engrave') this.select(type === 'zone' ? null : { kind: 'engrave', id });
  }

  // ---- Source guillochée du Chemin (R-036)

  /** Source des tracés du Chemin (null pour une autre disposition). */
  get pathSource(): PathSource | null {
    const l = this.project?.layout;
    return l?.mode === 'path' ? (l.source ?? { type: 'drawn' }) : null;
  }

  /** Modifie la source guillochée propre du Chemin en une étape
   *  (`field` : fusion des saisies). */
  editPathSource(fn: (s: GuillocheSource) => void, field = '') {
    this.edit((p) => {
      const l = p.layout;
      if (l.mode === 'path' && l.source?.type === 'guilloche') fn(l.source);
    }, field ? `layout.source.${field}` : '');
  }

  /** Générateur demandé au moteur pour la source guillochée du Chemin
   *  (calque 0 : préréglages à l'échelle des perforations). */
  async #pathGenerator(how: 'preset' | 'random' | 'kind', value: string): Promise<EngraveGenerator | null> {
    try {
      return JSON.parse(await this.engine.engraveGenerator(this.#snapshot(), 0, how, value)) as EngraveGenerator;
    } catch (e) {
      const code = e instanceof Error ? e.message : '';
      this.toast(t(`errors.${code}` as never));
      return null;
    }
  }

  /** Source des tracés du Chemin. Tracés : les tracés dessinés reviennent.
   *  Guilloché : les réglages du calque lié s'il y en avait un (les trous ne
   *  bougent pas), sinon une rosette à l'échelle des perforations. Calque :
   *  le calque choisi dans la section Gravure ; sans calque, un calque est
   *  créé avec les réglages de la source guillochée, ou une rosette à
   *  l'échelle des perforations. Une étape d'annulation. */
  async setPathSourceType(type: PathSourceType) {
    const cur = this.pathSource;
    if (!cur || cur.type === type) return;
    if (type === 'drawn') {
      this.edit((p) => {
        if (p.layout.mode === 'path') delete p.layout.source;
      }, 'layout.source');
      this.#checkTab();
      return;
    }
    if (type === 'guilloche') {
      const linked = cur.type === 'layer' ? this.engraveLayers.find((l) => l.id === cur.layer) : undefined;
      let src: GuillocheSource;
      if (linked) {
        src = { type: 'guilloche', generator: structuredClone($state.snapshot(linked.generator)), mask: structuredClone($state.snapshot(linked.mask)) };
        if (linked.center) src.center = { ...linked.center };
      } else {
        const g = await this.#pathGenerator('kind', 'rosette');
        if (!g) return;
        src = { type: 'guilloche', generator: g, mask: { type: 'zone' } };
      }
      this.edit((p) => {
        if (p.layout.mode === 'path') p.layout.source = src;
      }, 'layout.source');
      this.#checkTab();
      return;
    }
    let id = this.engraveLayer?.id ?? null;
    let fresh: EngraveLayer | null = null;
    if (id == null) {
      // Le nouveau calque reprend la source guillochée s'il y en avait une
      // (les trous ne bougent pas).
      id = 1;
      if (cur.type === 'guilloche') {
        fresh = { id, generator: structuredClone($state.snapshot(cur.generator)), mask: structuredClone($state.snapshot(cur.mask)), guard: 0.5, tool: 0.1 };
        if (cur.center) fresh.center = { ...cur.center };
      } else {
        const g = await this.#pathGenerator('kind', 'rosette');
        if (!g) return;
        fresh = { id, generator: g, mask: { type: 'zone' }, guard: 0.5, tool: 0.1 };
      }
    }
    const layer = id;
    this.edit((p) => {
      if (p.layout.mode !== 'path') return;
      if (fresh) {
        p.engraving ??= structuredClone(ENGRAVING_DEFAULT);
        p.engraving.layers.push(fresh);
      }
      p.layout.source = { type: 'layer', layer };
    }, 'layout.source');
    this.engraveSel = layer;
    this.#checkTab();
  }

  /** Calque de gravure dont le Chemin suit les courbes. */
  setPathLayer(id: number) {
    this.edit((p) => {
      if (p.layout.mode === 'path' && p.layout.source?.type === 'layer') p.layout.source.layer = id;
    }, 'layout.source.layer');
    this.engraveSel = id;
  }

  /** Générateur de la source guillochée : préréglage, tirage au hasard de
   *  graine `value`, ou générateur `value` à ses réglages de départ, à
   *  l'échelle des perforations. Une étape d'annulation. */
  async applyPathGenerator(how: 'preset' | 'random' | 'kind', value: string) {
    const g = await this.#pathGenerator(how, value);
    if (!g) return;
    this.editPathSource((s) => (s.generator = g));
    if (how === 'random') this.engraveSeeds[0] = Number(value);
    else delete this.engraveSeeds[0];
    if (how === 'preset') this.toast(t('engrave.presetApplied', { name: t(`engrave.presetItems.${value}.name` as never) }));
  }

  /** Centre de la source guillochée : celui du masque, ou un point réglé
   *  (parti du centre du masque). */
  async setPathCenter(mode: 'mask' | 'point') {
    const cur = this.pathSource;
    if (cur?.type !== 'guilloche' || (mode === 'point') === !!cur.center) return;
    if (mode === 'mask') {
      this.editPathSource((s) => delete s.center);
      return;
    }
    try {
      const at = JSON.parse(await this.engine.engraveGenerator(this.#snapshot(), 0, 'center')) as Vec2;
      this.editPathSource((s) => (s.center = { x: Math.round(at.x * 100) / 100, y: Math.round(at.y * 100) / 100 }));
    } catch (e) {
      const code = e instanceof Error ? e.message : '';
      this.toast(t(`errors.${code}` as never));
    }
  }

  /** Masque de la source guillochée : zone utile, ou cadran centré sur la
   *  plaque aux deux tiers de son plus petit côté. */
  setPathMask(type: 'zone' | 'dial') {
    const ext = this.plateExtent();
    const c = { x: Math.round(ext.x * 5) / 10, y: Math.round(ext.y * 5) / 10 };
    const r = Math.round(Math.min(ext.x, ext.y) / 3);
    this.editPathSource((s) => {
      if (s.mask.type === type) return;
      s.mask = type === 'zone' ? { type: 'zone' } : { type: 'dial', center: c, outer: r, inner: 0 };
    }, 'mask');
  }

  /** « Convertir en tracés » : les courbes de la source guillochée
   *  deviennent des tracés dessinés, modifiables nœud par nœud (géométrie
   *  des trous identique). Une étape d'annulation. */
  async convertPaths() {
    if (!this.project) return;
    try {
      const r = JSON.parse(await this.engine.pathCurves(this.#snapshot())) as { paths: Curve[]; nodes: number };
      this.edit((p) => {
        if (p.layout.mode !== 'path') return;
        p.layout.paths = r.paths;
        delete p.layout.source;
      });
      this.#checkTab();
      this.toast(t('layout.source.converted', { n: r.paths.length, nodes: r.nodes }));
    } catch (e) {
      const key = `errors.${e instanceof Error ? e.message : ''}`;
      const text = t(key as never);
      this.toast(text === key ? t('layout.source.convertFailed') : text);
    }
  }

  defaultInfluence(ch: Channel): Influence {
    const p = this.p;
    const ext = this.plateExtent();
    const reach = Math.max(5, Math.round(0.3 * Math.min(ext.x, ext.y)));
    if (ch === 'size' && p.layout.mode === 'turing') return { reach, target: Math.min(80, Math.round(p.layout.open * 1.5)), hard_edge: false };
    if (ch === 'size') return { reach, target: Math.round(baseSize(p) * 16) / 10, hard_edge: false };
    if (ch === 'morph') return { reach, target: 1, hard_edge: false };
    if (ch === 'spacing') return { reach, target: Math.round((baseSpacing(p.layout) ?? 8) * 5) / 10, hard_edge: false };
    return { reach, target: baseAngle(p) + 45, hard_edge: false };
  }

  /** Le contrôleur `id` agit (ou cesse d'agir) sur le canal `ch` (R-048) :
   *  une étape d'annulation chacun. Retirer le canal affiché fait passer à
   *  l'onglet d'un autre canal où il agit encore, la sélection gardée (sinon
   *  elle est quittée) ; un message dit comment annuler. */
  setControllerChannel(id: number, ch: Channel, on: boolean) {
    const c = this.project?.controllers.find((x) => x.id === id);
    if (!c || !!c[ch] === on) return;
    this.edit((p) => {
      const x = p.controllers.find((y) => y.id === id);
      if (!x) return;
      if (on) {
        x[ch] = this.defaultInfluence(ch);
        if (isField(x.geometry)) x[ch]!.reach = 1;
        if (x.geometry.type === 'noise' && ch === 'angle') x[ch]!.symmetric = true;
      } else delete x[ch];
    });
    if (on) return;
    if (this.isSelected({ kind: 'ctrl', id })) {
      const next = tabAfterRemoval(this.tab, ch, c, (k) => this.tabOff(k));
      if (next == null) this.select(null);
      else if (next !== this.tab) this.setTab(next as Tab);
    }
    this.toast(t('ctrl.channelRemoved', { channel: t(`channels.${ch}`) }));
  }

  /** Renomme le contrôleur `id` (vide : nom par défaut ; R-048). */
  renameController(id: number, text: string) {
    const name = normalizeName(text);
    this.edit((p) => {
      const c = p.controllers.find((x) => x.id === id);
      if (!c) return;
      if (name) c.name = name;
      else delete c.name;
    }, `c${id}.name`);
  }

  /** Nom affiché d'un contrôleur : son nom, sinon « Point 1 »… */
  controllerName(c: Controller): string {
    return nameOf(c, t(`ctrl.types.${c.geometry.type}`));
  }

  /** Unifier : donne à tous les contrôleurs du canal la portée ou la cible indiquée. */
  unify(ch: Channel, field: 'reach' | 'target', value: number) {
    this.edit((p) => {
      for (const c of p.controllers) {
        const inf = c[ch];
        if (inf && !isField(c.geometry)) inf[field] = value;
        else if (inf && field === 'target') inf.target = value;
      }
    });
    this.toast(t(field === 'reach' ? 'ctrl.unifiedReach' : 'ctrl.unifiedTarget'));
  }

  /** Ajoute un contrôleur Image à partir d'un fichier, ajusté à la plaque. */
  async addImage(file: File) {
    try {
      const raster = await rasterFromFile(file);
      const ext = this.plateExtent();
      const k = Math.min(ext.x / raster.width, ext.y / raster.height);
      const width = Math.round(raster.width * k * 10) / 10;
      const height = Math.round(raster.height * k * 10) / 10;
      const at = { x: Math.round(((ext.x - width) / 2) * 10) / 10, y: Math.round(((ext.y - height) / 2) * 10) / 10 };
      if (!this.channel) this.setTab('size');
      this.addItem({ type: 'image', at, width, height, raster });
      this.toast(t('ctrl.imageAdded', { name: file.name }));
    } catch {
      this.toast(t('ctrl.imageFailed', { name: file.name }));
    }
  }

  /** Ajoute un contrôleur Bruit sur le canal affiché (toute la plaque) :
   *  motifs d'un quart de la plaque, trois octaves, nouvelle graine. */
  addNoise() {
    if (!this.channel) this.setTab('size');
    const ext = this.plateExtent();
    const scale = Math.max(1, Math.round(Math.min(ext.x, ext.y) / 4 / 5) * 5);
    const seed = this.p.controllers.filter((c) => c.geometry.type === 'noise').length + 1;
    this.addItem({ type: 'noise', scale, octaves: 3, seed });
  }

  /** Aperçu d’un contrôleur sans portée (bruit, image traitée) sur un canal : sur toute la plaque, ou sur le rectangle `rect` (mm). */
  controllerPreview(c: Controller, ch: Channel, cols: number, rows: number, rect?: { x: number; y: number; w: number; h: number }): Promise<Float32Array> {
    const ext = this.plateExtent();
    const r = rect ?? { x: 0, y: 0, w: ext.x, h: ext.y };
    return this.engine.controllerPreview(JSON.stringify(c), ch, r.x, r.y, r.w, r.h, cols, rows);
  }

  /** Crêtes de la répétition d'un contrôleur sur un canal, sur toute la plaque (`x, y…`, polylignes séparées par NaN). */
  controllerCrests(c: Controller, ch: Channel, cols: number, rows: number): Promise<Float64Array> {
    const ext = this.plateExtent();
    return this.engine.controllerCrests(JSON.stringify(c), ch, ext.x, ext.y, cols, rows);
  }

  // ---- Contour de la plaque, gabarits

  /** Charge un gabarit de grille de ventilateur (nouveau projet, annulable). */
  async applyTemplate(size: number) {
    try {
      const json = await this.engine.fanTemplate(size);
      if (this.project) this.#push(this.#snapshot());
      this.#replace(json);
      this.select(null);
      this.fitSeq++;
      this.projectSeq++;
      this.toast(t('templates.loaded', { size }));
    } catch {
      this.toast(t('templates.failed'));
    }
  }

  /** Motif de la galerie appliqué à la plaque en cours (calculé par le
   *  moteur) : disposition, forme, bords et contrôleurs remplacés, adaptés à
   *  la taille de la zone utile ; contour, dimensions, marge, zone,
   *  épaisseur, éléments de plaque et fabrication gardés. Une étape
   *  d'annulation. */
  async applyGallery(id: string) {
    if (!this.project) return;
    try {
      const json = await this.engine.galleryApply(this.#snapshot(), id);
      this.#push(this.#snapshot());
      this.#replace(json);
      this.select(null);
      this.toast(t('gallery.applied', { name: t(`gallery.items.${id}.title` as never) }));
    } catch (e) {
      const code = e instanceof Error ? e.message : '';
      this.toast(t(`errors.${code}` as never));
    }
  }

  /** Perforer la plaque (R-038) : décoché, la plaque n'a que sa gravure ;
   *  la disposition et la forme restent dans le projet, recocher rend le
   *  même motif. Le champ disparaît du projet quand il est vrai. */
  setPerforate(on: boolean) {
    this.edit((p) => {
      if (on) delete p.perforate;
      else p.perforate = false;
    });
  }

  /** Préréglage appliqué à la plaque en cours : le motif est mis à l'échelle
   *  de ses proportions (pas, tailles, contrôleurs, trous de fixation) ; la
   *  plaque garde son contour, ses dimensions et son épaisseur. Une étape
   *  d'annulation. */
  applyPreset(preset: Project, name: string) {
    if (!this.project) return;
    const plate = $state.snapshot(this.p.plate);
    const keepName = this.p.name;
    const source = $state.snapshot(preset) as Project;
    const was = this.scalePattern;
    this.begin();
    try {
      this.edit((p) => {
        Object.assign(p, source);
        p.name = keepName;
        // Un motif choisi doit se voir : les perforations sont réactivées (R-038).
        delete p.perforate;
      });
      this.scalePattern = true;
      this.resizePlate(plate.width, plate.height);
      this.edit((p) => {
        p.plate.outline = plate.outline;
        p.plate.custom = plate.custom;
        p.plate.corner_radius = plate.corner_radius;
        p.plate.thickness = plate.thickness;
      });
    } finally {
      this.scalePattern = was;
      this.end();
    }
    this.select(null);
    this.fitSeq++;
    this.toast(t('presets.applied', { name }));
  }

  /** Solveur : règle la taille ou l'espacement de base pour viser `target`
   *  % d'ouverture (une étape d'annulation), et dit ce qui est obtenu. */
  async solveOpenRatio(target: number, param: 'size' | 'spacing') {
    if (!this.project) return;
    try {
      const r = JSON.parse(await this.engine.solve(JSON.stringify(this.project), target, param));
      this.#push(this.#snapshot());
      this.#replace(JSON.stringify(r.project));
      const s = r.solution as { value: number; open_ratio: number; reached: boolean; factor?: boolean };
      // Pas proportionnel : le solveur règle un facteur, pas une longueur.
      // Labyrinthe de Turing : le solveur règle le taux visé (%).
      const value = s.factor ? `${num(s.value, 2)} ×` : this.p.layout.mode === 'turing' ? pct(s.value, 1) : fmtLen(s.value, this.units, 2);
      this.toast(t(s.reached ? 'solve.reached' : 'solve.closest', { ratio: pct(s.open_ratio, 1), value, target: pct(target, 1) }));
    } catch (e) {
      const code = e instanceof Error ? e.message : '';
      this.toast(t(`errors.${code}` as never));
    }
  }

  /** Contour importé (SVG, DXF) : devient le contour de la plaque, ses
   *  contours intérieurs des découpes. */
  async importOutline(file: File) {
    await this.importOutlineText(await file.text(), file.name);
  }

  async importOutlineText(text: string, name: string) {
    const file = { name };
    try {
      const r: ImportedOutline = JSON.parse(await this.engine.importOutline(text));
      const round = (v: Vec2) => ({ x: Math.round(v.x * 1000) / 1000, y: Math.round(v.y * 1000) / 1000 });
      this.edit((p) => {
        p.plate.outline = 'custom';
        p.plate.custom = r.outer.map(round);
        p.plate.width = Math.round(r.width * 1000) / 1000;
        p.plate.height = Math.round(r.height * 1000) / 1000;
        p.features ??= [];
        let id = p.features.reduce((m, x) => Math.max(m, x.id), 0);
        for (const c of r.inner) p.features.push({ id: ++id, shape: { type: 'curve', points: c.map(round), closed: true }, cut: true, clearance: 2 });
      });
      this.fitSeq++;
      this.toast(t('plate.imported', { name: file.name, n: r.inner.length }));
    } catch (e) {
      const code = e instanceof Error ? e.message : '';
      this.toast(t('file.openFailed', { name: file.name, reason: t(`errors.${code}` as never) }));
    }
  }

  /** Le tracé fermé sélectionné (onglet Fixations) devient le contour de la plaque. */
  useAsOutline() {
    const f = this.selectedFeature;
    if (!f || f.shape.type !== 'curve') return;
    const pts = f.shape.points;
    const x0 = Math.min(...pts.map((p) => p.x));
    const y0 = Math.min(...pts.map((p) => p.y));
    const x1 = Math.max(...pts.map((p) => p.x));
    const y1 = Math.max(...pts.map((p) => p.y));
    const d = { x: -x0, y: -y0 };
    const id = f.id;
    this.edit((p) => {
      p.features = (p.features ?? []).filter((x) => x.id !== id);
      // Tout le projet suit, pour que le contour parte de l'origine.
      for (const c of p.controllers) c.geometry = translate(c.geometry, d);
      for (const x of p.features) {
        const s = toFeatureShape(translate(featureGeometry(x.shape), d));
        if (s) x.shape = s;
      }
      if (p.layout.mode === 'path') {
        p.layout.paths = p.layout.paths.map((c) => ({ ...c, points: c.points.map((q) => ({ x: q.x + d.x, y: q.y + d.y })) }));
      }
      if (p.layout.mode === 'veins' && p.layout.points) p.layout.points = p.layout.points.map((q) => ({ x: q.x + d.x, y: q.y + d.y }));
      if (p.layout.mode === 'flow' && p.layout.swirl) p.layout.swirl.center = { x: p.layout.swirl.center.x + d.x, y: p.layout.swirl.center.y + d.y };
      if (p.plate.zone && p.plate.zone.type !== 'plate') p.plate.zone.center = { x: p.plate.zone.center.x + d.x, y: p.plate.zone.center.y + d.y };
      p.plate.outline = 'custom';
      p.plate.custom = pts.map((q) => ({ x: q.x + d.x, y: q.y + d.y }));
      p.plate.width = x1 - x0;
      p.plate.height = y1 - y0;
    });
    this.select(null);
    this.fitSeq++;
  }

  // ---- Disposition et plaque

  /** Change de disposition en gardant une densité voisine. */
  setLayoutMode(mode: LayoutMode) {
    const cur = this.p.layout;
    if (cur.mode === mode) return;
    const s =
      cur.mode === 'grid'
        ? cur.pitch_x
        : cur.mode === 'cross_hatch'
          ? cur.step
          : cur.mode === 'script'
            ? 8
            : cur.mode === 'mesh' || cur.mode === 'polar'
              ? cur.pitch
              : cur.mode === 'turing'
                ? 2 * cur.scale
                : cur.mode === 'truchet'
                  ? Math.round((cur.side / 1.5) * 10) / 10
                  : cur.spacing;
    // Nervures : une racine posée au milieu du bas de la plaque, déplaçable.
    const ext = this.plateExtent();
    const trunk = 3.5;
    const root = { x: Math.round(ext.x * 5) / 10, y: Math.round((this.p.plate.margin + trunk / 2 + 0.5) * 10) / 10 };
    const off = 'offset_x' in cur ? { offset_x: cur.offset_x, offset_y: cur.offset_y } : { offset_x: 0, offset_y: 0 };
    const next: Record<LayoutMode, Layout> = {
      grid: { mode: 'grid', pattern: 'hexagonal', pitch_x: s, pitch_y: s, angle: 0, row_twist: 0, col_twist: 0, ...off },
      mesh: { mode: 'mesh', cell: 'hexagon', pitch: Math.max(s, 4), rib: 1.5, fillet: 0.5, angle: 0, acute: 60, ...off },
      random: { mode: 'random', spacing: s, seed: 1 },
      spiral: { mode: 'spiral', pitch: s, spacing: s, start: 0, clockwise: false, orient: true, ...off },
      concentric: { mode: 'concentric', pitch: s, spacing: s, start: 0, phase: 0, orient: true, ...off },
      polar: { mode: 'polar', spokes: 12, count: 'doubling', pitch: s, start: 0, twist: 0, orient: 'radial', ...off },
      fibonacci: { mode: 'fibonacci', spacing: s, divergence: GOLDEN, orient: false, ...off },
      cross_hatch: { mode: 'cross_hatch', step: s, line_spacing: s, angle: 45, cross: 90, ...off },
      path: { mode: 'path', paths: [], spacing: s, rows: 1, row_gap: s, orient: true },
      contour: { mode: 'contour', pitch: s, spacing: s, rows: 0, stagger: false, orient: true, around_features: false },
      voronoi: { mode: 'voronoi', spacing: s, relax: 3, seed: 1, rib: 1.5, fillet: 1 },
      // Semis complet pour une nouvelle disposition (absent des projets antérieurs).
      flow: { mode: 'flow', spacing: s, angle: 0, width: Math.max(1, Math.round(s * 4) / 10), ends: 'round', fill: true },
      // Échelle : la moitié du pas (une bande perforée et une nervure par pas).
      turing: { mode: 'turing', preset: 'labyrinth', scale: Math.max(1, Math.round(s * 5) / 10), open: 40, smoothing: 0.3, angle: 0, seed: 1 },
      // Écart : les trois quarts du pas (des branches plus serrées que des perforations).
      veins: { mode: 'veins', roots: 'points', points: [root], spacing: Math.max(2, Math.round(s * 7.5) / 10), coverage: 80, depth: 6, trunk, tip: 1, smoothing: 0.5, angle: 90, bias: 0.2, seed: 1 },
      // Côté : une fois et demie le pas (deux fentes par tuile).
      truchet: { mode: 'truchet', tile: 'arcs', side: Math.max(8, Math.round(s * 15) / 10), width: 2, bridge: 1.5, proportion: 0.5, seed: 1, angle: 0, ...off },
      script: { mode: 'script', source: this.engine.scriptExample, params: {}, seed: 1 },
    };
    // Le mode de pas suit d'une disposition qui pose des formes à l'autre.
    const target = next[mode];
    if (isLinkable(cur) && cur.pitch_link && isLinkable(target)) target.pitch_link = $state.snapshot(cur.pitch_link);
    this.edit((p) => {
      p.layout = target;
    });
    this.#checkTab();
    if (this.selection?.kind === 'path') this.select(null);
  }

  plateExtent(): Vec2 {
    const pl = this.p.plate;
    return pl.outline === 'circle' ? { x: pl.width, y: pl.width } : { x: pl.width, y: pl.height };
  }

  /** Nouvelles dimensions de la plaque : les contrôleurs et les tracés suivent
   *  la plaque ; avec `scalePattern`, tailles, pas, portées et cibles aussi. */
  resizePlate(width: number, height: number) {
    const before = this.plateExtent();
    this.edit((p) => {
      p.plate.width = width;
      p.plate.height = height;
    }, 'plate.size');
    const after = this.plateExtent();
    // Taille refusée par le moteur (≤ 0, tapée telle quelle, R-041) : rien
    // à mettre à l'échelle, ni à l'aller ni au retour.
    if (!(before.x > 0 && before.y > 0 && after.x > 0 && after.y > 0)) return;
    const kx = after.x / before.x;
    const ky = after.y / before.y;
    const k = Math.sqrt(kx * ky);
    const all = this.scalePattern;
    const r = (v: number) => v * k;
    this.edit((p) => {
      for (const c of p.controllers) {
        c.geometry = scaleGeometry(c.geometry, kx, ky, k, all);
        if (all) {
          for (const ch of CHANNELS) {
            const inf = c[ch];
            if (!inf) continue;
            if (!isField(c.geometry)) inf.reach = r(inf.reach);
            if (inf.repeat) inf.repeat.period = r(inf.repeat.period);
            // Cibles en mm seulement (pas l'angle, pas la part de morphing).
            if (ch === 'size' || ch === 'spacing') inf.target = r(inf.target);
          }
        }
      }
      if (p.plate.custom) p.plate.custom = p.plate.custom.map((q) => ({ x: q.x * kx, y: q.y * ky }));
      const z = p.plate.zone;
      if (z && z.type !== 'plate') {
        z.center = { x: z.center.x * kx, y: z.center.y * ky };
        if (all && z.type === 'circle') z.diameter = r(z.diameter);
        if (all && z.type === 'rectangle') {
          z.width *= kx;
          z.height *= ky;
          z.corner = r(z.corner);
        }
      }
      for (const f of p.features ?? []) {
        // Les trous de fixation gardent leur diamètre (celui de la vis).
        const s = toFeatureShape(scaleGeometry(featureGeometry(f.shape), kx, ky, k, all && !f.cut));
        if (s) f.shape = s;
      }
      const l = p.layout;
      // Le mode de pas et ses valeurs (facteur, écart) ne changent pas : un
      // facteur suit la taille d'elle-même, un écart est une nervure de
      // fabrication (préréglages, EXP-10).
      // Masques de gravure : ils suivent la plaque ; avec le motif, leurs
      // rayons et les longueurs des générateurs aussi.
      for (const e of p.engraving?.layers ?? []) {
        const g = maskGeometry(e.mask);
        const m = g && toMask(scaleGeometry(g, kx, ky, k, all));
        if (m) e.mask = m;
        if (e.center) e.center = { x: e.center.x * kx, y: e.center.y * ky };
        if (all) {
          // Longueurs du générateur (mm) ; nombres, angles et rapports gardés.
          const w = e.generator as unknown as Record<string, unknown>;
          for (const key of ['spacing', 'amplitude', 'wavelength', 'radius', 'harmonic', 'pitch', 'shrink']) {
            if (typeof w[key] === 'number') w[key] = r(w[key]);
          }
        }
      }
      if (l.mode === 'veins' && l.points) l.points = l.points.map((q) => ({ x: q.x * kx, y: q.y * ky }));
      if (l.mode === 'flow' && l.swirl) l.swirl.center = { x: l.swirl.center.x * kx, y: l.swirl.center.y * ky };
      // Source guillochée du Chemin (R-036) : comme un masque de gravure.
      if (l.mode === 'path' && l.source?.type === 'guilloche') {
        const src = l.source;
        const g = maskGeometry(src.mask);
        const m = g && toMask(scaleGeometry(g, kx, ky, k, all));
        if (m) src.mask = m;
        if (src.center) src.center = { x: src.center.x * kx, y: src.center.y * ky };
        if (all) {
          const w = src.generator as unknown as Record<string, unknown>;
          for (const key of ['spacing', 'amplitude', 'wavelength', 'radius', 'harmonic', 'pitch', 'shrink']) {
            if (typeof w[key] === 'number') w[key] = r(w[key]);
          }
        }
      }
      if (l.mode === 'path') {
        l.paths = l.paths.map((c) => {
          const g = scaleGeometry(curveGeometry(c), kx, ky, k, all) as Extract<CtrlGeometry, { type: 'curve' }>;
          return { points: g.points, closed: g.closed, fillets: g.fillets };
        });
      }
      if (!all) return;
      p.shape.size = r(p.shape.size);
      const sk = p.shape.kind;
      if (sk.type === 'rectangle' || sk.type === 'diamond' || sk.type === 'cross' || sk.type === 'chevron') sk.corner = r(sk.corner);
      if (sk.type === 'leaf') sk.tip = r(sk.tip);
      if (sk.type === 'bridged_ring') sk.bridge = r(sk.bridge);
      p.plate.margin = r(p.plate.margin);
      p.plate.corner_radius = r(p.plate.corner_radius);
      p.fabrication.min_size = r(p.fabrication.min_size);
      switch (l.mode) {
        case 'grid':
          l.pitch_x = r(l.pitch_x);
          l.pitch_y = r(l.pitch_y);
          l.offset_x = r(l.offset_x);
          l.offset_y = r(l.offset_y);
          if (l.alternate) {
            l.alternate.offset_x = r(l.alternate.offset_x);
            l.alternate.offset_y = r(l.alternate.offset_y);
          }
          if (l.wave) {
            l.wave.amplitude = r(l.wave.amplitude);
            l.wave.wavelength = r(l.wave.wavelength);
          }
          break;
        case 'cross_hatch':
          l.step = r(l.step);
          l.line_spacing = r(l.line_spacing);
          break;
        case 'random':
        case 'fibonacci':
          l.spacing = r(l.spacing);
          break;
        case 'spiral':
        case 'concentric':
          l.spacing = r(l.spacing);
          l.pitch = r(l.pitch);
          l.start = r(l.start);
          break;
        case 'path':
          l.spacing = r(l.spacing);
          l.row_gap = r(l.row_gap);
          break;
        case 'contour':
          l.spacing = r(l.spacing);
          l.pitch = r(l.pitch);
          if (l.start != null) l.start = r(l.start);
          break;
        case 'voronoi':
          l.spacing = r(l.spacing);
          l.rib = r(l.rib);
          l.fillet = r(l.fillet);
          break;
        case 'mesh':
          l.pitch = r(l.pitch);
          l.rib = r(l.rib);
          l.fillet = r(l.fillet);
          l.offset_x = r(l.offset_x);
          l.offset_y = r(l.offset_y);
          break;
        case 'polar':
          l.pitch = r(l.pitch);
          l.start = r(l.start);
          break;
        case 'flow':
          l.spacing = r(l.spacing);
          l.width = r(l.width);
          if (l.turbulence) l.turbulence.scale = r(l.turbulence.scale);
          if (l.wave) l.wave.wavelength = r(l.wave.wavelength);
          break;
        case 'turing':
          l.scale = r(l.scale);
          break;
        case 'veins':
          l.spacing = r(l.spacing);
          l.trunk = r(l.trunk);
          l.tip = r(l.tip);
          break;
        case 'truchet':
          l.side = r(l.side);
          l.width = r(l.width);
          l.bridge = r(l.bridge);
          l.offset_x = r(l.offset_x);
          l.offset_y = r(l.offset_y);
          break;
      }
    }, 'plate.size');
  }

  // ---- Vue

  /** Cadre la plaque dans le canevas. */
  fit() {
    const { w, h } = this.viewport;
    if (!this.project || w === 0) return;
    const ext = this.plateExtent();
    const pad = 48;
    const s = Math.min(MAX_SCALE, Math.max(MIN_SCALE, Math.min((w - 2 * pad) / Math.max(ext.x, 1), (h - 2 * pad) / Math.max(ext.y, 1))));
    this.view = { scale: s, ox: (w - ext.x * s) / 2, oy: (h + ext.y * s) / 2 };
    this.viewTouched = false;
  }

  /** Déplacement de la vue par l'utilisateur. */
  pan(ox: number, oy: number) {
    this.view = { scale: this.view.scale, ox, oy };
    this.viewTouched = true;
  }

  /** Zoom de facteur `f` autour du point d'écran (cx, cy), le centre par défaut. */
  zoomBy(f: number, cx = this.viewport.w / 2, cy = this.viewport.h / 2) {
    const v = this.view;
    const s = Math.min(MAX_SCALE, Math.max(MIN_SCALE, v.scale * f));
    const k = s / v.scale;
    this.view = { scale: s, ox: cx - (cx - v.ox) * k, oy: cy - (cy - v.oy) * k };
    this.viewTouched = true;
  }

  // ---- Messages

  toast(text: string) {
    const id = ++this.#toastSeq;
    this.toasts = [...this.toasts, { id, text }];
    setTimeout(() => (this.toasts = this.toasts.filter((x) => x.id !== id)), 3200);
  }
}

export const store = new Store();
