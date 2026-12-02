<script lang="ts">
  // Ligne de propriété numérique : LIBELLÉ | VALEUR | UNITÉ.
  // - Saisie selon la langue (virgule décimale en français), validée à la
  //   sortie du champ ou sur Entrée, Échap annule.
  // - Une valeur tapée part telle quelle (R-041) : hors du domaine du
  //   moteur, c'est lui qui la signale (champ souligné, message qui cite la
  //   valeur tapée). `min` / `max` ne bornent que les gestes de réglage.
  //   Refusés dans le champ, avec un message, sans toucher au projet : un
  //   texte illisible, un compte négatif (entier positif du moteur), et,
  //   avec `strict`, une valeur hors bornes d'un réglage que le moteur ne
  //   voit pas (voir `lib/numinput.ts`).
  // - Flèches haut / bas : ± pas (Maj × 10, Alt ÷ 10), bornées.
  // - Glisser horizontalement sur le libellé fait défiler la valeur
  //   (Maj × 10, Alt ÷ 10), bornée, en une seule étape d'annulation.
  // Les longueurs sont reçues et rendues en mm ; l'affichage suit l'unité
  // choisie (une unité de plus de trois caractères, « mm/min », élargit sa
  // colonne). Le champ est souligné en rouge si le moteur signale une erreur
  // sur `field`.
  import { Info } from '@lucide/svelte';
  import { tip } from '../lib/tip';
  import { store } from '../lib/store.svelte';
  import { i18n, intlLocale, t } from '../lib/i18n.svelte';
  import { fromDisplayLength, lengthUnit, toDisplayLength } from '../lib/format';
  import { readEntry, stepValue } from '../lib/numinput';
  import { registerFieldText } from '../lib/field-text.svelte';
  import { issueText } from '../lib/issues';

  type Kind = 'length' | 'angle' | 'count' | 'percent' | 'plain';

  let {
    label,
    value,
    onchange,
    kind = 'length',
    step,
    min = -Infinity,
    max = Infinity,
    strict = false,
    decimals,
    unit,
    hint,
    field,
    disabled = false,
  }: {
    label: string;
    value: number;
    onchange: (v: number) => void;
    /** `count` : entier positif ou nul (`u32` du moteur). */
    kind?: Kind;
    /** Pas en unités affichées. */
    step?: number;
    /** Bornes des gestes de réglage (flèches, défilement), en unités du
     *  modèle (mm, degrés…). Une saisie au clavier n'est pas bornée. */
    min?: number;
    max?: number;
    /** Réglage que le moteur ne contrôle pas (aperçu en situation) : une
     *  saisie hors de [min, max] est refusée dans le champ, avec un message. */
    strict?: boolean;
    decimals?: number;
    unit?: string;
    hint?: string;
    field?: string;
    disabled?: boolean;
  } = $props();

  const uid = `nf-${Math.random().toString(36).slice(2, 9)}`;
  const isLen = $derived(kind === 'length');
  const inch = $derived(isLen && store.units === 'in');
  const shown = (v: number) => (isLen ? toDisplayLength(v, store.units) : kind === 'percent' ? v * 100 : v);
  const model = (v: number) => (isLen ? fromDisplayLength(v, store.units) : kind === 'percent' ? v / 100 : v);
  const dec = $derived(decimals ?? (kind === 'count' ? 0 : inch ? 3 : isLen ? 2 : 1));
  const dstep = $derived(step ?? (kind === 'count' ? 1 : inch ? 0.01 : isLen ? 0.1 : 1));
  const shownUnit = $derived(unit ?? (isLen ? lengthUnit(store.units) : kind === 'angle' ? '°' : kind === 'percent' ? '%' : ''));
  /** Erreur du moteur sur ce champ (message lu par les lecteurs d'écran). */
  const engineIssue = $derived(
    field ? store.frame?.report.issues.find((i) => i.severity === 'error' && i.field === field) : undefined,
  );

  const fmt = (v: number) =>
    new Intl.NumberFormat(intlLocale(), { maximumFractionDigits: dec, useGrouping: false }).format(v);
  /** Valeur et unité telles qu'affichées (« −20 mm », « 12° »). */
  const withUnit = (txt: string) => (!shownUnit ? txt : shownUnit === '°' ? `${txt}°` : `${txt} ${shownUnit}`);

  let text = $state('');
  let focused = $state(false);
  /** Saisie refusée dans le champ : texte gardé, message, rien d'envoyé.
   *  Oubliée quand la valeur change (annulation, autre geste). */
  let rejected = $state<{ text: string; message: string; base: number } | null>(null);
  $effect(() => {
    const v = value;
    if (rejected && !Object.is(rejected.base, v)) rejected = null;
    if (!focused && !rejected) text = Number.isFinite(v) ? fmt(shown(v)) : '';
  });
  const invalid = $derived(!!rejected || !!engineIssue);

  // Les messages du moteur sur ce champ citent la valeur affichée.
  $effect(() => {
    if (!field) return;
    return registerFieldText(field, () => (rejected ? '' : Number.isFinite(value) ? withUnit(fmt(shown(value))) : ''));
  });

  function commit() {
    const lo = shown(min);
    const hi = shown(max);
    const e = readEntry(text, {
      locale: i18n.locale,
      count: kind === 'count',
      strict: strict ? [Math.min(lo, hi), Math.max(lo, hi)] : undefined,
    });
    if (e.kind === 'empty') {
      rejected = null;
      text = fmt(shown(value));
      return;
    }
    if (e.kind === 'reject') {
      const typed = e.shown == null ? text.trim() : withUnit(fmt(e.shown));
      const message =
        e.reason === 'unreadable'
          ? t('input.unreadable', { text: typed })
          : e.reason === 'count'
            ? t('input.count', { value: typed })
            : t('input.range', { value: typed, min: withUnit(fmt(Math.min(lo, hi))), max: withUnit(fmt(Math.max(lo, hi))) });
      rejected = { text: e.reason === 'unreadable' ? text : fmt(e.shown!), message, base: value };
      text = rejected.text;
      return;
    }
    rejected = null;
    const m = model(e.shown);
    if (m !== value) onchange(m);
    text = fmt(e.shown);
  }

  function key(e: KeyboardEvent) {
    const el = e.currentTarget as HTMLInputElement;
    if (e.key === 'Enter') el.blur();
    if (e.key === 'Escape') {
      rejected = null;
      text = fmt(shown(value));
      el.blur();
    }
    if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      e.preventDefault();
      const typed = readEntry(text, { locale: i18n.locale });
      const base = typed.kind === 'send' ? typed.shown : shown(value);
      const k = e.shiftKey ? 10 : e.altKey ? 0.1 : 1;
      const next = stepValue(base, (e.key === 'ArrowUp' ? 1 : -1) * k, { step: dstep, dec, min, max, toModel: model });
      rejected = null;
      text = fmt(shown(next));
      onchange(next);
    }
  }

  // Défilement par le libellé.
  let scrub: { x: number; start: number; pointer: number } | null = null;
  function scrubStart(e: PointerEvent) {
    // Désactivé, ou dans un groupe désactivé (réglages d'une plaque sans perforation).
    if (disabled || e.button !== 0 || (e.currentTarget as HTMLElement).closest('fieldset:disabled')) return;
    scrub = { x: e.clientX, start: shown(value), pointer: e.pointerId };
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    store.begin();
    e.preventDefault();
  }
  function scrubMove(e: PointerEvent) {
    if (!scrub || e.pointerId !== scrub.pointer) return;
    const k = e.shiftKey ? 10 : e.altKey ? 0.1 : 1;
    const steps = Math.round((e.clientX - scrub.x) / 4);
    const next = stepValue(scrub.start, steps * k, { step: dstep, dec, min, max, toModel: model });
    rejected = null;
    if (next !== value) onchange(next);
  }
  function scrubEnd(e: PointerEvent) {
    if (!scrub || e.pointerId !== scrub.pointer) return;
    scrub = null;
    store.end();
  }
</script>

<div class="field" class:wide-unit={shownUnit.length > 3} class:disabled>
  <label
    class="label"
    for={uid}
    onpointerdown={scrubStart}
    onpointermove={scrubMove}
    onpointerup={scrubEnd}
    onpointercancel={scrubEnd}
  >
    <span class="ltext">{label}</span>
    {#if hint}
      <span class="hint" use:tip={hint} tabindex="-1"><Info size={11} /></span>
    {/if}
  </label>
  <input
    id={uid}
    aria-label={label}
    aria-invalid={invalid || undefined}
    aria-describedby={invalid ? `${uid}-msg` : undefined}
    class="input tabular"
    class:bad={invalid}
    inputmode="decimal"
    {disabled}
    bind:value={text}
    onfocus={(e) => {
      focused = true;
      (e.currentTarget as HTMLInputElement).select();
    }}
    onblur={() => {
      focused = false;
      commit();
    }}
    onkeydown={key}
  />
  <span class="unit">{shownUnit}</span>
  {#if rejected}
    <p class="msg" id={`${uid}-msg`} role="alert">{rejected.message}</p>
  {:else if engineIssue}
    <span class="sr-only" id={`${uid}-msg`}>{issueText(engineIssue)}</span>
  {/if}
</div>

<style>
  .field {
    display: grid;
    grid-template-columns: 100px minmax(0, 1fr) 30px;
    align-items: center;
    gap: var(--s2);
    min-height: var(--control-h);
  }

  /* Unité longue (« mm/min ») : la colonne s'élargit, le champ cède la place. */
  .field.wide-unit {
    grid-template-columns: 100px minmax(0, 1fr) max-content;
  }

  .label {
    display: flex;
    align-items: center;
    gap: 4px;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    cursor: ew-resize;
    user-select: none;
    touch-action: none;
    min-width: 0;
  }

  .ltext {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .label:hover .ltext {
    color: var(--text-primary);
  }

  .disabled .label {
    cursor: default;
    opacity: 0.5;
  }

  .hint {
    display: inline-flex;
    flex: none;
    color: var(--text-muted);
    cursor: help;
  }

  .hint:hover {
    color: var(--text-primary);
  }

  input {
    width: 100%;
    text-align: right;
  }

  input:disabled {
    opacity: 0.5;
  }

  .bad {
    border-color: var(--danger) !important;
  }

  .unit {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  /* Saisie refusée dans le champ (R-041) : sous la valeur, en texte d'erreur. */
  .msg {
    grid-column: 2 / -1;
    margin: 0;
    color: var(--danger-text);
    font-size: var(--fs-xs);
    line-height: 1.35;
  }
</style>
