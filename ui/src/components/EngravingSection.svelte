<script lang="ts">
  // Section Gravure du panneau gauche (R-033) : liste des calques de
  // gravure (ajouter, dupliquer, supprimer, réordonner, montrer / masquer),
  // réglages du calque choisi (générateur, masque, garde, épaisseur
  // d'outil) et réglages communs (avance, tolérance). Les masques (cadran,
  // tracé) se dessinent dans l'onglet Gravure du canevas (7). Chaque valeur
  // modifie le projet en une étape d'annulation.
  import { ArrowDown, ArrowUp, Copy, Eye, EyeOff, Plus, Trash2, Waves } from '@lucide/svelte';
  import Section from './Section.svelte';
  import NumField from './NumField.svelte';
  import Field from './Field.svelte';
  import Segmented from './Segmented.svelte';
  import Disclosure from './Disclosure.svelte';
  import { store } from '../lib/store.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';
  import { ENGRAVING_DEFAULT, type EngraveLayer, type MaskType, type Waves as WavesSettings } from '../lib/types';

  const layers = $derived(store.engraveLayers);
  const layer = $derived(store.engraveLayer);
  const engraving = $derived(store.p.engraving ?? ENGRAVING_DEFAULT);
  const index = $derived(layer ? layers.findIndex((l) => l.id === layer.id) : -1);

  /** Champ du calque dans les messages du moteur (`engraving.3.spacing`). */
  const f = (name: string) => (layer ? `engraving.${layer.id}.${name}` : undefined);

  function setWaves(field: keyof WavesSettings, v: number) {
    if (layer) store.editEngraveLayer(layer.id, (l) => (l.generator[field] = v), field);
  }

  function setLayer(field: 'guard' | 'tool', v: number) {
    if (layer) store.editEngraveLayer(layer.id, (l) => (l[field] = v), field);
  }

  function setDial(field: 'outer' | 'inner' | 'cx' | 'cy', v: number) {
    if (!layer) return;
    store.editEngraveLayer(
      layer.id,
      (l) => {
        const m = l.mask;
        if (m.type !== 'dial') return;
        if (field === 'cx') m.center = { ...m.center, x: v };
        else if (field === 'cy') m.center = { ...m.center, y: v };
        else m[field] = v;
      },
      `mask.${field}`,
    );
  }

  /** Masque en quelques mots (liste des calques). */
  function maskShort(l: EngraveLayer): string {
    return t(`engrave.masks.${l.mask.type}`);
  }

  function choose(l: EngraveLayer) {
    store.engraveSel = l.id;
    if (store.tab === 'engrave') store.select(store.itemExists({ kind: 'engrave', id: l.id }) ? { kind: 'engrave', id: l.id } : null);
  }
</script>

<Section id="engraving" title={t('engrave.title')} step={6}>
  {#snippet actions()}
    <button class="btn quiet icon" type="button" aria-label={t('engrave.add')} use:tip={t('engrave.addHint')} onclick={() => store.addEngraveLayer()}><Plus size={14} /></button>
  {/snippet}
  {#if layers.length && layer}
    <ul class="layers" aria-label={t('engrave.layers')}>
      {#each layers as l, k (l.id)}
        {@const hidden = l.visible === false}
        <li class:on={l.id === layer.id} class:hidden>
          <button type="button" class="row" aria-pressed={l.id === layer.id} onclick={() => choose(l)}>
            <Waves size={13} />
            <span class="rname">{t('engrave.layerName', { n: k + 1 })}</span>
            <span class="rval">{maskShort(l)}</span>
          </button>
          <button
            type="button"
            class="eye"
            aria-label={hidden ? t('engrave.show') : t('engrave.hide')}
            use:tip={hidden ? t('engrave.show') : t('engrave.hideHint')}
            onclick={() => store.toggleEngraveLayer(l.id)}>{#if hidden}<EyeOff size={13} />{:else}<Eye size={13} />{/if}</button
          >
        </li>
      {/each}
    </ul>
    <div class="tools">
      <button class="btn quiet icon" type="button" disabled={index <= 0} aria-label={t('engrave.up')} use:tip={t('engrave.upHint')} onclick={() => store.moveEngraveLayer(layer.id, -1)}><ArrowUp size={14} /></button>
      <button class="btn quiet icon" type="button" disabled={index >= layers.length - 1} aria-label={t('engrave.down')} use:tip={t('engrave.downHint')} onclick={() => store.moveEngraveLayer(layer.id, 1)}><ArrowDown size={14} /></button>
      <span class="grow"></span>
      <button class="btn quiet icon" type="button" aria-label={t('engrave.duplicate')} use:tip={t('engrave.duplicate')} onclick={() => store.duplicateEngraveLayer(layer.id)}><Copy size={14} /></button>
      <button class="btn quiet icon" type="button" aria-label={t('engrave.remove')} use:tip={t('engrave.remove')} onclick={() => store.removeEngraveLayer(layer.id)}><Trash2 size={14} /></button>
    </div>

    <p class="sub">{t('engrave.layerName', { n: index + 1 })}</p>
    <Field label={t('engrave.generator')} hint={t('engrave.generatorHint')}>
      <span class="val">{t('engrave.generators.waves')}</span>
    </Field>
    <NumField label={t('engrave.waves.spacing')} hint={t('engrave.waves.spacingHint')} field={f('spacing')} min={0} value={layer.generator.spacing} onchange={(v) => setWaves('spacing', v)} />
    <NumField label={t('engrave.waves.amplitude')} hint={t('engrave.waves.amplitudeHint')} field={f('amplitude')} min={0} value={layer.generator.amplitude} onchange={(v) => setWaves('amplitude', v)} />
    <NumField label={t('engrave.waves.wavelength')} hint={t('engrave.waves.wavelengthHint')} field={f('wavelength')} min={0} value={layer.generator.wavelength} onchange={(v) => setWaves('wavelength', v)} />
    <NumField label={t('engrave.waves.phase')} hint={t('engrave.waves.phaseHint')} field={f('phase')} kind="angle" value={layer.generator.phase} onchange={(v) => setWaves('phase', v)} />
    <NumField label={t('engrave.waves.angle')} hint={t('engrave.waves.angleHint')} field={f('angle')} kind="angle" value={layer.generator.angle} onchange={(v) => setWaves('angle', v)} />

    <p class="sub" use:tip={t('engrave.maskHint')}>{t('engrave.mask')}</p>
    <Segmented
      label={t('engrave.mask')}
      value={layer.mask.type}
      options={[
        { id: 'zone', label: t('engrave.masks.zone'), hint: t('engrave.masks.zoneHint') },
        { id: 'dial', label: t('engrave.masks.dial'), hint: t('engrave.masks.dialHint') },
        { id: 'curve', label: t('engrave.masks.curve'), hint: t('engrave.masks.curveHint') },
      ]}
      onchange={(v: MaskType) => store.setEngraveMask(layer.id, v)}
    />
    {#if layer.mask.type === 'dial'}
      <NumField label={t('engrave.outer')} hint={t('engrave.outerHint')} field={f('mask.outer')} min={0} value={layer.mask.outer} onchange={(v) => setDial('outer', v)} />
      <NumField label={t('engrave.inner')} hint={t('engrave.innerHint')} field={f('mask.inner')} min={0} value={layer.mask.inner} onchange={(v) => setDial('inner', v)} />
      <Disclosure id="engrave.center" label={t('engrave.center')}>
        <NumField label={t('ctrl.cx')} value={layer.mask.center.x} onchange={(v) => setDial('cx', v)} />
        <NumField label={t('ctrl.cy')} value={layer.mask.center.y} onchange={(v) => setDial('cy', v)} />
      </Disclosure>
    {:else if layer.mask.type === 'curve'}
      <p class="note">{t('engrave.curveNote', { n: layer.mask.points.length })}</p>
    {/if}
    {#if layer.mask.type !== 'zone' && store.tab !== 'engrave'}
      <button class="btn quiet edit" type="button" use:tip={t('engrave.editMaskHint')} onclick={() => { store.setTab('engrave'); choose(layer); }}>{t('engrave.editMask')}</button>
    {/if}

    <NumField label={t('engrave.guard')} hint={t('engrave.guardHint')} field={f('guard')} min={0} value={layer.guard} onchange={(v) => setLayer('guard', v)} />
    <NumField label={t('engrave.tool')} hint={t('engrave.toolHint')} field={f('tool')} min={0} decimals={store.units === 'in' ? 4 : 2} value={layer.tool} onchange={(v) => setLayer('tool', v)} />

    <p class="sub">{t('engrave.common')}</p>
    <NumField
      label={t('engrave.feed')}
      hint={t('engrave.feedHint')}
      field="engraving.feed"
      unit={store.units === 'in' ? 'in/min' : 'mm/min'}
      decimals={0}
      step={store.units === 'in' ? 1 : 50}
      min={0}
      value={engraving.feed}
      onchange={(v) => store.editEngraving((e) => (e.feed = v), 'feed')}
    />
    <Disclosure id="engrave.advanced" label={t('engrave.advanced')}>
      <NumField
        label={t('engrave.tolerance')}
        hint={t('engrave.toleranceHint')}
        field="engraving.tolerance"
        decimals={store.units === 'in' ? 5 : 3}
        step={store.units === 'in' ? 0.0001 : 0.001}
        min={0}
        value={engraving.tolerance}
        onchange={(v) => store.editEngraving((e) => (e.tolerance = v), 'tolerance')}
      />
    </Disclosure>
  {:else}
    <p class="note">{t('engrave.empty')}</p>
    <button class="btn add" type="button" onclick={() => store.addEngraveLayer()}><Plus size={14} /> {t('engrave.add')}</button>
  {/if}
</Section>

<style>
  .layers {
    list-style: none;
    margin: 0;
    padding: 2px;
    display: flex;
    flex-direction: column;
    gap: 1px;
    background: var(--bg-control);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .layers li {
    display: flex;
    align-items: center;
    border-radius: 3px;
  }

  .layers li.on {
    background: var(--bg-selected);
  }

  .row {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: var(--s2);
    height: 26px;
    padding: 0 var(--s1) 0 6px;
    background: none;
    border: 0;
    color: var(--text-secondary);
    text-align: left;
  }

  .layers li:not(.on) .row:hover {
    color: var(--text-primary);
  }

  .layers li.on .row {
    color: var(--text-primary);
  }

  .layers li.hidden .row {
    color: var(--text-muted);
  }

  .rname {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rval {
    color: var(--text-muted);
    font-size: var(--fs-sm);
    white-space: nowrap;
  }

  .eye {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    flex: none;
    background: none;
    border: 0;
    border-radius: 3px;
    color: var(--text-muted);
  }

  .eye:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }

  .tools {
    display: flex;
    align-items: center;
    gap: 2px;
    margin-top: -4px;
  }

  .grow {
    flex: 1;
  }

  .sub {
    margin: var(--s1) 0 0;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
  }

  .val {
    color: var(--text-primary);
  }

  .note {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    line-height: 1.45;
  }

  .add,
  .edit {
    align-self: flex-start;
  }
</style>
