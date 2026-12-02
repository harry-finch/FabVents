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
