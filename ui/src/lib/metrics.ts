// Mesures du motif (R-045) : quelles lignes montrer selon la disposition, et
// l'état de la nervure mini repris dans la barre d'état. Module pur (sans
// Svelte), testé par `metrics.test.ts`. Aucun nouveau calcul : on lit les
// mesures du moteur (`Metrics`).

/** Ligne de taille des mesures :
 *  - `size` : taille des perforations (forme posée par la disposition) ;
 *  - `slot` : largeur des fentes (Truchet : la taille mesurée de chaque
 *    fente est sa largeur, canal Taille compris) ;
 *  - null : pas de ligne. Pour les dispositions qui dessinent elles-mêmes
 *    leurs perforations (cellules de Voronoï et du maillage, labyrinthe de
 *    Turing, nervures, rubans des lignes fluides), la « taille » mesurée est
 *    le diamètre d'un disque de même aire : 3,6 à 79 mm pour un labyrinthe,
 *    ce qui ne dit rien d'utile. La grandeur qui compte y est la nervure,
 *    déjà dans les mesures (« Nervure mini »). */
export type SizeRow = 'size' | 'slot' | null;

export function sizeRow(mode: string): SizeRow {
  if (mode === 'truchet') return 'slot';
  if (mode === 'voronoi' || mode === 'mesh' || mode === 'turing' || mode === 'veins' || mode === 'flow') return null;
  return 'size';
}

/** Mesures utiles à la barre d'état (sous-ensemble de `Metrics`). */
export interface BridgeFacts {
  holes: number;
  bridge_min: number | null;
  bridge_search: number;
  overlaps: number;
}

/** État de la nervure mini :
 *  - `none` : aucune perforation, pas de nervure ;
 *  - `overlap` : des perforations se touchent (avertissement) ;
 *  - `thin` : nervure sous le minimum de fabrication (avertissement) ;
 *  - `far` : aucune paire plus proche que la distance explorée (« > 5 mm ») ;
 *  - `ok` : nervure mesurée, au moins égale au minimum. */
export type BridgeState = 'none' | 'overlap' | 'thin' | 'far' | 'ok';

export function bridgeState(m: BridgeFacts, minBridge: number): BridgeState {
  if (m.holes === 0) return 'none';
  if (m.overlaps > 0) return 'overlap';
  if (m.bridge_min == null) return 'far';
  return m.bridge_min < minBridge ? 'thin' : 'ok';
}

/** La nervure demande l'attention (couleur et icône d'avertissement). */
export const bridgeWarns = (s: BridgeState) => s === 'thin' || s === 'overlap';
