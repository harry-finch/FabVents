// Saisie d'un champ numérique (`NumField`), sans Svelte : testée par
// `numinput.test.ts` (R-041).
//
// Règle : une valeur tapée au clavier part telle quelle vers le moteur, qui
// la signale si elle est hors de son domaine (code stable). Seuls les gestes
// de réglage (flèches, défilement du libellé) restent dans les bornes du
// champ. Deux cas ne peuvent pas partir et sont refusés dans le champ, avec
// un message, sans rien changer au projet :
// - un texte qui n'est pas un nombre ;
// - un entier hors du type du moteur (nombre négatif ou trop grand pour un
//   compte), ou une valeur hors bornes d'un champ « strict » (réglage que le
//   moteur ne voit pas, comme l'intensité de l'aperçu en situation).

/** Plus grand entier d'un compte (`u32` du moteur). */
export const MAX_COUNT = 4294967295;

/** Texte saisi → nombre. `null` : champ vide ; `NaN` : texte illisible.
 *  Virgule décimale en français, espaces ignorés, signe moins typographique
 *  (U+2212) accepté. */
export function parseNumber(raw: string, locale: string): number | null {
  const compact = raw.trim().replace(/\s/g, '').replace(/−/g, '-');
  const s = locale === 'fr' ? compact.replace(',', '.') : compact.replace(/,/g, '');
  if (s === '') return null;
  const n = Number(s);
  return Number.isFinite(n) ? n : NaN;
}

/** Arrondi à `dec` décimales (valeur affichée). */
export function roundTo(v: number, dec: number): number {
  const k = 10 ** dec;
  return Math.round(v * k) / k;
}

export type Entry =
  /** Champ vidé : on rétablit la valeur. */
  | { kind: 'empty' }
  /** À envoyer au moteur : `shown` (unités affichées, arrondie pour un compte). */
  | { kind: 'send'; shown: number }
  /** Refusée dans le champ. */
  | { kind: 'reject'; reason: 'unreadable' | 'count' | 'range'; shown: number | null };

/** Lecture d'une saisie validée (Entrée, sortie du champ).
 *  `count` : entier positif ou nul ; `strict` : bornes [min, max] en unités
 *  affichées d'un réglage que le moteur ne contrôle pas. */
export function readEntry(
  raw: string,
  opts: { locale: string; count?: boolean; strict?: [number, number] },
): Entry {
  const n = parseNumber(raw, opts.locale);
  if (n === null) return { kind: 'empty' };
  if (Number.isNaN(n)) return { kind: 'reject', reason: 'unreadable', shown: null };
  if (opts.count) {
    const r = Math.round(n);
    if (r < 0 || r > MAX_COUNT) return { kind: 'reject', reason: 'count', shown: r };
    return { kind: 'send', shown: r };
  }
  if (opts.strict && (n < opts.strict[0] || n > opts.strict[1])) return { kind: 'reject', reason: 'range', shown: n };
  return { kind: 'send', shown: n };
}

/** Geste de réglage (flèche, défilement) : `base` + `steps` pas, arrondi à
 *  l'affichage, puis borné à [min, max] (unités du modèle, via `toModel`). */
export function stepValue(
  base: number,
  steps: number,
  opts: { step: number; dec: number; min: number; max: number; toModel: (shown: number) => number },
): number {
  const m = opts.toModel(roundTo(base + steps * opts.step, opts.dec));
  return Math.min(opts.max, Math.max(opts.min, m));
}
