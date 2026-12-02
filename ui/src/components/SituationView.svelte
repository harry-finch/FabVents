<script lang="ts">
  // Espace de travail « En situation » (R-032) : la photo, et la plaque
  // posée dessus en perspective par ses quatre coins, avec la matière et le
  // fond choisis dans le panneau de droite. Le motif suit le projet en direct.
  //
  // Souris : glisser un coin = le déplacer ; glisser la plaque = la déplacer
  // entière ; glisser le fond, bouton du milieu ou Espace + glisser =
  // déplacer la vue ; molette = zoom au curseur ; F = recadrer la photo.
  // Rendu : Canvas 2D (situation-render.ts) sur une copie réduite de la
  // photo, une image par trame au plus ; poignées et cadre par les jetons.
  import { untrack } from 'svelte';
  import { ImagePlus, LoaderCircle } from '@lucide/svelte';
  import { store } from '../lib/store.svelte';
  import { situation, TEXTURE_VIEW } from '../lib/situation.svelte';
  import { drawPhoto, renderSituation } from '../lib/situation-render';
  import { finishTexture, type Texture } from '../lib/materials';
  import { theme } from '../lib/theme.svelte';
  import { t } from '../lib/i18n.svelte';
  import type { Vec2 } from '../lib/types';

  const HANDLE = 6;
  const HIT = 9;
  const PAD = 24;

  type Drag =
    | { kind: 'corner'; i: number; dx: number; dy: number }
    | { kind: 'plate'; start: Vec2; corners: Vec2[] }
    | { kind: 'pan'; x: number; y: number; ox: number; oy: number };

  let host = $state<HTMLDivElement>();
  let canvas = $state<HTMLCanvasElement>();
  let size = $state({ w: 0, h: 0 });
  /** Vue : px CSS = `s` × px de photo + (`ox`, `oy`). */
  let view = $state({ s: 1, ox: 0, oy: 0 });
  let touched = false;
  let hover = $state<number | 'plate' | null>(null);
  let active = $state<Drag['kind'] | null>(null);
  let drag: Drag | null = null;
  let lastFit = -1;
  const layer = document.createElement('canvas');
  const glow = document.createElement('canvas');
  /** Photo dessinée à l'échelle de la vue : refaite seulement quand la vue,
   *  la taille ou la photo changent (pas quand on glisse un coin). */
  const back = document.createElement('canvas');
  let backKey = '';
  let backPhoto: HTMLCanvasElement | null = null;

  const photo = $derived(situation.photo);

  function fit() {
    const p = situation.photo;
    if (!p || size.w === 0) return;
    const s = Math.max(1e-4, Math.min((size.w - 2 * PAD) / p.width, (size.h - 2 * PAD) / p.height));
    view = { s, ox: (size.w - p.width * s) / 2, oy: (size.h - p.height * s) / 2 };
    touched = false;
  }

  $effect(() => {
    if (!host) return;
    const ro = new ResizeObserver(([e]) => {
      size = { w: e.contentRect.width, h: e.contentRect.height };
      if (!touched) untrack(fit);
    });
    ro.observe(host);
    return () => ro.disconnect();
  });

  // Nouvelle photo, ou recadrage demandé (F).
  $effect(() => {
    const seq = situation.fitSeq;
    if (size.w > 0 && situation.photo && seq !== lastFit) {
      lastFit = seq;
      untrack(fit);
    }
  });

  const toScreen = (p: Vec2) => ({ x: view.ox + p.x * view.s, y: view.oy + p.y * view.s });
  const toPhoto = (x: number, y: number): Vec2 => ({ x: (x - view.ox) / view.s, y: (y - view.oy) / view.s });

  // ---- Couleurs (jetons du thème)

  let colors: Record<string, string> = {};
  const TOKENS = ['canvas-bg', 'ctrl', 'ctrl-edge', 'ctrl-active', 'canvas-alert'];
  function readColors() {
    const cs = getComputedStyle(document.documentElement);
    colors = Object.fromEntries(TOKENS.map((k) => [k, cs.getPropertyValue(`--${k}`).trim()]));
  }

  // ---- Texture de la matière (repère de la plaque), recalculée seulement
  // quand l'aspect ou les dimensions de la plaque changent.

  let tex: { key: string; texture: Texture } | null = null;
  function textureFor(finish: string, extent: Vec2): Texture | null {
    if (finish === 'color') return null;
    const key = `${finish}:${extent.x}:${extent.y}`;
    if (tex?.key !== key) tex = { key, texture: finishTexture(finish as Exclude<typeof situation.look.finish, 'color'>, extent, TEXTURE_VIEW) };
    return tex.texture;
  }

  // ---- Dessin : une image par trame au plus.

  let raf = 0;
  let pending: (() => void) | null = null;

  $effect(() => {
    void theme.applied;
    readColors();
    const p = situation.photo;
    const corners = situation.corners;
    const look = { ...situation.look };
    const frame = store.frame;
    const extent = store.project ? store.plateExtent() : { x: 1, y: 1 };
    const v = { ...view };
    const sz = { ...size };
    const hv = hover;
    const act = active;
    pending = () => paint(p, corners, look, frame, extent, v, sz, hv, act);
    if (!raf) raf = requestAnimationFrame(() => {
      raf = 0;
      pending?.();
    });
  });

  function paint(
    p: typeof situation.photo,
    corners: Vec2[] | null,
    look: typeof situation.look,
    frame: typeof store.frame,
    extent: Vec2,
    v: { s: number; ox: number; oy: number },
    sz: { w: number; h: number },
    hv: number | 'plate' | null,
    act: Drag['kind'] | null,
  ) {
    if (!canvas) return;
    const dpr = window.devicePixelRatio || 1;
    const W = Math.max(1, Math.round(sz.w * dpr));
    const H = Math.max(1, Math.round(sz.h * dpr));
    if (canvas.width !== W || canvas.height !== H) {
      canvas.width = W;
      canvas.height = H;
    }
    const ctx = canvas.getContext('2d')!;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.fillStyle = colors['canvas-bg'];
    ctx.fillRect(0, 0, W, H);
    if (!p || !corners) return;

    const pv = { s: v.s * dpr, ox: v.ox * dpr, oy: v.oy * dpr };
    const key = `${p.name}:${p.width}:${p.height}:${W}:${H}:${pv.s}:${pv.ox}:${pv.oy}:${colors['canvas-bg']}`;
    if (key !== backKey || p.view !== backPhoto) {
      back.width = W;
      back.height = H;
      const b = back.getContext('2d')!;
      b.fillStyle = colors['canvas-bg'];
      b.fillRect(0, 0, W, H);
      drawPhoto(b, pv, p.view, p.width, p.height);
      backKey = key;
      backPhoto = p.view;
    }
    ctx.drawImage(back, 0, 0);
    const ok = renderSituation(
      ctx,
      W,
      H,
      pv,
      {
        corners,
        extent,
        frame,
        texture: textureFor(look.finish, extent),
        color: look.color,
        background: look.background,
        backColor: look.backColor,
        lightColor: look.lightColor,
        intensity: look.intensity,
        grid: 16,
      },
      layer,
      glow,
    );

    // Cadre de la plaque (pointillés lisibles sur toute photo) et poignées.
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const q = corners.map((c) => ({ x: v.ox + c.x * v.s, y: v.oy + c.y * v.s }));
    ctx.beginPath();
    q.forEach((s, i) => (i ? ctx.lineTo(s.x, s.y) : ctx.moveTo(s.x, s.y)));
    ctx.closePath();
    if (ok) {
      ctx.setLineDash([5, 4]);
      ctx.lineWidth = 3;
      ctx.strokeStyle = colors['ctrl-edge'];
      ctx.globalAlpha = 0.5;
      ctx.stroke();
      ctx.globalAlpha = 1;
      ctx.lineWidth = 1;
      ctx.strokeStyle = hv === 'plate' || act === 'plate' ? colors['ctrl-active'] : colors['ctrl'];
      ctx.stroke();
      ctx.setLineDash([]);
    } else {
      ctx.lineWidth = 2;
      ctx.strokeStyle = colors['canvas-alert'];
      ctx.stroke();
    }
    q.forEach((s, i) => {
      const on = hv === i;
      ctx.beginPath();
      ctx.arc(s.x, s.y, on ? HANDLE + 1 : HANDLE, 0, Math.PI * 2);
      ctx.fillStyle = on ? colors['ctrl-active'] : colors['ctrl'];
      ctx.fill();
      ctx.lineWidth = 1.5;
      ctx.strokeStyle = colors['ctrl-edge'];
      ctx.stroke();
    });
  }

  // ---- Souris

  function local(e: MouseEvent) {
    const r = canvas!.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  }

  function inside(pt: Vec2, poly: Vec2[]) {
    let c = false;
    for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
      const a = poly[i];
      const b = poly[j];
      if (a.y > pt.y !== b.y > pt.y && pt.x < ((b.x - a.x) * (pt.y - a.y)) / (b.y - a.y) + a.x) c = !c;
    }
    return c;
  }

  function hitTest(sp: Vec2): number | 'plate' | null {
    const corners = situation.corners;
    if (!corners) return null;
    const q = corners.map(toScreen);
    let best = -1;
    let bd = HIT;
    q.forEach((s, i) => {
      const d = Math.hypot(s.x - sp.x, s.y - sp.y);
      if (d <= bd) {
        bd = d;
        best = i;
      }
    });
    if (best >= 0) return best;
    return inside(sp, q) ? 'plate' : null;
  }

  function down(e: PointerEvent) {
    if (!situation.photo) return;
    canvas!.focus();
    const sp = local(e);
    const pan = e.button === 1 || (e.button === 0 && store.spacePan);
    if (e.button !== 0 && !pan) return;
    const h = pan ? null : hitTest(sp);
    const corners = situation.corners;
    if (typeof h === 'number' && corners) {
      const s = toScreen(corners[h]);
      drag = { kind: 'corner', i: h, dx: s.x - sp.x, dy: s.y - sp.y };
    } else if (h === 'plate' && corners) {
      drag = { kind: 'plate', start: toPhoto(sp.x, sp.y), corners: corners.map((c) => ({ ...c })) };
    } else {
      drag = { kind: 'pan', x: sp.x, y: sp.y, ox: view.ox, oy: view.oy };
    }
    active = drag.kind;
    canvas!.setPointerCapture(e.pointerId);
    e.preventDefault();
  }

  function move(e: PointerEvent) {
    const sp = local(e);
    if (!drag) {
      hover = store.spacePan ? null : hitTest(sp);
      return;
    }
    if (drag.kind === 'pan') {
      view = { s: view.s, ox: drag.ox + sp.x - drag.x, oy: drag.oy + sp.y - drag.y };
      touched = true;
    } else if (drag.kind === 'corner' && situation.corners) {
      const c = situation.corners.slice();
      c[drag.i] = toPhoto(sp.x + drag.dx, sp.y + drag.dy);
      situation.setCorners(c);
    } else if (drag.kind === 'plate') {
      const p = toPhoto(sp.x, sp.y);
      const dx = p.x - drag.start.x;
      const dy = p.y - drag.start.y;
      situation.setCorners(drag.corners.map((c) => ({ x: c.x + dx, y: c.y + dy })));
    }
  }

  function up(e: PointerEvent) {
    if (!drag) return;
    drag = null;
    active = null;
    if (canvas?.hasPointerCapture(e.pointerId)) canvas.releasePointerCapture(e.pointerId);
  }

  function wheel(e: WheelEvent) {
    if (!situation.photo) return;
    e.preventDefault();
    const sp = local(e);
    const dy = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaY;
    const p = situation.photo;
    const fitS = Math.min((size.w - 2 * PAD) / p.width, (size.h - 2 * PAD) / p.height);
    const s = Math.min(Math.max(view.s * Math.exp(-dy * 0.0015), fitS * 0.25), 8);
    view = { s, ox: sp.x - ((sp.x - view.ox) * s) / view.s, oy: sp.y - ((sp.y - view.oy) * s) / view.s };
    touched = true;
  }

  const cursor = $derived(
    active ? (active === 'pan' ? 'grabbing' : 'move') : store.spacePan ? 'grab' : hover != null ? 'move' : 'grab',
  );
  const errors = $derived(store.frame?.report.issues.filter((i) => i.severity === 'error') ?? []);
</script>

<div class="host" data-zone="canvas" bind:this={host}>
  <canvas
    bind:this={canvas}
    tabindex="-1"
    aria-label={t('situation.viewLabel')}
    style:cursor={photo ? cursor : 'default'}
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    onpointerleave={() => {
      if (!drag) hover = null;
    }}
    onwheel={wheel}
  ></canvas>
  {#if !photo}
    <div class="empty">
      {#if situation.busy}
        <LoaderCircle size={28} class="spin" />
        <p>{t('situation.reading')}</p>
      {:else}
        <ImagePlus size={28} />
        <p class="lead">{t('situation.emptyTitle')}</p>
        <p>{t('situation.emptyText')}</p>
        <button class="btn" type="button" onclick={() => situation.pick()}><ImagePlus size={14} />{t('situation.choose')}</button>
        <p class="small">{t('situation.dropHint')}</p>
      {/if}
    </div>
  {:else}
    {#if !situation.placed}
      <div class="banner" role="status">{t('situation.crossed')}</div>
    {:else if errors.length}
      <div class="banner" role="status">{t('canvas.notComputed')}</div>
    {/if}
    {#if situation.busy}
      <div class="busy" role="status"><LoaderCircle size={14} class="spin" />{t('situation.working')}</div>
    {/if}
    <div class="hint">{t('situation.hint')}</div>
  {/if}
</div>

<style>
  .host {
    position: relative;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    background: var(--canvas-bg);
  }

  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    display: block;
    outline: none;
    touch-action: none;
  }

  .empty {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: var(--s2);
    padding: var(--s4);
    color: var(--text-muted);
    text-align: center;
  }

  .empty p {
    margin: 0;
    max-width: 380px;
    font-size: var(--fs-md);
  }

  .empty .lead {
    color: var(--text-primary);
    font-size: var(--fs-lg);
    font-weight: 600;
  }

  .empty .small {
    font-size: var(--fs-sm);
  }

  .empty .btn {
    margin-top: var(--s2);
    color: var(--text-primary);
  }

  .banner {
    position: absolute;
    top: var(--s3);
    left: 50%;
    transform: translateX(-50%);
    max-width: calc(100% - 2 * var(--s3));
    padding: 5px 10px;
    border-radius: var(--radius);
    background: var(--danger-tint);
    border: 1px solid var(--danger);
    color: var(--danger-text);
    font-size: var(--fs-sm);
    pointer-events: none;
  }

  .busy {
    position: absolute;
    top: var(--s3);
    right: var(--s3);
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px;
    border-radius: var(--radius);
    background: var(--tooltip-bg);
    color: var(--tooltip-text);
    font-size: var(--fs-sm);
    pointer-events: none;
  }

  .hint {
    position: absolute;
    left: var(--s3);
    bottom: var(--s3);
    max-width: 60%;
    padding: 2px 6px;
    border-radius: var(--radius);
    background: var(--bg-panel);
    color: var(--text-muted);
    font-size: var(--fs-sm);
    pointer-events: none;
  }

  :global(.spin) {
    animation: spin 0.9s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    :global(.spin) {
      animation: none;
    }
  }
</style>
