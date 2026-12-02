// Inspecteur d'un contrôleur (R-048) : sections des seuls canaux actifs,
// ligne « Agir aussi sur » pour les autres, nom facultatif. Module pur (sans
// Svelte), testé par `controller.test.ts`.

import type { TabOff } from './tabs';

/** Canaux d'un contrôleur, dans l'ordre des onglets (touches 1, 2, 3, 6). */
export type ChannelId = 'size' | 'spacing' | 'angle' | 'morph';
export const CHANNEL_ORDER: readonly ChannelId[] = ['size', 'spacing', 'angle', 'morph'];

/** Ce qu'il faut d'un contrôleur : ses influences par canal. */
export type ChannelSet = Partial<Record<ChannelId, unknown>>;

/** Canaux où le contrôleur agit : une section chacun, dans l'ordre des
 *  onglets (y compris un canal devenu sans objet pour la disposition, pour
 *  qu'on puisse le retirer). */
export function activeChannels(c: ChannelSet): ChannelId[] {
  return CHANNEL_ORDER.filter((ch) => c[ch] != null);
}

/** Puce de la ligne « Agir aussi sur » : un canal où le contrôleur n'agit
 *  pas encore ; `off` : sans objet pour la disposition (puce atténuée, non
 *  activable, raison en infobulle), comme l'onglet du même canal. */
export interface ChannelChip {
  ch: ChannelId;
  off: TabOff | null;
}

export function addableChannels(c: ChannelSet, offOf: (ch: ChannelId) => TabOff | null): ChannelChip[] {
  return CHANNEL_ORDER.filter((ch) => c[ch] == null).map((ch) => ({ ch, off: offOf(ch) }));
}

/** Nom saisi, normalisé : espaces de bord retirés ; vide → absent (le
 *  contrôleur reprend son nom par défaut, « Point 1 »). */
export function normalizeName(text: string): string | undefined {
  const v = text.trim().replace(/\s+/g, ' ');
  return v ? v : undefined;
}

/** Nom affiché : celui donné par l'utilisateur, sinon type et numéro. */
export function controllerName(c: { id: number; name?: string }, typeName: string): string {
  return normalizeName(c.name ?? '') ?? `${typeName} ${c.id}`;
}

/** Canal à afficher après en avoir retiré un au contrôleur sélectionné :
 *  - le même onglet s'il ne s'agissait pas du canal affiché ;
 *  - sinon le premier canal où le contrôleur agit encore et qui a un sens
 *    pour la disposition (la sélection est gardée, l'annulation la
 *    retrouve) ;
 *  - null s'il n'en reste aucun (la sélection est quittée). */
export function tabAfterRemoval(shown: string, removed: ChannelId, rest: ChannelSet, offOf: (ch: ChannelId) => TabOff | null): string | null {
  if (shown !== removed) return shown;
  return activeChannels(rest).find((ch) => ch !== removed && offOf(ch) == null) ?? null;
}
