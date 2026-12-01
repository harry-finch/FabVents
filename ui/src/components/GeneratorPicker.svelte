<script lang="ts">
  // Choix du générateur d'un calque de gravure : menu des générateurs,
  // pictogramme et usage (comme le choix de la disposition). Changer de
  // générateur demande au moteur ses réglages de départ, adaptés au masque.
  // `blend` : second générateur du mélange (R-035), parmi ceux de même
  // nature de traits que le générateur du calque.
  import { Check, ChevronDown } from '@lucide/svelte';
  import Popover from './Popover.svelte';
  import EngraveGlyph from './EngraveGlyph.svelte';
  import { store } from '../lib/store.svelte';
  import { t } from '../lib/i18n.svelte';
  import { GENERATOR_TYPES, generatorNature, type EngraveLayer, type GeneratorType } from '../lib/types';

  // `current` et `onpick` : générateur d'une autre cible que le calque
  // (source guillochée d'un Chemin, R-036).
  let {
    layer,
    blend = false,
    current,
    onpick,
  }: { layer?: EngraveLayer; blend?: boolean; current?: GeneratorType; onpick?: (g: GeneratorType) => void } = $props();
  const kind = $derived(current ?? (blend ? (layer?.blend?.type ?? null) : (layer?.generator.type ?? null)));
  const kinds = $derived(blend && layer ? GENERATOR_TYPES.filter((g) => generatorNature(g) === generatorNature(layer.generator.type)) : GENERATOR_TYPES);
</script>

<Popover label={blend ? t('engrave.blend') : t('engrave.generator')} width={300}>
  {#snippet trigger({ open, toggle })}
    <button class="pick input" class:open type="button" onclick={toggle} aria-haspopup="menu" aria-expanded={open} aria-label={blend ? t('engrave.blend') : undefined}>
      {#if kind}<EngraveGlyph {kind} size={15} />{/if}
      <span class="name">{kind ? t(`engrave.generators.${kind}`) : '—'}</span>
      <ChevronDown size={13} />
    </button>
  {/snippet}
  {#snippet content({ close })}
    {#each kinds as g (g)}
      <button
        class="row"
        class:selected={g === kind}
        type="button"
        onclick={() => {
          if (g !== kind) {
            if (onpick) onpick(g);
            else if (layer && blend) void store.setEngraveBlend(layer.id, g);
            else if (layer) void store.applyEngraveGenerator(layer.id, 'kind', g);
          }
          close();
        }}
      >
        <span class="glyph"><EngraveGlyph kind={g} /></span>
        <span class="txt">
          <span class="rname">{t(`engrave.generators.${g}`)}</span>
          <span class="desc">{t(`engrave.generatorHints.${g}`)}</span>
        </span>
        {#if g === kind}<Check size={14} />{/if}
      </button>
    {/each}
  {/snippet}
</Popover>

<style>
  .pick {
    display: flex;
    align-items: center;
    gap: var(--s2);
    width: 100%;
    color: var(--text-primary);
    text-align: left;
  }

  .pick.open {
    border-color: var(--accent);
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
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
    color: var(--accent-text);
  }

  .row:hover {
    background: var(--bg-hover);
  }

  .row.selected {
    background: var(--bg-selected);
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
