<script lang="ts">
  // Galerie de motifs (R-028) : une vignette par motif, calculée par le
  // moteur sur une petite plaque (gardée pour la session), avec son titre et
  // une ligne de description. Choisir un motif l'applique à la plaque en
  // cours (adapté à sa taille, une étape d'annulation) et ferme la fenêtre :
  // c'est la seule action. Une vignette encore en calcul montre un fond
  // neutre, une vignette en échec un tiret.
  import { X as Close } from '@lucide/svelte';
  import { store } from '../lib/store.svelte';
  import { gallery } from '../lib/gallery.svelte';
  import { t } from '../lib/i18n.svelte';

  let dialog = $state<HTMLDialogElement>();
  $effect(() => dialog?.showModal());
  $effect(() => void gallery.load(store.engine));

  const ids = store.engine.galleryIds;

  function choose(id: string) {
    void store.applyGallery(id);
    dialog?.close();
  }
</script>

<dialog bind:this={dialog} class="dlg" aria-labelledby="gallery-title" onclose={() => (store.galleryOpen = false)}>
  <header>
    <h2 id="gallery-title">{t('gallery.title')}</h2>
    <button class="btn quiet icon" type="button" aria-label={t('help.close')} onclick={() => dialog?.close()}><Close size={16} /></button>
  </header>
  <div class="body">
    <p class="lead">{t('gallery.intro')}</p>
    <ul class="grid">
      {#each ids as id (id)}
        {@const th = gallery.thumbs[id]}
        {@const title = t(`gallery.items.${id}.title` as never)}
        {@const desc = t(`gallery.items.${id}.desc` as never)}
        <li>
          <button class="card" type="button" title={desc} onclick={() => choose(id)}>
            <span class="thumb" aria-hidden="true">
              {#if th}
                <svg viewBox="0 0 {th.width} {th.height}" preserveAspectRatio="xMidYMid meet"><path d={th.path} fill-rule="evenodd" /></svg>
              {:else if th === null}
                <span class="none" title={t('gallery.failed')}>—</span>
              {:else}
                <span class="wait" title={t('gallery.computing')}></span>
              {/if}
            </span>
            <span class="name">{title}</span>
            <span class="desc">{desc}</span>
          </button>
        </li>
      {/each}
    </ul>
  </div>
</dialog>

<style>
  .dlg {
    width: min(620px, calc(100vw - 32px));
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
    padding: var(--s3) var(--s4);
    border-bottom: 1px solid var(--border);
  }

  h2 {
    margin: 0;
    font-size: var(--fs-lg);
  }

  .body {
    display: flex;
    flex-direction: column;
    gap: var(--s3);
    padding: var(--s3) var(--s4) var(--s4);
    max-height: 78vh;
    overflow: auto;
  }

  .lead {
    margin: 0;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    line-height: 1.5;
  }

  .grid {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(168px, 1fr));
    gap: var(--s2);
  }

  .card {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 2px;
    width: 100%;
    padding: var(--s1) var(--s1) var(--s2);
    background: none;
    border: 1px solid transparent;
    border-radius: var(--radius-lg);
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .card:hover {
    background: var(--bg-hover);
  }

  .card:hover .thumb {
    border-color: var(--accent);
  }

  .card:focus-visible {
    outline: none;
    border-color: var(--accent);
  }

  .thumb {
    display: grid;
    place-items: center;
    aspect-ratio: 4 / 3;
    margin-bottom: var(--s1);
    padding: var(--s1);
    background: var(--canvas-bg);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    overflow: hidden;
  }

  .thumb svg {
    width: 100%;
    height: 100%;
  }

  .thumb path {
    fill: var(--plate-fill);
  }

  .wait {
    width: 100%;
    height: 100%;
    border-radius: var(--radius);
    background: var(--neutral-tint);
  }

  .none {
    color: var(--text-muted);
  }

  .name {
    padding: 0 2px;
    font-size: var(--fs-md);
    font-weight: 500;
    color: var(--text-primary);
  }

  .desc {
    padding: 0 2px;
    font-size: var(--fs-sm);
    line-height: 1.4;
    color: var(--text-muted);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
</style>
