<script lang="ts">
  // Section repliable d'un panneau : titre discret en petites capitales
  // (un `h2` pour les lecteurs d'écran),
  // numéro d'étape optionnel, actions à droite. L'état ouvert est mémorisé.
  // `collapsed` : section sans objet (Forme et Bords d'une plaque sans
  // perforation, Gravure sans calque) ; repliée d'office, rouvrable sans
  // que ce soit mémorisé, puis rendue à son état mémorisé quand `collapsed` redevient faux.
  // `reveal` : compteur ; chaque nouvelle valeur ouvre la section (et le
  // mémorise) et la fait défiler à l'écran dans son panneau (onglet Gravure
  // du canevas → section ⑥, R-044).
  // `flash` : en plus, la section est mise en évidence un instant et son
  // titre reçoit le focus (Messages, depuis « Voir les messages » du menu
  // Exporter, R-047).
  import { ChevronRight } from '@lucide/svelte';
  import { tick, untrack, type Snippet } from 'svelte';
  import { revealScroll } from '../lib/tabs';

  let {
    id,
    title,
    step,
    open: initiallyOpen = true,
    collapsed = false,
    reveal = 0,
    flash = false,
    actions,
    children,
  }: {
    id: string;
    title: string;
    step?: number;
    open?: boolean;
    collapsed?: boolean;
    reveal?: number;
    flash?: boolean;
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

  function remember(v: boolean) {
    try {
      localStorage.setItem(key(), v ? '1' : '0');
    } catch {
      /* ignoré */
    }
  }

  function toggle() {
    open = !open;
    if (!collapsed) remember(open);
  }

  // Ouverture demandée de l'extérieur : mémorisée même sans objet (la
  // section reste ouverte quand on y ajoute le premier élément).
  let el = $state<HTMLElement>();
  let lit = $state(false);
  let litTimer: ReturnType<typeof setTimeout> | undefined;
  let revealed = untrack(() => reveal);
  $effect(() => {
    const r = reveal;
    if (!r || r === revealed) return;
    revealed = r;
    untrack(() => {
      open = true;
      remember(true);
      tick().then(() => {
        scrollIntoPanel();
        if (!flash) return;
        el?.querySelector<HTMLButtonElement>('.toggle')?.focus({ preventScroll: true });
        lit = false;
        clearTimeout(litTimer);
        requestAnimationFrame(() => {
          lit = true;
          litTimer = setTimeout(() => (lit = false), 1600);
        });
      });
    });
  });

  /** Fait défiler le premier ancêtre défilant pour montrer la section. */
  function scrollIntoPanel() {
    if (!el) return;
    let box = el.parentElement;
    while (box && !/(auto|scroll)/.test(getComputedStyle(box).overflowY)) box = box.parentElement;
    if (!box) return;
    const view = box.getBoundingClientRect();
    const r = el.getBoundingClientRect();
    const top = revealScroll(box.scrollTop, box.clientHeight, r.top - view.top, r.height);
    if (top == null) return;
    const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
    box.scrollTo({ top, behavior: still ? 'auto' : 'smooth' });
  }
</script>

<section class="section" class:open class:collapsed class:lit bind:this={el} data-section={id}>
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

  /* Mise en évidence passagère (`flash`) : fond de sélection et filet
     d'accent, qui s'effacent ; sans animation si le mouvement est réduit. */
  .section.lit {
    background: var(--bg-selected);
    box-shadow: inset 2px 0 0 var(--accent);
  }

  @media (prefers-reduced-motion: no-preference) {
    .section {
      transition:
        background 600ms ease-out,
        box-shadow 600ms ease-out;
    }

    .section.lit {
      transition: none;
    }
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
