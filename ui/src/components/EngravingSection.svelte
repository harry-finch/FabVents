<script lang="ts">
  // Section Gravure du panneau gauche (R-033, R-034) : liste des calques de
  // gravure (ajouter, dupliquer, supprimer, réordonner, montrer / masquer),
  // réglages du calque choisi (générateur et ses réglages, préréglages,
  // tirage au hasard à graine affichée, centre, masque, garde, épaisseur
  // d'outil) et réglages communs (avance, tolérance). Les masques (cadran,
  // tracé) et le centre déplaçable se règlent dans l'onglet Gravure du
  // canevas (7). Chaque valeur modifie le projet en une étape d'annulation.
  // R-035 : « Suivre les contrôleurs » canal par canal (amplitude, écart,
  // phase, mélange avec un second générateur de même nature).
  import { ArrowDown, ArrowUp, Copy, Dices, Eye, EyeOff, Plus, Trash2 } from '@lucide/svelte';
  import Section from './Section.svelte';
  import NumField from './NumField.svelte';
  import Field from './Field.svelte';
  import Segmented from './Segmented.svelte';
  import Disclosure from './Disclosure.svelte';
  import EngraveGlyph from './EngraveGlyph.svelte';
  import GeneratorPicker from './GeneratorPicker.svelte';
  import EngravePresets from './EngravePresets.svelte';
  import { store } from '../lib/store.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';
  import { CHANNELS, ENGRAVING_DEFAULT, generatorFollows, type Channel, type EngraveLayer, type MaskType, type SpiralsKind } from '../lib/types';

  const layers = $derived(store.engraveLayers);
  const layer = $derived(store.engraveLayer);
  const engraving = $derived(store.p.engraving ?? ENGRAVING_DEFAULT);
  const index = $derived(layer ? layers.findIndex((l) => l.id === layer.id) : -1);

  /** Champ du calque dans les messages du moteur (`engraving.3.spacing`). */
  const f = (name: string) => (layer ? `engraving.${layer.id}.${name}` : undefined);

  /** Graine du dernier tirage « Au hasard » du calque choisi. */
  const seed = $derived(layer ? (store.engraveSeeds[layer.id] ?? null) : null);

  /** Réglage du générateur du calque choisi. */
  function setGen(field: string, v: number | string) {
    if (!layer) return;
    store.editEngraveLayer(
      layer.id,
      (l) => {
        (l.generator as unknown as Record<string, unknown>)[field] = v;
      },
      field,
    );
  }

  /** Option du générateur (absente quand elle est fausse, comme dans le fichier). */
  function setFlag(field: 'golden' | 'counter', on: boolean) {
    if (!layer) return;
    store.editEngraveLayer(layer.id, (l) => {
      const g = l.generator as unknown as Record<string, unknown>;
      if (on) g[field] = true;
      else delete g[field];
    });
  }

  function setCenter(axis: 'x' | 'y', v: number) {
    if (!layer) return;
    store.editEngraveLayer(
      layer.id,
      (l) => {
        if (l.center) l.center = { ...l.center, [axis]: v };
      },
      `center.${axis}`,
    );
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

  /** Générateur du calque (liste des calques ; le masque se voit sur le canevas). */
  function maskShort(l: EngraveLayer): string {
    return t(`engrave.generators.${l.generator.type}`);
  }

  /** Canaux suivis sans aucun contrôleur qui y agisse. */
  const idle = $derived(
    layer
      ? CHANNELS.filter((ch) => layer.follow?.[ch] && generatorFollows(layer.generator.type, ch) && !store.p.controllers.some((c) => c[ch]))
      : [],
  );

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
            <EngraveGlyph kind={l.generator.type} size={13} />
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
    <p class="sub" use:tip={t('engrave.generatorHint')}>{t('engrave.generator')}</p>
    <GeneratorPicker {layer} />
    <div class="draw">
      <EngravePresets {layer} />
      <button class="btn roll" type="button" aria-label={t('engrave.random')} use:tip={t('engrave.randomHint')} onclick={() => store.rollEngraveLayer(layer.id)}><Dices size={14} /></button>
    </div>
    {#if seed != null}
      <NumField label={t('engrave.seed')} hint={t('engrave.seedHint')} kind="count" min={0} max={4294967295} value={seed} onchange={(v) => store.applyEngraveGenerator(layer.id, 'random', String(Math.round(v)))} />
    {/if}

    {@const g = layer.generator}
    {#if g.type === 'waves'}
      <NumField label={t('engrave.waves.spacing')} hint={t('engrave.waves.spacingHint')} field={f('spacing')} min={0} value={g.spacing} onchange={(v) => setGen('spacing', v)} />
      <NumField label={t('engrave.waves.amplitude')} hint={t('engrave.waves.amplitudeHint')} field={f('amplitude')} min={0} value={g.amplitude} onchange={(v) => setGen('amplitude', v)} />
      <NumField label={t('engrave.waves.wavelength')} hint={t('engrave.waves.wavelengthHint')} field={f('wavelength')} min={0} value={g.wavelength} onchange={(v) => setGen('wavelength', v)} />
      <NumField label={t('engrave.waves.phase')} hint={t('engrave.waves.phaseHint')} field={f('phase')} kind="angle" value={g.phase} onchange={(v) => setGen('phase', v)} />
      <NumField label={t('engrave.waves.angle')} hint={t('engrave.waves.angleHint')} field={f('angle')} kind="angle" value={g.angle} onchange={(v) => setGen('angle', v)} />
    {:else if g.type === 'rosette' || g.type === 'barleycorn' || g.type === 'moire'}
      <NumField label={t('engrave.f.lobes')} hint={t('engrave.f.lobesHint')} field={f('lobes')} kind="count" min={0} value={g.lobes} onchange={(v) => setGen('lobes', v)} />
      {#if g.type === 'moire'}
        <Field label={t('engrave.f.symmetry')} hint={t('engrave.f.symmetryHint')}>
          <Segmented label={t('engrave.f.symmetry')} value={String(g.symmetry)} options={['1', '2', '3', '4'].map((id) => ({ id, label: id }))} onchange={(v: string) => setGen('symmetry', Number(v))} />
        </Field>
      {/if}
      <NumField label={g.type === 'moire' ? t('engrave.f.clear') : t('engrave.f.radius')} hint={g.type === 'moire' ? t('engrave.f.clearHint') : t('engrave.f.radiusHint')} field={f('radius')} min={0} value={g.radius} onchange={(v) => setGen('radius', v)} />
      <NumField label={t('engrave.f.spacing')} hint={t('engrave.f.spacingHint')} field={f('spacing')} min={0} value={g.spacing} onchange={(v) => setGen('spacing', v)} />
      <NumField label={t('engrave.f.amplitude')} hint={t('engrave.f.amplitudeHint')} field={f('amplitude')} min={0} value={g.amplitude} onchange={(v) => setGen('amplitude', v)} />
      <NumField label={t('engrave.f.phase')} hint={t('engrave.f.phaseHint')} field={f('phase')} kind="angle" value={g.phase} onchange={(v) => setGen('phase', v)} />
      {#if g.type === 'rosette'}
        <Disclosure id="engrave.rosette" label={t('engrave.f.more')}>
          <NumField label={t('engrave.f.damping')} hint={t('engrave.f.dampingHint')} field={f('damping')} kind="percent" decimals={0} step={5} min={0} value={g.damping} onchange={(v) => setGen('damping', v)} />
          <NumField label={t('engrave.f.harmonic')} hint={t('engrave.f.harmonicHint')} field={f('harmonic')} min={0} value={g.harmonic} onchange={(v) => setGen('harmonic', v)} />
          <NumField label={t('engrave.f.rank')} hint={t('engrave.f.rankHint')} field={f('rank')} kind="count" min={0} value={g.rank} onchange={(v) => setGen('rank', v)} />
        </Disclosure>
      {/if}
    {:else if g.type === 'compass'}
      <NumField label={t('engrave.f.points')} hint={t('engrave.f.pointsHint')} field={f('lobes')} kind="count" min={0} value={g.lobes} onchange={(v) => setGen('lobes', v)} />
      <NumField label={t('engrave.f.radius')} hint={t('engrave.f.radiusHint')} field={f('radius')} min={0} value={g.radius} onchange={(v) => setGen('radius', v)} />
      <NumField label={t('engrave.f.spacing')} hint={t('engrave.f.spacingHint')} field={f('spacing')} min={0} value={g.spacing} onchange={(v) => setGen('spacing', v)} />
      <NumField label={t('engrave.f.amplitude')} hint={t('engrave.f.amplitudeHint')} field={f('amplitude')} min={0} value={g.amplitude} onchange={(v) => setGen('amplitude', v)} />
      <NumField label={t('engrave.f.sharpness')} hint={t('engrave.f.sharpnessHint')} field={f('sharpness')} kind="plain" decimals={2} step={0.5} min={0} value={g.sharpness} onchange={(v) => setGen('sharpness', v)} />
      <NumField label={t('engrave.f.rotation')} hint={t('engrave.f.rotationHint')} field={f('rotation')} kind="angle" value={g.rotation} onchange={(v) => setGen('rotation', v)} />
    {:else if g.type === 'sunburst'}
      <NumField label={t('engrave.f.rays')} hint={t('engrave.f.raysHint')} field={f('rays')} kind="count" min={0} value={g.rays} onchange={(v) => setGen('rays', v)} />
      <NumField label={t('engrave.f.start')} hint={t('engrave.f.startHint')} field={f('radius')} min={0} value={g.radius} onchange={(v) => setGen('radius', v)} />
      <NumField label={t('engrave.f.twist')} hint={t('engrave.f.twistHint')} field={f('twist')} kind="angle" value={g.twist} onchange={(v) => setGen('twist', v)} />
      <NumField label={t('engrave.f.amplitude')} hint={t('engrave.f.rayAmplitudeHint')} field={f('amplitude')} min={0} value={g.amplitude} onchange={(v) => setGen('amplitude', v)} />
      <NumField label={t('engrave.f.wavelength')} hint={t('engrave.f.wavelengthHint')} field={f('wavelength')} min={0} value={g.wavelength} onchange={(v) => setGen('wavelength', v)} />
      <NumField label={t('engrave.f.rotation')} hint={t('engrave.f.rotationHint')} field={f('rotation')} kind="angle" value={g.rotation} onchange={(v) => setGen('rotation', v)} />
    {:else if g.type === 'spirals'}
      <p class="sub">{t('engrave.f.spiral')}</p>
      <Segmented
        label={t('engrave.f.spiral')}
        value={g.kind}
        options={[
          { id: 'archimedean', label: t('engrave.f.archimedean'), hint: t('engrave.f.archimedeanHint') },
          { id: 'logarithmic', label: t('engrave.f.logarithmic'), hint: t('engrave.f.logarithmicHint') },
        ]}
        onchange={(v: SpiralsKind) => setGen('kind', v)}
      />
      <NumField label={t('engrave.f.arms')} hint={t('engrave.f.armsHint')} field={f('arms')} kind="count" min={0} value={g.arms} onchange={(v) => setGen('arms', v)} />
      <NumField label={t('engrave.f.radius')} hint={t('engrave.f.radiusHint')} field={f('radius')} min={0} value={g.radius} onchange={(v) => setGen('radius', v)} />
      {#if g.kind === 'archimedean'}
        <NumField label={t('engrave.f.pitch')} hint={t('engrave.f.pitchHint')} field={f('pitch')} min={0} value={g.pitch} onchange={(v) => setGen('pitch', v)} />
      {:else}
        <label class="check" use:tip={t('engrave.f.goldenHint')}>
          <input type="checkbox" checked={!!g.golden} onchange={(e) => setFlag('golden', (e.currentTarget as HTMLInputElement).checked)} />
          {t('engrave.f.golden')}
        </label>
        {#if !g.golden}
          <NumField label={t('engrave.f.growth')} hint={t('engrave.f.growthHint')} field={f('growth')} kind="plain" unit="×" decimals={2} step={0.1} min={0} value={g.growth} onchange={(v) => setGen('growth', v)} />
        {/if}
      {/if}
      <NumField label={t('engrave.f.amplitude')} hint={t('engrave.f.spiralAmplitudeHint')} field={f('amplitude')} min={0} value={g.amplitude} onchange={(v) => setGen('amplitude', v)} />
      {#if g.amplitude > 0}
        <NumField label={t('engrave.f.undulations')} hint={t('engrave.f.undulationsHint')} field={f('lobes')} kind="count" min={0} value={g.lobes} onchange={(v) => setGen('lobes', v)} />
      {/if}
      <label class="check" use:tip={t('engrave.f.counterHint')}>
        <input type="checkbox" checked={!!g.counter} onchange={(e) => setFlag('counter', (e.currentTarget as HTMLInputElement).checked)} />
        {t('engrave.f.counter')}
      </label>
      <NumField label={t('engrave.f.rotation')} hint={t('engrave.f.rotationHint')} field={f('rotation')} kind="angle" value={g.rotation} onchange={(v) => setGen('rotation', v)} />
    {:else if g.type === 'spirograph'}
      <p class="sub">{t('engrave.f.trochoid')}</p>
      <Segmented
        label={t('engrave.f.trochoid')}
        value={g.kind}
        options={[
          { id: 'hypo', label: t('engrave.f.hypo'), hint: t('engrave.f.hypoHint') },
          { id: 'epi', label: t('engrave.f.epi'), hint: t('engrave.f.epiHint') },
        ]}
        onchange={(v: 'hypo' | 'epi') => setGen('kind', v)}
      />
      <NumField label={t('engrave.f.ring')} hint={t('engrave.f.ringHint')} field={f('p')} kind="count" min={0} value={g.p} onchange={(v) => setGen('p', v)} />
      <NumField label={t('engrave.f.wheel')} hint={t('engrave.f.wheelHint')} field={f('q')} kind="count" min={0} value={g.q} onchange={(v) => setGen('q', v)} />
      <NumField label={t('engrave.f.pen')} hint={t('engrave.f.penHint')} field={f('pen')} kind="plain" decimals={2} step={0.05} min={0} value={g.pen} onchange={(v) => setGen('pen', v)} />
      <NumField label={t('engrave.f.outer')} hint={t('engrave.f.outerHint')} field={f('radius')} min={0} value={g.radius} onchange={(v) => setGen('radius', v)} />
      <NumField label={t('engrave.f.copies')} hint={t('engrave.f.copiesHint')} field={f('copies')} kind="count" min={0} value={g.copies} onchange={(v) => setGen('copies', v)} />
      {#if g.copies > 1}
        <NumField label={t('engrave.f.shrink')} hint={t('engrave.f.shrinkHint')} field={f('shrink')} min={0} value={g.shrink} onchange={(v) => setGen('shrink', v)} />
        <NumField label={t('engrave.f.turn')} hint={t('engrave.f.turnHint')} field={f('turn')} kind="angle" value={g.turn} onchange={(v) => setGen('turn', v)} />
      {/if}
      <NumField label={t('engrave.f.rotation')} hint={t('engrave.f.rotationHint')} field={f('rotation')} kind="angle" value={g.rotation} onchange={(v) => setGen('rotation', v)} />
    {:else if g.type === 'hobnail'}
      <Field label={t('engrave.f.cell')} hint={t('engrave.f.cellHint')}>
        <Segmented
          label={t('engrave.f.cell')}
          value={g.cell}
          options={[
            { id: 'square', label: t('engrave.f.square') },
            { id: 'diamond', label: t('engrave.f.diamond') },
          ]}
          onchange={(v: 'square' | 'diamond') => setGen('cell', v)}
        />
      </Field>
      <NumField label={t('engrave.f.spacing')} hint={t('engrave.f.lineSpacingHint')} field={f('spacing')} min={0} value={g.spacing} onchange={(v) => setGen('spacing', v)} />
      {#if g.cell === 'diamond'}
        <NumField label={t('engrave.f.angle')} hint={t('engrave.f.angleHint')} field={f('angle')} kind="angle" value={g.angle} onchange={(v) => setGen('angle', v)} />
      {/if}
      <NumField label={t('engrave.f.rotation')} hint={t('engrave.f.rotationHint')} field={f('rotation')} kind="angle" value={g.rotation} onchange={(v) => setGen('rotation', v)} />
    {/if}

    <p class="sub" use:tip={t('engrave.followHint')}>{t('engrave.follow')}</p>
    <div class="follow" role="group" aria-label={t('engrave.follow')}>
      {#each CHANNELS as ch (ch)}
        {@const on = !!layer.follow?.[ch]}
        {@const ok = generatorFollows(g.type, ch)}
        <button
          type="button"
          class:on
          aria-pressed={on}
          disabled={!ok && !on}
          use:tip={ok ? t(`engrave.followHints.${ch}`) : t('engrave.followUnsupported')}
          onclick={() => store.setEngraveFollow(layer.id, ch as Channel, !on)}>{t(`engrave.followItems.${ch}`)}</button
        >
      {/each}
    </div>
    {#if idle.length}
      <p class="note">{t('engrave.followIdle', { channels: idle.map((ch) => t(`channels.${ch}`)).join(', ') })}</p>
    {/if}
    {#if layer.follow?.morph && generatorFollows(g.type, 'morph')}
      <p class="sub" use:tip={t('engrave.blendHint')}>{t('engrave.blend')}</p>
      <GeneratorPicker {layer} blend />
      {@const b = layer.blend}
      {#if b}
        {@const setB = (field: string, v: number) => store.setEngraveBlendField(layer.id, field, v)}
        {#if b.type === 'waves'}
          <NumField label={t('engrave.waves.amplitude')} hint={t('engrave.waves.amplitudeHint')} field={f('blend.amplitude')} min={0} value={b.amplitude} onchange={(v) => setB('amplitude', v)} />
          <NumField label={t('engrave.waves.wavelength')} hint={t('engrave.waves.wavelengthHint')} field={f('blend.wavelength')} min={0} value={b.wavelength} onchange={(v) => setB('wavelength', v)} />
          <NumField label={t('engrave.waves.phase')} hint={t('engrave.waves.phaseHint')} field={f('blend.phase')} kind="angle" value={b.phase} onchange={(v) => setB('phase', v)} />
        {:else if b.type === 'rosette' || b.type === 'barleycorn' || b.type === 'moire' || b.type === 'compass'}
          <NumField label={b.type === 'compass' ? t('engrave.f.points') : t('engrave.f.lobes')} hint={b.type === 'compass' ? t('engrave.f.pointsHint') : t('engrave.f.lobesHint')} field={f('blend.lobes')} kind="count" min={0} value={b.lobes} onchange={(v) => setB('lobes', v)} />
          <NumField label={t('engrave.f.amplitude')} hint={t('engrave.f.amplitudeHint')} field={f('blend.amplitude')} min={0} value={b.amplitude} onchange={(v) => setB('amplitude', v)} />
          {#if b.type === 'compass'}
            <NumField label={t('engrave.f.sharpness')} hint={t('engrave.f.sharpnessHint')} field={f('blend.sharpness')} kind="plain" decimals={2} step={0.5} min={0} value={b.sharpness} onchange={(v) => setB('sharpness', v)} />
          {:else}
            <NumField label={t('engrave.f.phase')} hint={t('engrave.f.phaseHint')} field={f('blend.phase')} kind="angle" value={b.phase} onchange={(v) => setB('phase', v)} />
          {/if}
        {:else if b.type === 'hobnail'}
          <p class="note">{t('engrave.blendStraight')}</p>
        {/if}
      {/if}
    {/if}

    <p class="sub" use:tip={t('engrave.centerHint')}>{t('engrave.centerTitle')}</p>
    <Segmented
      label={t('engrave.centerTitle')}
      value={layer.center ? 'point' : 'mask'}
      options={[
        { id: 'mask', label: t('engrave.centerMask'), hint: t('engrave.centerMaskHint') },
        { id: 'point', label: t('engrave.centerPoint'), hint: t('engrave.centerPointHint') },
      ]}
      onchange={(v: 'mask' | 'point') => store.setEngraveCenter(layer.id, v)}
    />
    {#if layer.center}
      <NumField label={t('ctrl.cx')} field={f('center')} value={layer.center.x} onchange={(v) => setCenter('x', v)} />
      <NumField label={t('ctrl.cy')} field={f('center')} value={layer.center.y} onchange={(v) => setCenter('y', v)} />
    {/if}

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

  .follow {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 2px;
    padding: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  .follow button {
    height: calc(var(--control-h) - 6px);
    min-width: 0;
    padding: 0 6px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    border: 0;
    border-radius: 3px;
    background: transparent;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    font-weight: 500;
  }

  .follow button:hover:not(:disabled) {
    color: var(--text-primary);
    background: var(--bg-hover);
  }

  .follow button.on {
    background: var(--bg-elevated);
    color: var(--accent-text);
    box-shadow: inset 0 0 0 1px var(--accent);
  }

  .follow button:disabled {
    color: var(--text-muted);
    opacity: 0.5;
  }

  .draw {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--s2);
  }

  .roll {
    justify-content: center;
    white-space: nowrap;
    width: var(--control-h);
    padding: 0;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    cursor: pointer;
  }

  input[type='checkbox'] {
    accent-color: var(--accent);
    margin: 0;
  }
</style>
