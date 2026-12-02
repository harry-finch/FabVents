// Contrastes des jetons de couleur (WCAG 2.x), sans dépendance : lit les
// jetons des deux thèmes dans le texte de `app.css` et calcule les rapports
// de contraste. Sert au test `contrast.test.ts` (R-039) : texte ≥ 4,5:1,
// bords des contrôles ≥ 3:1 (WCAG 1.4.11), dans les deux thèmes.

export type Rgba = { r: number; g: number; b: number; a: number };
export type Theme = 'dark' | 'light';
export type Tokens = Record<string, string>;

/** Corps du premier bloc `selector { … }` du texte CSS (sans imbrication). */
function block(css: string, selector: string): string {
  const i = css.indexOf(`${selector} {`);
  if (i < 0) throw new Error(`bloc introuvable : ${selector}`);
  const start = css.indexOf('{', i) + 1;
  const end = css.indexOf('}', start);
  return css.slice(start, end);
}

function declarations(body: string): Tokens {
  const out: Tokens = {};
  const clean = body.replace(/\/\*[\s\S]*?\*\//g, '');
  for (const m of clean.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) out[m[1]] = m[2].trim();
  return out;
}

/** Jetons des deux thèmes : le thème clair reprend les jetons sombres qu'il
 *  ne redéfinit pas (comme la cascade de `:root[data-theme='light']`). */
export function parseTokens(css: string): Record<Theme, Tokens> {
  const dark = declarations(block(css, ':root'));
  const light = { ...dark, ...declarations(block(css, ":root[data-theme='light']")) };
  return { dark, light };
}

/** Couleur `#rgb`, `#rrggbb` ou `rgb(r g b / a)` ; `var(--x)` est résolu dans `tokens`. */
export function parseColor(value: string, tokens: Tokens = {}): Rgba {
  const v = value.trim();
  const ref = /^var\((--[\w-]+)\)$/.exec(v);
  if (ref) {
    const t = tokens[ref[1]];
    if (t == null) throw new Error(`jeton inconnu : ${ref[1]}`);
    return parseColor(t, tokens);
  }
  let m = /^#([0-9a-f]{3})$/i.exec(v);
  if (m) {
    const [r, g, b] = [...m[1]].map((c) => parseInt(c + c, 16));
    return { r, g, b, a: 1 };
  }
  m = /^#([0-9a-f]{6})$/i.exec(v);
  if (m) {
    const n = parseInt(m[1], 16);
    return { r: (n >> 16) & 255, g: (n >> 8) & 255, b: n & 255, a: 1 };
  }
  m = /^rgba?\(\s*([\d.]+)[\s,]+([\d.]+)[\s,]+([\d.]+)\s*(?:[/,]\s*([\d.]+)(%?))?\s*\)$/i.exec(v);
  if (m) {
    const a = m[4] == null ? 1 : Number(m[4]) / (m[5] ? 100 : 1);
    return { r: Number(m[1]), g: Number(m[2]), b: Number(m[3]), a };
  }
  throw new Error(`couleur illisible : ${value}`);
}

/** Couleur translucide posée sur un fond opaque. */
export function over(top: Rgba, bottom: Rgba): Rgba {
  const a = top.a;
  return { r: top.r * a + bottom.r * (1 - a), g: top.g * a + bottom.g * (1 - a), b: top.b * a + bottom.b * (1 - a), a: 1 };
}

/** Luminance relative (WCAG 2.x). */
export function luminance(c: Rgba): number {
  const lin = (u: number) => {
    const s = u / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
}

/** Rapport de contraste entre deux couleurs (le premier plan translucide est
 *  d'abord posé sur le fond). De 1 à 21. */
export function contrast(fg: Rgba, bg: Rgba): number {
  const f = fg.a < 1 ? over(fg, bg) : fg;
  const [hi, lo] = [luminance(f), luminance(bg)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/** Contraste de deux jetons d'un même thème. */
export function tokenContrast(tokens: Tokens, fg: string, bg: string): number {
  return contrast(parseColor(`var(${fg})`, tokens), parseColor(`var(${bg})`, tokens));
}

/** Exigences de R-039 : chaque paire (premier plan, fond) et son minimum. */
export const TEXT_TOKENS = ['--text-primary', '--text-secondary', '--text-muted', '--text-section'] as const;
export const TEXT_SURFACES = ['--bg-panel', '--bg-chrome', '--bg-control'] as const;
/** Fonds sur lesquels se pose un contrôle bordé (champ, sélecteur, rail). */
export const CONTROL_SURFACES = ['--bg-panel', '--bg-chrome', '--bg-control', '--bg-elevated', '--segment-track'] as const;

export type Requirement = { fg: string; bg: string; min: number };

export function requirements(): Requirement[] {
  const out: Requirement[] = [];
  for (const fg of TEXT_TOKENS) for (const bg of TEXT_SURFACES) out.push({ fg, bg, min: 4.5 });
  out.push({ fg: '--on-accent', bg: '--accent-strong', min: 4.5 });
  out.push({ fg: '--on-accent', bg: '--accent-strong-hover', min: 4.5 });
  for (const bg of CONTROL_SURFACES) {
    out.push({ fg: '--border-control', bg, min: 3 });
    out.push({ fg: '--border-control-hover', bg, min: 3 });
  }
  return out;
}

/** Paires sous leur minimum, dans un thème. */
export function failures(tokens: Tokens): (Requirement & { ratio: number })[] {
  return requirements()
    .map((r) => ({ ...r, ratio: tokenContrast(tokens, r.fg, r.bg) }))
    .filter((r) => r.ratio < r.min);
}
