// Menu Exporter et ⌘E (R-047) : état courant des formats (d'après le
// résultat du moteur et la mise en situation) et lancement d'un export.
// La logique est dans `export-check.ts` (pur, testé).

import { store } from './store.svelte';
import { situation } from './situation.svelte';
import { exportAs, exportPng } from './files';
import type { ExportFacts, ExportFormat } from './export-check';

/** Codes du moteur qui empêchent l'export STEP (voir `solid.rs`). */
export const STEP_BLOCKING = ['draft.collapse', 'draft.pierce', 'tiles.draft', 'features.outside'];

/** Ce qui rend chaque format exportable à l'instant. */
export function exportFacts(): ExportFacts {
  const issues = store.frame?.report.issues ?? [];
  const blocked = issues.some((i) => i.severity === 'error');
  const tiles = store.project?.fabrication.tiles ?? [1, 1];
  return {
    blocked,
    stepBlocked: blocked || issues.some((i) => STEP_BLOCKING.includes(i.code)),
    engraved: (store.frame?.report.engraving?.metrics.strokes ?? 0) > 0,
    tiles: tiles[0] * tiles[1],
    frame: !!store.frame,
    photo: !!situation.photo,
    placed: !!situation.placed,
    busy: situation.busy,
  };
}

/** Lance l'export d'un format ; `quick` : réexport par ⌘E (sans fenêtre
 *  sur le bureau, dans le dossier du dernier export). */
export function runExport(format: ExportFormat, quick = false) {
  if (format === 'png') exportPng(quick);
  else if (format === 'situation-png') void situation.exportPng(quick);
  else void exportAs(format, quick);
}
