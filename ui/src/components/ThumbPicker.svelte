<script lang="ts" generics="T extends string">
  // Sélecteur illustré (R-046) : déclencheur de panneau (pictogramme, nom,
  // chevron) qui ouvre, à côté de lui, les options groupées par famille sur
  // deux colonnes ; chaque carte montre la vignette calculée par le moteur,
  // le nom et une ligne de description. Clavier : une tabulation, flèches
  // (↑ ↓ vers la carte la plus proche), Entrée choisit, Échap ferme ; le
  // focus va à l'option courante à l'ouverture et revient au déclencheur.
  import type { Snippet } from 'svelte';
  import { Check, ChevronDown } from '@lucide/svelte';
  import Popover from './Popover.svelte';
  import { roving } from '../lib/roving';
  import type { PickerGroup } from '../lib/pickers';
  import type { Thumb } from '../lib/gallery.svelte';
  import { t } from '../lib/i18n.svelte';

  let {
    label,
    groups,
    groupLabel,
    current,
    name,
    desc,
    thumb,
    strokes = false,
    icon,
    triggerLabel,
    onopen,
    onpick,
  }: {
    /** Nom du sélecteur (panneau et liste). */
    label: string;
    groups: readonly PickerGroup<T>[];
    groupLabel: (id: string) => string;
    current: T | null;
    name: (x: T) => string;
    desc: (x: T) => string;
    /** Vignette : `undefined` en calcul, `null` si le calcul a échoué. */
    thumb: (x: T) => Thumb | null | undefined;
    /** Vignettes de traits (gravure) plutôt que de plaque. */
    strokes?: boolean;
    /** Pictogramme du déclencheur. */
    icon: Snippet<[T]>;
    triggerLabel?: string;
    onopen?: () => void;
    onpick: (x: T) => void;
  } = $props();

  const uid = `pick-${Math.random().toString(36).slice(2, 8)}`;
  let button = $state<HTMLButtonElement>();

  /** À l'ouverture : focus sur l'option courante (sinon la première). */
  function focusCurrent(node: HTMLElement) {
    onopen?.();
    const id = requestAnimationFrame(() => {
      const el = node.querySelector<HTMLElement>('[aria-selected="true"]') ?? node.querySelector<HTMLElement>('[role="option"]');
      el?.focus();
    });
    return { destroy: () => cancelAnimationFrame(id) };
  }

  function pick(x: T, close: () => void) {
    if (x !== current) onpick(x);
    close();
    button?.focus();
  }
</script>

<Popover {label} width={600} side>
  {#snippet trigger({ open, toggle })}
    <button bind:this={button} class="pick input" class:open type="button" onclick={toggle} aria-haspopup="listbox" aria-expanded={open} aria-label={triggerLabel}>
      {#if current}{@render icon(current)}{/if}
      <span class="name">{current ? name(current) : '—'}</span>
      <ChevronDown size={13} />
    </button>
  {/snippet}
  {#snippet content({ close })}
    <div class="list" role="listbox" aria-label={label} use:roving={{ items: '[role="option"]', spatial: true }} use:focusCurrent>
      {#each groups as g (g.id)}
        <div class="group" role="group" aria-labelledby="{uid}-{g.id}">
          <p class="gtitle" id="{uid}-{g.id}">{groupLabel(g.id)}</p>
          <div class="cards">
            {#each g.items as x (x)}
              {@const th = thumb(x)}
              <button type="button" class="card" class:selected={x === current} role="option" aria-selected={x === current} onclick={() => pick(x, close)}>
                <span class="thumb" class:strokes aria-hidden="true">
                  {#if th}
                    <svg viewBox="0 0 {th.width} {th.height}" preserveAspectRatio="xMidYMid meet"><path d={th.path} fill-rule="evenodd" /></svg>
                  {:else if th === null}
                    <span class="none" title={t('gallery.failed')}>—</span>
                  {:else}
                    <span class="wait"></span>
                  {/if}
                </span>
                <span class="txt">
                  <span class="nm">{name(x)}</span>
                  <span class="desc">{desc(x)}</span>
                </span>
                {#if x === current}<span class="check"><Check size={14} /></span>{/if}
              </button>
            {/each}
          </div>
        </div>
      {/each}
    </div>
  {/snippet}
</Popover>

<style>
  .pick {
    display: flex;
    align-items: center;
    gap: var(--s2);
    width: 100%;
    color: var(--text-primary);
    text-align: left;
  }

  .pick.open {
    border-color: var(--accent);
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .gtitle {
    margin: 8px 8px 4px;
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-section);
  }

  .group:first-child .gtitle {
    margin-top: 4px;
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 2px;
  }

  .card {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--s2);
    min-width: 0;
    padding: 5px 6px;
    background: none;
    border: 0;
    border-radius: var(--radius);
    color: inherit;
    text-align: left;
  }

  .card:hover {
    background: var(--bg-hover);
  }

  .card.selected {
    background: var(--bg-selected);
  }

  .card:hover .thumb {
    border-color: var(--border-strong);
  }

  .card.selected .thumb {
    border-color: var(--accent);
  }

  .thumb {
    flex: none;
    display: grid;
    place-items: center;
    width: 64px;
    height: 48px;
    padding: 2px;
    background: var(--canvas-bg);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    overflow: hidden;
  }

  .thumb svg {
    width: 100%;
    height: 100%;
  }

  .thumb path {
    fill: var(--plate-fill);
  }

  .thumb.strokes path {
    fill: none;
    stroke: var(--engrave-stroke);
    stroke-width: 0.9px;
    vector-effect: non-scaling-stroke;
    stroke-linejoin: round;
  }

  .wait {
    width: 100%;
    height: 100%;
    border-radius: 3px;
    background: var(--neutral-tint);
  }

  .none {
    color: var(--text-muted);
  }

  .txt {
    display: flex;
    flex-direction: column;
    gap: 1px;
    flex: 1;
    min-width: 0;
    padding-right: 14px;
  }

  .nm {
    color: var(--text-primary);
    font-weight: 500;
  }

  .desc {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    line-height: 1.35;
  }

  .check {
    position: absolute;
    top: 6px;
    right: 6px;
    display: grid;
    color: var(--accent-text);
  }
</style>
