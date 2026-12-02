<script lang="ts">
  // Barre d'outils du canevas : outils (sélection, main, point, ligne,
  // courbe, image, bruit, règle), onglet affiché (canaux Taille, Espacement, Angle,
  // et tracés du Chemin), annuler / rétablir, zoom et cadrage.
  //
  // Barre étroite (canevas réduit par les panneaux, vers 1100 px de large) :
  // rien ne passe sous l'inspecteur. La barre se compacte par paliers selon
  // la place mesurée : 1. le zoom garde son pourcentage et le cadrage (−/+ :
  // molette) ; 2. image, bruit et règle passent dans un menu « Plus
  // d'outils » ; 3. les onglets deviennent un menu à l'onglet actif.
  // Raccourcis inchangés.
  //
  // Onglets (R-044) : toujours les sept, dans l'ordre des raccourcis 1 à 7 ;
  // un onglet sans objet pour la disposition reste à sa place, atténué et
  // non activable (`aria-disabled`), son infobulle dit pourquoi. Un point
  // discret signale un onglet qui a des éléments ; leur nombre et le
  // raccourci sont dans l'infobulle (un chiffre à côté du nom se lisait
  // comme le numéro de l'onglet).
  //
  // En situation (aperçu sur photo, R-032) : changer de photo, replacer la
  // plaque, annuler / rétablir (le motif reste réglable à gauche), cadrer.
  import { Check, ChevronDown, Ellipsis, Hand, Maximize, MousePointer2, Redo2, Slash, Undo2, ZoomIn, ZoomOut, Crosshair, Spline, Image, Ruler, WavesHorizontal, ImagePlus, RotateCcw } from '@lucide/svelte';
  import Popover from './Popover.svelte';
  import { store } from '../lib/store.svelte';
  import { labelled, t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';
  import { roving } from '../lib/roving';
  import { pct } from '../lib/format';
  import { pickImage } from '../lib/files';
  import { pitchLinked, type Tab, type Tool } from '../lib/types';
  import { TAB_KEYS, TAB_ORDER, tabTipText } from '../lib/tabs';
  import { situation } from '../lib/situation.svelte';

  const TOOLS: { id: Tool; icon: typeof Hand; key: string }[] = [
    { id: 'select', icon: MousePointer2, key: 'V' },
    { id: 'hand', icon: Hand, key: 'H' },
    { id: 'point', icon: Crosshair, key: 'P' },
    { id: 'line', icon: Slash, key: 'L' },
    { id: 'curve', icon: Spline, key: 'C' },
  ];

  // Zoom : 100 % = taille réelle à l'écran (96 px par pouce CSS).
  const zoomPct = $derived((store.view.scale / (96 / 25.4)) * 100);
  const name = (tab: Tab) => t(`channels.${store.tabName(tab)}`);
  const off = (tab: Tab) => store.tabOff(tab) != null;
  /** Canal gardé pour ses contrôleurs mais sans effet (Espacement quand le pas suit la taille). */
  const idle = (tab: Tab) => tab === 'spacing' && pitchLinked(store.p.layout);
  /** Infobulle : nom (raccourci), effet ou raison, nombre d'éléments. */
  const tabTip = (tab: Tab) => {
    const n = store.tabCount(tab);
    const body = store.tabOffText(tab) ?? (idle(tab) ? t('channels.spacingLinkedTab') : t(`channels.hint.${store.tabName(tab)}`));
    return tabTipText(name(tab), TAB_KEYS[tab], body, n ? store.countText(tab, n) : null);
  };
  /** Nom lu par un lecteur d'écran : nom, nombre d'éléments, raison. */
  const tabLabel = (tab: Tab) => {
    const n = store.tabCount(tab);
    return [name(tab), n ? store.countText(tab, n) : null, store.tabOffText(tab)].filter(Boolean).join(', ');
  };

  // Place mesurée : largeur de la barre, largeur naturelle des onglets
  // (copie invisible), du menu d'onglets. Le reste suit les dimensions du
  // design system : marges 2 × 8, six écarts de 8, deux séparateurs,
  // annuler / rétablir 62, outils 8 × 30 + 7 × 2 (6 × 30 + 5 × 2 avec le
  // menu), zoom 3 × 30 + 48 + 3 × 2 (48 + 30 + 2 réduit).
  let barW = $state(0);
  let tabsW = $state(0);
  const FIXED = 16 + 48 + 2 + 62;
  const W_TOOLS = 254;
  const W_TOOLS_SHORT = 190;
  const W_ZOOM = 144;
  const W_ZOOM_SHORT = 80;
  /** 0 : tout ; 1 : zoom réduit ; 2 : outils secondaires en menu ; 3 : onglets en menu aussi. */
  const level = $derived.by(() => {
    if (barW === 0) return 0;
    if (barW >= FIXED + W_TOOLS + W_ZOOM + tabsW) return 0;
    if (barW >= FIXED + W_TOOLS + W_ZOOM_SHORT + tabsW) return 1;
    if (barW >= FIXED + W_TOOLS_SHORT + W_ZOOM_SHORT + tabsW) return 2;
    return 3;
  });

</script>

<div class="bar" role="toolbar" aria-label={t('canvas.toolbar')} data-zone="toolbar" bind:clientWidth={barW}>
  {#if store.workspace === 'situation'}
  <div class="group">
    <button type="button" class="tool" aria-label={t('situation.choose')} disabled={situation.busy} use:tip={situation.photo ? t('situation.changeHint') : t('situation.choose')} onclick={() => situation.pick()}><ImagePlus size={16} /></button>
    <button type="button" class="tool" aria-label={t('situation.reset')} disabled={!situation.photo} use:tip={t('situation.resetHint')} onclick={() => situation.resetPlacement()}><RotateCcw size={16} /></button>
  </div>
  <span class="grow"></span>
  <div class="group">
    <button type="button" class="tool" disabled={!store.canUndo} aria-label={t('canvas.undo')} use:tip={`${t('canvas.undo')} (⌘Z)`} onclick={() => store.undo()}><Undo2 size={16} /></button>
    <button type="button" class="tool" disabled={!store.canRedo} aria-label={t('canvas.redo')} use:tip={`${t('canvas.redo')} (⇧⌘Z)`} onclick={() => store.redo()}><Redo2 size={16} /></button>
  </div>
  <span class="sep"></span>
  <div class="group">
    <button type="button" class="tool" disabled={!situation.photo} aria-label={t('situation.fit')} use:tip={`${t('situation.fit')} (F)`} onclick={() => situation.fitSeq++}><Maximize size={16} /></button>
  </div>
  {:else}
  <div class="group" role="radiogroup" aria-label={t('canvas.tool')} data-tour="tools" use:roving={{ items: 'button.tool' }}>
    {#each TOOLS as tl (tl.id)}
      {@const Icon = tl.icon}
      <button
        type="button"
        role="radio"
        class="tool"
        class:on={store.tool === tl.id}
        aria-checked={store.tool === tl.id}
        aria-label={t(`canvas.tools.${tl.id}`)}
        use:tip={`${t(`canvas.tools.${tl.id}`)} (${tl.key})\n${t(`canvas.toolHints.${tl.id}`)}`}
        onclick={() => (store.tool = tl.id)}><Icon size={16} /></button
      >
    {/each}
    {#if level < 2}
    <button
      type="button"
      class="tool"
      aria-label={t('canvas.tools.image')}
      disabled={!store.channel}
      use:tip={`${t('canvas.tools.image')} (I)\n${t('canvas.toolHints.image')}`}
      onclick={pickImage}><Image size={16} /></button
    >
    <button
      type="button"
      class="tool"
      aria-label={t('canvas.tools.noise')}
      disabled={!store.channel}
      use:tip={`${t('canvas.tools.noise')} (N)\n${t('canvas.toolHints.noise')}`}
      onclick={() => store.addNoise()}><WavesHorizontal size={16} /></button
    >
    <button
      type="button"
      role="radio"
      class="tool"
      class:on={store.tool === 'ruler'}
      aria-checked={store.tool === 'ruler'}
      aria-label={t('canvas.tools.ruler')}
      use:tip={`${t('canvas.tools.ruler')} (R)\n${t('canvas.toolHints.ruler')}`}
      onclick={() => (store.tool = 'ruler')}><Ruler size={16} /></button
    >
    {:else}
      <Popover label={t('canvas.moreTools')} width={220}>
        {#snippet trigger({ open, toggle })}
          <button
            type="button"
            class="tool"
            class:on={store.tool === 'ruler' || open}
            aria-label={t('canvas.moreTools')}
            aria-haspopup="menu"
            aria-expanded={open}
            use:tip={t('canvas.moreTools')}
            onclick={toggle}><Ellipsis size={16} /></button
          >
        {/snippet}
        {#snippet content({ close })}
          <div role="menu" aria-label={t('canvas.moreTools')}>
            <button type="button" role="menuitem" class="mrow" disabled={!store.channel} onclick={() => { close(); pickImage(); }}>
              <Image size={14} /><span class="mname">{t('canvas.tools.image')}</span><kbd>I</kbd>
            </button>
            <button type="button" role="menuitem" class="mrow" disabled={!store.channel} onclick={() => { close(); store.addNoise(); }}>
              <WavesHorizontal size={14} /><span class="mname">{t('canvas.tools.noise')}</span><kbd>N</kbd>
            </button>
            <button type="button" role="menuitemradio" aria-checked={store.tool === 'ruler'} class="mrow" class:selected={store.tool === 'ruler'} onclick={() => { close(); store.tool = 'ruler'; }}>
              <Ruler size={14} /><span class="mname">{t('canvas.tools.ruler')}</span><kbd>R</kbd>
            </button>
          </div>
        {/snippet}
      </Popover>
    {/if}
  </div>

  <span class="sep"></span>

  {#if level < 3}
  <div class="channels" role="tablist" aria-label={t('canvas.channel')} use:roving>
    {#each TAB_ORDER as tab (tab)}
      <button
        type="button"
        role="tab"
        data-tab={tab}
        aria-selected={store.tab === tab}
        aria-disabled={off(tab) || undefined}
        aria-label={tabLabel(tab)}
        class:on={store.tab === tab}
        class:inactive={idle(tab) || off(tab)}
        use:tip={tabTip(tab)}
        onclick={() => !off(tab) && store.setTab(tab)}
      >
        {name(tab)}
        {#if store.tabCount(tab)}<span class="dot" aria-hidden="true"></span>{/if}
      </button>
    {/each}
  </div>
  {:else}
  <div class="channels picker">
    <Popover label={t('canvas.channel')} width={240}>
      {#snippet trigger({ open, toggle })}
        <button
          type="button"
          class="on"
          class:inactive={idle(store.tab)}
          aria-haspopup="menu"
          aria-expanded={open}
          aria-label={labelled(t('canvas.channel'), tabLabel(store.tab))}
          use:tip={tabTip(store.tab)}
          onclick={toggle}
        >
          <span class="pname">{name(store.tab)}</span>
          {#if store.tabCount(store.tab)}<span class="dot tdot" aria-hidden="true"></span>{/if}
          <ChevronDown size={13} />
        </button>
      {/snippet}
      {#snippet content({ close })}
        <div role="menu" aria-label={t('canvas.channel')}>
          {#each TAB_ORDER as tab (tab)}
            <button
              type="button"
              role="menuitemradio"
              aria-checked={store.tab === tab}
              aria-disabled={off(tab) || undefined}
              aria-label={tabLabel(tab)}
              class="mrow"
              class:selected={store.tab === tab}
              class:inactive={idle(tab) || off(tab)}
              use:tip={tabTip(tab)}
              onclick={() => {
                if (off(tab)) return;
                close();
                store.setTab(tab);
              }}
            >
              <span class="mname">{name(tab)}{#if store.tabCount(tab)}<span class="dot" aria-hidden="true"></span>{/if}</span>
              <kbd>{TAB_KEYS[tab]}</kbd>
              <span class="mcheck">{#if store.tab === tab}<Check size={14} />{/if}</span>
            </button>
          {/each}
        </div>
      {/snippet}
    </Popover>
  </div>
  {/if}
  <!-- Largeur naturelle des onglets, pour choisir le palier. -->
  <div class="channels measure" aria-hidden="true" inert bind:offsetWidth={tabsW}>
    {#each TAB_ORDER as tab (tab)}
      <button type="button" tabindex="-1">
        {name(tab)}
        {#if store.tabCount(tab)}<span class="dot"></span>{/if}
      </button>
    {/each}
  </div>

  <span class="grow"></span>

  <div class="group">
    <button type="button" class="tool" disabled={!store.canUndo} aria-label={t('canvas.undo')} use:tip={`${t('canvas.undo')} (⌘Z)`} onclick={() => store.undo()}><Undo2 size={16} /></button>
    <button type="button" class="tool" disabled={!store.canRedo} aria-label={t('canvas.redo')} use:tip={`${t('canvas.redo')} (⇧⌘Z)`} onclick={() => store.redo()}><Redo2 size={16} /></button>
  </div>
  <span class="sep"></span>
  <div class="group">
    {#if level === 0}
      <button type="button" class="tool" aria-label={t('canvas.zoomOut')} use:tip={t('canvas.zoomOut')} onclick={() => store.zoomBy(1 / 1.25)}><ZoomOut size={16} /></button>
    {/if}
    <span class="zoom tabular" use:tip={t('canvas.zoomHint')}>{pct(zoomPct)}</span>
    {#if level === 0}
      <button type="button" class="tool" aria-label={t('canvas.zoomIn')} use:tip={t('canvas.zoomIn')} onclick={() => store.zoomBy(1.25)}><ZoomIn size={16} /></button>
    {/if}
    <button type="button" class="tool" aria-label={t('canvas.fit')} use:tip={`${t('canvas.fit')} (F)`} onclick={() => store.fit()}><Maximize size={16} /></button>
  </div>
  {/if}
</div>

<style>
  .bar {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--s2);
    height: 38px;
    padding: 0 var(--s2);
    background: var(--bg-panel);
    border-bottom: 1px solid var(--border);
    min-width: 0;
  }

  .group {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .tool {
    display: grid;
    place-items: center;
    width: 30px;
    height: 28px;
    border: 0;
    border-radius: var(--radius);
    background: transparent;
    color: var(--text-secondary);
  }

  .tool:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .tool.on {
    background: var(--bg-selected);
    color: var(--accent-text);
  }

  .tool:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .sep {
    width: 1px;
    height: 18px;
    background: var(--border-strong);
  }

  .grow {
    flex: 1;
  }

  /* Onglets compacts, actif souligné. Écart de 10 px : les sept onglets
     tiennent à 1440 px sans passer en menu (R-044). */
  .channels {
    display: flex;
    align-items: stretch;
    gap: 10px;
    height: 100%;
    padding-left: var(--s1);
  }

  .channels button {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 2px;
    border: 0;
    border-bottom: 2px solid transparent;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-md);
    font-weight: 500;
    white-space: nowrap;
  }

  .channels button:hover {
    color: var(--text-primary);
  }

  .channels button.on {
    color: var(--text-primary);
    border-bottom-color: var(--accent);
  }

  /* Canal sans effet (Espacement quand le pas suit la taille) : gardé
     pour ses contrôleurs, atténué. Onglet sans objet pour la disposition
     (`aria-disabled`) : même teinte, à sa place, pas de survol. */
  .channels button.inactive,
  .channels button.inactive.on {
    color: var(--text-disabled);
  }

  .channels button[aria-disabled='true'] {
    cursor: default;
  }

  .channels button[aria-disabled='true']:hover {
    color: var(--text-disabled);
  }

  /* Copie hors flux qui mesure la largeur naturelle des onglets. */
  .channels.measure {
    position: absolute;
    left: 0;
    top: 0;
    visibility: hidden;
    pointer-events: none;
  }

  /* Onglets en menu : l'onglet actif, souligné, ouvre la liste. */
  .channels.picker :global(.pop) {
    display: flex;
    height: 100%;
  }

  .channels.picker button {
    max-width: 160px;
  }

  .pname {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .mrow {
    display: flex;
    align-items: center;
    gap: var(--s2);
    width: 100%;
    height: 28px;
    padding: 0 var(--s2);
    border: 0;
    border-radius: var(--radius);
    background: none;
    color: var(--text-secondary);
    font-size: var(--fs-md);
    text-align: left;
  }

  .mrow:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .mrow.selected {
    background: var(--bg-selected);
    color: var(--text-primary);
  }

  .mrow.inactive {
    color: var(--text-disabled);
  }

  .mrow[aria-disabled='true'] {
    cursor: default;
  }

  .mrow[aria-disabled='true']:hover {
    background: none;
    color: var(--text-disabled);
  }

  .mrow:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .mname {
    flex: 1;
    min-width: 0;
  }

  .mcheck {
    display: grid;
    place-items: center;
    width: 14px;
    color: var(--accent-text);
  }

  kbd {
    display: inline-block;
    padding: 1px 6px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--bg-control);
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    font-weight: 500;
    font-family: inherit;
  }

  /* Onglet qui a des éléments : point de 5 px en exposant, dans l'écart
     qui suit le nom (la largeur de l'onglet ne change pas quand on pose le
     premier élément) ; le nombre est dans l'infobulle. */
  .channels button {
    position: relative;
  }

  .dot {
    position: absolute;
    top: 9px;
    right: -5px;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: currentColor;
    opacity: 0.75;
    pointer-events: none;
  }

  /* Menu d'onglets et son déclencheur : le point suit le nom. */
  .mrow .dot,
  .tdot {
    position: static;
    flex: none;
  }

  .mrow .dot {
    display: inline-block;
    margin-left: 6px;
    vertical-align: super;
  }

  .tdot {
    align-self: flex-start;
    margin-top: 11px;
    margin-left: -3px;
  }

  .zoom {
    min-width: 48px;
    text-align: center;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
  }
</style>
