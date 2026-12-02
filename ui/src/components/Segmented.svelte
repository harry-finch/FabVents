<script lang="ts" generics="T extends string">
  // Groupe de boutons exclusifs (radio), compact. Navigation au clavier par flèches.
  import { tip } from '../lib/tip';

  let {
    options,
    value,
    onchange,
    label,
    grid = false,
  }: {
    options: { id: T; label: string; hint?: string }[];
    value: T;
    onchange: (v: T) => void;
    label: string;
    /** Deux colonnes (options aux libellés longs dans un panneau étroit ; avec un
     *  nombre impair d'options, la dernière prend toute la rangée). */
    grid?: boolean;
  } = $props();

  function key(e: KeyboardEvent, i: number) {
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const next = options[(i + d + options.length) % options.length];
    onchange(next.id);
    const group = (e.currentTarget as HTMLElement).parentElement;
    (group?.children[(i + d + options.length) % options.length] as HTMLElement | undefined)?.focus();
  }
</script>

<div class="seg" class:grid role="radiogroup" aria-label={label}>
  {#each options as o, i (o.id)}
    <button
      type="button"
      role="radio"
      aria-checked={o.id === value}
      tabindex={o.id === value ? 0 : -1}
      class:on={o.id === value}
      use:tip={o.hint}
      onclick={() => onchange(o.id)}
      onkeydown={(e) => key(e, i)}>{o.label}</button
    >
  {/each}
</div>

<style>
  .seg {
    display: flex;
    width: 100%;
    height: var(--control-h);
    padding: 1px;
    gap: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border-control);
    border-radius: var(--radius);
  }

  .seg.grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    height: auto;
  }

  /* Segments de 24 px de haut (cible minimale, WCAG 2.5.8). */
  .seg.grid button {
    height: calc(var(--control-h) - 4px);
  }

  /* Nombre impair d'options : la dernière occupe toute la rangée. */
  .seg.grid button:last-child:nth-child(odd) {
    grid-column: 1 / -1;
  }

  button {
    flex: 1 1 auto;
    min-width: 0;
    padding: 0 6px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    border: 0;
    border-radius: 3px;
    background: transparent;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    font-weight: 500;
  }

  button:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }

  button.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }
</style>
