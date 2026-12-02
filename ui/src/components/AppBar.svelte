<script lang="ts">
  // Barre d'application : identité, projet (nom et menu Fichier), unités,
  // langue, thème, aide, et l'action principale : exporter. Le sélecteur
  // Plan / En situation change l'espace de travail (aperçu sur photo, R-032).
  // Menu Exporter (R-047) : ligne de contrôle en tête (avertissements et
  // « Voir les messages », ou « Prêt à découper »), une ligne par format,
  // le dernier format exporté marqué ⌘E (réexport rapide, voir App.svelte).
  import { ChevronDown, CircleHelp, Download, FilePlus, FolderOpen, Monitor, Moon, Save, Sparkles, Sun, FileImage, FileCode, FileText, Fan, ImageDown, PenLine, Box, Grid2x2, Bookmark, DraftingCompass, LayoutGrid, Image as ImageIcon, TriangleAlert, CircleX, CircleCheck } from '@lucide/svelte';
  import { tick } from 'svelte';
  import Popover from './Popover.svelte';
  import { theme, THEMES } from '../lib/theme.svelte';
  import { store } from '../lib/store.svelte';
  import { tip } from '../lib/tip';
  import { roving } from '../lib/roving';
  import { i18n, LOCALES, t } from '../lib/i18n.svelte';
  import { exportAs, openRecent, pickFile } from '../lib/files';
  import { exportFacts, runExport } from '../lib/export-run';
  import { exportCheck, formatEnabled, formatShown, type ExportFormat } from '../lib/export-check';
  import { issueText } from '../lib/issues';
  import type { Issue } from '../lib/types';
  import { fileName, isDesktop, recentFiles } from '../lib/desktop';
  import { FAN_SIZES } from '../lib/types';
  import { gallery } from '../lib/gallery.svelte';

  // Texte en cours de saisie : l'encart suit sa longueur (voir `.sizer`).
  let draft = $state<string | null>(null);
  const shown = $derived(draft ?? store.p.name);

  let recent = $state<string[]>([]);
  const facts = $derived(exportFacts());
  const check = $derived(exportCheck(store.frame?.report.issues ?? []));

  /** Lignes du menu Exporter, dans l'ordre. */
  const ROWS: { f: ExportFormat; icon: typeof Box; tip?: boolean }[] = [
    { f: 'svg', icon: FileImage },
    { f: 'dxf', icon: FileCode },
    { f: 'engrave-svg', icon: PenLine, tip: true },
    { f: 'engrave-dxf', icon: PenLine, tip: true },
    { f: 'step', icon: Box },
    { f: 'step-zip', icon: Grid2x2 },
    { f: 'png', icon: ImageDown },
    { f: 'situation-png', icon: ImageIcon },
  ];
  const rowName = (f: ExportFormat) =>
    ({ svg: t('export.svg'), dxf: t('export.dxf'), 'engrave-svg': t('export.engraveSvg'), 'engrave-dxf': t('export.engraveDxf'), step: t('export.step'), 'step-zip': t('export.stepZip'), png: t('export.png'), 'situation-png': t('situation.exportMenu') })[f];
  const rowDesc = (f: ExportFormat) =>
    ({ svg: t('export.svgHint'), dxf: t('export.dxfHint'), 'engrave-svg': t('export.engraveSvgHint'), 'engrave-dxf': t('export.engraveDxfHint'), step: t('export.stepHint'), 'step-zip': t('export.stepZipHint', { n: facts.tiles }), png: t('export.pngHint'), 'situation-png': t('situation.exportMenuHint') })[f];

  /** Résumé du message le plus grave, court pour les plus fréquents. */
  function summary(i: Issue): string {
    const n = i.count ?? 0;
    if (i.code === 'holes.islands') return t(n === 1 ? 'export.check.islandOne' : 'export.check.islands', { count: n });
    if (i.code === 'bridge.thin') return t(n === 1 ? 'export.check.thinOne' : 'export.check.thin', { count: n });
    return issueText(i);
  }

  /** Ouvre et met en évidence la section Messages de l'inspecteur. */
  function seeMessages(close: () => void) {
    close();
    // En situation, l'inspecteur revient d'abord (monté au tour suivant).
    if (store.workspace === 'situation') {
      store.workspace = 'plan';
      void tick().then(() => store.revealSection('issues'));
    } else store.revealSection('issues');
  }
</script>

<header class="bar" data-zone="appbar">
  <div class="brand">
    <img class="logo" src="/fabvents-logo.svg" alt="" width="24" height="24" />
    <h1 class="name">FabVents</h1>
    <span class="tag">{t('app.tagline')}</span>
  </div>

  <div class="project">
    <Popover label={t('file.menu')} width={260}>
      {#snippet trigger({ open, toggle })}
        <button
          class="fbtn"
          class:open
          type="button"
          data-tour="file"
          onclick={async () => {
            if (!open) void gallery.load(store.engine);
            if (isDesktop && !open) recent = await recentFiles();
            toggle();
          }}
          aria-haspopup="menu"
          aria-expanded={open}>
          {t('file.menu')}
          <ChevronDown size={13} />
        </button>
      {/snippet}
      {#snippet content({ close })}
        <button class="row" type="button" onclick={() => { close(); store.newProject(false); }}><FilePlus size={14} /><span class="rname">{t('file.new')}</span></button>
        <button class="row" type="button" onclick={() => { close(); store.newProject(true); }}><Sparkles size={14} /><span class="rname">{t('file.example')}</span></button>
        <button class="row" type="button" use:tip={t('gallery.menuHint')} onclick={() => { close(); store.galleryOpen = true; }}><LayoutGrid size={14} /><span class="rname">{t('gallery.menu')}</span></button>
        <p class="sub">{t('templates.fan')}</p>
        <div class="fans">
          {#each FAN_SIZES as size (size)}
            <button class="chip tabular" type="button" use:tip={t('templates.fanHint', { size })} onclick={() => { close(); void store.applyTemplate(size); }}><Fan size={12} /> {size}</button>
          {/each}
        </div>
        <button class="row" type="button" onclick={() => { close(); store.presetsOpen = true; }}><Bookmark size={14} /><span class="rname">{t('presets.menu')}</span></button>
        <div class="divider"></div>
        <button class="row" type="button" onclick={() => { close(); pickFile(); }}><FolderOpen size={14} /><span class="rname">{t('file.open')}</span><span class="kbd">⌘O</span></button>
        <button class="row" type="button" onclick={() => { close(); void exportAs('project'); }}><Save size={14} /><span class="rname">{t('file.save')}</span><span class="kbd">⌘S</span></button>
        {#if recent.length}
          <p class="sub">{t('file.recent')}</p>
          {#each recent as path (path)}
            <button class="row" type="button" use:tip={path} onclick={() => { close(); void openRecent(path); }}><FileText size={14} /><span class="rname">{fileName(path)}</span></button>
          {/each}
        {/if}
        <p class="note">{t('file.dropHint')}</p>
      {/snippet}
    </Popover>
    <label class="pbox" use:tip={t('file.nameHint')}>
      <FileText size={14} />
      <!-- Sans nom, l'encart lit « Projet sans nom » : le libellé « Projet »
           ne reste que pour les lecteurs d'écran. -->
      <span class="plabel" class:sr-only={!shown}>{t('file.project')}</span>
      <span class="pfield">
        <span class="sizer" aria-hidden="true">{shown || t('file.untitled')}</span>
        <input
          class="pname"
          type="text"
          size="1"
          placeholder={t('file.untitled')}
          aria-label={t('file.name')}
          value={store.p.name}
          oninput={(e) => (draft = (e.currentTarget as HTMLInputElement).value)}
          onchange={(e) => {
            const v = (e.currentTarget as HTMLInputElement).value;
            draft = null;
            store.edit((p) => (p.name = v));
          }}
          onkeydown={(e) => e.key === 'Enter' && (e.currentTarget as HTMLInputElement).blur()}
        />
      </span>
    </label>
  </div>

  <div class="right">
    <div class="units view" role="radiogroup" aria-label={t('situation.workspace')} use:roving>
      <button type="button" role="radio" aria-checked={store.workspace === 'plan'} class:on={store.workspace === 'plan'} use:tip={t('situation.planHint')} onclick={() => (store.workspace = 'plan')}><DraftingCompass size={13} /><span class="vlabel">{t('situation.plan')}</span></button>
      <button type="button" role="radio" aria-checked={store.workspace === 'situation'} class:on={store.workspace === 'situation'} use:tip={t('situation.modeHint')} onclick={() => (store.workspace = 'situation')}><ImageIcon size={13} /><span class="vlabel">{t('situation.mode')}</span></button>
    </div>
    <span class="vsep"></span>
    <div class="units" role="radiogroup" aria-label={t('app.units')} use:roving>
      {#each [['mm', 'mm'], ['in', t('app.inches')]] as [id, label] (id)}
        <button type="button" role="radio" aria-checked={store.units === id} class:on={store.units === id} onclick={() => (store.units = id as 'mm' | 'in')}>{label}</button>
      {/each}
    </div>
    <div class="units" role="radiogroup" aria-label={t('app.language')} use:roving>
      {#each LOCALES as l (l.id)}
        <button type="button" role="radio" aria-checked={i18n.locale === l.id} aria-label={l.label} class:on={i18n.locale === l.id} onclick={() => i18n.set(l.id)}>{l.id.toUpperCase()}</button>
      {/each}
    </div>
    <div class="units theme" role="radiogroup" aria-label={t('app.theme')} use:roving>
      {#each THEMES as th (th)}
        {@const Icon = { system: Monitor, light: Sun, dark: Moon }[th]}
        <button type="button" role="radio" aria-checked={theme.choice === th} aria-label={t(`app.themes.${th}`)} class:on={theme.choice === th} use:tip={t(`app.themes.${th}`)} onclick={() => theme.set(th)}><Icon size={12} /></button>
      {/each}
    </div>
    <button class="btn quiet icon" type="button" use:tip={`${t('app.help')} (?)`} aria-label={t('app.help')} onclick={() => (store.help = true)}>
      <CircleHelp size={16} />
    </button>
    <Popover label={t('export.menu')} width={300} openSeq={store.exportMenuSeq}>
      {#snippet trigger({ open, toggle })}
        <button
          class="btn primary"
          class:open
          type="button"
          data-tour="export"
          use:tip={store.lastExport ? t('export.buttonHint', { format: rowName(store.lastExport) }) : undefined}
          onclick={toggle}
          aria-haspopup="menu"
          aria-expanded={open}>
          <Download size={14} />
          {t('export.button')}
          <ChevronDown size={13} />
        </button>
      {/snippet}
      {#snippet content({ close })}
        <!-- Contrôle avant export (R-047) : les avertissements n'empêchent
             pas l'export, ils sont rappelés ; une erreur le bloque. -->
        {#if check.state === 'ready'}
          <p class="check ready" data-check="ready"><CircleCheck size={13} />{t('export.check.ready')}</p>
        {:else}
          <div class="check {check.state}" data-check={check.state} data-count={check.count}>
            {#if check.state === 'errors'}<CircleX size={14} />{:else}<TriangleAlert size={14} />{/if}
            <div class="ctext">
              <span class="csum">{summary(check.top)}</span>
              <span class="cmeta">
                {#if check.state === 'errors'}
                  {check.count === 1 ? t('export.check.errorOne') : t('export.check.errors', { n: check.count })}
                {:else}
                  {check.count === 1 ? t('export.check.warningOne') : t('export.check.warnings', { n: check.count })}
                {/if}
                · <button class="link" type="button" onclick={() => seeMessages(close)}>{t('export.check.see')}</button>
              </span>
            </div>
          </div>
        {/if}
        <div class="divider"></div>
        {#each ROWS as r (r.f)}
          {#if formatShown(r.f, facts)}
            {@const Icon = r.icon}
            {@const last = store.lastExport === r.f}
            {#if r.f === 'step' && facts.stepBlocked && !facts.blocked}<p class="note warn">{t('export.stepBlocked')}</p>{/if}
            <!-- `data-autofocus` : ⌘E qui ouvre le menu met le focus sur le
                 premier format exportable. -->
            <button
              class="row"
              type="button"
              data-autofocus
              disabled={!formatEnabled(r.f, facts)}
              aria-keyshortcuts={last ? 'Meta+E Control+E' : undefined}
              use:tip={r.tip ? t('export.engraveHint') : undefined}
              onclick={() => {
                close();
                runExport(r.f);
              }}
            >
              <Icon size={14} />
              <span class="txt"><span class="rname">{rowName(r.f)}</span><span class="desc">{rowDesc(r.f)}</span></span>
              {#if last}<span class="kbd last" use:tip={t('export.lastHint')}>⌘E</span><span class="sr-only">{t('export.lastHint')}</span>{/if}
            </button>
          {/if}
        {/each}
      {/snippet}
    </Popover>
  </div>
</header>

<style>
  .bar {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--s4);
    height: 42px;
    padding: 0 var(--s3);
    background: var(--bg-chrome);
    border-bottom: 1px solid var(--border);
  }

  .bar::before {
    content: '';
    position: absolute;
    inset: 0 0 auto 0;
    height: 2px;
    background: var(--identity);
    opacity: 0.85;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  .logo {
    width: 24px;
    height: 24px;
    display: block;
  }

  .name {
    margin: 0;
    line-height: inherit;
    font-weight: 700;
    font-size: var(--fs-lg);
    letter-spacing: -0.01em;
  }

  .tag {
    color: var(--text-muted);
    font-size: var(--fs-sm);
    white-space: nowrap;
  }

  @media (max-width: 1100px) {
    .tag {
      display: none;
    }
  }

  .project {
    display: flex;
    align-items: center;
    gap: var(--s1);
    min-width: 0;
  }

  .fbtn {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 26px;
    padding: 0 var(--s2);
    background: none;
    border: 1px solid transparent;
    border-radius: var(--radius);
    color: var(--text-secondary);
    font-size: var(--fs-md);
    white-space: nowrap;
  }

  .fbtn:hover,
  .fbtn.open {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  /* Encart du projet : même dessin que l'encart de la machine dans FabSpeed. */
  .project :global(.pop) {
    width: auto;
  }

  .pbox {
    flex: none;
    display: flex;
    align-items: center;
    gap: var(--s2);
    min-width: 0;
    max-width: 460px;
    height: var(--control-h);
    padding: 0 var(--s2);
    background: var(--bg-panel);
    border: 1px solid var(--border-control);
    border-radius: var(--radius);
    color: var(--text-secondary);
    cursor: text;
  }

  .pbox:hover {
    border-color: var(--border-control-hover);
  }

  .pbox:focus-within {
    border-color: var(--accent);
  }

  .plabel {
    font-size: var(--fs-sm);
    white-space: nowrap;
  }

  /* Champ à la largeur de son texte : le texte invisible du `.sizer` et le
     champ partagent la même case de grille. */
  .pfield {
    display: inline-grid;
    min-width: 0;
    height: 100%;
    align-items: center;
  }

  .sizer,
  .pname {
    grid-area: 1 / 1;
    font: inherit;
    font-weight: 600;
    white-space: pre;
  }

  .sizer {
    visibility: hidden;
    min-width: 40px;
    padding-right: 2px;
    overflow: hidden;
  }

  .pname {
    width: 100%;
    min-width: 0;
    height: 100%;
    padding: 0;
    background: transparent;
    border: 0;
    outline: none;
    color: var(--text-primary);
    font-weight: 600;
    text-overflow: ellipsis;
  }

  @media (max-width: 1100px) {
    .pbox {
      max-width: 280px;
    }
  }

  .pname::placeholder {
    color: var(--text-muted);
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--s2);
    width: 100%;
    padding: 6px var(--s2);
    background: none;
    border: 0;
    border-radius: var(--radius);
    text-align: left;
    color: var(--text-secondary);
  }

  .row:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .row:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .txt {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
  }

  .rname {
    flex: 1;
    color: var(--text-primary);
    font-weight: 500;
  }

  .desc {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .kbd {
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .divider {
    height: 1px;
    margin: var(--s1) 0;
    background: var(--divider);
  }

  .sub {
    margin: var(--s2) var(--s2) var(--s1);
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-section);
  }

  .fans {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s1);
    padding: 0 var(--s2) var(--s1);
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 24px;
    padding: 0 var(--s2);
    background: var(--bg-control);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    color: var(--text-primary);
    font-size: var(--fs-sm);
  }

  .chip:hover {
    border-color: var(--accent);
  }

  .note {
    margin: var(--s1) var(--s2);
    color: var(--text-muted);
    font-size: var(--fs-xs);
  }

  .note.warn {
    color: var(--warning);
  }

  /* Ligne de contrôle en tête du menu Exporter (R-047). */
  .check {
    display: grid;
    grid-template-columns: 14px 1fr;
    gap: var(--s2);
    align-items: start;
    margin: 0;
    padding: 6px var(--s2);
    font-size: var(--fs-sm);
  }

  .check > :global(svg) {
    margin-top: 1px;
  }

  .check.warnings > :global(svg) {
    color: var(--warning);
  }

  .check.errors {
    background: var(--danger-tint);
    border-radius: var(--radius);
  }

  .check.errors > :global(svg) {
    color: var(--danger);
  }

  .check.errors .csum {
    color: var(--danger-text);
  }

  .check.ready {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text-muted);
  }

  .check.ready > :global(svg) {
    margin: 0;
    color: var(--success);
  }

  .ctext {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .csum {
    color: var(--text-primary);
    font-weight: 500;
  }

  .cmeta {
    color: var(--text-muted);
  }

  .link {
    padding: 0;
    background: none;
    border: 0;
    color: var(--accent-text);
    font: inherit;
  }

  .link:hover {
    text-decoration: underline;
  }

  .kbd.last {
    flex: none;
    align-self: center;
  }

  .right {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: var(--s2);
  }

  .right :global(.pop) {
    width: auto;
  }

  /* Rails de la barre : 28 px comme les autres contrôles, segments de 24 px
     de haut au moins (cible minimale, WCAG 2.5.8). */
  .units {
    display: flex;
    height: var(--control-h);
    padding: 1px;
    gap: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border-control);
    border-radius: var(--radius);
  }

  .units button {
    min-width: 24px;
    height: 24px;
    padding: 0 var(--s2);
    border: 0;
    border-radius: 3px;
    background: none;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .units button.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border);
  }

  .view button {
    display: flex;
    align-items: center;
    gap: 5px;
  }

  .vsep {
    width: 1px;
    height: 18px;
    margin: 0 var(--s1);
    background: var(--border-strong);
  }

  .theme button {
    display: grid;
    place-items: center;
    padding: 0 6px;
  }
</style>
