<script lang="ts" generics="T extends string">
  // Groupe de boutons exclusifs (radio), compact. Une seule tabulation pour
  // le groupe ; les flèches (↑ ↓ aussi, en grille) déplacent le focus,
  // Entrée ou Espace choisit (R-042, `use:roving`).
  import { tip } from '../lib/tip';
  import { roving } from '../lib/roving';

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
</script>

<div class="seg" class:grid role="radiogroup" aria-label={label} use:roving>
  {#each options as o (o.id)}
    <button
      type="button"
      role="radio"
      aria-checked={o.id === value}
      class:on={o.id === value}
      use:tip={o.hint}
      onclick={() => onchange(o.id)}>{o.label}</button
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
