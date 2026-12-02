<script lang="ts">
  // Panneau gauche : le motif (plaque, disposition, forme, bords,
  // fabrication) et la gravure. Chaque valeur modifie le projet en une étape d'annulation.
  import Section from './Section.svelte';
  import NumField from './NumField.svelte';
  import Field from './Field.svelte';
  import Segmented from './Segmented.svelte';
  import Disclosure from './Disclosure.svelte';
  import ShapeGlyph from './ShapeGlyph.svelte';
  import LayoutPicker from './LayoutPicker.svelte';
  import EngravingSection from './EngravingSection.svelte';
  import GeneratorPicker from './GeneratorPicker.svelte';
  import GeneratorFields from './GeneratorFields.svelte';
  import EngravePresets from './EngravePresets.svelte';
  import { Dices, PenTool, Spline, Upload, Ban, Triangle, Crosshair, Image, Shapes, CircleDot, ScanEye } from '@lucide/svelte';
  import { pickImage, pickOutline } from '../lib/files';
  import { advancedSummary, joinSummary, pitchModeNeutral, pitchModeSummary, scatterSummary, showTargets, stepSummary, variationsSummary, zoneSummary, type SummaryPart } from '../lib/disclosure';
  import { numTrim } from '../lib/format';
  import { toCustom } from '../lib/shapes';
  import { triangleTiling } from '../lib/geometry';
  import { store } from '../lib/store.svelte';
  import { t, type Key } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';
  import { roving } from '../lib/roving';
  import { FREE_PITCH, NO_SCATTER, baseSpacing, isLinkable, pitchLink, shapesHoles, turingOriented, type GeneratorFlag, type TuringPreset, type TruchetTile, type VeinRoots, type PitchLink, type PitchMode, type AlternateMode, type GridWave, type RingPolygon, type SpiralKind, type SpiralSpacing, type WaveAxis, type EdgeMode, type FlowEnds, type FlowLayout, type Vec2, type GridPattern, type MeshCell, type PathSourceType, type Outline, type PolarCount, type PolarOrient, type Scatter, type ShapeKind, type ShapeType, type Zone } from '../lib/types';
  import { peeked, type Peek } from '../lib/pickers';

  const p = $derived(store.p);
  const l = $derived(p.layout);
  /** Perforations actives (R-038) ; décochées, disposition, forme et bords
   *  sont grisés et gardés tels quels. */
  const perforate = $derived(p.perforate !== false);
  const kind = $derived(p.shape.kind);

  /** Résumé d'un repli non neutre (R-043), nombres dans la langue courante. */
  const sum = (parts: SummaryPart[]) =>
    joinSummary(parts, (k, prm) => t(k as Key, prm && Object.fromEntries(Object.entries(prm).map(([a, v]) => [a, typeof v === 'number' ? numTrim(v, 2) : v]))));

  const scatter = $derived(p.shape.scatter ?? NO_SCATTER);
  /** Réglage de la dispersion (forme). */
  function setScatter(field: keyof Scatter, v: number) {
    store.edit((q) => {
      q.shape.scatter = { ...(q.shape.scatter ?? NO_SCATTER), [field]: v };
    }, `shape.scatter.${field}`);
  }

  /** Champ de la disposition courante (le champ n'est montré que pour les modes qui l'ont). */
  function setL(field: string, v: number | boolean | string) {
    store.edit((q) => {
      (q.layout as unknown as Record<string, unknown>)[field] = v;
    }, `layout.${field}`);
  }

  /** Mode de pas (R-031) : libre, proportionnel ou écart constant. Revenu
   *  au pas libre avec les valeurs par défaut, le champ disparaît du projet. */
  const link = $derived(pitchLink(l));
  const linked = $derived(link != null && link.mode !== 'free');
  function setLinkMode(mode: PitchMode) {
    store.edit((q) => {
      const ql = q.layout;
      if (!isLinkable(ql)) return;
      const next: PitchLink = { ...FREE_PITCH, ...(ql.pitch_link ?? {}), mode };
      if ((Object.keys(FREE_PITCH) as (keyof PitchLink)[]).every((k) => next[k] === FREE_PITCH[k])) delete ql.pitch_link;
      else ql.pitch_link = next;
    }, 'layout.pitch_link.mode');
  }
  type LinkValue = 'factor' | 'factor_across' | 'gap' | 'gap_across';
  function setLink(field: LinkValue, v: number) {
    store.edit((q) => {
      const ql = q.layout;
      if (isLinkable(ql)) ql.pitch_link = { ...FREE_PITCH, ...(ql.pitch_link ?? {}), [field]: v };
    }, `layout.pitch_link.${field}`);
  }
  /** Nom de l'axe d'une valeur liée, selon la disposition (aucun : pas seul). */
  const alongAxis = $derived(l.mode === 'grid' && l.pattern !== 'hexagonal' ? 'x' : null);
  const acrossAxis = $derived(
    l.mode === 'grid' ? 'y' : l.mode === 'spiral' ? 'turns' : l.mode === 'concentric' ? 'rings' : l.mode === 'cross_hatch' || l.mode === 'path' || l.mode === 'contour' ? 'rows' : null,
  );
  /** Les distances « le long » suivent-elles la taille locale (dispositions
   *  qui suivent le canal Espacement) ou la taille de base ? */
  const localPitch = $derived(baseSpacing(l) != null);

  /** Alternance de la grille : mode (« aucune » la retire), puis ses réglages. */
  function setAlternateMode(mode: AlternateMode | 'none') {
    store.edit((q) => {
      if (q.layout.mode !== 'grid') return;
      if (mode === 'none') delete q.layout.alternate;
      else q.layout.alternate = { ...(q.layout.alternate ?? { rotation: 90, offset_x: 0, offset_y: 0 }), mode };
    }, 'layout.alternate.mode');
  }
  function setAlternate(field: 'rotation' | 'offset_x' | 'offset_y', v: number) {
    store.edit((q) => {
      if (q.layout.mode === 'grid' && q.layout.alternate) q.layout.alternate[field] = v;
    }, `layout.alternate.${field}`);
  }

  /** Ondulation de la grille : axe (« aucune » la retire), puis ses réglages.
   *  Première ondulation : amplitude d'un quart du pas des lignes, longueur
   *  d'onde de cinq pas le long des lignes. */
  function setWaveAxis(axis: WaveAxis | 'none') {
    store.edit((q) => {
      const g = q.layout;
      if (g.mode !== 'grid') return;
      if (axis === 'none') {
        delete g.wave;
        return;
      }
      const py = g.pattern === 'hexagonal' ? (g.pitch_x * Math.sqrt(3)) / 2 : g.pitch_y;
      const across = axis === 'rows' ? py : g.pitch_x;
      const along = axis === 'rows' ? g.pitch_x : py;
      const r = (v: number) => Math.round(v * 10) / 10;
      g.wave = { ...(g.wave ?? { amplitude: r(across / 4), wavelength: r(along * 5), phase: 0, along: true, orient: true }), axis };
    }, 'layout.wave.axis');
  }
  function setWave<K extends keyof GridWave>(field: K, v: GridWave[K]) {
    store.edit((q) => {
      if (q.layout.mode === 'grid' && q.layout.wave) q.layout.wave[field] = v;
    }, `layout.wave.${field}`);
  }

  /** Type de spirale et répartition : la spirale logarithmique et
   *  l'espacement proportionnel partent d'un rayon non nul ; un départ nul
   *  devient l'espacement (le champ reste modifiable). */
  function setSpiral(field: 'kind' | 'spacing_mode', v: SpiralKind | SpiralSpacing) {
    store.edit((q) => {
      const sp = q.layout;
      if (sp.mode !== 'spiral') return;
      if (field === 'kind') sp.kind = v as SpiralKind;
      else sp.spacing_mode = v as SpiralSpacing;
      const needsStart = sp.kind === 'logarithmic' || sp.spacing_mode === 'proportional';
      if (needsStart && sp.start <= 0) sp.start = sp.spacing;
    }, `layout.${field}`);
  }

  /** Forme des anneaux : cercle (retire le polygone) ou polygone. */
  function setRingShape(shape: 'circle' | 'polygon') {
    store.edit((q) => {
      const c = q.layout;
      if (c.mode !== 'concentric') return;
      if (shape === 'circle') delete c.polygon;
      else c.polygon ??= { sides: 6, rotation: 0, vertices: true };
    }, 'layout.polygon');
  }
  function setPolygon<K extends keyof RingPolygon>(field: K, v: RingPolygon[K]) {
    store.edit((q) => {
      if (q.layout.mode === 'concentric' && q.layout.polygon) q.layout.polygon[field] = v;
    }, `layout.polygon.${field}`);
  }

  /** Triangles alternés qui pavent la plaque : grille carrée en damier,
   *  rotation 180°, pas et décalage calculés pour une nervure égale à la
   *  nervure mini (1 mm si elle est nulle) ; la taille du triangle est gardée. */
  function tileTriangles() {
    store.edit((q) => {
      if (q.layout.mode !== 'grid') return;
      if (Math.abs(q.shape.rotation / 60 - Math.round(q.shape.rotation / 60)) > 1e-9) q.shape.rotation = 0;
      const rib = q.fabrication.min_bridge > 0 ? q.fabrication.min_bridge : 1;
      const tri = triangleTiling(q.shape.size, rib, q.shape.rotation);
      q.layout.pattern = 'square';
      q.layout.pitch_x = tri.pitch_x;
      q.layout.pitch_y = tri.pitch_y;
      q.layout.alternate = { mode: 'checker', rotation: 180, offset_x: 0, offset_y: tri.offset_y };
    });
  }

  function setOutline(v: Outline) {
    if (v === 'custom' && !(p.plate.custom?.length ?? 0)) {
      pickOutline();
      return;
    }
    store.edit((q) => (q.plate.outline = v));
  }

  const zone = $derived<Zone>(p.plate.zone ?? { type: 'plate' });
  function setZone(type: Zone['type']) {
    const ext = store.plateExtent();
    const center = { x: ext.x / 2, y: ext.y / 2 };
    const r = (v: number) => Math.round(v * 10) / 10;
    store.edit((q) => {
      if (type === 'plate') delete q.plate.zone;
      else if (type === 'circle') q.plate.zone = { type, center, diameter: r(0.8 * Math.min(ext.x, ext.y)) };
      else q.plate.zone = { type, center, width: r(0.8 * ext.x), height: r(0.8 * ext.y), corner: 4 };
    });
  }
  function setZoneField(field: string, v: number) {
    store.edit((q) => {
      const z = q.plate.zone as unknown as Record<string, unknown> | undefined;
      if (!z) return;
      if (field === 'cx' || field === 'cy') {
        const c = z.center as { x: number; y: number };
        z.center = field === 'cx' ? { ...c, x: v } : { ...c, y: v };
      } else z[field] = v;
    }, `zone.${field}`);
  }

  /** Le long du contour : retrait automatique (un demi-pas) ou réglé ; le
   *  retrait réglé part du demi-pas courant. */
  function setAutoStart(auto: boolean) {
    store.edit((q) => {
      const c = q.layout;
      if (c.mode !== 'contour') return;
      if (auto) delete c.start;
      else c.start = Math.round((c.pitch / 2) * 100) / 100;
    }, 'layout.start');
  }

  // ---- Source guillochée du Chemin (R-036)

  function setSourceGen(field: string, v: unknown) {
    store.editPathSource((s) => {
      const g = s.generator as unknown as Record<string, unknown>;
      if (v === undefined) delete g[field];
      else g[field] = v;
    }, field);
  }
  /** Option du générateur (absente quand elle est fausse, comme dans le fichier). */
  function setSourceFlag(field: GeneratorFlag, on: boolean) {
    store.editPathSource((s) => {
      const g = s.generator as unknown as Record<string, unknown>;
      if (on) g[field] = true;
      else delete g[field];
    });
  }
  function setSourceCenter(axis: 'x' | 'y', v: number) {
    store.editPathSource((s) => {
      if (s.center) s.center = { ...s.center, [axis]: v };
    }, `center.${axis}`);
  }
  function setSourceDial(field: 'outer' | 'inner' | 'cx' | 'cy', v: number) {
    store.editPathSource((s) => {
      const m = s.mask;
      if (m.type !== 'dial') return;
      if (field === 'cx') m.center = { ...m.center, x: v };
      else if (field === 'cy') m.center = { ...m.center, y: v };
      else m[field] = v;
    }, `mask.${field}`);
  }

  function drawPath() {
    store.setTab('path');
    store.tool = 'curve';
  }

  /** Truchet : le canal Morphing est-il piloté (il impose alors l'orientation) ? */
  const morphDriven = $derived(p.controllers.some((c) => c.morph));
  /** Fixations : nombre d'éléments ; sans élément, onglet Fixations et outil Point. */
  const featureCount = $derived(p.features?.length ?? 0);
  function addFeature() {
    store.setTab('plate');
    store.tool = 'point';
  }
  /** Morphing : onglet Morphing du canevas, outil Point pour poser un contrôleur. */
  function startMorph() {
    store.setTab('morph');
    store.tool = 'point';
  }
  /** Truchet : orienter les tuiles par une image (onglet Morphing, import). */
  function orientByImage() {
    store.setTab('morph');
    pickImage();
  }

  /** Champ optionnel de la disposition : retiré du projet à sa valeur par défaut. */
  function setOptional(field: string, v: number, dflt: number) {
    store.edit((q) => {
      const ql = q.layout as unknown as Record<string, unknown>;
      if (v === dflt) delete ql[field];
      else ql[field] = v;
    }, `layout.${field}`);
  }

  /** Voronoï : étirement (1 : retiré du projet, avec sa direction). */
  function setStretch(v: number) {
    store.edit((q) => {
      if (q.layout.mode !== 'voronoi') return;
      if (v === 1) {
        delete q.layout.stretch;
        delete q.layout.stretch_angle;
      } else q.layout.stretch = v;
    }, 'layout.stretch');
  }

  // ---- Lignes fluides (R-025)

  /** Milieu de l'emprise de la plaque (centre par défaut du tourbillon). */
  function plateMiddle(): Vec2 {
    const e = store.plateExtent();
    return { x: Math.round(e.x * 5) / 10, y: Math.round(e.y * 5) / 10 };
  }
  /** Plus petite dimension de la plaque, base des échelles par défaut. */
  const plateSide = () => {
    const e = store.plateExtent();
    return Math.min(e.x, e.y);
  };
  const round1 = (v: number) => Math.max(1, Math.round(v));

  function setFlow<K extends 'turbulence' | 'wave' | 'swirl' | 'fill'>(field: K, v: FlowLayout[K] | undefined) {
    store.edit((q) => {
      if (q.layout.mode !== 'flow') return;
      if (v === undefined || v === false) delete q.layout[field];
      else q.layout[field] = v;
    }, `layout.${field}`);
  }
  const setFlowFill = (on: boolean) => setFlow('fill', on || undefined);
  function setFlowSwirl(on: boolean) {
    if (l.mode !== 'flow') return;
    setFlow('swirl', on ? (l.swirl ?? { center: plateMiddle(), inward: 0 }) : undefined);
  }
  /** Amplitude de la turbulence : 0 la retire ; la première fois, échelle d'un tiers de la plaque. */
  function setTurbulenceAmplitude(v: number) {
    if (l.mode !== 'flow') return;
    setFlow('turbulence', v === 0 ? undefined : { ...(l.turbulence ?? { scale: round1(plateSide() / 3), seed: 1 }), amplitude: v });
  }
  /** Amplitude de l'ondulation : 0 la retire ; la première fois, période d'un tiers de la plaque. */
  function setWaveAmplitude(v: number) {
    if (l.mode !== 'flow') return;
    setFlow('wave', v === 0 ? undefined : { ...(l.wave ?? { wavelength: round1(plateSide() / 3) }), amplitude: v });
  }

  type FlowPreset = 'calm' | 'sweep' | 'swirl';
  /** Réglages d'un préréglage : direction, turbulence, ondulation, semis complet.
   *  L'écart, la largeur, les extrémités, l'angle de base et le tirage restent. */
  function flowPresetOf(id: FlowPreset, f: FlowLayout): Pick<FlowLayout, 'turbulence' | 'wave' | 'swirl' | 'fill'> {
    const m = plateSide();
    const seed = f.turbulence?.seed ?? 1;
    switch (id) {
      case 'calm':
        return { fill: true, turbulence: { amplitude: 10, scale: round1(m * 0.6), seed }, wave: { amplitude: 15, wavelength: round1(m / 3) } };
      case 'sweep':
        return { fill: true, turbulence: { amplitude: 35, scale: round1(m / 3), seed } };
      case 'swirl':
        return { fill: true, swirl: { center: f.swirl?.center ?? plateMiddle(), inward: 20 } };
    }
  }
  /** Préréglage dont les réglages sont ceux de la disposition (sinon aucun). */
  const flowPreset = $derived.by(() => {
    if (l.mode !== 'flow') return '';
    const cur = JSON.stringify([l.turbulence ?? null, l.wave ?? null, l.swirl ?? null, !!l.fill]);
    return (['calm', 'sweep', 'swirl'] as FlowPreset[]).find((id) => {
      const v = flowPresetOf(id, l);
      return JSON.stringify([v.turbulence ?? null, v.wave ?? null, v.swirl ?? null, !!v.fill]) === cur;
    }) ?? '';
  });
  function applyFlowPreset(id: FlowPreset) {
    if (l.mode !== 'flow') return;
    const v = flowPresetOf(id, l);
    store.edit((q) => {
      if (q.layout.mode !== 'flow') return;
      const f = q.layout;
      delete f.turbulence;
      delete f.wave;
      delete f.swirl;
      Object.assign(f, v);
    }, 'layout.flow.preset');
  }

  /** Nervures : poser une racine (outil Point dans l'onglet Racines). */
  function placeRoot() {
    store.setTab('path');
    store.tool = 'point';
  }

  const SHAPES: ShapeType[] = ['circle', 'rectangle', 'polygon', 'star', 'slot', 'ellipse', 'diamond', 'cross', 'chevron', 'leaf', 'bridged_ring', 'custom'];
  /** Formes possibles comme cible du canal Morphing (l'anneau à ponts a plusieurs pièces). */
  const TARGETS = SHAPES.filter((s) => s !== 'bridged_ring');
  // Nom écrit sous les grilles de formes (R-046) : la forme choisie, ou
  // celle survolée / focalisée.
  let shapePeek = $state<Peek<ShapeType>>({ hover: null, focus: null });
  let targetPeek = $state<Peek<ShapeType | 'none'>>({ hover: null, focus: null });
  function peekOn<T extends string>(peek: Peek<T>, v: T) {
    return {
      onpointerenter: () => (peek.hover = v),
      onpointerleave: () => (peek.hover = null),
      onfocus: () => (peek.focus = v),
      onblur: () => (peek.focus = null),
    };
  }
  const shapeName = (s: ShapeType | 'none') => (s === 'none' ? t('shape.noTarget') : t(`shape.types.${s}`));
  const DEFAULT_KIND: Record<ShapeType, ShapeKind> = {
    circle: { type: 'circle' },
    rectangle: { type: 'rectangle', aspect: 0.6, corner: 0.5 },
    polygon: { type: 'polygon', sides: 6 },
    star: { type: 'star', points: 5, inner: 0.5 },
    slot: { type: 'slot', aspect: 0.35 },
    ellipse: { type: 'ellipse', aspect: 0.6 },
    diamond: { type: 'diamond', aspect: 1.5, corner: 0.3 },
    cross: { type: 'cross', arm: 0.3, corner: 0.3 },
    chevron: { type: 'chevron', opening: 90, thickness: 0.15, corner: 0.2 },
    leaf: { type: 'leaf', aspect: 0.5, tip: 0.3 },
    bridged_ring: { type: 'bridged_ring', width: 0.2, bridges: 3, bridge: 1 },
    custom: { type: 'custom', layers: [], pivot: { x: 0, y: 0 } },
  };

  /** Rapport d'une forme réglé par une longueur (mm) : longueur / taille. */
  const ratio = (v: number, size: number) => (size > 0 ? v / size : 1);
  /** Modifie un paramètre de la forme si elle est toujours du type `type`. */
  function setKind<T extends ShapeType>(type: T, field: string, f: (k: Extract<ShapeKind, { type: T }>, size: number) => void) {
    store.edit((q) => {
      if (q.shape.kind.type === type) f(q.shape.kind as Extract<ShapeKind, { type: T }>, q.shape.size);
    }, field);
  }

  /** Forme choisie ; « dessinée » part de la forme actuelle et ouvre l'atelier. */
  function setShape(type: ShapeType) {
    if (type === kind.type) {
      if (type === 'custom') store.workshop = 'kind';
      return;
    }
    store.edit((q) => {
      q.shape.kind = type === 'custom' ? { type: 'custom', ...toCustom(q.shape.kind, q.shape.size) } : structuredClone(DEFAULT_KIND[type]);
    });
    if (type === 'custom') store.workshop = 'kind';
  }

  const morphType = $derived(p.shape.morph?.type ?? 'none');
  function setMorph(type: ShapeType | 'none') {
    store.edit((q) => {
      if (type === 'none') {
        q.shape.morph = null;
        for (const c of q.controllers) delete c.morph;
      } else if (type !== q.shape.morph?.type) {
        q.shape.morph = type === 'custom' ? { type: 'custom', ...toCustom(q.shape.kind, q.shape.size) } : structuredClone(DEFAULT_KIND[type]);
      }
    });
    if (type === 'custom') store.workshop = 'morph';
  }

  const sizeLabel = $derived(
    kind.type === 'rectangle' || kind.type === 'custom' || kind.type === 'ellipse' || kind.type === 'diamond'
      ? t('shape.width')
      : kind.type === 'slot' || kind.type === 'leaf'
        ? t('shape.length')
        : kind.type === 'cross' || kind.type === 'chevron'
          ? t('shape.span')
          : t('shape.diameter'),
  );
</script>

<!-- Mode de pas : replié en pas libre, ouvert d'office quand il est lié
     (les champs de pas deviennent un facteur ou un écart ; R-043). -->
{#snippet pitchMode()}
  {#if link}
    <Disclosure id="layout.pitchMode" label={t('layout.link.mode')} hint={t('layout.link.hint')} summary={sum(pitchModeSummary(link))} force={!pitchModeNeutral(link)}>
      <Segmented
        label={t('layout.link.title')}
        value={link.mode}
        options={[
          { id: 'free', label: t('layout.link.free'), hint: t('layout.link.freeHint') },
          { id: 'proportional', label: t('layout.link.proportional'), hint: t('layout.link.proportionalHint') },
          { id: 'gap', label: t('layout.link.gap'), hint: t('layout.link.gapHint') },
        ]}
        onchange={setLinkMode}
      />
      {#if linked}
        <p class="note">{t('layout.link.reference')}{localPitch ? ` ${t('layout.link.spacingInactive')}` : ''}</p>
      {/if}
    </Disclosure>
  {/if}
{/snippet}

<!-- Une distance de la disposition : en mm (pas libre), ou son facteur ou
     son écart (pas lié). `across` : distance entre les lignes. -->
{#snippet pitch(across: boolean, label: string, hint: string | undefined, field: string, value: number)}
  {#if !link || link.mode === 'free'}
    <NumField {label} {hint} field={`layout.${field}`} min={0} {value} onchange={(v) => setL(field, v)} />
  {:else}
    {@const prop = link.mode === 'proportional'}
    {@const key = (prop ? (across ? 'factor_across' : 'factor') : across ? 'gap_across' : 'gap') as LinkValue}
    {@const axis = across ? acrossAxis : alongAxis}
    {@const name = axis
      ? t(prop ? 'layout.link.factorOf' : 'layout.link.gapOf', { axis: t(`layout.link.axis.${axis}`) })
      : t(prop ? 'layout.link.factor' : 'layout.link.gap')}
    {@const follows = t(across || !localPitch ? 'layout.link.base' : 'layout.link.local')}
    {#if prop}
      <NumField label={name} hint={`${t('layout.link.factorHint')} ${follows}`} kind="plain" decimals={2} step={0.05} unit="×" field={`layout.pitch_link.${key}`} min={0} value={link[key]} onchange={(v) => setLink(key, v)} />
    {:else}
      <NumField label={name} hint={`${t('layout.link.gapValueHint')} ${follows}`} field={`layout.pitch_link.${key}`} min={0} value={link[key]} onchange={(v) => setLink(key, v)} />
    {/if}
  {/if}
{/snippet}

<aside class="panel" aria-label={t('panel.pattern')} data-zone="pattern">
  <Section id="plate" title={t('plate.title')} step={1}>
    <Segmented
      label={t('plate.outline')}
      value={p.plate.outline}
      options={[
        { id: 'rectangle', label: t('plate.rectangle') },
        { id: 'circle', label: t('plate.circle') },
        { id: 'ellipse', label: t('plate.ellipse') },
        { id: 'custom', label: t('plate.custom'), hint: t('plate.customHint') },
      ]}
      onchange={setOutline}
    />
    {#if p.plate.outline === 'circle'}
      <NumField label={t('plate.diameter')} field="plate.width" min={0} value={p.plate.width} onchange={(v) => store.resizePlate(v, p.plate.height)} />
    {:else}
      <NumField label={t('plate.width')} field="plate.width" min={0} value={p.plate.width} onchange={(v) => store.resizePlate(v, p.plate.height)} />
      <NumField label={t('plate.height')} field="plate.height" min={0} value={p.plate.height} onchange={(v) => store.resizePlate(p.plate.width, v)} />
    {/if}
    {#if p.plate.outline === 'rectangle'}
      <NumField label={t('plate.corner')} field="plate.corner_radius" min={0} value={p.plate.corner_radius} onchange={(v) => store.edit((q) => (q.plate.corner_radius = v), 'plate.corner')} />
    {/if}
    <!-- Sans contour importé, « Libre » ouvre le choix du fichier : le bouton
         ne sert qu'à remplacer le contour libre (R-043). -->
    {#if p.plate.outline === 'custom'}
      <button class="btn quiet import" type="button" use:tip={t('plate.importHint')} onclick={pickOutline}><Upload size={14} /> {t('plate.import')}</button>
    {/if}
    <label class="check" use:tip={t('plate.scalePatternHint')}>
      <input type="checkbox" bind:checked={store.scalePattern} />
      {t('plate.scalePattern')}
    </label>
    <NumField label={t('plate.margin')} hint={t('plate.marginHint')} field="plate.margin" min={0} value={p.plate.margin} onchange={(v) => store.edit((q) => (q.plate.margin = v), 'plate.margin')} />
    <NumField label={t('plate.thickness')} hint={t('plate.thicknessHint')} field="plate.thickness" min={0} value={p.plate.thickness} onchange={(v) => store.edit((q) => (q.plate.thickness = v), 'plate.thickness')} />
    <!-- Les fixations se posent sur le canevas et se règlent dans
         l'inspecteur : la section y mène (R-044). -->
    <Field label={t('plate.features')} hint={t('plate.featuresHint')}>
      {#if featureCount}
        <button class="btn quiet" type="button" use:tip={t('plate.featuresSeeHint', { count: store.countText('plate', featureCount) })} onclick={() => store.setTab('plate')}><ScanEye size={14} /> {t('plate.featuresSee')}</button>
      {:else}
        <button class="btn quiet" type="button" use:tip={t('plate.featuresAddHint')} onclick={addFeature}><CircleDot size={14} /> {t('plate.featuresAdd')}</button>
      {/if}
    </Field>
    <Disclosure id="plate.zone" label={t('zone.title')} hint={t('zone.hint')} summary={sum(zoneSummary(zone))}>
      <Segmented
        label={t('zone.title')}
        value={zone.type}
        options={[
          { id: 'plate', label: t('zone.plate'), hint: t('zone.hint') },
          { id: 'circle', label: t('zone.circle'), hint: t('zone.hint') },
          { id: 'rectangle', label: t('zone.rectangle'), hint: t('zone.hint') },
        ]}
        onchange={setZone}
      />
      {#if zone.type === 'circle'}
        <NumField label={t('plate.diameter')} field="plate.zone.diameter" min={0} value={zone.diameter} onchange={(v) => setZoneField('diameter', v)} />
      {:else if zone.type === 'rectangle'}
        <NumField label={t('plate.width')} field="plate.zone.width" min={0} value={zone.width} onchange={(v) => setZoneField('width', v)} />
        <NumField label={t('plate.height')} field="plate.zone.height" min={0} value={zone.height} onchange={(v) => setZoneField('height', v)} />
        <NumField label={t('plate.corner')} field="plate.zone.corner" min={0} value={zone.corner} onchange={(v) => setZoneField('corner', v)} />
      {/if}
      {#if zone.type !== 'plate'}
        <Disclosure id="zone.center" label={t('zone.center')}>
          <NumField label={t('ctrl.cx')} value={zone.center.x} onchange={(v) => setZoneField('cx', v)} />
          <NumField label={t('ctrl.cy')} value={zone.center.y} onchange={(v) => setZoneField('cy', v)} />
        </Disclosure>
      {/if}
    </Disclosure>
  </Section>

  <Section id="layout" title={t('layout.title')} step={2}>
    <!-- Case Perforer en tête de la section (R-038), dans son en-tête : visible
         section repliée, une ligne de moins dans le panneau (R-043). -->
    {#snippet actions()}
      <label class="check head" use:tip={t('layout.perforateHint')}>
        <input type="checkbox" checked={perforate} onchange={(e) => store.setPerforate(e.currentTarget.checked)} />
        {t('layout.perforate')}
      </label>
    {/snippet}
    {#if !perforate}<p class="note">{t('layout.perforateOff')}</p>{/if}
    <fieldset class="group" disabled={!perforate}>
      <Field label={t('layout.mode')}>
        <LayoutPicker />
      </Field>
      {#if l.mode === 'grid'}
        <Segmented
          label={t('layout.pattern')}
          value={l.pattern}
          options={[
            { id: 'square', label: t('layout.square'), hint: t('layout.squareHint') },
            { id: 'hexagonal', label: t('layout.hexagonal'), hint: t('layout.hexagonalHint') },
            { id: 'staggered', label: t('layout.staggered'), hint: t('layout.staggeredHint') },
          ]}
          onchange={(v: GridPattern) => setL('pattern', v as never)}
        />
        {@render pitchMode()}
        {#if l.pattern === 'hexagonal'}
          {@render pitch(false, t('layout.pitch'), t('layout.pitchHint'), 'pitch_x', l.pitch_x)}
        {:else}
          {@render pitch(false, t('layout.pitchX'), t('layout.pitchHint'), 'pitch_x', l.pitch_x)}
          {@render pitch(true, t('layout.pitchY'), undefined, 'pitch_y', l.pitch_y)}
        {/if}
        <NumField label={t('layout.angle')} kind="angle" field="layout.angle" value={l.angle} onchange={(v) => setL('angle', v)} />
        <Disclosure id="layout.variations" label={t('layout.variations')} hint={t('layout.variationsHint')} summary={sum(variationsSummary(l))}>
          <p class="sub" use:tip={t('layout.alternate.hint')}>{t('layout.alternate.title')}</p>
          <Segmented
            grid
            label={t('layout.alternate.title')}
            value={l.alternate?.mode ?? 'none'}
            options={[
              { id: 'none', label: t('layout.alternate.none'), hint: t('layout.alternate.noneHint') },
              { id: 'checker', label: t('layout.alternate.checker'), hint: t('layout.alternate.checkerHint') },
              { id: 'rows', label: t('layout.alternate.rows'), hint: t('layout.alternate.rowsHint') },
              { id: 'columns', label: t('layout.alternate.columns'), hint: t('layout.alternate.columnsHint') },
            ]}
            onchange={setAlternateMode}
          />
          {#if l.alternate}
            {@const alt = l.alternate}
            <NumField label={t('layout.alternate.rotation')} hint={t('layout.alternate.rotationHint')} kind="angle" field="layout.alternate.rotation" value={alt.rotation} onchange={(v) => setAlternate('rotation', v)} />
            <NumField label={t('layout.alternate.offsetX')} hint={t('layout.alternate.offsetHint')} field="layout.alternate.offset_x" value={alt.offset_x} onchange={(v) => setAlternate('offset_x', v)} />
            <NumField label={t('layout.alternate.offsetY')} hint={t('layout.alternate.offsetHint')} field="layout.alternate.offset_y" value={alt.offset_y} onchange={(v) => setAlternate('offset_y', v)} />
          {/if}
          {#if kind.type === 'polygon' && kind.sides === 3}
            <button class="btn quiet import" type="button" use:tip={t('layout.alternate.trianglesHint')} onclick={tileTriangles}><Triangle size={14} /> {t('layout.alternate.triangles')}</button>
          {/if}
          <p class="sub" use:tip={t('layout.wave.hint')}>{t('layout.wave.title')}</p>
          <Segmented
            label={t('layout.wave.title')}
            value={l.wave?.axis ?? 'none'}
            options={[
              { id: 'none', label: t('layout.wave.none'), hint: t('layout.wave.noneHint') },
              { id: 'rows', label: t('layout.wave.rows'), hint: t('layout.wave.rowsHint') },
              { id: 'columns', label: t('layout.wave.columns'), hint: t('layout.wave.columnsHint') },
            ]}
            onchange={setWaveAxis}
          />
          {#if l.wave}
            {@const w = l.wave}
            <NumField label={t('layout.wave.amplitude')} hint={t('layout.wave.amplitudeHint')} field="layout.wave.amplitude" min={0} value={w.amplitude} onchange={(v) => setWave('amplitude', v)} />
            <NumField label={t('layout.wave.wavelength')} hint={t('layout.wave.wavelengthHint')} field="layout.wave.wavelength" min={0} value={w.wavelength} onchange={(v) => setWave('wavelength', v)} />
            <NumField label={t('layout.wave.phase')} hint={t('layout.wave.phaseHint')} kind="angle" field="layout.wave.phase" value={w.phase} onchange={(v) => setWave('phase', v)} />
            <label class="check" use:tip={t('layout.wave.alongHint')}>
              <input type="checkbox" checked={w.along} onchange={(e) => setWave('along', (e.currentTarget as HTMLInputElement).checked)} />
              {t('layout.wave.along')}
            </label>
            <label class="check" use:tip={t('layout.wave.orientHint')}>
              <input type="checkbox" checked={w.orient} onchange={(e) => setWave('orient', (e.currentTarget as HTMLInputElement).checked)} />
              {t('layout.wave.orient')}
            </label>
          {/if}
        </Disclosure>
        <Disclosure id="layout.advanced" label={t('layout.advanced')} summary={sum(advancedSummary(l))}>
          <NumField label={t('layout.offsetX')} field="layout.offset_x" value={l.offset_x} onchange={(v) => setL('offset_x', v)} />
          <NumField label={t('layout.offsetY')} field="layout.offset_y" value={l.offset_y} onchange={(v) => setL('offset_y', v)} />
          <NumField label={t('layout.rowTwist')} hint={t('layout.twistHint')} kind="angle" field="layout.row_twist" value={l.row_twist} onchange={(v) => setL('row_twist', v)} />
          <NumField label={t('layout.colTwist')} kind="angle" field="layout.col_twist" value={l.col_twist} onchange={(v) => setL('col_twist', v)} />
        </Disclosure>
      {:else if l.mode === 'mesh'}
        <p class="sub" use:tip={t('layout.mesh.cellHint')}>{t('layout.mesh.cell')}</p>
        <Segmented
          grid
          label={t('layout.mesh.cell')}
          value={l.cell}
          options={[
            { id: 'hexagon', label: t('layout.mesh.hexagon'), hint: t('layout.mesh.hexagonHint') },
            { id: 'square', label: t('layout.mesh.square'), hint: t('layout.mesh.squareHint') },
            { id: 'triangle', label: t('layout.mesh.triangle'), hint: t('layout.mesh.triangleHint') },
            { id: 'rhombus', label: t('layout.mesh.rhombus'), hint: t('layout.mesh.rhombusHint') },
          ]}
          onchange={(v: MeshCell) => setL('cell', v)}
        />
        <NumField label={t('layout.mesh.pitch')} hint={t('layout.mesh.pitchHint')} field="layout.pitch" min={0} value={l.pitch} onchange={(v) => setL('pitch', v)} />
        <NumField label={t('layout.mesh.rib')} hint={t('layout.mesh.ribHint')} field="layout.rib" min={0} value={l.rib} onchange={(v) => setL('rib', v)} />
        <NumField label={t('layout.mesh.fillet')} hint={t('layout.mesh.filletHint')} field="layout.fillet" min={0} value={l.fillet} onchange={(v) => setL('fillet', v)} />
        {#if l.cell === 'rhombus'}
          <NumField label={t('layout.mesh.acute')} hint={t('layout.mesh.acuteHint')} kind="angle" field="layout.acute" min={30} max={90} value={l.acute} onchange={(v) => setL('acute', v)} />
        {/if}
        <NumField label={t('layout.angle')} kind="angle" field="layout.angle" value={l.angle} onchange={(v) => setL('angle', v)} />
      {:else if l.mode === 'polar'}
        <NumField label={t('layout.polar.spokes')} hint={t('layout.polar.spokesHint')} kind="count" field="layout.spokes" min={2} max={360} value={l.spokes} onchange={(v) => setL('spokes', Math.round(v))} />
        <p class="sub">{t('layout.polar.count')}</p>
        <Segmented
          label={t('layout.polar.count')}
          value={l.count}
          options={[
            { id: 'fixed', label: t('layout.polar.fixed'), hint: t('layout.polar.fixedHint') },
            { id: 'doubling', label: t('layout.polar.doubling'), hint: t('layout.polar.doublingHint') },
          ]}
          onchange={(v: PolarCount) => setL('count', v)}
        />
        {@render pitchMode()}
        {@render pitch(false, t('layout.polar.pitch'), t('layout.polar.pitchHint'), 'pitch', l.pitch)}
        <NumField label={t('layout.start')} hint={t('layout.startHint')} field="layout.start" min={0} value={l.start} onchange={(v) => setL('start', v)} />
        <NumField label={t('layout.polar.twist')} hint={t('layout.polar.twistHint')} kind="angle" field="layout.twist" value={l.twist} onchange={(v) => setL('twist', v)} />
        <p class="sub">{t('layout.polar.orient')}</p>
        <Segmented
          label={t('layout.polar.orient')}
          value={l.orient}
          options={[
            { id: 'none', label: t('layout.polar.orientNone'), hint: t('layout.polar.orientNoneHint') },
            { id: 'radial', label: t('layout.polar.orientRadial'), hint: t('layout.polar.orientRadialHint') },
            { id: 'tangential', label: t('layout.polar.orientTangential'), hint: t('layout.polar.orientTangentialHint') },
          ]}
          onchange={(v: PolarOrient) => setL('orient', v)}
        />
      {:else if l.mode === 'random'}
        {@render pitchMode()}
        {@render pitch(false, t('layout.spacing'), t('layout.spacingHint'), 'spacing', l.spacing)}
        <Field label={t('layout.seed')} hint={t('layout.seedHint')}>
          <span class="val tabular">{l.seed}</span>
          <button class="btn quiet grow-right" type="button" use:tip={t('layout.reroll')} onclick={() => setL('seed', (l.seed % 99999) + 1)}><Dices size={14} /> {t('ctrl.rerollShort')}</button>
        </Field>
      {:else if l.mode === 'spiral'}
        {@const log = l.kind === 'logarithmic'}
        <p class="sub">{t('layout.spiral.kind')}</p>
        <Segmented
          label={t('layout.spiral.kind')}
          value={l.kind ?? 'archimedean'}
          options={[
            { id: 'archimedean', label: t('layout.spiral.archimedean'), hint: t('layout.spiral.archimedeanHint') },
            { id: 'logarithmic', label: t('layout.spiral.logarithmic'), hint: t('layout.spiral.logarithmicHint') },
          ]}
          onchange={(v: SpiralKind) => setSpiral('kind', v)}
        />
        {#if log}
          <NumField label={t('layout.spiral.growth')} hint={t('layout.spiral.growthHint')} kind="percent" field="layout.growth" min={0} value={l.growth ?? 0.5} onchange={(v) => setL('growth', v)} />
        {/if}
        {@render pitchMode()}
        {#if !log}
          {@render pitch(true, t('layout.turnPitch'), t('layout.turnPitchHint'), 'pitch', l.pitch)}
        {/if}
        {@render pitch(false, t('layout.spacingAlong'), t('layout.spacingHint'), 'spacing', l.spacing)}
        <p class="sub">{t('layout.spiral.spacingMode')}</p>
        <Segmented
          label={t('layout.spiral.spacingMode')}
          value={l.spacing_mode ?? 'constant'}
          options={[
            { id: 'constant', label: t('layout.spiral.constant'), hint: t('layout.spiral.constantHint') },
            { id: 'proportional', label: t('layout.spiral.proportional'), hint: t('layout.spiral.proportionalHint') },
          ]}
          onchange={(v: SpiralSpacing) => setSpiral('spacing_mode', v)}
        />
        <NumField label={t('layout.start')} hint={t(log || l.spacing_mode === 'proportional' ? 'layout.spiral.startHint' : 'layout.startHint')} field="layout.start" min={0} value={l.start} onchange={(v) => setL('start', v)} />
        <Segmented
        label={t('layout.direction')}
        value={l.clockwise ? 'cw' : 'ccw'}
        options={[
          { id: 'ccw', label: t('layout.ccw') },
          { id: 'cw', label: t('layout.cw') },
        ]}
        onchange={(v: 'cw' | 'ccw') => setL('clockwise', v === 'cw')}
        />
      {:else if l.mode === 'concentric'}
        <Field label={t('layout.rings.shape')}>
          <Segmented
            label={t('layout.rings.shape')}
            value={l.polygon ? 'polygon' : 'circle'}
            options={[
              { id: 'circle', label: t('layout.rings.circle'), hint: t('layout.rings.circleHint') },
              { id: 'polygon', label: t('layout.rings.polygon'), hint: t('layout.rings.polygonHint') },
            ]}
            onchange={setRingShape}
          />
        </Field>
        {#if l.polygon}
          {@const poly = l.polygon}
          <NumField label={t('layout.rings.sides')} hint={t('layout.rings.sidesHint')} kind="count" field="layout.polygon.sides" min={3} max={12} value={poly.sides} onchange={(v) => setPolygon('sides', Math.round(v))} />
          <NumField label={t('layout.rings.rotation')} hint={t('layout.rings.rotationHint')} kind="angle" field="layout.polygon.rotation" value={poly.rotation} onchange={(v) => setPolygon('rotation', v)} />
          <label class="check" use:tip={t('layout.rings.verticesHint')}>
            <input type="checkbox" checked={poly.vertices} onchange={(e) => setPolygon('vertices', (e.currentTarget as HTMLInputElement).checked)} />
            {t('layout.rings.vertices')}
          </label>
        {/if}
        {@render pitchMode()}
        {@render pitch(true, t('layout.ringPitch'), l.polygon ? t('layout.rings.pitchHint') : undefined, 'pitch', l.pitch)}
        {@render pitch(false, t('layout.spacingAlong'), t('layout.spacingHint'), 'spacing', l.spacing)}
        <NumField label={t('layout.start')} hint={t(l.polygon ? 'layout.rings.startHint' : 'layout.startHint')} field="layout.start" min={0} value={l.start} onchange={(v) => setL('start', v)} />
        <NumField label={t('layout.phase')} hint={t('layout.phaseHint')} kind="angle" field="layout.phase" value={l.phase} onchange={(v) => setL('phase', v)} />
      {:else if l.mode === 'fibonacci'}
        {@render pitchMode()}
        {@render pitch(false, t('layout.spacing'), t('layout.spacingHint'), 'spacing', l.spacing)}
        <NumField label={t('layout.divergence')} hint={t('layout.divergenceHint')} kind="angle" decimals={3} field="layout.divergence" value={l.divergence} onchange={(v) => setL('divergence', v)} />
      {:else if l.mode === 'cross_hatch'}
        {@render pitchMode()}
        {@render pitch(false, t('layout.step'), t('layout.stepHint'), 'step', l.step)}
        {@render pitch(true, t('layout.lineSpacing'), undefined, 'line_spacing', l.line_spacing)}
        <NumField label={t('layout.angle')} kind="angle" field="layout.angle" value={l.angle} onchange={(v) => setL('angle', v)} />
        <NumField label={t('layout.cross')} hint={t('layout.crossHint')} kind="angle" field="layout.cross" value={l.cross} onchange={(v) => setL('cross', v)} />
      {:else if l.mode === 'path'}
        {@const src = l.source ?? { type: 'drawn' as const }}
        <p class="sub" use:tip={t('layout.source.hint')}>{t('layout.source.title')}</p>
        <Segmented
          label={t('layout.source.title')}
          value={src.type}
          options={[
            { id: 'drawn', label: t('layout.source.drawn'), hint: t('layout.source.drawnHint') },
            { id: 'guilloche', label: t('layout.source.guilloche'), hint: t('layout.source.guillocheHint') },
            { id: 'layer', label: t('layout.source.layer'), hint: t('layout.source.layerHint') },
          ]}
          onchange={(v: PathSourceType) => void store.setPathSourceType(v)}
        />
        {#if src.type === 'guilloche'}
          <GeneratorPicker current={src.generator.type} onpick={(g) => void store.applyPathGenerator('kind', g)} />
          <div class="draw">
            <EngravePresets onpick={(id) => void store.applyPathGenerator('preset', id)} />
            <button class="btn roll" type="button" aria-label={t('engrave.random')} use:tip={t('layout.source.randomHint')} onclick={() => void store.applyPathGenerator('random', String(Math.floor(Math.random() * 100000)))}><Dices size={14} /></button>
          </div>
          {#if store.engraveSeeds[0] != null}
            <NumField label={t('engrave.seed')} hint={t('engrave.seedHint')} kind="count" min={0} max={4294967295} value={store.engraveSeeds[0]} onchange={(v) => void store.applyPathGenerator('random', String(Math.round(v)))} />
          {/if}
          <GeneratorFields g={src.generator} f={(n) => `layout.source.${n}`} set={setSourceGen} flag={setSourceFlag} />
        {:else if src.type === 'layer'}
          {@const layers = store.engraveLayers}
          {#if layers.length}
            {#if layers.length > 1}
              <p class="sub">{t('layout.source.layerPick')}</p>
              <Segmented
                label={t('layout.source.layerPick')}
                grid={layers.length > 3}
                value={String(src.layer)}
                options={layers.map((x, k) => ({ id: String(x.id), label: t('engrave.layerName', { n: k + 1 }), hint: t(`engrave.generators.${x.generator.type}`) }))}
                onchange={(v: string) => store.setPathLayer(Number(v))}
              />
            {/if}
            {@const linked = layers.find((x) => x.id === src.layer)}
            <p class="note">{linked ? t('layout.source.layerNote', { n: layers.indexOf(linked) + 1, generator: t(`engrave.generators.${linked.generator.type}`) }) : t('layout.source.layerMissing')}</p>
          {:else}
            <p class="note">{t('layout.source.layerMissing')}</p>
          {/if}
        {/if}
        {@render pitchMode()}
        {@render pitch(false, t('layout.spacingAlong'), t('layout.spacingHint'), 'spacing', l.spacing)}
        <NumField label={t('layout.rows')} kind="count" field="layout.rows" min={1} max={50} value={l.rows} onchange={(v) => setL('rows', Math.round(v))} />
        {#if l.rows > 1}
          {@render pitch(true, t('layout.rowGap'), undefined, 'row_gap', l.row_gap)}
        {/if}
        {#if src.type === 'guilloche'}
          <Disclosure id="layout.source.mask" label={t('layout.source.maskCenter')}>
            <p class="sub" use:tip={t('engrave.maskHint')}>{t('engrave.mask')}</p>
            {#if src.mask.type === 'curve'}
              <p class="note">{t('layout.source.curveMask', { n: src.mask.points.length })}</p>
            {:else}
              <Segmented
                label={t('engrave.mask')}
                value={src.mask.type}
                options={[
                  { id: 'zone', label: t('engrave.masks.zone'), hint: t('engrave.masks.zoneHint') },
                  { id: 'dial', label: t('engrave.masks.dial'), hint: t('engrave.masks.dialHint') },
                ]}
                onchange={(v: 'zone' | 'dial') => store.setPathMask(v)}
              />
            {/if}
            {#if src.mask.type === 'dial'}
              {@const m = src.mask}
              <NumField label={t('engrave.outer')} hint={t('engrave.outerHint')} field="layout.source.mask.outer" min={0} value={m.outer} onchange={(v) => setSourceDial('outer', v)} />
              <NumField label={t('engrave.inner')} hint={t('engrave.innerHint')} field="layout.source.mask.inner" min={0} value={m.inner} onchange={(v) => setSourceDial('inner', v)} />
              <NumField label={t('layout.source.dialX')} value={m.center.x} onchange={(v) => setSourceDial('cx', v)} />
              <NumField label={t('layout.source.dialY')} value={m.center.y} onchange={(v) => setSourceDial('cy', v)} />
            {/if}
            <p class="sub" use:tip={t('engrave.centerHint')}>{t('engrave.centerTitle')}</p>
            <Segmented
              label={t('engrave.centerTitle')}
              value={src.center ? 'point' : 'mask'}
              options={[
                { id: 'mask', label: t('engrave.centerMask'), hint: t('engrave.centerMaskHint') },
                { id: 'point', label: t('engrave.centerPoint'), hint: t('engrave.centerPointHint') },
              ]}
              onchange={(v: 'mask' | 'point') => void store.setPathCenter(v)}
            />
            {#if src.center}
              <NumField label={t('ctrl.cx')} field="layout.source.center" value={src.center.x} onchange={(v) => setSourceCenter('x', v)} />
              <NumField label={t('ctrl.cy')} field="layout.source.center" value={src.center.y} onchange={(v) => setSourceCenter('y', v)} />
            {/if}
          </Disclosure>
        {/if}
        {#if src.type === 'drawn'}
          <button class="btn" type="button" onclick={drawPath}><Spline size={14} /> {l.paths.length ? t('layout.drawAnother') : t('layout.drawPath')}</button>
        {:else}
          <button class="btn" type="button" use:tip={t('layout.source.convertHint')} onclick={() => void store.convertPaths()}><Spline size={14} /> {t('layout.source.convert')}</button>
        {/if}
      {:else if l.mode === 'contour'}
        {@render pitchMode()}
        {@render pitch(true, t('layout.contour.pitch'), t('layout.contour.pitchHint'), 'pitch', l.pitch)}
        {@render pitch(false, t('layout.spacingAlong'), t('layout.contour.spacingHint'), 'spacing', l.spacing)}
        <label class="check" use:tip={t('layout.contour.autoStartHint')}>
          <input type="checkbox" checked={l.start == null} onchange={(e) => setAutoStart((e.currentTarget as HTMLInputElement).checked)} />
          {t('layout.contour.autoStart')}
        </label>
        {#if l.start != null}
          <NumField label={t('layout.contour.start')} hint={t('layout.contour.startHint')} field="layout.start" min={0} value={l.start} onchange={(v) => setL('start', v)} />
        {/if}
        <NumField label={t('layout.contour.rows')} hint={t('layout.contour.rowsHint')} kind="count" field="layout.rows" min={0} max={500} value={l.rows} onchange={(v) => setL('rows', Math.round(v))} />
        <label class="check" use:tip={t('layout.contour.staggerHint')}>
          <input type="checkbox" checked={l.stagger} onchange={(e) => setL('stagger', (e.currentTarget as HTMLInputElement).checked)} />
          {t('layout.contour.stagger')}
        </label>
        <label class="check" use:tip={t('layout.contour.aroundHint')}>
          <input type="checkbox" checked={l.around_features} onchange={(e) => setL('around_features', (e.currentTarget as HTMLInputElement).checked)} />
          {t('layout.contour.around')}
        </label>
        <label class="check" use:tip={t('layout.contour.orientHint')}>
          <input type="checkbox" checked={l.orient} onchange={(e) => setL('orient', (e.currentTarget as HTMLInputElement).checked)} />
          {t('layout.contour.orient')}
        </label>
      {:else if l.mode === 'voronoi'}
        <NumField label={t('layout.cellSize')} hint={t('layout.cellSizeHint')} field="layout.spacing" min={0} value={l.spacing} onchange={(v) => setL('spacing', v)} />
        <NumField label={t('layout.rib')} hint={t('layout.ribHint')} field="layout.rib" min={0} value={l.rib} onchange={(v) => setL('rib', v)} />
        <NumField label={t('layout.fillet')} hint={t('layout.filletHint')} field="layout.fillet" min={0} value={l.fillet} onchange={(v) => setL('fillet', v)} />
        <NumField label={t('layout.relax')} hint={t('layout.relaxHint')} kind="count" field="layout.relax" min={0} max={20} value={l.relax} onchange={(v) => setL('relax', Math.round(v))} />
        <NumField label={t('layout.stretch')} hint={t('layout.stretchHint')} kind="plain" unit="×" decimals={1} step={0.1} field="layout.stretch" min={1} max={5} value={l.stretch ?? 1} onchange={setStretch} />
        {#if (l.stretch ?? 1) !== 1}
          <NumField label={t('layout.stretchAngle')} hint={t('layout.stretchAngleHint')} kind="angle" field="layout.stretch_angle" value={l.stretch_angle ?? 0} onchange={(v) => setOptional('stretch_angle', v, 0)} />
        {/if}
        <Field label={t('layout.seed')} hint={t('layout.seedHint')}>
          <span class="val tabular">{l.seed}</span>
          <button class="btn quiet grow-right" type="button" use:tip={t('layout.reroll')} onclick={() => setL('seed', (l.seed % 99999) + 1)}><Dices size={14} /> {t('ctrl.rerollShort')}</button>
        </Field>
      {:else if l.mode === 'script'}
        <p class="sub" use:tip={t('layout.scriptHint')}>{t('layout.script')}</p>
        <textarea
          class="input code"
          rows="14"
          spellcheck="false"
          aria-label={t('layout.script')}
          value={l.source}
          oninput={(e) => {
            const v = (e.currentTarget as HTMLTextAreaElement).value;
            store.edit((q) => q.layout.mode === 'script' && (q.layout.source = v), 'layout.source');
          }}
        ></textarea>
        {#each store.frame?.report.sliders ?? [] as sl (sl.name)}
          <NumField
            label={sl.name}
            hint={t('layout.sliderHint', { min: sl.min, max: sl.max, value: sl.default })}
            kind="plain"
            field={`layout.params.${sl.name}`}
            min={sl.min}
            max={sl.max}
            decimals={2}
            step={(sl.max - sl.min) / 100}
            value={sl.value}
            onchange={(v) =>
              store.edit((q) => {
                if (q.layout.mode !== 'script') return;
                q.layout.params = { ...(q.layout.params ?? {}), [sl.name]: v };
              }, `layout.params.${sl.name}`)}
          />
        {/each}
        <Field label={t('layout.seed')} hint={t('layout.scriptSeedHint')}>
          <span class="val tabular">{l.seed}</span>
          <button class="btn quiet grow-right" type="button" use:tip={t('layout.reroll')} onclick={() => setL('seed', (l.seed % 99999) + 1)}><Dices size={14} /> {t('ctrl.rerollShort')}</button>
        </Field>
      {:else if l.mode === 'flow'}
        <p class="sub" use:tip={t('layout.flow.presetHint')}>{t('layout.flow.preset')}</p>
        <Segmented
          grid
          label={t('layout.flow.preset')}
          value={flowPreset as FlowPreset}
          options={[
            { id: 'calm', label: t('layout.flow.calm'), hint: t('layout.flow.calmHint') },
            { id: 'sweep', label: t('layout.flow.sweep'), hint: t('layout.flow.sweepHint') },
            { id: 'swirl', label: t('layout.flow.swirl'), hint: t('layout.flow.swirlHint') },
          ]}
          onchange={applyFlowPreset}
        />
        <NumField label={t('layout.lineGap')} hint={t('layout.lineGapHint')} field="layout.spacing" min={0} value={l.spacing} onchange={(v) => setL('spacing', v)} />
        <NumField label={t('layout.ribbon')} hint={t('layout.ribbonHint')} field="layout.width" min={0} value={l.width} onchange={(v) => setL('width', v)} />
        <Field label={t('layout.ends')}>
          <Segmented
            label={t('layout.ends')}
            value={l.ends}
            options={[
              { id: 'round', label: t('layout.endsRound') },
              { id: 'flat', label: t('layout.endsFlat') },
            ]}
            onchange={(v: FlowEnds) => setL('ends', v as never)}
          />
        </Field>
        <label class="check" use:tip={t('layout.flow.fillHint')}>
          <input type="checkbox" checked={!!l.fill} onchange={(e) => setFlowFill((e.currentTarget as HTMLInputElement).checked)} />
          {t('layout.flow.fill')}
        </label>
        <p class="sub" use:tip={t('layout.flow.directionHint')}>{t('layout.flow.direction')}</p>
        <Segmented
          label={t('layout.flow.direction')}
          value={l.swirl ? 'center' : 'parallel'}
          options={[
            { id: 'parallel', label: t('layout.flow.parallel'), hint: t('layout.flow.parallelHint') },
            { id: 'center', label: t('layout.flow.around'), hint: t('layout.flow.aroundHint') },
          ]}
          onchange={(v: 'parallel' | 'center') => setFlowSwirl(v === 'center')}
        />
        {#if l.swirl}
          {@const sw = l.swirl}
          <NumField label={t('layout.flow.inward')} hint={t('layout.flow.inwardHint')} kind="angle" field="layout.swirl.inward" min={-90} max={90} value={sw.inward} onchange={(v) => setFlow('swirl', { ...sw, inward: v })} />
          <p class="note">{t('layout.flow.centerNote')}</p>
          <button class="btn" type="button" use:tip={t('layout.flow.recenterHint')} onclick={() => setFlow('swirl', { ...sw, center: plateMiddle() })}><Crosshair size={14} /> {t('layout.flow.recenter')}</button>
        {:else}
          <NumField label={t('layout.angle')} hint={t('layout.flowAngleHint')} kind="angle" field="layout.angle" value={l.angle} onchange={(v) => setL('angle', v)} />
        {/if}
        <p class="sub" use:tip={t('layout.flow.turbulenceHint')}>{t('layout.flow.turbulence')}</p>
        <NumField label={t('layout.flow.amplitude')} hint={t('layout.flow.turbulenceAmpHint')} kind="angle" field="layout.turbulence.amplitude" min={0} max={90} value={l.turbulence?.amplitude ?? 0} onchange={setTurbulenceAmplitude} />
        {#if l.turbulence}
          {@const tb = l.turbulence}
          <NumField label={t('layout.flow.scale')} hint={t('layout.flow.scaleHint')} field="layout.turbulence.scale" min={0} value={tb.scale} onchange={(v) => setFlow('turbulence', { ...tb, scale: v })} />
          <Field label={t('layout.seed')} hint={t('layout.seedHint')}>
            <span class="val tabular">{tb.seed}</span>
            <button class="btn quiet grow-right" type="button" use:tip={t('layout.reroll')} onclick={() => setFlow('turbulence', { ...tb, seed: (tb.seed % 99999) + 1 })}><Dices size={14} /> {t('ctrl.rerollShort')}</button>
          </Field>
        {/if}
        <p class="sub" use:tip={t('layout.flow.waveHint')}>{t('layout.flow.wave')}</p>
        <NumField label={t('layout.flow.amplitude')} hint={t('layout.flow.waveAmpHint')} kind="angle" field="layout.wave.amplitude" min={0} max={90} value={l.wave?.amplitude ?? 0} onchange={setWaveAmplitude} />
        {#if l.wave}
          {@const wv = l.wave}
          <NumField label={t('layout.flow.wavelength')} hint={t(l.swirl ? 'layout.flow.wavelengthSwirlHint' : 'layout.flow.wavelengthHint')} field="layout.wave.wavelength" min={0} value={wv.wavelength} onchange={(v) => setFlow('wave', { ...wv, wavelength: v })} />
        {/if}
      {:else if l.mode === 'turing'}
        <p class="sub" use:tip={t('layout.turing.presetHint')}>{t('layout.turing.preset')}</p>
        <Segmented
          grid
          label={t('layout.turing.preset')}
          value={l.preset}
          options={[
            { id: 'labyrinth', label: t('layout.turing.labyrinth'), hint: t('layout.turing.labyrinthHint') },
            { id: 'fingerprint', label: t('layout.turing.fingerprint'), hint: t('layout.turing.fingerprintHint') },
            { id: 'spots', label: t('layout.turing.spots'), hint: t('layout.turing.spotsHint') },
            { id: 'stripes', label: t('layout.turing.stripes'), hint: t('layout.turing.stripesHint') },
          ]}
          onchange={(v: TuringPreset) => {
            setL('preset', v);
            // Labyrinthe et Taches sont isotropes : l'onglet Angle disparaît.
            if (!store.tabs.includes(store.tab)) store.setTab('size');
          }}
        />
        <NumField label={t('layout.turing.scale')} hint={t(l.preset === 'spots' ? 'layout.turing.scaleSpotsHint' : 'layout.turing.scaleHint')} field="layout.scale" min={0} value={l.scale} onchange={(v) => setL('scale', v)} />
        <NumField label={t('layout.turing.open')} hint={t('layout.turing.openHint')} kind="plain" unit="%" decimals={1} step={1} field="layout.open" min={0} max={100} value={l.open} onchange={(v) => setL('open', v)} />
        <NumField label={t('layout.turing.smoothing')} hint={t('layout.turing.smoothingHint')} kind="percent" decimals={0} step={5} field="layout.smoothing" min={0} max={1} value={l.smoothing} onchange={(v) => setL('smoothing', v)} />
        {#if turingOriented(l.preset)}
          <NumField label={t('layout.turing.angle')} hint={t('layout.turing.angleHint')} kind="angle" field="layout.angle" value={l.angle} onchange={(v) => setL('angle', v)} />
        {/if}
        <Field label={t('layout.seed')} hint={t('layout.seedHint')}>
          <span class="val tabular">{l.seed}</span>
          <button class="btn quiet grow-right" type="button" use:tip={t('layout.reroll')} onclick={() => setL('seed', (l.seed % 99999) + 1)}><Dices size={14} /> {t('ctrl.rerollShort')}</button>
        </Field>
      {:else if l.mode === 'veins'}
        <p class="sub" use:tip={t('layout.veins.rootsHint')}>{t('layout.veins.roots')}</p>
        <Segmented
          label={t('layout.veins.roots')}
          value={l.roots}
          options={[
            { id: 'points', label: t('layout.veins.points'), hint: t('layout.veins.pointsHint') },
            { id: 'bottom', label: t('layout.veins.bottom'), hint: t('layout.veins.bottomHint') },
          ]}
          onchange={(v: VeinRoots) => {
            setL('roots', v);
            // Racines au bas de la zone : l'onglet Racines disparaît.
            if (!store.tabs.includes(store.tab)) store.setTab('size');
            if (store.selection?.kind === 'path' && v === 'bottom') store.select(null);
          }}
        />
        {#if l.roots === 'points'}
          <button class="btn" type="button" onclick={placeRoot}><Crosshair size={14} /> {t('layout.veins.placeRoot')}</button>
        {/if}
        <NumField label={t('layout.veins.spacing')} hint={t('layout.veins.spacingHint')} field="layout.spacing" min={0} value={l.spacing} onchange={(v) => setL('spacing', v)} />
        <NumField label={t('layout.veins.coverage')} hint={t('layout.veins.coverageHint')} kind="plain" unit="%" decimals={0} step={5} field="layout.coverage" min={0} max={100} value={l.coverage} onchange={(v) => setL('coverage', v)} />
        <NumField label={t('layout.veins.depth')} hint={t('layout.veins.depthHint')} kind="count" field="layout.depth" min={0} max={16} value={l.depth} onchange={(v) => setL('depth', Math.round(v))} />
        <NumField label={t('layout.veins.trunk')} hint={t('layout.veins.trunkHint')} field="layout.trunk" min={0} value={l.trunk} onchange={(v) => setL('trunk', v)} />
        <NumField label={t('layout.veins.tip')} hint={t('layout.veins.tipHint')} field="layout.tip" min={0} value={l.tip} onchange={(v) => setL('tip', v)} />
        <NumField label={t('layout.veins.smoothing')} hint={t('layout.veins.smoothingHint')} kind="percent" decimals={0} step={5} field="layout.smoothing" min={0} max={1} value={l.smoothing} onchange={(v) => setL('smoothing', v)} />
        <NumField label={t('layout.veins.angle')} hint={t('layout.veins.angleHint')} kind="angle" field="layout.angle" value={l.angle} onchange={(v) => setL('angle', v)} />
        <NumField label={t('layout.veins.bias')} hint={t('layout.veins.biasHint')} kind="percent" decimals={0} step={5} field="layout.bias" min={0} max={1} value={l.bias} onchange={(v) => setL('bias', v)} />
        <Field label={t('layout.seed')} hint={t('layout.seedHint')}>
          <span class="val tabular">{l.seed}</span>
          <button class="btn quiet grow-right" type="button" use:tip={t('layout.reroll')} onclick={() => setL('seed', (l.seed % 99999) + 1)}><Dices size={14} /> {t('ctrl.rerollShort')}</button>
        </Field>
      {:else if l.mode === 'truchet'}
        <p class="sub" use:tip={t('layout.truchet.tileHint')}>{t('layout.truchet.tile')}</p>
        <Segmented
          label={t('layout.truchet.tile')}
          value={l.tile}
          options={[
            { id: 'arcs', label: t('layout.truchet.arcs'), hint: t('layout.truchet.arcsHint') },
            { id: 'diagonals', label: t('layout.truchet.diagonals'), hint: t('layout.truchet.diagonalsHint') },
          ]}
          onchange={(v: TruchetTile) => setL('tile', v)}
        />
        <NumField label={t('layout.truchet.side')} hint={t('layout.truchet.sideHint')} field="layout.side" min={0} value={l.side} onchange={(v) => setL('side', v)} />
        <NumField label={t('layout.truchet.width')} hint={t('layout.truchet.widthHint')} field="layout.width" min={0} value={l.width} onchange={(v) => setL('width', v)} />
        <NumField label={t('layout.truchet.bridge')} hint={t('layout.truchet.bridgeHint')} field="layout.bridge" min={0} value={l.bridge} onchange={(v) => setL('bridge', v)} />
        {#if morphDriven}
          <p class="note">{t('layout.truchet.driven')}</p>
        {:else}
          <NumField label={t('layout.truchet.proportion')} hint={t('layout.truchet.proportionHint')} kind="percent" decimals={0} step={5} field="layout.proportion" min={0} max={1} value={l.proportion} onchange={(v) => setL('proportion', v)} />
          <Field label={t('layout.seed')} hint={t('layout.seedHint')}>
            <span class="val tabular">{l.seed}</span>
            <button class="btn quiet grow-right" type="button" use:tip={t('layout.reroll')} onclick={() => setL('seed', (l.seed % 99999) + 1)}><Dices size={14} /> {t('ctrl.rerollShort')}</button>
          </Field>
          <button class="btn" type="button" use:tip={t('layout.truchet.byImageHint')} onclick={orientByImage}><Image size={14} /> {t('layout.truchet.byImage')}</button>
        {/if}
        <NumField label={t('layout.angle')} kind="angle" field="layout.angle" value={l.angle} onchange={(v) => setL('angle', v)} />
      {/if}
      {#if l.mode === 'spiral' || l.mode === 'concentric' || l.mode === 'path' || l.mode === 'fibonacci'}
        <label class="check" use:tip={t(l.mode === 'fibonacci' ? 'layout.orientRadialHint' : 'layout.orientHint')}>
          <input type="checkbox" checked={l.orient} onchange={(e) => setL('orient', (e.currentTarget as HTMLInputElement).checked)} />
          {t(l.mode === 'fibonacci' ? 'layout.orientRadial' : 'layout.orient')}
        </label>
      {/if}
      {#if l.mode === 'spiral' || l.mode === 'concentric' || l.mode === 'fibonacci' || l.mode === 'cross_hatch' || l.mode === 'mesh' || l.mode === 'polar' || l.mode === 'truchet'}
        <Disclosure id="layout.advanced" label={t('layout.advanced')} summary={sum(advancedSummary(l))}>
          <NumField label={t('layout.offsetX')} hint={t('layout.offsetHint')} field="layout.offset_x" value={l.offset_x} onchange={(v) => setL('offset_x', v)} />
          <NumField label={t('layout.offsetY')} field="layout.offset_y" value={l.offset_y} onchange={(v) => setL('offset_y', v)} />
        </Disclosure>
      {/if}
    </fieldset>
  </Section>

  <Section id="shape" title={t('shape.title')} step={3} collapsed={!perforate}>
    <fieldset class="group" disabled={!perforate}>
      {#if shapesHoles(l)}
        <p class="note">{t(l.mode === 'voronoi' ? 'shape.byVoronoi' : l.mode === 'mesh' ? 'shape.byMesh' : l.mode === 'turing' ? 'shape.byTuring' : l.mode === 'veins' ? 'shape.byVeins' : l.mode === 'truchet' ? 'shape.byTruchet' : 'shape.byFlow')}</p>
      {:else}
      <div class="shapes" role="radiogroup" aria-label={t('shape.type')} use:roving>
        {#each SHAPES as s (s)}
          <button
            type="button"
            role="radio"
            aria-checked={kind.type === s}
            aria-label={t(`shape.types.${s}`)}
            class:on={kind.type === s}
            {...peekOn(shapePeek, s)}
            onclick={() => setShape(s)}><ShapeGlyph type={s} /></button
          >
        {/each}
      </div>
      <p class="shape-name" aria-hidden="true">{shapeName(peeked(shapePeek, kind.type))}</p>
      <NumField label={sizeLabel} hint={t('shape.sizeHint')} field="shape.size" min={0} value={p.shape.size} onchange={(v) => store.edit((q) => (q.shape.size = v), 'shape.size')} />
      {#if kind.type === 'custom'}
        <button class="btn import" type="button" use:tip={t('workshop.openHint')} onclick={() => (store.workshop = 'kind')}><PenTool size={14} /> {t('workshop.open')}</button>
      {/if}
      {#if kind.type === 'rectangle'}
        {@const k = kind}
        <NumField
          label={t('shape.height')}
          field="shape.aspect"
          min={0}
          value={p.shape.size * k.aspect}
          onchange={(v) => store.edit((q) => q.shape.kind.type === 'rectangle' && (q.shape.kind.aspect = q.shape.size > 0 ? v / q.shape.size : 1), 'shape.aspect')}
        />
        <NumField label={t('shape.corner')} field="shape.corner" min={0} value={k.corner} onchange={(v) => store.edit((q) => q.shape.kind.type === 'rectangle' && (q.shape.kind.corner = v), 'shape.corner')} />
      {:else if kind.type === 'slot'}
        {@const k = kind}
        <NumField
          label={t('shape.slotWidth')}
          field="shape.aspect"
          min={0}
          value={p.shape.size * k.aspect}
          onchange={(v) => store.edit((q) => q.shape.kind.type === 'slot' && (q.shape.kind.aspect = q.shape.size > 0 ? v / q.shape.size : 1), 'shape.aspect')}
        />
      {:else if kind.type === 'polygon'}
        {@const k = kind}
        <NumField label={t('shape.sides')} kind="count" field="shape.sides" min={3} max={64} value={k.sides} onchange={(v) => store.edit((q) => q.shape.kind.type === 'polygon' && (q.shape.kind.sides = Math.round(v)), 'shape.sides')} />
      {:else if kind.type === 'star'}
        {@const k = kind}
        <NumField label={t('shape.points')} kind="count" field="shape.points" min={3} max={64} value={k.points} onchange={(v) => store.edit((q) => q.shape.kind.type === 'star' && (q.shape.kind.points = Math.round(v)), 'shape.points')} />
        <NumField label={t('shape.inner')} hint={t('shape.innerHint')} kind="percent" field="shape.inner" min={0.01} max={0.99} value={k.inner} onchange={(v) => store.edit((q) => q.shape.kind.type === 'star' && (q.shape.kind.inner = v), 'shape.inner')} />
      {:else if kind.type === 'ellipse'}
        {@const k = kind}
        <NumField label={t('shape.height')} field="shape.aspect" min={0} value={p.shape.size * k.aspect} onchange={(v) => setKind('ellipse', 'shape.aspect', (k, s) => (k.aspect = ratio(v, s)))} />
      {:else if kind.type === 'diamond'}
        {@const k = kind}
        <NumField label={t('shape.height')} field="shape.aspect" min={0} value={p.shape.size * k.aspect} onchange={(v) => setKind('diamond', 'shape.aspect', (k, s) => (k.aspect = ratio(v, s)))} />
        <NumField label={t('shape.corner')} hint={t('shape.cornerHint')} field="shape.corner" min={0} value={k.corner} onchange={(v) => setKind('diamond', 'shape.corner', (k) => (k.corner = v))} />
      {:else if kind.type === 'cross'}
        {@const k = kind}
        <NumField label={t('shape.arm')} field="shape.arm" min={0} value={p.shape.size * k.arm} onchange={(v) => setKind('cross', 'shape.arm', (k, s) => (k.arm = ratio(v, s)))} />
        <NumField label={t('shape.corner')} hint={t('shape.outerCornerHint')} field="shape.corner" min={0} value={k.corner} onchange={(v) => setKind('cross', 'shape.corner', (k) => (k.corner = v))} />
      {:else if kind.type === 'chevron'}
        {@const k = kind}
        <NumField label={t('shape.opening')} hint={t('shape.openingHint')} kind="angle" field="shape.opening" min={1} max={179} value={k.opening} onchange={(v) => setKind('chevron', 'shape.opening', (k) => (k.opening = v))} />
        <NumField label={t('shape.thickness')} field="shape.thickness" min={0} value={p.shape.size * k.thickness} onchange={(v) => setKind('chevron', 'shape.thickness', (k, s) => (k.thickness = ratio(v, s)))} />
        <NumField label={t('shape.corner')} hint={t('shape.outerCornerHint')} field="shape.corner" min={0} value={k.corner} onchange={(v) => setKind('chevron', 'shape.corner', (k) => (k.corner = v))} />
      {:else if kind.type === 'leaf'}
        {@const k = kind}
        <NumField label={t('shape.slotWidth')} field="shape.aspect" min={0} value={p.shape.size * k.aspect} onchange={(v) => setKind('leaf', 'shape.aspect', (k, s) => (k.aspect = ratio(v, s)))} />
        <NumField label={t('shape.tip')} hint={t('shape.tipHint')} field="shape.tip" min={0} value={k.tip} onchange={(v) => setKind('leaf', 'shape.tip', (k) => (k.tip = v))} />
      {:else if kind.type === 'bridged_ring'}
        {@const k = kind}
        <NumField label={t('shape.ringWidth')} field="shape.width" min={0} value={p.shape.size * k.width} onchange={(v) => setKind('bridged_ring', 'shape.width', (k, s) => (k.width = ratio(v, s)))} />
        <NumField label={t('shape.bridges')} kind="count" field="shape.bridges" min={2} max={12} value={k.bridges} onchange={(v) => setKind('bridged_ring', 'shape.bridges', (k) => (k.bridges = Math.round(v)))} />
        <NumField label={t('shape.bridge')} hint={t('shape.bridgeHint')} field="shape.bridge" min={0} value={k.bridge} onchange={(v) => setKind('bridged_ring', 'shape.bridge', (k) => (k.bridge = v))} />
      {/if}
      {#if kind.type !== 'circle'}
        <NumField label={t('shape.rotation')} kind="angle" field="shape.rotation" value={p.shape.rotation} onchange={(v) => store.edit((q) => (q.shape.rotation = v), 'shape.rotation')} />
      {/if}
      <!-- Forme cible : seulement quand le canal Morphing est piloté ou qu'une
           cible est choisie ; sinon une ligne renvoie à l'onglet Morphing (R-043). -->
      {#if showTargets(morphType, morphDriven)}
        <p class="sub" use:tip={t('shape.targetHint')}>{t('shape.target')}</p>
        {#if kind.type === 'bridged_ring'}
          <p class="note">{t('shape.ringNoMorph')}</p>
        {/if}
        <div class="shapes" role="radiogroup" aria-label={t('shape.target')} use:roving>
          <button type="button" role="radio" aria-checked={morphType === 'none'} aria-label={t('shape.noTarget')} class:on={morphType === 'none'} {...peekOn(targetPeek, 'none')} onclick={() => setMorph('none')}><Ban size={16} /></button>
          {#each TARGETS as s (s)}
            <button
              type="button"
              role="radio"
              aria-checked={morphType === s}
              aria-label={t(`shape.types.${s}`)}
              class:on={morphType === s}
              disabled={kind.type === 'bridged_ring' && morphType !== s}
              {...peekOn(targetPeek, s)}
              onclick={() => setMorph(s)}><ShapeGlyph type={s} /></button
            >
          {/each}
        </div>
        <p class="shape-name" aria-hidden="true">{shapeName(peeked(targetPeek, morphType))}</p>
        {#if morphType === 'custom'}
          <button class="btn import" type="button" onclick={() => (store.workshop = 'morph')}><PenTool size={14} /> {t('shape.editTarget')}</button>
        {/if}
      {:else if kind.type !== 'bridged_ring'}
        <Field label={t('shape.morphing')} hint={t('shape.morphingHint')}>
          <button class="btn quiet" type="button" data-morph-start use:tip={t('shape.morphingStartHint')} onclick={startMorph}><Shapes size={14} /> {t('shape.morphingStart')}</button>
        </Field>
      {/if}
      <Disclosure id="shape.scatter" label={t('shape.scatter.title')} summary={sum(scatterSummary(p.shape.scatter))}>
        <p class="note">{t('shape.scatter.intro')}</p>
        <NumField
          label={t('shape.scatter.size')}
          hint={t('shape.scatter.sizeHint')}
          kind="percent"
          decimals={0}
          field="shape.scatter.size"
          min={0}
          value={scatter.size}
          onchange={(v) => setScatter('size', v)}
        />
        <NumField
          label={t('shape.scatter.angle')}
          hint={t('shape.scatter.angleHint')}
          kind="angle"
          field="shape.scatter.angle"
          min={0}
          value={scatter.angle}
          onchange={(v) => setScatter('angle', v)}
        />
        <NumField
          label={t('shape.scatter.position')}
          hint={t('shape.scatter.positionHint')}
          field="shape.scatter.position"
          min={0}
          value={scatter.position}
          onchange={(v) => setScatter('position', v)}
        />
        <Field label={t('shape.scatter.seed')} hint={t('shape.scatter.seedHint')}>
          <span class="val tabular">{scatter.seed}</span>
          <button class="btn quiet grow-right" type="button" use:tip={t('ctrl.reroll')} onclick={() => setScatter('seed', (scatter.seed % 99999) + 1)}><Dices size={14} /> {t('ctrl.rerollShort')}</button>
        </Field>
      </Disclosure>
      {/if}
    </fieldset>
  </Section>

  <Section id="edge" title={t('edge.title')} step={4} collapsed={!perforate}>
    <fieldset class="group" disabled={!perforate}>
      {#if l.mode === 'turing' || l.mode === 'veins'}
        <p class="note">{t(l.mode === 'veins' ? 'edge.byVeins' : 'edge.byTuring')}</p>
      {:else}
      <Segmented
        label={t('edge.title')}
        value={p.edge}
        options={[
          { id: 'center', label: t('edge.center'), hint: t('edge.centerHint') },
          { id: 'whole', label: t('edge.whole'), hint: t('edge.wholeHint') },
          { id: 'clip', label: t('edge.clip'), hint: t('edge.clipHint') },
        ]}
        onchange={(v: EdgeMode) => store.edit((q) => (q.edge = v))}
      />
      {/if}
    </fieldset>
  </Section>

  <Section id="fabrication" title={t('fab.title')} step={5}>
    <NumField label={t('fab.minSize')} hint={t('fab.minSizeHint')} field="fabrication.min_size" min={0} value={p.fabrication.min_size} onchange={(v) => store.edit((q) => (q.fabrication.min_size = v), 'fab.min_size')} />
    <NumField label={t('fab.minBridge')} hint={t('fab.minBridgeHint')} field="fabrication.min_bridge" min={0} value={p.fabrication.min_bridge} onchange={(v) => store.edit((q) => (q.fabrication.min_bridge = v), 'fab.min_bridge')} />
    <Disclosure id="fab.step" label={t('fab.step')} summary={sum(stepSummary(p.fabrication))}>
      <NumField label={t('fab.draft')} hint={t('fab.draftHint')} field="fabrication.draft" kind="angle" step={0.5} value={p.fabrication.draft ?? 0} onchange={(v) => store.edit((q) => (q.fabrication.draft = v), 'fab.draft')} />
      {#each [0, 1] as axis (axis)}
        <NumField
          label={t(axis === 0 ? 'fab.tilesX' : 'fab.tilesY')}
          hint={t('fab.tilesHint')}
          field={axis === 0 ? 'fabrication.tiles_x' : 'fabrication.tiles_y'}
          kind="count"
          min={1}
          value={(p.fabrication.tiles ?? [1, 1])[axis]}
          onchange={(v) =>
            store.edit((q) => {
              const tiles: [number, number] = [...(q.fabrication.tiles ?? [1, 1])];
              tiles[axis] = Math.round(v);
              q.fabrication.tiles = tiles;
            }, `fab.tiles${axis}`)}
        />
      {/each}
    </Disclosure>
  </Section>

  <EngravingSection />
</aside>

<style>
  .panel {
    background: var(--bg-panel);
    border-right: 1px solid var(--border);
    overflow-y: auto;
    min-height: 0;
  }

  /* Groupe de réglages grisé d'un coup (plaque sans perforation) : mêmes
     espacements que le corps d'une section, opacité des éléments désactivés. */
  .group {
    display: flex;
    flex-direction: column;
    gap: var(--s2);
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  .group:disabled {
    opacity: 0.45;
  }

  /* Les éléments du groupe ne s'estompent pas une seconde fois. */
  .group:disabled :global(input:disabled),
  .group:disabled :global(.btn:disabled) {
    opacity: 1;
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

  /* Case dans l'en-tête d'une section : même ton que les actions. */
  .check.head {
    padding: 0 var(--s1);
  }

  input[type='checkbox'] {
    accent-color: var(--accent);
    margin: 0;
  }

  .val {
    color: var(--text-primary);
  }

  .grow-right {
    margin-left: auto;
  }

  .import {
    align-self: flex-start;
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

  .sub {
    margin: var(--s1) 0 0;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
  }

  .code {
    width: 100%;
    height: auto;
    min-height: 200px;
    padding: var(--s2);
    font: 11.5px/1.45 var(--mono);
    resize: vertical;
    white-space: pre;
    tab-size: 4;
  }

  .note {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
    line-height: 1.45;
  }

  .shapes {
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    grid-auto-rows: 28px;
    gap: 2px;
    padding: 2px;
    background: var(--segment-track);
    border: 1px solid var(--border-control);
    border-radius: var(--radius);
  }

  .shape-name {
    margin: -4px 0 0;
    min-height: 1.45em;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
    line-height: 1.45;
  }

  .shapes button {
    display: grid;
    place-items: center;
    border: 0;
    border-radius: 3px;
    background: transparent;
    color: var(--text-secondary);
  }

  .shapes button:hover:not(:disabled) {
    color: var(--text-primary);
    background: var(--bg-hover);
  }

  .shapes button:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .shapes button.on {
    background: var(--bg-elevated);
    color: var(--text-primary);
    box-shadow: inset 0 0 0 1px var(--border-strong);
  }
</style>
