// Navigation au clavier, sans DOM ni Svelte : déplacement dans un groupe à
// une seule tabulation (`roving.ts`). Repris de FabVents (R-042), où le même
// module ordonne aussi les zones de F6 et le Tab dans le canevas.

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
