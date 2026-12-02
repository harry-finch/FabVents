<script lang="ts" generics="T extends string">
  // Groupe de boutons exclusifs (radio), compact. Une seule tabulation pour
  // le groupe ; les flèches déplacent le focus, Entrée ou Espace choisit
  // (`use:roving`).
  import { tip } from '../lib/tip';
  import { roving } from '../lib/roving';

  let {
    options,
    value,
    onchange,
    label,
  }: {
    options: { id: T; label: string; hint?: string }[];
    value: T;
    onchange: (v: T) => void;
    label: string;
  } = $props();
</script>

<div class="seg" role="radiogroup" aria-label={label} use:roving>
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

  button {
    flex: 1;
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
