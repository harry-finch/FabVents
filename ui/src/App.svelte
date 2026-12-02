<script lang="ts">
  // Mise en page : barre d'application, motif (gauche), canevas (centre),
  // inspecteur (droite), barre d'état. En situation (R-032), la photo et son
  // panneau prennent la place du canevas et de l'inspecteur. Raccourcis
  // clavier et dépôt de fichiers au niveau de la fenêtre.
  import AppBar from './components/AppBar.svelte';
  import PatternPanel from './components/PatternPanel.svelte';
  import CanvasToolbar from './components/CanvasToolbar.svelte';
  import Canvas from './components/Canvas.svelte';
  import Inspector from './components/Inspector.svelte';
  import StatusBar from './components/StatusBar.svelte';
  import HelpDialog from './components/HelpDialog.svelte';
  import ShapeWorkshop from './components/ShapeWorkshop.svelte';
  import PresetsDialog from './components/PresetsDialog.svelte';
  import GalleryDialog from './components/GalleryDialog.svelte';
  import SituationView from './components/SituationView.svelte';
  import SituationPanel from './components/SituationPanel.svelte';
  import { situation, PHOTO_TYPES } from './lib/situation.svelte';
  import { untrack } from 'svelte';
  import { store } from './lib/store.svelte';
  import { t } from './lib/i18n.svelte';
  import { exportAs, isImageFile, openFile, pickFile, pickImage } from './lib/files';
  import { translate } from './lib/geometry';
  import { cycleZone, focusZone, trackZoneFocus } from './lib/zones';
  import type { Tool } from './lib/types';
  import { tabForKey } from './lib/tabs';
  import { isTyping, quickExport } from './lib/export-check';
  import { exportFacts, runExport } from './lib/export-run';
  import TourBubble from './components/TourBubble.svelte';

  // Recalcul à chaque changement du projet (le moteur garde en cache les
  // étages inchangés ; un seul calcul en cours, le plus récent gagne).
  // Motif lourd : pendant un geste, le calcul attend le relâchement.
  $effect(() => {
    if (!store.project) return;
    const json = JSON.stringify(store.project);
    if (store.deferred) return;
    store.engine.compute(json);
  });

  // Sauvegarde automatique (reprise au prochain lancement).
  let saveTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    if (!store.project) return;
    void JSON.stringify(store.project);
    void store.units;
    void store.tab;
    void store.scalePattern;
    void store.workspace;
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => store.persist(), 400);
  });

  // Un autre projet (nouveau, exemple, gabarit, fichier ouvert) : la photo
  // et le placement de l'aperçu en situation sont oubliés.
  let projectSeq = untrack(() => store.projectSeq);
  $effect(() => {
    const seq = store.projectSeq;
    if (seq === projectSeq) return;
    projectSeq = seq;
    untrack(() => situation.clear());
  });

  const TOOL_KEYS: Record<string, Tool> = { v: 'select', h: 'hand', p: 'point', l: 'line', c: 'curve', r: 'ruler' };

  const typing = (e: KeyboardEvent) => isTyping(e.target as HTMLElement | null);

  function nudge(dx: number, dy: number) {
    const k = store.selection;
    const g = store.selectedGeometry;
    if (!k || !g) return;
    store.setGeometry(k, translate(g, { x: dx, y: dy }), 'nudge');
  }

  function keydown(e: KeyboardEvent) {
    if (!store.project || store.help || store.workshop || store.presetsOpen || store.galleryOpen) return;
    // Zone suivante / précédente (R-042), même depuis un champ.
    if (e.key === 'F6' && !e.metaKey && !e.ctrlKey && !e.altKey) {
      e.preventDefault();
      cycleZone(e.shiftKey);
      return;
    }
    // Touche déjà traitée par un groupe (flèches d'un segmenté) ou le canevas (Tab).
    if (e.defaultPrevented) return;
    const mod = e.metaKey || e.ctrlKey;
    const k = e.key.toLowerCase();
    if (mod && !typing(e)) {
      if (k === 'z') {
        e.preventDefault();
        if (e.shiftKey) store.redo();
        else store.undo();
      } else if (k === 'y') {
        e.preventDefault();
        store.redo();
      }
    }
    if (mod && k === 'o') {
      e.preventDefault();
      pickFile();
    } else if (mod && k === 's') {
      e.preventDefault();
      void exportAs('project');
    } else if (mod && k === 'e') {
      // Réexport rapide (R-047) : le dernier format, sinon le menu Exporter.
      // Rien pendant la saisie dans un champ.
      const q = quickExport(e, typing(e), store.lastExport, exportFacts());
      if (q) {
        e.preventDefault();
        if (q.kind === 'export') runExport(q.format, true);
        else store.exportMenuSeq++;
      }
    }
    if (mod || e.altKey || typing(e)) return;
    // En situation : seuls la vue (Espace, F) et l'aide ont un raccourci.
    if (store.workspace === 'situation') {
      if (e.key === ' ' && (e.target as HTMLElement)?.tagName !== 'BUTTON') {
        e.preventDefault();
        store.spacePan = true;
      } else if (k === 'f') situation.fitSeq++;
      else if (e.key === '?') store.help = true;
      return;
    }
    if (e.key === ' ') {
      if ((e.target as HTMLElement)?.tagName === 'BUTTON') return;
      e.preventDefault();
      store.spacePan = true;
    } else if (TOOL_KEYS[k]) {
      store.tool = TOOL_KEYS[k];
    } else if (k === 'i' && store.channel) {
      pickImage();
    } else if (k === 'n' && store.channel) {
      store.addNoise();
    } else if (k === 'f') {
      store.fit();
    } else if (tabForKey(k)) {
      // Onglet sans objet : pas choisi, un message dit pourquoi (R-044).
      store.chooseTab(tabForKey(k)!);
    } else if ((e.key === 'Delete' || e.key === 'Backspace') && store.selection && store.tool !== 'curve') {
      e.preventDefault();
      store.removeSelected();
    } else if (e.key === 'Escape') {
      if (store.tool !== 'select') store.tool = 'select';
      else store.select(null);
    } else if (e.key.startsWith('Arrow') && store.selection) {
      e.preventDefault();
      const step = e.shiftKey ? 10 : 1;
      const d = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, step], ArrowDown: [0, -step] }[e.key];
      if (d) nudge(d[0], d[1]);
    } else if (e.key === '?') {
      store.help = true;
    }
  }

  function keyup(e: KeyboardEvent) {
    if (e.key === ' ') store.spacePan = false;
  }

  // Glisser-déposer d'un projet (.fabvents.json ou SVG exporté par FabVents).
  let dropping = $state(false);
  function dragover(e: DragEvent) {
    if (!e.dataTransfer?.types.includes('Files')) return;
    e.preventDefault();
    dropping = true;
  }
  function drop(e: DragEvent) {
    e.preventDefault();
    dropping = false;
    const f = e.dataTransfer?.files?.[0];
    if (!f) return;
    if (store.workspace === 'situation' && PHOTO_TYPES.includes(f.type)) void situation.load(f);
    else if (isImageFile(f)) void store.addImage(f);
    else void openFile(f);
  }
</script>

<svelte:window onkeydown={keydown} onkeyup={keyup} onblur={() => (store.spacePan = false)} ondragover={dragover} ondrop={drop} />
<svelte:document onfocusin={trackZoneFocus} />

<div class="app">
  {#if store.project}
    <!-- Lien d'évitement (R-042) : premier arrêt de tabulation, visible au focus. -->
    <a
      class="skip"
      href="#workspace"
      onclick={(e) => {
        e.preventDefault();
        focusZone('canvas');
      }}>{t('a11y.skipToCanvas')}</a
    >
    <AppBar />
    <div class="main">
      <PatternPanel />
      <main class="center" id="workspace">
        <CanvasToolbar />
        {#if store.workspace === 'situation'}<SituationView />{:else}<Canvas />{/if}
      </main>
      {#if store.workspace === 'situation'}<SituationPanel />{:else}<Inspector />{/if}
    </div>
    <StatusBar />
  {:else}
    <div class="splash">
      <img src="/fabvents-logo.svg" alt="" width="48" height="48" />
      {#if store.engineState === 'failed'}
        <p class="err">{t('status.failedLong')}</p>
      {:else}
        <p>{t('status.loading')}</p>
      {/if}
    </div>
  {/if}
</div>

{#if dropping}
  <div class="drop" role="presentation" ondragleave={() => (dropping = false)}>
    <p>{store.workspace === 'situation' ? t('situation.dropHere') : t('file.dropHere')}</p>
  </div>
{/if}

{#if store.help}<HelpDialog />{/if}
{#if store.workshop}<ShapeWorkshop />{/if}
{#if store.presetsOpen}<PresetsDialog />{/if}
{#if store.galleryOpen}<GalleryDialog />{/if}
{#if store.project}<TourBubble />{/if}

<div class="toasts" aria-live="polite">
  {#each store.toasts as tt (tt.id)}
    <div class="toast">{tt.text}</div>
  {/each}
</div>

<style>
  .app {
    display: grid;
    grid-template-rows: auto 1fr auto;
    height: 100vh;
    min-width: 0;
  }

  .main {
    display: grid;
    grid-template-columns: 296px minmax(0, 1fr) 296px;
    min-height: 0;
  }

  @media (max-width: 1100px) {
    .main {
      grid-template-columns: 264px minmax(0, 1fr) 264px;
    }
  }

  .center {
    display: grid;
    grid-template-rows: auto 1fr;
    min-width: 0;
    min-height: 0;
  }

  /* Hors de l'écran tant qu'il n'a pas le focus. */
  .skip {
    position: fixed;
    top: var(--s2);
    left: var(--s2);
    z-index: 950;
    padding: 6px 12px;
    border-radius: var(--radius);
    background: var(--bg-elevated);
    border: 1px solid var(--border-strong);
    color: var(--text-primary);
    font-size: var(--fs-sm);
    box-shadow: var(--shadow-pop);
    transform: translateY(calc(-100% - 2 * var(--s2)));
  }

  .skip:focus {
    transform: none;
    text-decoration: none;
  }

  .splash {
    grid-row: 1 / -1;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: var(--s3);
    color: var(--text-muted);
  }

  .err {
    color: var(--danger-text);
    max-width: 420px;
    text-align: center;
  }

  .drop {
    position: fixed;
    inset: 0;
    z-index: 800;
    display: grid;
    place-items: center;
    background: var(--backdrop);
    border: 2px dashed var(--accent);
    color: var(--text-primary);
    font-size: var(--fs-lg);
  }

  .toasts {
    position: fixed;
    bottom: 36px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    gap: 6px;
    z-index: 900;
    pointer-events: none;
  }

  .toast {
    padding: 8px 14px;
    border-radius: var(--radius-lg);
    background: var(--tooltip-bg);
    color: var(--tooltip-text);
    font-size: var(--fs-sm);
    box-shadow: var(--shadow-pop);
    animation: rise 160ms ease-out;
  }

  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
</style>
