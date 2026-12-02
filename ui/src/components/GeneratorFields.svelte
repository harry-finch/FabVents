<script lang="ts">
  // Réglages d'un générateur guilloché (R-033, R-034) : ceux du calque de
  // gravure choisi, ou de la source guillochée d'un Chemin (R-036).
  // `f` : champ d'un réglage dans les messages du moteur ; `set` et `flag`
  // modifient le générateur en une étape d'annulation.
  import NumField from './NumField.svelte';
  import Field from './Field.svelte';
  import Segmented from './Segmented.svelte';
  import Disclosure from './Disclosure.svelte';
  import { Dices } from '@lucide/svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';
  import { store } from '../lib/store.svelte';
  import { fmtLen } from '../lib/format';
  import { DISTORTION_DEFAULT, type Distortion, type EngraveGenerator, type GeneratorFlag, type SpiralsKind, type TileFit, type TruchetSymmetry, type TruchetTile } from '../lib/types';

  // `lines` : nombre de lignes des vagues sur le masque (R-050), donné par
  // le moteur ; `tiles` : réseau d'un Truchet ajusté au masque (R-052) ;
  // absents pour une source de Chemin.
  let {
    g,
    f,
    set,
    flag,
    lines,
    tiles,
  }: {
    g: EngraveGenerator;
    f: (name: string) => string | undefined;
    set: (field: string, v: unknown) => void;
    flag: (field: GeneratorFlag, on: boolean) => void;
    lines?: number;
    tiles?: TileFit;
  } = $props();

  /** Intensité de la distorsion (R-050) : 0 la retire (vagues régulières,
   *  au micron) ; la première fois, réglages de départ. */
  function setIntensity(v: number) {
    if (g.type !== 'waves') return;
    set('distortion', v === 0 ? undefined : { ...(g.distortion ?? DISTORTION_DEFAULT), intensity: v });
  }

  function setDistortion(d: Distortion, patch: Partial<Distortion>) {
    set('distortion', { ...d, ...patch });
  }
</script>

{#if g.type === 'waves'}
  <NumField label={t('engrave.waves.spacing')} hint={t('engrave.waves.spacingHint')} field={f('spacing')} min={0} value={g.spacing} onchange={(v) => set('spacing', v)} />
  {#if lines != null}
    <Field label={t('engrave.waves.lines')} hint={t('engrave.waves.linesHint')}>
      <span class="val tabular">{lines}</span>
    </Field>
  {/if}
  <NumField label={t('engrave.waves.amplitude')} hint={t('engrave.waves.amplitudeHint')} field={f('amplitude')} min={0} value={g.amplitude} onchange={(v) => set('amplitude', v)} />
  <NumField label={t('engrave.waves.wavelength')} hint={t('engrave.waves.wavelengthHint')} field={f('wavelength')} min={0} value={g.wavelength} onchange={(v) => set('wavelength', v)} />
  <NumField label={t('engrave.waves.phase')} hint={t('engrave.waves.phaseHint')} field={f('phase')} kind="angle" value={g.phase} onchange={(v) => set('phase', v)} />
  <NumField label={t('engrave.waves.angle')} hint={t('engrave.waves.angleHint')} field={f('angle')} kind="angle" value={g.angle} onchange={(v) => set('angle', v)} />
  <p class="sub" use:tip={t('engrave.waves.distortionHint')}>{t('engrave.waves.distortion')}</p>
  <NumField label={t('engrave.waves.intensity')} hint={t('engrave.waves.intensityHint')} field={f('distortion.intensity')} min={0} value={g.distortion?.intensity ?? 0} onchange={setIntensity} />
  {#if g.distortion}
    {@const d = g.distortion}
    <NumField label={t('engrave.waves.scale')} hint={t('engrave.waves.scaleHint')} field={f('distortion.scale')} min={0} value={d.scale} onchange={(v) => setDistortion(d, { scale: v })} />
    <Field label={t('engrave.waves.octaves')} hint={t('engrave.waves.octavesHint')}>
      <Segmented label={t('engrave.waves.octaves')} value={String(d.octaves)} options={['1', '2', '3', '4'].map((id) => ({ id, label: id }))} onchange={(v: string) => setDistortion(d, { octaves: Number(v) })} />
    </Field>
    <Field label={t('engrave.seed')} hint={t('engrave.waves.seedHint')}>
      <span class="val tabular">{d.seed}</span>
      <button class="btn quiet grow-right" type="button" use:tip={t('engrave.reroll')} onclick={() => setDistortion(d, { seed: (d.seed % 99999) + 1 })}><Dices size={14} /> {t('ctrl.rerollShort')}</button>
    </Field>
  {/if}
{:else if g.type === 'rosette' || g.type === 'barleycorn' || g.type === 'moire'}
  <NumField label={t('engrave.f.lobes')} hint={t('engrave.f.lobesHint')} field={f('lobes')} kind="count" min={0} value={g.lobes} onchange={(v) => set('lobes', v)} />
  {#if g.type === 'moire'}
    <Field label={t('engrave.f.symmetry')} hint={t('engrave.f.symmetryHint')}>
      <Segmented label={t('engrave.f.symmetry')} value={String(g.symmetry)} options={['1', '2', '3', '4'].map((id) => ({ id, label: id }))} onchange={(v: string) => set('symmetry', Number(v))} />
    </Field>
  {/if}
  <NumField label={g.type === 'moire' ? t('engrave.f.clear') : t('engrave.f.radius')} hint={g.type === 'moire' ? t('engrave.f.clearHint') : t('engrave.f.radiusHint')} field={f('radius')} min={0} value={g.radius} onchange={(v) => set('radius', v)} />
  <NumField label={t('engrave.f.spacing')} hint={t('engrave.f.spacingHint')} field={f('spacing')} min={0} value={g.spacing} onchange={(v) => set('spacing', v)} />
  <NumField label={t('engrave.f.amplitude')} hint={t('engrave.f.amplitudeHint')} field={f('amplitude')} min={0} value={g.amplitude} onchange={(v) => set('amplitude', v)} />
  <NumField label={t('engrave.f.phase')} hint={t('engrave.f.phaseHint')} field={f('phase')} kind="angle" value={g.phase} onchange={(v) => set('phase', v)} />
  {#if g.type === 'rosette'}
    <Disclosure id="engrave.rosette" label={t('engrave.f.more')}>
      <NumField label={t('engrave.f.damping')} hint={t('engrave.f.dampingHint')} field={f('damping')} kind="percent" decimals={0} step={5} min={0} value={g.damping} onchange={(v) => set('damping', v)} />
      <NumField label={t('engrave.f.harmonic')} hint={t('engrave.f.harmonicHint')} field={f('harmonic')} min={0} value={g.harmonic} onchange={(v) => set('harmonic', v)} />
      <NumField label={t('engrave.f.rank')} hint={t('engrave.f.rankHint')} field={f('rank')} kind="count" min={0} value={g.rank} onchange={(v) => set('rank', v)} />
    </Disclosure>
  {/if}
{:else if g.type === 'compass'}
  <NumField label={t('engrave.f.points')} hint={t('engrave.f.pointsHint')} field={f('lobes')} kind="count" min={0} value={g.lobes} onchange={(v) => set('lobes', v)} />
  <NumField label={t('engrave.f.radius')} hint={t('engrave.f.radiusHint')} field={f('radius')} min={0} value={g.radius} onchange={(v) => set('radius', v)} />
  <NumField label={t('engrave.f.spacing')} hint={t('engrave.f.spacingHint')} field={f('spacing')} min={0} value={g.spacing} onchange={(v) => set('spacing', v)} />
  <NumField label={t('engrave.f.amplitude')} hint={t('engrave.f.amplitudeHint')} field={f('amplitude')} min={0} value={g.amplitude} onchange={(v) => set('amplitude', v)} />
  <NumField label={t('engrave.f.sharpness')} hint={t('engrave.f.sharpnessHint')} field={f('sharpness')} kind="plain" decimals={2} step={0.5} min={0} value={g.sharpness} onchange={(v) => set('sharpness', v)} />
  <NumField label={t('engrave.f.rotation')} hint={t('engrave.f.rotationHint')} field={f('rotation')} kind="angle" value={g.rotation} onchange={(v) => set('rotation', v)} />
{:else if g.type === 'sunburst'}
  <NumField label={t('engrave.f.rays')} hint={t('engrave.f.raysHint')} field={f('rays')} kind="count" min={0} value={g.rays} onchange={(v) => set('rays', v)} />
  <NumField label={t('engrave.f.start')} hint={t('engrave.f.startHint')} field={f('radius')} min={0} value={g.radius} onchange={(v) => set('radius', v)} />
  <NumField label={t('engrave.f.twist')} hint={t('engrave.f.twistHint')} field={f('twist')} kind="angle" value={g.twist} onchange={(v) => set('twist', v)} />
  <NumField label={t('engrave.f.amplitude')} hint={t('engrave.f.rayAmplitudeHint')} field={f('amplitude')} min={0} value={g.amplitude} onchange={(v) => set('amplitude', v)} />
  <NumField label={t('engrave.f.wavelength')} hint={t('engrave.f.wavelengthHint')} field={f('wavelength')} min={0} value={g.wavelength} onchange={(v) => set('wavelength', v)} />
  <NumField label={t('engrave.f.rotation')} hint={t('engrave.f.rotationHint')} field={f('rotation')} kind="angle" value={g.rotation} onchange={(v) => set('rotation', v)} />
{:else if g.type === 'spirals'}
  <p class="sub">{t('engrave.f.spiral')}</p>
  <Segmented
    label={t('engrave.f.spiral')}
    value={g.kind}
    options={[
      { id: 'archimedean', label: t('engrave.f.archimedean'), hint: t('engrave.f.archimedeanHint') },
      { id: 'logarithmic', label: t('engrave.f.logarithmic'), hint: t('engrave.f.logarithmicHint') },
    ]}
    onchange={(v: SpiralsKind) => set('kind', v)}
  />
  <NumField label={t('engrave.f.arms')} hint={t('engrave.f.armsHint')} field={f('arms')} kind="count" min={0} value={g.arms} onchange={(v) => set('arms', v)} />
  <NumField label={t('engrave.f.radius')} hint={t('engrave.f.radiusHint')} field={f('radius')} min={0} value={g.radius} onchange={(v) => set('radius', v)} />
  {#if g.kind === 'archimedean'}
    <NumField label={t('engrave.f.pitch')} hint={t('engrave.f.pitchHint')} field={f('pitch')} min={0} value={g.pitch} onchange={(v) => set('pitch', v)} />
  {:else}
    <label class="check" use:tip={t('engrave.f.goldenHint')}>
      <input type="checkbox" checked={!!g.golden} onchange={(e) => flag('golden', (e.currentTarget as HTMLInputElement).checked)} />
      {t('engrave.f.golden')}
    </label>
    {#if !g.golden}
      <NumField label={t('engrave.f.growth')} hint={t('engrave.f.growthHint')} field={f('growth')} kind="plain" unit="×" decimals={2} step={0.1} min={0} value={g.growth} onchange={(v) => set('growth', v)} />
    {/if}
  {/if}
  <NumField label={t('engrave.f.amplitude')} hint={t('engrave.f.spiralAmplitudeHint')} field={f('amplitude')} min={0} value={g.amplitude} onchange={(v) => set('amplitude', v)} />
  {#if g.amplitude > 0}
    <NumField label={t('engrave.f.undulations')} hint={t('engrave.f.undulationsHint')} field={f('lobes')} kind="count" min={0} value={g.lobes} onchange={(v) => set('lobes', v)} />
  {/if}
  <label class="check" use:tip={t('engrave.f.counterHint')}>
    <input type="checkbox" checked={!!g.counter} onchange={(e) => flag('counter', (e.currentTarget as HTMLInputElement).checked)} />
    {t('engrave.f.counter')}
  </label>
  <NumField label={t('engrave.f.rotation')} hint={t('engrave.f.rotationHint')} field={f('rotation')} kind="angle" value={g.rotation} onchange={(v) => set('rotation', v)} />
{:else if g.type === 'spirograph'}
  <p class="sub">{t('engrave.f.trochoid')}</p>
  <Segmented
    label={t('engrave.f.trochoid')}
    value={g.kind}
    options={[
      { id: 'hypo', label: t('engrave.f.hypo'), hint: t('engrave.f.hypoHint') },
      { id: 'epi', label: t('engrave.f.epi'), hint: t('engrave.f.epiHint') },
    ]}
    onchange={(v: 'hypo' | 'epi') => set('kind', v)}
  />
  <NumField label={t('engrave.f.ring')} hint={t('engrave.f.ringHint')} field={f('p')} kind="count" min={0} value={g.p} onchange={(v) => set('p', v)} />
  <NumField label={t('engrave.f.wheel')} hint={t('engrave.f.wheelHint')} field={f('q')} kind="count" min={0} value={g.q} onchange={(v) => set('q', v)} />
  <NumField label={t('engrave.f.pen')} hint={t('engrave.f.penHint')} field={f('pen')} kind="plain" decimals={2} step={0.05} min={0} value={g.pen} onchange={(v) => set('pen', v)} />
  <NumField label={t('engrave.f.outer')} hint={t('engrave.f.outerHint')} field={f('radius')} min={0} value={g.radius} onchange={(v) => set('radius', v)} />
  <NumField label={t('engrave.f.copies')} hint={t('engrave.f.copiesHint')} field={f('copies')} kind="count" min={0} value={g.copies} onchange={(v) => set('copies', v)} />
  {#if g.copies > 1}
    <NumField label={t('engrave.f.shrink')} hint={t('engrave.f.shrinkHint')} field={f('shrink')} min={0} value={g.shrink} onchange={(v) => set('shrink', v)} />
    <NumField label={t('engrave.f.turn')} hint={t('engrave.f.turnHint')} field={f('turn')} kind="angle" value={g.turn} onchange={(v) => set('turn', v)} />
  {/if}
  <NumField label={t('engrave.f.rotation')} hint={t('engrave.f.rotationHint')} field={f('rotation')} kind="angle" value={g.rotation} onchange={(v) => set('rotation', v)} />
{:else if g.type === 'hobnail'}
  <Field label={t('engrave.f.cell')} hint={t('engrave.f.cellHint')}>
    <Segmented
      label={t('engrave.f.cell')}
      value={g.cell}
      options={[
        { id: 'square', label: t('engrave.f.square') },
        { id: 'diamond', label: t('engrave.f.diamond') },
      ]}
      onchange={(v: 'square' | 'diamond') => set('cell', v)}
    />
  </Field>
  <NumField label={t('engrave.f.spacing')} hint={t('engrave.f.lineSpacingHint')} field={f('spacing')} min={0} value={g.spacing} onchange={(v) => set('spacing', v)} />
  {#if g.cell === 'diamond'}
    <NumField label={t('engrave.f.angle')} hint={t('engrave.f.angleHint')} field={f('angle')} kind="angle" value={g.angle} onchange={(v) => set('angle', v)} />
  {/if}
  <NumField label={t('engrave.f.rotation')} hint={t('engrave.f.rotationHint')} field={f('rotation')} kind="angle" value={g.rotation} onchange={(v) => set('rotation', v)} />
{:else if g.type === 'truchet'}
  <p class="sub" use:tip={t('engrave.truchet.tileHint')}>{t('engrave.truchet.tile')}</p>
  <Segmented
    label={t('engrave.truchet.tile')}
    value={g.tile}
    options={[
      { id: 'arcs', label: t('engrave.truchet.arcs'), hint: t('engrave.truchet.arcsHint') },
      { id: 'diagonals', label: t('engrave.truchet.diagonals'), hint: t('engrave.truchet.diagonalsHint') },
    ]}
    onchange={(v: TruchetTile) => set('tile', v)}
  />
  <label class="check" use:tip={t(g.tile === 'diagonals' ? 'engrave.truchet.closedEdgeDiagonalsHint' : 'engrave.truchet.closedEdgeHint')}>
    <input type="checkbox" checked={!!g.closed_edge} onchange={(e) => flag('closed_edge', (e.currentTarget as HTMLInputElement).checked)} />
    {t('engrave.truchet.closedEdge')}
  </label>
  <NumField label={t('engrave.truchet.side')} hint={t(g.fit_mask ? 'engrave.truchet.sideFitHint' : 'engrave.truchet.sideHint')} field={f('side')} min={0} value={g.side} onchange={(v) => set('side', v)} />
  <label class="check" use:tip={t('engrave.truchet.fitMaskHint')}>
    <input type="checkbox" checked={!!g.fit_mask} onchange={(e) => flag('fit_mask', (e.currentTarget as HTMLInputElement).checked)} />
    {t('engrave.truchet.fitMask')}
  </label>
  {#if g.fit_mask && tiles}
    <Field label={t('engrave.truchet.realSide')} hint={t('engrave.truchet.realSideHint')}>
      <span class="val tabular">{fmtLen(tiles.side, store.units)}</span>
      <span class="muted tabular">{tiles.columns} × {tiles.rows}</span>
    </Field>
  {/if}
  <NumField label={t('engrave.truchet.proportion')} hint={t('engrave.truchet.proportionHint')} kind="percent" decimals={0} step={5} field={f('proportion')} min={0} max={1} value={g.proportion} onchange={(v) => set('proportion', v)} />
  <Field label={t('engrave.seed')} hint={t('engrave.truchet.seedHint')}>
    <span class="val tabular">{g.seed}</span>
    <button class="btn quiet grow-right" type="button" use:tip={t('engrave.reroll')} onclick={() => set('seed', (g.seed % 99999) + 1)}><Dices size={14} /> {t('ctrl.rerollShort')}</button>
  </Field>
  <p class="sub" use:tip={t('engrave.truchet.symmetryHint')}>{t('engrave.truchet.symmetry')}</p>
  <Segmented
    label={t('engrave.truchet.symmetry')}
    value={g.symmetry ?? 'none'}
    options={[
      { id: 'none', label: t('engrave.truchet.symNone'), hint: t('engrave.truchet.symNoneHint') },
      { id: 'vertical', label: t('engrave.truchet.symVertical'), hint: t('engrave.truchet.symVerticalHint') },
      { id: 'horizontal', label: t('engrave.truchet.symHorizontal'), hint: t('engrave.truchet.symHorizontalHint') },
      { id: 'both', label: t('engrave.truchet.symBoth'), hint: t('engrave.truchet.symBothHint') },
    ]}
    onchange={(v: TruchetSymmetry) => set('symmetry', v === 'none' ? undefined : v)}
  />
  <NumField label={t('engrave.truchet.angle')} hint={t('engrave.truchet.angleHint')} field={f('angle')} kind="angle" value={g.angle} onchange={(v) => set('angle', v)} />
  <Disclosure id="engrave.truchet" label={t('engrave.truchet.offset')}>
    {@const offHint = t(g.fit_mask ? 'engrave.truchet.offsetFitHint' : 'engrave.truchet.offsetHint')}
    <NumField label={t('engrave.truchet.offsetX')} hint={offHint} field={f('offset_x')} disabled={!!g.fit_mask} value={g.offset_x} onchange={(v) => set('offset_x', v)} />
    <NumField label={t('engrave.truchet.offsetY')} hint={offHint} field={f('offset_y')} disabled={!!g.fit_mask} value={g.offset_y} onchange={(v) => set('offset_y', v)} />
  </Disclosure>
{/if}

<style>
  .val {
    color: var(--text-primary);
  }

  .muted {
    margin-left: auto;
    color: var(--text-secondary);
  }

  .grow-right {
    margin-left: auto;
  }

  .sub {
    margin: var(--s1) 0 0;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
  }

  .check {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 24px;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    cursor: pointer;
  }

  input[type='checkbox'] {
    accent-color: var(--accent);
    margin: 0;
  }
</style>
