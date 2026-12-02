<script lang="ts">
  // Premier lancement guidé (R-049) : trois bulles discrètes, l'une après
  // l'autre, ancrées sur le menu Fichier (galerie), les outils du canevas
  // (contrôleur) et le bouton Exporter. Non modales : rien n'est voilé, le
  // travail reste utilisable. « Suivant » passe à la bulle suivante, X ou
  // Échap ferment la visite ; fermée ou terminée, elle ne revient plus
  // d'elle-même (clé `fabvents.tour.v1`), l'aide la rejoue. Le focus va au
  // bouton « Suivant » et revient où il était à la fin. Logique pure dans
  // `lib/tour.ts`.
  import { onMount, tick } from 'svelte';
  import { X } from '@lucide/svelte';
  import { store } from '../lib/store.svelte';
  import { t } from '../lib/i18n.svelte';
  import { placeBubble, TOUR_ANCHOR, TOUR_STEPS } from '../lib/tour';

  /** Délai avant la première bulle au premier lancement (la plaque est dessinée). */
  const FIRST_DELAY = 1200;

  onMount(() => {
    if (!store.firstRun) return;
    const timer = setTimeout(() => {
      if (store.tour == null) store.startTour();
    }, FIRST_DELAY);
    return () => clearTimeout(timer);
  });

  // Une fenêtre modale (aide, galerie, atelier, préréglages) passe devant :
  // la bulle attend qu'elle soit fermée.
  const visible = $derived(store.tour != null && !store.help && !store.galleryOpen && !store.workshop && !store.presetsOpen);
  const step = $derived(store.tour == null ? null : TOUR_STEPS[store.tour]);
  const last = $derived(store.tour === TOUR_STEPS.length - 1);

  let el = $state<HTMLDivElement>();
  let next = $state<HTMLButtonElement>();
  let pos = $state({ top: -9999, left: -9999, arrow: 24, below: true });
  /** Élément focalisé avant la visite, rendu à la fin. */
  let before: HTMLElement | null = null;

  function anchor(): DOMRect | null {
    if (!step) return null;
    const a = document.querySelector(`[data-tour="${TOUR_ANCHOR[step]}"]`) ?? (step === 'controller' ? document.querySelector('[data-zone="toolbar"]') : null);
    return a ? a.getBoundingClientRect() : null;
  }

  function place() {
    if (!el) return;
    const r = anchor();
    const size = { w: el.offsetWidth, h: el.offsetHeight };
    const view = { w: window.innerWidth, h: window.innerHeight };
    pos = r
      ? placeBubble({ x: r.x, y: r.y, w: r.width, h: r.height }, size, view)
      : { top: 56, left: Math.round((view.w - size.w) / 2), arrow: size.w / 2, below: true };
  }

  // À chaque bulle : placement, puis focus sur « Suivant ».
  $effect(() => {
    if (!visible || !step) return;
    void step;
    if (!before) before = document.activeElement instanceof HTMLElement && document.activeElement !== document.body ? document.activeElement : null;
    void tick().then(() => {
      place();
      next?.focus({ preventScroll: true });
    });
  });

  function end() {
    store.endTour();
    const back = before;
    before = null;
    if (back && back.isConnected) back.focus({ preventScroll: true });
  }

  function advance() {
    if (last) end();
    else store.nextTour();
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      end();
    }
  }

  // Échap ferme aussi la visite quand le focus n'est nulle part (après un
  // clic sur le canevas vide, par exemple), sans gêner un champ ou un menu.
  function windowKey(e: KeyboardEvent) {
    if (!visible || e.key !== 'Escape') return;
    const a = document.activeElement;
    if (!a || a === document.body) end();
  }
</script>

<svelte:window onresize={place} onkeydown={windowKey} />

{#if visible && step}
  <div
    class="tour"
    class:above={!pos.below}
    bind:this={el}
    role="dialog"
    aria-labelledby="tour-title"
    aria-describedby="tour-body"
    data-tour-step={step}
    style:top={`${pos.top}px`}
    style:left={`${pos.left}px`}
    style:--arrow={`${pos.arrow}px`}
    tabindex="-1"
    onkeydown={keydown}
  >
    <div class="head">
      <p class="title" id="tour-title">{t(`tour.${step}.title`)}</p>
      <button class="btn quiet icon close" type="button" aria-label={t('tour.close')} onclick={end}><X size={14} /></button>
    </div>
    <p class="body" id="tour-body">{t(`tour.${step}.body`)}</p>
    <div class="foot">
      <span class="count tabular" aria-hidden="true">{t('tour.count', { i: (store.tour ?? 0) + 1, n: TOUR_STEPS.length })}</span>
      <button class="btn" type="button" bind:this={next} onclick={advance}>{last ? t('tour.done') : t('tour.next')}</button>
    </div>
  </div>
{/if}

<style>
  /* Bulle de premier lancement : panneau de menu (fond élevé, ombre), une
     pointe vers l'élément concerné, 280 px. */
  .tour {
    position: fixed;
    z-index: 450;
    width: 280px;
    padding: var(--s2) var(--s3) var(--s3);
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-pop);
    color: var(--text-primary);
  }

  .tour:focus {
    outline: none;
  }

  /* Pointe : carré tourné, mêmes fond et bord que la bulle. */
  .tour::before {
    content: '';
    position: absolute;
    top: -6px;
    left: calc(var(--arrow) - 5px);
    width: 10px;
    height: 10px;
    background: var(--bg-elevated);
    border-left: 1px solid var(--border-strong);
    border-top: 1px solid var(--border-strong);
    transform: rotate(45deg);
  }

  .tour.above::before {
    top: auto;
    bottom: -6px;
    transform: rotate(225deg);
  }

  @media (prefers-reduced-motion: no-preference) {
    .tour {
      animation: rise 160ms ease-out;
    }
  }

  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }

  .head {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  .title {
    flex: 1;
    margin: 0;
    font-size: var(--fs-md);
    font-weight: 600;
  }

  .close {
    width: 24px;
    height: 24px;
    margin-right: -6px;
  }

  .body {
    margin: 2px 0 var(--s3);
    font-size: var(--fs-sm);
    line-height: 1.45;
    color: var(--text-secondary);
  }

  .foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .count {
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
</style>
