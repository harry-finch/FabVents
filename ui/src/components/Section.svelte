<script lang="ts">
  // Section repliable d'un panneau : titre discret en petites capitales
  // (un `h2` pour les lecteurs d'écran),
  // numéro d'étape optionnel, actions à droite. L'état ouvert est mémorisé.
  // `collapsed` : section sans objet (Forme et Bords d'une plaque sans
  // perforation, Gravure sans calque) ; repliée d'office, rouvrable sans
  // que ce soit mémorisé, puis rendue à son état mémorisé quand `collapsed` redevient faux.
  import { ChevronRight } from '@lucide/svelte';
  import type { Snippet } from 'svelte';

  let {
    id,
    title,
    step,
    open: initiallyOpen = true,
    collapsed = false,
    actions,
    children,
  }: {
    id: string;
    title: string;
    step?: number;
    open?: boolean;
    collapsed?: boolean;
    actions?: Snippet;
    children: Snippet;
  } = $props();

  const key = () => `fabvents.section.${id}`;
  function initial(): boolean {
    try {
      const v = localStorage.getItem(key());
      return v == null ? initiallyOpen : v === '1';
    } catch {
      return initiallyOpen;
    }
  }
  let open = $state(initial());
  $effect(() => {
    open = collapsed ? false : initial();
  });

  function toggle() {
    open = !open;
    if (collapsed) return;
    try {
      localStorage.setItem(key(), open ? '1' : '0');
    } catch {
      /* ignoré */
    }
  }
</script>

<section class="section" class:open class:collapsed>
  <header>
    <!-- Vrai titre (niveau 2) pour les lecteurs d'écran, même apparence (R-042). -->
    <h2 class="heading">
      <button class="toggle" type="button" aria-expanded={open} onclick={toggle}>
        <ChevronRight size={14} class="chev" />
        {#if step}<span class="step">{step}</span>{/if}
        <span class="title">{title}</span>
      </button>
    </h2>
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </header>
  {#if open}
    <div class="body">{@render children()}</div>
  {/if}
</section>

<style>
  .section {
    border-bottom: 1px solid var(--divider);
  }

  header {
    display: flex;
    align-items: center;
    height: 34px;
    padding-right: var(--s2);
  }

  .heading {
    flex: 1;
    min-width: 0;
    height: 100%;
    margin: 0;
    font: inherit;
  }

  .toggle {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 6px;
    height: 100%;
    padding: 0 var(--s3);
    background: none;
    border: 0;
    text-align: left;
    color: var(--text-section);
  }

  .toggle:hover {
    color: var(--text-primary);
  }

  /* Le titre touche les bords du panneau (défilant) : contour intérieur,
     sinon rogné. */
  .toggle:focus-visible {
    outline-offset: -2px;
  }

  .toggle :global(.chev) {
    transition: transform 120ms;
    flex: none;
    color: var(--text-muted);
  }

  .collapsed .title,
  .collapsed .step {
    color: var(--text-muted);
  }

  .open .toggle :global(.chev) {
    transform: rotate(90deg);
  }

  .step {
    display: inline-grid;
    place-items: center;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 1px solid var(--border-strong);
    font-size: var(--fs-xs);
    line-height: 1;
    font-weight: 600;
    color: var(--text-secondary);
  }

  .title {
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }

  .actions {
    display: flex;
    gap: 2px;
  }

  .body {
    padding: 2px var(--s3) var(--s3);
    display: flex;
    flex-direction: column;
    gap: var(--s2);
  }
</style>
