<script lang="ts">
  // Ligne de divulgation discrète (« ▸ Avancé ») ; l'état est mémorisé par
  // poste (`<app>.disclosure.<id>`).
  // `summary` : résumé de la valeur quand elle n'est pas neutre, montré
  // replié à côté du libellé (« ▸ Variations : damier, ondulation »). Un
  // réglage neutre replié ne montre rien.
  // `force` : réglage non neutre qui s'ouvre d'office ; refermable sans que
  // ce soit mémorisé. Quand `force` redevient faux, le repli reste tel quel
  // (le focus ne disparaît pas sous la main).
  import { ChevronRight } from '@lucide/svelte';
  import { untrack, type Snippet } from 'svelte';
  import { storageKey } from '../lib/app';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';

  let {
    id,
    label,
    summary = '',
    hint,
    open: initiallyOpen = false,
    force = false,
    children,
  }: {
    id: string;
    label: string;
    summary?: string;
    hint?: string;
    open?: boolean;
    force?: boolean;
    children: Snippet;
  } = $props();

  const key = () => storageKey(`disclosure.${id}`);
  function initial(): boolean {
    try {
      const v = localStorage.getItem(key());
      return v == null ? initiallyOpen : v === '1';
    } catch {
      return initiallyOpen;
    }
  }
  let open = $state(untrack(() => force) || initial());
  $effect(() => {
    if (force) open = true;
  });

  function toggle() {
    open = !open;
    if (force) return;
    try {
      localStorage.setItem(key(), open ? '1' : '0');
    } catch {
      /* ignoré */
    }
  }
</script>

<button class="disc" class:open type="button" aria-expanded={open} use:tip={hint} onclick={toggle}>
  <ChevronRight size={13} class="chev" />
  <span class="label">{label}</span>
  {#if !open && summary}<span class="summary">{t('common.summarySep')}{summary}</span>{/if}
</button>
{#if open}
  <div class="body">{@render children()}</div>
{/if}

<style>
  .disc {
    display: flex;
    align-items: center;
    gap: 4px;
    max-width: 100%;
    height: 24px;
    padding: 0;
    background: none;
    border: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    text-align: left;
  }

  .disc:hover {
    color: var(--text-primary);
  }

  .disc :global(.chev) {
    flex: none;
    transition: transform 120ms;
  }

  .open :global(.chev) {
    transform: rotate(90deg);
  }

  .label {
    flex: none;
  }

  /* Résumé d'un réglage non neutre : lisible (secondary), tronqué au besoin. */
  .summary {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    margin-left: -4px;
    color: var(--text-secondary);
  }

  .body {
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }
</style>
