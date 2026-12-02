// Menu Exporter (R-047) : contrôle avant export (ligne en tête du menu),
// formats disponibles et réexport rapide (⌘E, dernier format mémorisé par
// poste). Module pur, sans DOM ni Svelte : testé par `export-check.test.ts`.

/** Formats du menu Exporter (le projet `.fabvents.json` n'en fait plus
 *  partie : Fichier → Enregistrer le projet). */
export const EXPORT_FORMATS = ['svg', 'dxf', 'engrave-svg', 'engrave-dxf', 'step', 'step-zip', 'png', 'situation-png'] as const;
export type ExportFormat = (typeof EXPORT_FORMATS)[number];

/** Clé du dernier format exporté (par poste). */
export const LAST_EXPORT_KEY = 'fabvents.lastExport.v1';
/** Clé du dossier du dernier export (application de bureau). */
export const LAST_DIR_KEY = 'fabvents.lastExportDir.v1';

export const isExportFormat = (v: unknown): v is ExportFormat => typeof v === 'string' && (EXPORT_FORMATS as readonly string[]).includes(v);

/** Dernier format mémorisé ; `null` s'il n'y en a pas ou s'il est inconnu. */
export function parseLastExport(v: string | null | undefined): ExportFormat | null {
  return isExportFormat(v) ? v : null;
}

// ---- Formats disponibles

/** Ce qui rend un format exportable à l'instant. */
export interface ExportFacts {
  /** Le motif a une erreur : rien ne s'exporte. */
  blocked: boolean;
  /** L'export STEP est impossible (dépouille, dalles, fixations). */
  stepBlocked: boolean;
  /** Des traits gravés à exporter. */
  engraved: boolean;
  /** Nombre de dalles (STEP par dalle au-delà de 1). */
  tiles: number;
  /** Un résultat calculé à dessiner (PNG). */
  frame: boolean;
  /** Photo de mise en situation : chargée, plaque posée, pas d'export en cours. */
  photo: boolean;
  placed: boolean;
  busy: boolean;
}

/** Le format figure-t-il dans le menu ? */
export function formatShown(f: ExportFormat, x: ExportFacts): boolean {
  if (f === 'engrave-svg' || f === 'engrave-dxf') return x.engraved;
  if (f === 'step-zip') return x.tiles > 1;
  if (f === 'situation-png') return x.photo;
  return true;
}

/** Le format peut-il être exporté maintenant ? */
export function formatEnabled(f: ExportFormat, x: ExportFacts): boolean {
  if (!formatShown(f, x)) return false;
  switch (f) {
    case 'step':
    case 'step-zip':
      return !x.stepBlocked;
    case 'png':
      return !x.blocked && x.frame;
    case 'situation-png':
      return x.placed && x.frame && !x.busy;
    default:
      return !x.blocked;
  }
}

// ---- Contrôle avant export

/** Message du moteur, tel que le rapport le donne. */
export interface CheckIssue {
  code: string;
  severity: 'error' | 'warning' | 'info';
  count?: number;
}

/** Avertissements du plus grave au moins grave : d'abord ce qui abîme la
 *  pièce à la découpe (îlots qui tombent, solide percé), puis les nervures
 *  qui risquent de casser, puis le reste dans l'ordre du rapport. */
export const WARNING_RANK = [
  'holes.islands',
  'draft.pierce',
  'draft.collapse',
  'features.outside',
  'tiles.draft',
  'bridge.thin',
  'shape.bridge_thin',
  'layout.bridge_thin',
  'engraving.strokes_too_close',
] as const;

/** Ligne de contrôle en tête du menu Exporter : prêt à découper, des
 *  avertissements (l'export reste possible) ou des erreurs (bloqué).
 *  `top` : le message le plus grave, résumé dans la ligne ; `count` : le
 *  nombre de messages de ce niveau. Les informations ne comptent pas. */
export type Check<I extends CheckIssue = CheckIssue> =
  | { state: 'ready' }
  | { state: 'warnings'; count: number; top: I }
  | { state: 'errors'; count: number; top: I };

export function exportCheck<I extends CheckIssue>(issues: readonly I[]): Check<I> {
  const errors = issues.filter((i) => i.severity === 'error');
  if (errors.length) return { state: 'errors', count: errors.length, top: errors[0] };
  const warnings = issues.filter((i) => i.severity === 'warning');
  if (!warnings.length) return { state: 'ready' };
  const rank = (i: I) => {
    const r = (WARNING_RANK as readonly string[]).indexOf(i.code);
    return r < 0 ? WARNING_RANK.length : r;
  };
  // Tri stable : à rang égal, l'ordre du rapport.
  const top = warnings.map((i, k) => ({ i, k })).sort((a, b) => rank(a.i) - rank(b.i) || a.k - b.k)[0].i;
  return { state: 'warnings', count: warnings.length, top };
}

// ---- Réexport rapide (⌘E)

/** Touche pressée (sous-ensemble de `KeyboardEvent`). */
export interface KeyLike {
  key: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

/** Effet de `⌘E` (`Ctrl+E` hors macOS) : réexporter le dernier format s'il
 *  est exportable maintenant, sinon ouvrir le menu Exporter (premier export,
 *  format sans objet ou bloqué : le menu dit pourquoi). `null` : touche
 *  sans rapport, ou saisie dans un champ (⌘E n'y fait rien). */
export function quickExport(e: KeyLike, typing: boolean, last: ExportFormat | null, facts: ExportFacts): { kind: 'export'; format: ExportFormat } | { kind: 'menu' } | null {
  if (typing) return null;
  if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== 'e') return null;
  if (last && formatEnabled(last, facts)) return { kind: 'export', format: last };
  return { kind: 'menu' };
}

/** Le focus est-il dans un champ de saisie ? (`tagName` et `isContentEditable`
 *  de la cible de l'événement.) */
export function isTyping(el: { tagName?: string; isContentEditable?: boolean } | null | undefined): boolean {
  if (!el) return false;
  return el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || !!el.isContentEditable;
}

/** Dossier d'un chemin de fichier (bureau), séparateur gardé ; `null` sans dossier. */
export function dirOf(path: string): string | null {
  const i = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
  return i > 0 ? path.slice(0, i + 1) : null;
}
