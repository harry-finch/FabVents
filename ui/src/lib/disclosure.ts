// Replis du panneau (« ▸ Variations », « ▸ Export STEP »… ; R-043) : mémoire
// par poste et résumés d'un réglage replié non neutre. Module pur, testé par
// `disclosure.test.ts`.
//
// Règle (skill fab-design-system, mise-en-page.md) : un réglage replié dont la
// valeur n'est pas neutre montre un résumé à côté de son libellé ; un réglage
// neutre replié ne montre rien.

/** Morceau de résumé : clé de traduction et ses paramètres. */
export interface SummaryPart {
  key: string;
  params?: Record<string, string | number>;
}

// ---- Mémoire par poste

/** Stockage minimal (localStorage, ou un double dans les tests). */
export interface KeyStore {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

export const disclosureKey = (id: string) => `fabvents.disclosure.${id}`;

/** État mémorisé d'un repli ; `dflt` s'il n'a jamais été ouvert ni fermé
 *  sur ce poste ou si le stockage est indisponible. */
export function readOpen(store: KeyStore | undefined, id: string, dflt: boolean): boolean {
  try {
    const v = store?.getItem(disclosureKey(id));
    return v == null ? dflt : v === '1';
  } catch {
    return dflt;
  }
}

/** Mémorise l'état d'un repli (stockage indisponible ou plein : ignoré). */
export function writeOpen(store: KeyStore | undefined, id: string, open: boolean): void {
  try {
    store?.setItem(disclosureKey(id), open ? '1' : '0');
  } catch {
    /* ignoré */
  }
}

// ---- Résumés

/** Variations de la grille : alternance (damier, rangées, colonnes) puis
 *  ondulation. Aucune : résumé vide. */
export function variationsSummary(l: { alternate?: { mode: string } | null; wave?: { axis: string } | null }): SummaryPart[] {
  const out: SummaryPart[] = [];
  if (l.alternate) out.push({ key: `summary.alternate.${l.alternate.mode}` });
  if (l.wave) out.push({ key: `summary.wave.${l.wave.axis}` });
  return out;
}

/** Mode de pas : rien en pas libre, sinon le mode. */
export function pitchModeSummary(link: { mode: string } | null | undefined): SummaryPart[] {
  return link && link.mode !== 'free' ? [{ key: `summary.pitch.${link.mode}` }] : [];
}

/** Le mode de pas est-il neutre (libre ou sans objet) ? Non neutre, son
 *  repli reste ouvert : les champs de pas changent de sens (facteur, écart). */
export const pitchModeNeutral = (link: { mode: string } | null | undefined) => !link || link.mode === 'free';

/** Export STEP : dépouille non nulle, découpage en plusieurs dalles. */
export function stepSummary(fab: { draft?: number | null; tiles?: readonly [number, number] | null }): SummaryPart[] {
  const out: SummaryPart[] = [];
  const draft = fab.draft ?? 0;
  if (draft !== 0) out.push({ key: 'summary.draft', params: { angle: draft } });
  const [x, y] = fab.tiles ?? [1, 1];
  if (x !== 1 || y !== 1) out.push({ key: 'summary.tiles', params: { x, y } });
  return out;
}

/** Zone perforée : rien pour toute la plaque, sinon sa forme. */
export function zoneSummary(zone: { type: string } | null | undefined): SummaryPart[] {
  return zone && zone.type !== 'plate' ? [{ key: `summary.zone.${zone.type}` }] : [];
}

/** Dispersion de la forme : les écarts non nuls (taille, angle, position). */
export function scatterSummary(s: { size: number; angle: number; position: number } | null | undefined): SummaryPart[] {
  if (!s) return [];
  return (['size', 'angle', 'position'] as const).filter((k) => s[k] !== 0).map((k) => ({ key: `summary.scatter.${k}` }));
}

/** Avancé (grille et dispositions centrées) : décalage, torsion. */
export function advancedSummary(l: { offset_x?: number; offset_y?: number; row_twist?: number; col_twist?: number }): SummaryPart[] {
  const out: SummaryPart[] = [];
  if ((l.offset_x ?? 0) !== 0 || (l.offset_y ?? 0) !== 0) out.push({ key: 'summary.offset' });
  if ((l.row_twist ?? 0) !== 0 || (l.col_twist ?? 0) !== 0) out.push({ key: 'summary.twist' });
  return out;
}

/** Forme cible : la grille des formes cibles n'est montrée que si le canal
 *  Forme est piloté par un contrôleur ou si une cible est déjà choisie ;
 *  sinon une ligne « Morphing » renvoie à l'onglet Morphing du canevas. */
export const showTargets = (target: string | null | undefined, driven: boolean) => driven || (target != null && target !== 'none');

/** Résumé affiché : morceaux traduits, séparés par une virgule. */
export function joinSummary(parts: readonly SummaryPart[], tr: (key: string, params?: Record<string, string | number>) => string): string {
  return parts.map((p) => tr(p.key, p.params)).join(', ');
}
