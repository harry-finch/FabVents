<script lang="ts">
  // Aide (R-049) : prise en main en étapes courtes (galerie, plaque et
  // perforation, contrôleurs et canaux, gravure, vérification, export, en
  // situation), la visite guidée à rejouer, le lien vers la documentation
  // et le tableau complet des raccourcis, par groupe.
  import { X, Play, BookOpen } from '@lucide/svelte';
  import { store } from '../lib/store.svelte';
  import { t, type Key } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';
  import { HELP_STEPS, SHORTCUT_GROUPS, DOCS_URL } from '../lib/help';

  /** Touche affichée : texte tel quel, ou clé de traduction (`help.wheel`). */
  const keyText = (k: string) => (k.startsWith('help.') ? t(k as Key) : k);

  let dialog = $state<HTMLDialogElement>();
  $effect(() => dialog?.showModal());

  /** Ferme l'aide et rejoue les trois bulles du premier lancement. */
  function replay() {
    store.startTour();
    dialog?.close();
  }
</script>

<dialog bind:this={dialog} class="dlg" aria-labelledby="help-title" onclose={() => (store.help = false)}>
  <header>
    <h2 id="help-title">{t('help.title')}</h2>
    <button class="btn quiet icon" type="button" aria-label={t('help.close')} onclick={() => dialog?.close()}><X size={16} /></button>
  </header>
  <div class="body">
    <ol class="steps">
      {#each HELP_STEPS as s (s)}
        <li><strong>{t(`help.steps.${s}.title`)}</strong> — {t(`help.steps.${s}.text`)}</li>
      {/each}
    </ol>
    <div class="links">
      <button class="btn" type="button" use:tip={t('help.tourHint')} onclick={replay}><Play size={13} />{t('help.tour')}</button>
      <a class="doc" href={DOCS_URL} target="_blank" rel="noopener noreferrer" use:tip={`${t('help.docsHint')}\n${DOCS_URL}`}><BookOpen size={13} />{t('help.docs')}</a>
    </div>
    <h3>{t('help.shortcuts')}</h3>
    {#each SHORTCUT_GROUPS as g (g.id)}
      <h4>{t(`help.sections.${g.id}`)}</h4>
      <dl class="keys">
        {#each g.keys as [k, label] (label)}
          <dt><kbd>{keyText(k)}</kbd></dt>
          <dd>{t(label)}</dd>
        {/each}
      </dl>
    {/each}
  </div>
</dialog>

<style>
  .dlg {
    width: min(600px, calc(100vw - 32px));
    padding: 0;
    border: 0;
    border-radius: var(--radius-lg);
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: var(--shadow-pop);
  }

  .dlg::backdrop {
    background: var(--backdrop);
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--s3) var(--s3) var(--s3) var(--s4);
    border-bottom: 1px solid var(--divider);
  }

  h2 {
    margin: 0;
    font-size: var(--fs-lg);
  }

  h3,
  h4 {
    margin: var(--s4) 0 var(--s2);
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-section);
  }

  h4 {
    margin: var(--s3) 0 6px;
    letter-spacing: 0.04em;
    text-transform: none;
    font-size: var(--fs-sm);
    color: var(--text-secondary);
  }

  .body {
    max-height: min(78vh, 720px);
    overflow-y: auto;
    padding: var(--s3) var(--s4) var(--s4);
    line-height: 1.55;
  }

  .steps {
    margin: 0;
    padding-left: 18px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    color: var(--text-secondary);
  }

  .steps strong {
    color: var(--text-primary);
    font-weight: 600;
  }

  .links {
    display: flex;
    align-items: center;
    gap: var(--s3);
    margin-top: var(--s3);
  }

  .doc {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: var(--fs-sm);
    color: var(--accent-text);
  }

  /* Même colonne des touches dans tous les groupes : les libellés sont
     alignés d'un groupe à l'autre. */
  .keys {
    display: grid;
    grid-template-columns: 172px 1fr;
    gap: 6px var(--s3);
    margin: 0;
  }

  dd {
    margin: 0;
    color: var(--text-secondary);
  }

  kbd {
    display: inline-block;
    padding: 1px 6px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius);
    background: var(--bg-control);
    font: 500 var(--fs-sm) var(--font);
    color: var(--text-primary);
  }
</style>
