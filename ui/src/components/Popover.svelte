<script lang="ts">
  // Menu déroulant ancré à son déclencheur, en position fixe pour ne pas être
  // rogné par les panneaux qui défilent. S'ouvre vers le haut s'il manque de
  // place. Fermeture : clic extérieur, Échap, défilement, ou `close()`.
  // `side` (sélecteur illustré, R-046) : s'ouvre à côté du déclencheur
  // (à droite, sinon à gauche), aussi haut que la fenêtre le permet,
  // décalé vers le haut pour ne jamais en dépasser le bas ; au-delà, il
  // défile à l'intérieur.
  // `openSeq` (menu Exporter, ⌘E, R-047) : chaque nouvelle valeur ouvre le
  // menu et met le focus sur sa première ligne marquée `data-autofocus`
  // active (sinon son premier bouton actif).
  import { tick, untrack, type Snippet } from 'svelte';

  let {
    trigger,
    content,
    width = 320,
    label,
    side = false,
    openSeq = 0,
  }: {
    trigger: Snippet<[{ open: boolean; toggle: () => void }]>;
    content: Snippet<[{ close: () => void }]>;
    width?: number;
    label: string;
    side?: boolean;
    openSeq?: number;
  } = $props();

  /** Hauteur au plus d'un menu sous son déclencheur. */
  const MENU_MAX = 520;

  let open = $state(false);
  let root: HTMLDivElement;
  let panel = $state<HTMLDivElement>();
  let pos = $state({ top: 0, left: 0, maxHeight: 400 });

  async function place() {
    const r = root.getBoundingClientRect();
    const margin = 8;
    if (side) {
      const right = r.right + margin;
      const left = right + width <= window.innerWidth - margin ? right : Math.max(margin, r.left - margin - width);
      const maxHeight = window.innerHeight - 2 * margin;
      pos = { top: margin, left, maxHeight };
      await tick();
      const h = Math.min(panel?.offsetHeight ?? maxHeight, maxHeight);
      pos = { top: Math.max(margin, Math.min(r.top, window.innerHeight - margin - h)), left, maxHeight };
      return;
    }
    const below = window.innerHeight - r.bottom - margin;
    const above = r.top - margin;
    const left = Math.max(margin, Math.min(r.left, window.innerWidth - width - margin));
    await tick();
    const h = Math.min(panel?.scrollHeight ?? 400, MENU_MAX);
    if (below >= Math.min(h, 260) || below >= above) {
      pos = { top: r.bottom + 4, left, maxHeight: below - 4 };
    } else {
      const maxHeight = above - 4;
      pos = { top: Math.max(margin, r.top - 4 - Math.min(h, maxHeight)), left, maxHeight };
    }
  }

  async function toggle() {
    open = !open;
    if (open) await place();
  }

  const close = () => (open = false);

  // Ouverture demandée de l'extérieur (raccourci) : focus sur la première
  // ligne active, pour continuer au clavier.
  let seen = untrack(() => openSeq);
  $effect(() => {
    const n = openSeq;
    if (!n || n === seen) return;
    seen = n;
    untrack(async () => {
      if (!open) await toggle();
      await tick();
      const first = panel?.querySelector('[data-autofocus]:not(:disabled)') ?? panel?.querySelector('button:not(:disabled), a[href]');
      (first as HTMLElement | null)?.focus();
    });
  });

  function outside(e: PointerEvent) {
    const t = e.target as Node;
    if (open && !root.contains(t) && !panel?.contains(t)) close();
  }

  function key(e: KeyboardEvent) {
    if (open && e.key === 'Escape') {
      close();
      (root.querySelector('button') as HTMLButtonElement | null)?.focus();
    }
  }

  function scrolled(e: Event) {
    if (open && !panel?.contains(e.target as Node)) close();
  }
</script>

<svelte:window onpointerdown={outside} onkeydown={key} onresize={close} onscrollcapture={scrolled} />

<div class="pop" bind:this={root}>
  {@render trigger({ open, toggle })}
</div>
{#if open}
  <div
    class="panel"
    bind:this={panel}
    style:top={`${pos.top}px`}
    style:left={`${pos.left}px`}
    style:width={`${width}px`}
    style:max-height={`${side ? pos.maxHeight : Math.min(pos.maxHeight, MENU_MAX)}px`}
    role="dialog"
    aria-label={label}
  >
    {@render content({ close })}
  </div>
{/if}

<style>
  .pop {
    width: 100%;
  }

  .panel {
    position: fixed;
    z-index: 500;
    overflow: auto;
    background: var(--bg-elevated);
    border-radius: var(--radius-lg);
    box-shadow: var(--shadow-pop);
    padding: var(--s1);
  }
</style>
