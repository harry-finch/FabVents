<script lang="ts">
  // Choix du générateur d'un calque de gravure (R-046) : sélecteur illustré
  // comme celui de la disposition, générateurs groupés par nature de traits,
  // vignette calculée par le moteur pour chacun. Changer de générateur
  // demande au moteur ses réglages de départ, adaptés au masque.
  // `blend` : second générateur du mélange (R-035), parmi ceux de même
  // nature de traits que le générateur du calque.
  import ThumbPicker from './ThumbPicker.svelte';
  import EngraveGlyph from './EngraveGlyph.svelte';
  import { store } from '../lib/store.svelte';
  import { t } from '../lib/i18n.svelte';
  import { thumbs } from '../lib/thumbs.svelte';
  import { GENERATOR_GROUPS, offeredGroups } from '../lib/pickers';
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

  function pick(g: GeneratorType) {
    if (onpick) onpick(g);
    else if (layer && blend) void store.setEngraveBlend(layer.id, g);
    else if (layer) void store.applyEngraveGenerator(layer.id, 'kind', g);
  }
</script>

<ThumbPicker
  label={blend ? t('engrave.blend') : t('engrave.generator')}
  triggerLabel={blend ? t('engrave.blend') : undefined}
  groups={offeredGroups(GENERATOR_GROUPS, kinds)}
  groupLabel={(id) => t(`engrave.generatorGroups.${id}` as never)}
  current={kind}
  name={(g: GeneratorType) => t(`engrave.generators.${g}`)}
  desc={(g: GeneratorType) => t(`engrave.generatorHints.${g}`)}
  thumb={(g: GeneratorType) => thumbs.generators[g]}
  strokes
  onopen={() => void thumbs.load(store.engine, 'generators')}
  onpick={pick}
>
  {#snippet icon(g: GeneratorType)}<EngraveGlyph kind={g} size={15} />{/snippet}
</ThumbPicker>
