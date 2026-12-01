<script lang="ts">
  // Préréglages de la couche de gravure : menu des préréglages (pictogramme
  // du générateur, nom, usage). Le préréglage choisi est calculé par le
  // moteur pour le masque du calque (rayons, écarts) et remplace son
  // générateur, en une étape d'annulation. En tête, le portrait guilloché
  // (R-035) : vagues serrées dont l'amplitude suit la première image du
  // projet ; sans image, il en fait choisir une.
  import { ChevronDown, ScanFace } from '@lucide/svelte';
  import Popover from './Popover.svelte';
  import EngraveGlyph from './EngraveGlyph.svelte';
  import { store } from '../lib/store.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';
  import { pickPortraitImage } from '../lib/files';
  import type { EngraveLayer } from '../lib/types';

  // `onpick` : préréglage choisi pour une autre cible que le calque
  // (source guillochée d'un Chemin, R-036) ; le portrait n'y est pas proposé.
  let { layer, onpick }: { layer?: EngraveLayer; onpick?: (id: string) => void } = $props();
</script>

<Popover label={t('engrave.presets')} width={320}>
  {#snippet trigger({ open, toggle })}
    <button class="btn pick" class:open type="button" onclick={toggle} aria-haspopup="menu" aria-expanded={open} use:tip={t('engrave.presetsHint')}>
      <span class="name">{t('engrave.presets')}</span>
      <ChevronDown size={13} />
    </button>
  {/snippet}
  {#snippet content({ close })}
    <p class="intro">{t(onpick ? 'layout.source.presetsIntro' : 'engrave.presetsIntro')}</p>
    {#if layer && !onpick}
    <button
      class="row"
      type="button"
      onclick={() => {
        if (!layer) return;
        if (store.images.length) void store.engravePortrait(layer.id);
        else pickPortraitImage(layer.id);
        close();
      }}
    >
      <span class="glyph"><ScanFace size={16} /></span>
      <span class="txt">
        <span class="rname">{t('engrave.portrait')}</span>
        <span class="desc">{store.images.length ? t('engrave.portraitDesc') : t('engrave.portraitPick')}</span>
      </span>
    </button>
    <hr />
    {/if}
    {#each store.engine.engravePresets as p (p.id)}
      <button
        class="row"
        type="button"
        onclick={() => {
          if (onpick) onpick(p.id);
          else if (layer) void store.applyEngraveGenerator(layer.id, 'preset', p.id);
          close();
        }}
      >
        <span class="glyph"><EngraveGlyph kind={p.kind} /></span>
        <span class="txt">
          <span class="rname">{t(`engrave.presetItems.${p.id}.name` as never)}</span>
          <span class="desc">{t(`engrave.presetItems.${p.id}.desc` as never)}</span>
        </span>
      </button>
    {/each}
  {/snippet}
</Popover>

<style>
  .pick {
    display: flex;
    align-items: center;
    gap: var(--s1);
    width: 100%;
  }

  .pick.open {
    border-color: var(--accent);
  }

  .name {
    flex: 1;
    min-width: 0;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .intro {
    margin: 4px var(--s2) 6px;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    line-height: 1.4;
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
  }

  hr {
    margin: 4px var(--s2);
    border: 0;
    border-top: 1px solid var(--border);
  }

  .row:hover {
    background: var(--bg-hover);
  }

  .glyph {
    display: grid;
    place-items: center;
    width: 22px;
    color: var(--text-secondary);
  }

  .txt {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-width: 0;
  }

  .rname {
    color: var(--text-primary);
    font-weight: 500;
  }

  .desc {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }
</style>
