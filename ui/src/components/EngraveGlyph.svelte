<script lang="ts">
  // Pictogramme d'un générateur de gravure (trait, couleur du texte), même
  // graisse que les icônes Lucide ; tracé d'après la formule du générateur.
  import type { GeneratorType } from '../lib/types';

  let { kind, size = 16 }: { kind: GeneratorType; size?: number } = $props();

  const C = 12;
  const f = (v: number) => Math.round(v * 100) / 100;

  /** Courbe polaire fermée r(θ) autour du centre. */
  function polar(r: (a: number) => number, steps = 144): string {
    let d = '';
    for (let i = 0; i <= steps; i++) {
      const a = (i / steps) * Math.PI * 2;
      const v = r(a);
      d += `${i ? 'L' : 'M'}${f(C + v * Math.cos(a))} ${f(C - v * Math.sin(a))}`;
    }
    return d + 'Z';
  }

  /** Courbe paramétrée ouverte. */
  function curve(p: (t: number) => [number, number], t0: number, t1: number, steps = 120): string {
    let d = '';
    for (let i = 0; i <= steps; i++) {
      const [x, y] = p(t0 + ((t1 - t0) * i) / steps);
      d += `${i ? 'L' : 'M'}${f(x)} ${f(y)}`;
    }
    return d;
  }

  const paths: Record<GeneratorType, string[]> = {
    waves: [6, 12, 18].map((y) => curve((t) => [t, y + 1.6 * Math.sin((t / 8) * Math.PI * 2)], 3, 21, 48)),
    rosette: [5, 9.5].map((r) => polar((a) => r + 0.9 * Math.sin(8 * a))),
    barleycorn: [1, -1].map((s) => polar((a) => 8 + s * 1.6 * Math.sin(8 * a))),
    moire: [6, 8].map((n) => polar((a) => 8.5 + 1.2 * Math.sin(n * a))),
    compass: [polar((a) => 3 + 7 * Math.abs(Math.cos(4 * a)) ** 3, 240), polar(() => 2.2)],
    sunburst: Array.from({ length: 12 }, (_, i) => {
      const a = (i / 12) * Math.PI * 2;
      return `M${f(C + 3 * Math.cos(a))} ${f(C - 3 * Math.sin(a))}L${f(C + 10 * Math.cos(a))} ${f(C - 10 * Math.sin(a))}`;
    }),
    spirals: [0, 1, 2].map((k) =>
      curve(
        (t) => {
          const r = 1 + (t / (Math.PI * 2)) * 4.5;
          const a = t + (k * Math.PI * 2) / 3;
          return [C + r * Math.cos(a), C - r * Math.sin(a)];
        },
        0,
        Math.PI * 4,
      ),
    ),
    spirograph: [
      curve(
        (t) => {
          // Hypotrochoïde 5 : 2, stylo à 0,8 × la roue, rayon extérieur 10.
          const R = 10 / (1 - 0.4 + 0.8 * 0.4);
          const r = R * 0.4;
          const d = 0.8 * r;
          return [C + (R - r) * Math.cos(t) + d * Math.cos(-t * 1.5), C - ((R - r) * Math.sin(t) + d * Math.sin(-t * 1.5))];
        },
        0,
        Math.PI * 4,
        240,
      ),
    ],
    hobnail: ['M3 9l6-6M3 15l12-12M3 21l18-18M9 21l12-12M15 21l6-6', 'M3 15l6 6M3 9l12 12M3 3l18 18M9 3l12 12M15 3l6 6'],
    // Quatre tuiles de Truchet : un cercle au coin commun, un arc à chaque coin.
    truchet: ['M17 12A5 5 0 1 1 7 12A5 5 0 1 1 17 12', 'M7 2A5 5 0 0 1 2 7M17 2A5 5 0 0 0 22 7M2 17A5 5 0 0 1 7 22M22 17A5 5 0 0 0 17 22'],
  };
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#each paths[kind] as d, i (i)}<path {d} />{/each}
</svg>
