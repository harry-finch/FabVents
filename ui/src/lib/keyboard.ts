// Navigation au clavier, sans DOM ni Svelte (R-042) : testée par
// `keyboard.test.ts`. Le DOM est dans `roving.ts` (groupes) et `zones.ts`
// (F6, lien d'évitement).

/** Groupe à une seule tabulation (« roving tabindex ») : élément focalisé
 *  après `key` depuis l'élément `i` d'un groupe de `n` éléments rangés en
 *  `cols` colonnes. `null` : touche sans effet dans le groupe.
 *  - ← → : précédent / suivant, en bouclant ;
 *  - ↑ ↓ : rangée précédente / suivante (sur une seule rangée : comme ← →) ;
 *  - Début / Fin : premier / dernier.
 *  Les éléments désactivés sont sautés ; une flèche qui sortirait de la
 *  grille laisse le focus en place. */
export function nextIndex(key: string, i: number, n: number, cols: number, disabled: (k: number) => boolean = () => false): number | null {
  if (n <= 0) return null;
  const row = cols >= n;
  const ring = (d: number) => {
    let j = i;
    for (let tries = 0; tries < n; tries++) {
      j = (j + d + n) % n;
      if (!disabled(j)) return j;
    }
    return i;
  };
  const column = (d: number) => {
    for (let j = i + d; j >= 0 && j < n; j += d) if (!disabled(j)) return j;
    return i;
  };
  const first = (from: number, d: number) => {
    for (let j = from; j >= 0 && j < n; j += d) if (!disabled(j)) return j;
    return i;
  };
  switch (key) {
    case 'ArrowRight':
      return ring(1);
    case 'ArrowLeft':
      return ring(-1);
    case 'ArrowDown':
      return row ? ring(1) : column(cols);
    case 'ArrowUp':
      return row ? ring(-1) : column(-cols);
    case 'Home':
      return first(0, 1);
    case 'End':
      return first(n - 1, -1);
    default:
      return null;
  }
}

/** Boîte d'un élément à l'écran (px). */
export type Box = { x: number; y: number; w: number; h: number };

/** Groupe à une seule tabulation dont les éléments ne forment pas une
 *  grille régulière (sélecteur illustré, R-046 : groupes de tailles
 *  différentes sur deux colonnes) : élément focalisé après `key` depuis
 *  l'élément `i`, d'après la place de chacun à l'écran (`boxes`, dans
 *  l'ordre de lecture). `null` : touche sans effet.
 *  - ← → : précédent / suivant dans l'ordre de lecture, en bouclant ;
 *  - ↑ ↓ : rangée au-dessus / au-dessous la plus proche, élément le plus
 *    proche horizontalement ; reste en place sur la première / dernière ;
 *  - Début / Fin : premier / dernier. Les éléments désactivés sont sautés. */
export function spatialIndex(key: string, i: number, boxes: readonly Box[], disabled: (k: number) => boolean = () => false): number | null {
  if (key !== 'ArrowUp' && key !== 'ArrowDown') return nextIndex(key, i, boxes.length, boxes.length, disabled);
  const cy = (b: Box) => b.y + b.h / 2;
  const cx = (b: Box) => b.x + b.w / 2;
  const me = boxes[i];
  const dir = key === 'ArrowDown' ? 1 : -1;
  const ahead = boxes.map((b, k) => ({ b, k })).filter(({ b, k }) => k !== i && !disabled(k) && (cy(b) - cy(me)) * dir > me.h / 2);
  if (!ahead.length) return i;
  const rowY = Math.min(...ahead.map(({ b }) => Math.abs(cy(b) - cy(me))));
  const row = ahead.filter(({ b }) => Math.abs(cy(b) - cy(me)) - rowY < me.h / 2);
  row.sort((a, b) => Math.abs(cx(a.b) - cx(me)) - Math.abs(cx(b.b) - cx(me)) || a.k - b.k);
  return row[0].k;
}

/** Zones parcourues par F6 / Maj + F6, dans l'ordre de l'écran. */
export const ZONES = ['appbar', 'pattern', 'toolbar', 'canvas', 'inspector'] as const;
export type Zone = (typeof ZONES)[number];

/** Zone suivante (ou précédente) de `order` (zones présentes, dans l'ordre).
 *  Sans zone focalisée (au chargement, ou sur le lien d'évitement) : F6 va à
 *  `start` (l'espace de travail), Maj + F6 à la dernière zone (l'inspecteur). */
export function nextZone<Z extends string>(order: readonly Z[], current: Z | null, back: boolean, start?: Z): Z | null {
  const n = order.length;
  if (!n) return null;
  const i = current == null ? -1 : order.indexOf(current);
  if (i < 0) return back ? order[n - 1] : start && order.includes(start) ? start : order[0];
  return order[(i + (back ? -1 : 1) + n) % n];
}

/** Tab dans le canevas : élément suivant (ou précédent) de l'onglet affiché.
 *  Sans sélection : le premier (Maj : le dernier). `null` après le dernier
 *  (Maj : avant le premier) : le focus quitte le canevas. */
export function nextItem<T>(items: readonly T[], current: T | null, back: boolean, same: (a: T, b: T) => boolean): T | null {
  const n = items.length;
  if (!n) return null;
  const i = current == null ? -1 : items.findIndex((x) => same(x, current));
  if (i < 0) return back ? items[n - 1] : items[0];
  const j = i + (back ? -1 : 1);
  return j >= 0 && j < n ? items[j] : null;
}

/** Message à annoncer ; `key` l'identifie (code, champ, valeur) quand son
 *  texte peut changer sans qu'il change lui-même (valeur citée par un champ
 *  affiché ou non). */
export type Announced = { text: string; severity: 'error' | 'warning' | 'info'; key?: string };

/** Ce que les régions `aria-live` annoncent quand les messages du moteur
 *  passent de `before` (clés déjà annoncées) à `after` : seulement les
 *  messages nouveaux ; une erreur (motif non calculé) en `assertive`, le
 *  reste en `polite` ; `cleared` quand il n'en reste plus aucun. */
export function announcement(before: readonly string[], after: readonly Announced[]): { assertive: string; polite: string; cleared: boolean } {
  const known = new Set(before);
  const fresh = after.filter((m) => !known.has(m.key ?? m.text));
  return {
    assertive: fresh.filter((m) => m.severity === 'error').map((m) => m.text).join(' '),
    polite: fresh.filter((m) => m.severity !== 'error').map((m) => m.text).join(' '),
    cleared: before.length > 0 && after.length === 0,
  };
}
