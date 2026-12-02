<script lang="ts">
  // Choix de la disposition (R-046) : sélecteur illustré, dispositions
  // groupées par famille, vignette calculée par le moteur pour chacune.
  import ThumbPicker from './ThumbPicker.svelte';
  import LayoutGlyph from './LayoutGlyph.svelte';
  import { store } from '../lib/store.svelte';
  import { t } from '../lib/i18n.svelte';
  import { thumbs } from '../lib/thumbs.svelte';
  import { LAYOUT_GROUPS } from '../lib/pickers';
  import type { LayoutMode } from '../lib/types';
</script>

<ThumbPicker
  label={t('layout.mode')}
  groups={LAYOUT_GROUPS}
  groupLabel={(id) => t(`layout.groups.${id}` as never)}
  current={store.p.layout.mode}
  name={(m: LayoutMode) => t(`layout.modes.${m}`)}
  desc={(m: LayoutMode) => t(`layout.modeLines.${m}`)}
  thumb={(m: LayoutMode) => thumbs.layouts[m]}
  onopen={() => void thumbs.load(store.engine, 'layouts')}
  onpick={(m: LayoutMode) => store.setLayoutMode(m)}
>
  {#snippet icon(m: LayoutMode)}<LayoutGlyph mode={m} size={15} />{/snippet}
</ThumbPicker>
