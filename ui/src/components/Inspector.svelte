<script lang="ts">
  // Panneau droit : l'élément sélectionné (contrôleur ou tracé de chemin),
  // ou le canal affiché, qui défile ; en bas, fixés et repliables (R-045),
  // les mesures du motif, celles de la gravure et les messages du moteur.
  // Contrôleur (R-048) : nom modifiable, une section par canal où il agit
  // (retirable depuis son en-tête), « Agir aussi sur » pour les autres.
  import { Copy, Trash2, TriangleAlert, CircleX, Info, Dices, Equal, Circle, Hexagon, Ellipse, Frame, Plus, Square, Target, X } from '@lucide/svelte';
  import Section from './Section.svelte';
  import Popover from './Popover.svelte';
  import NumField from './NumField.svelte';
  import Field from './Field.svelte';
  import Segmented from './Segmented.svelte';
  import Disclosure from './Disclosure.svelte';
  import GeometryIcon from './GeometryIcon.svelte';
  import { store } from '../lib/store.svelte';
  import { t } from '../lib/i18n.svelte';
  import { tip } from '../lib/tip';
  import { fmtArea, fmtDistance, fmtDuration, fmtLen, num, pct } from '../lib/format';
  import { issueText } from '../lib/issues';
  import { announcement } from '../lib/keyboard';
  import { tick } from 'svelte';
  import { isClosed, isField, isOpenPath } from '../lib/geometry';
  import { ENGRAVE_HELP_KEY, engraveHelp } from '../lib/panel-rules';
  import { sizeRow } from '../lib/metrics';
  import { activeChannels, addableChannels, controllerName } from '../lib/controller';
  import { baseAngle, baseAngleField, baseSize, baseSizeField, baseSpacing, baseSpacingField, sizeIsPercent, pitchLink, pitchLinked, type Channel, type Controller, type CtrlGeometry, type CullMode, type Feature, type Influence, type Side, type Wave } from '../lib/types';

  const key = $derived(store.selection);
  let solveTarget = $state(0.4);
  let solveParam = $state<'size' | 'spacing'>('size');
  let solving = $state(false);
  const geom = $derived(store.selectedGeometry);
  const ctrl = $derived(store.selectedController);
  const report = $derived(store.frame?.report ?? null);
  const m = $derived(report?.metrics ?? null);
  const em = $derived(report?.engraving?.metrics ?? null);
  const issues = $derived(report?.issues ?? []);
  const thin = $derived(m != null && m.bridge_min != null && m.bridge_min < store.p.fabrication.min_bridge);
  const sizeLine = $derived(sizeRow(store.p.layout.mode));
  const editKey = $derived(key ? (key.kind === 'path' ? `p${key.index}` : `${key.kind[0]}${key.id}`) : '');
  /** Champ du moteur de la géométrie sélectionnée (messages, champs soulignés). */
  const geomField = $derived(
    !key ? '' : key.kind === 'ctrl' ? `controllers.${key.id}.geometry` : key.kind === 'feature' ? `features.${key.id}` : key.kind === 'engrave' ? `engraving.${key.id}.mask` : `layout.paths.${key.index}`,
  );
  const feat = $derived(store.selectedFeature);

  function editFeature(fn: (f: Feature) => void, field: string) {
    const id = feat?.id;
    if (id == null) return;
    store.edit((p) => {
      const f = (p.features ?? []).find((x) => x.id === id);
      if (f) fn(f);
    }, `f${id}.${field}`);
  }

  /** Nouveau trou de fixation ou zone rectangulaire au centre de la plaque. */
  function addAtCenter(kind: 'hole' | 'rect') {
    const c = { x: store.plateExtent().x / 2, y: store.plateExtent().y / 2 };
    if (kind === 'hole') store.addFeature({ shape: { type: 'circle', center: c, diameter: 4 }, cut: true, clearance: 2 });
    else store.addFeature({ shape: { type: 'rectangle', center: c, width: 30, height: 20, corner: 2 }, cut: false, clearance: 1 });
  }

  /** Modifie la géométrie de l'élément sélectionné. */
  function setGeom(fn: (g: CtrlGeometry) => CtrlGeometry, field: string) {
    if (!key || !geom) return;
    store.setGeometry(key, fn($state.snapshot(geom) as CtrlGeometry), `${editKey}.${field}`);
  }

  function editCtrl(fn: (c: Controller) => void, field: string) {
    const id = ctrl?.id;
    if (id == null) return;
    store.edit((p) => {
      const c = p.controllers.find((x) => x.id === id);
      if (c) fn(c);
    }, `c${id}.${field}`);
  }

  function editInf(ch: Channel, fn: (i: Influence) => void, field: string) {
    editCtrl((c) => {
      const i = c[ch];
      if (i) fn(i);
    }, `${ch}.${field}`);
  }

  const baseOf = (ch: Channel) =>
    ch === 'size' ? baseSize(store.p) : ch === 'angle' ? baseAngle(store.p) : (baseSpacing(store.p.layout) ?? 0);
  function setBase(ch: Channel, v: number) {
    store.edit((q) => {
      const l = q.layout;
      if (ch === 'size') {
        if (l.mode === 'voronoi' || l.mode === 'mesh') l.rib = v;
        else if (l.mode === 'flow' || l.mode === 'truchet') l.width = v;
        else if (l.mode === 'turing') l.open = v;
        else if (l.mode === 'veins') l.trunk = v;
        else q.shape.size = v;
      } else if (ch === 'angle') {
        if (l.mode === 'flow' || l.mode === 'turing' || l.mode === 'veins') l.angle = v;
        else q.shape.rotation = v;
      } else if (l.mode === 'polar') l.pitch = v;
      else if (l.mode === 'turing') l.scale = v;
      else if (l.mode !== 'grid' && l.mode !== 'cross_hatch' && l.mode !== 'script' && l.mode !== 'mesh' && l.mode !== 'truchet') l.spacing = v;
    }, `base.${ch}`);
  }

  // Messages du moteur annoncés aux lecteurs d'écran (R-042) : seulement les
  // nouveaux, une erreur bloquante en `assertive`, le reste en `polite`.
  let announced: string[] | null = null;
  let livePolite = $state('');
  let liveAssertive = $state('');
  function say(which: 'polite' | 'assertive', text: string) {
    // Vidée puis remplie : un même texte revenu plus tard est annoncé de nouveau.
    if (which === 'polite') livePolite = '';
    else liveAssertive = '';
    void tick().then(() => {
      if (which === 'polite') livePolite = text;
      else liveAssertive = text;
    });
  }
  $effect(() => {
    if (!report) return;
    const list = issues.map((i) => ({ text: issueText(i), severity: i.severity, key: `${i.code}|${i.field ?? ''}|${i.value ?? ''}|${i.count ?? ''}|${i.detail ?? ''}` }));
    const before = announced;
    announced = list.map((m) => m.key);
    // Premier calcul (chargement) : rien d'annoncé, ce n'est pas un changement.
    if (before == null) return;
    const a = announcement(before, list);
    if (a.assertive) say('assertive', a.assertive);
    else if (!list.some((m) => m.severity === 'error')) liveAssertive = '';
    if (a.polite) say('polite', a.polite);
    else if (a.cleared) say('polite', t('a11y.issuesCleared'));
  });

  // Canal ajouté par « Agir aussi sur » : sa section s'ouvre, défile à
  // l'écran et prend le focus ; canal retiré : le focus va à sa puce revenue
  // (le bouton cliqué disparaît dans les deux cas).
  let revealed = $state<{ ch: Channel | null; n: number }>({ ch: null, n: 0 });
  async function addChannel(id: number, ch: Channel) {
    store.setControllerChannel(id, ch, true);
    await tick();
    revealed = { ch, n: revealed.n + 1 };
    await tick();
    (document.querySelector(`[data-section="controller.${ch}"] .toggle`) as HTMLElement | null)?.focus({ preventScroll: true });
  }
  async function removeChannel(id: number, ch: Channel) {
    store.setControllerChannel(id, ch, false);
    await tick();
    (document.querySelector(`[data-chip="${ch}"]`) as HTMLElement | null)?.focus();
  }

  const fillets = $derived(geom?.type === 'curve' ? (geom.fillets ?? []) : []);
  const allFillet = $derived(fillets.length && fillets.every((r) => r === fillets[0]) ? fillets[0] : 0);
  const node = $derived(geom?.type === 'curve' && store.node != null && store.node < geom.points.length ? store.node : null);
</script>

<aside class="panel" aria-label={t('panel.inspector')} data-zone="inspector">
  <!-- Élément sélectionné ou canal affiché : défile au-dessus des mesures. -->
  <div class="scroll" data-inspector-scroll>
  {#if key && geom}
    {@const g = geom}
    {@const root = key.kind === 'path' && store.p.layout.mode === 'veins'}
    {@const engraveIndex = key.kind === 'engrave' ? store.engraveLayers.findIndex((l) => l.id === key.id) : -1}
    <Section id="item" title={root ? t('ctrl.rootTitle') : key.kind === 'path' ? t('ctrl.pathTitle') : key.kind === 'feature' ? t('features.title') : key.kind === 'engrave' ? t('engrave.maskTitle') : t('ctrl.title')}>
      {#snippet actions()}
        <button class="btn quiet icon" type="button" aria-label={t('ctrl.duplicate')} use:tip={t('ctrl.duplicate')} onclick={() => store.duplicateSelected()}><Copy size={14} /></button>
        {@const del = key.kind === 'engrave' ? t('engrave.removeMask') : t('ctrl.delete')}
        <button class="btn quiet icon" type="button" aria-label={del} use:tip={`${del} (⌫)`} onclick={() => store.removeSelected()}><Trash2 size={14} /></button>
      {/snippet}
      {#if ctrl}
        {@const id = ctrl.id}
        <label class="kind cname-row" use:tip={t('ctrl.nameHint')}>
          <GeometryIcon type={g.type} />
          <input
            class="cname"
            type="text"
            data-ctrl-name
            aria-label={t('ctrl.name')}
            placeholder={controllerName({ id }, t(`ctrl.types.${g.type}`))}
            value={ctrl.name ?? ''}
            onchange={(e) => store.renameController(id, (e.currentTarget as HTMLInputElement).value)}
            onkeydown={(e) => {
              const el = e.currentTarget as HTMLInputElement;
              if (e.key === 'Enter') el.blur();
              else if (e.key === 'Escape') {
                // Rendre le nom enregistré, sans quitter la sélection.
                e.stopPropagation();
                el.value = ctrl?.name ?? '';
                el.blur();
              }
            }}
          />
        </label>
      {:else}
      <div class="kind">
        <GeometryIcon type={g.type} />
        <span
          >{root
            ? t('ctrl.rootName', { n: key.index + 1 })
            : key.kind === 'path'
            ? t('ctrl.pathName', { n: key.index + 1 })
            : key.kind === 'feature'
              ? `${feat?.cut ? t('features.hole') : t('features.reserved')} ${key.id}`
              : key.kind === 'engrave'
                ? `${t('engrave.layerName', { n: engraveIndex + 1 })} · ${t(`engrave.masks.${g.type === 'ring' ? 'dial' : 'curve'}`)}`
                : `${t(`ctrl.types.${g.type}`)} ${key.id}`}</span
        >
      </div>
      {/if}

      {#if g.type === 'point'}
        <NumField label="X" value={g.at.x} onchange={(v) => setGeom((x) => (x.type === 'point' ? { ...x, at: { ...x.at, x: v } } : x), 'x')} />
        <NumField label="Y" value={g.at.y} onchange={(v) => setGeom((x) => (x.type === 'point' ? { ...x, at: { ...x.at, y: v } } : x), 'y')} />
      {:else if g.type === 'line'}
        <NumField label={t('ctrl.ax')} value={g.a.x} onchange={(v) => setGeom((x) => (x.type === 'line' ? { ...x, a: { ...x.a, x: v } } : x), 'ax')} />
        <NumField label={t('ctrl.ay')} value={g.a.y} onchange={(v) => setGeom((x) => (x.type === 'line' ? { ...x, a: { ...x.a, y: v } } : x), 'ay')} />
        <NumField label={t('ctrl.bx')} value={g.b.x} onchange={(v) => setGeom((x) => (x.type === 'line' ? { ...x, b: { ...x.b, x: v } } : x), 'bx')} />
        <NumField label={t('ctrl.by')} value={g.b.y} onchange={(v) => setGeom((x) => (x.type === 'line' ? { ...x, b: { ...x.b, y: v } } : x), 'by')} />
      {:else if g.type === 'curve'}
        <Field label={t('ctrl.nodes')}>
          <span class="val tabular">{g.points.length}</span>
          <label class="check grow-right" use:tip={t('ctrl.closedHint')}>
            <input
              type="checkbox"
              checked={g.closed}
              disabled={(!g.closed && g.points.length < 3) || key.kind === 'engrave'}
              onchange={(e) => {
                const on = (e.currentTarget as HTMLInputElement).checked;
                setGeom((x) => (x.type === 'curve' ? { ...x, closed: on } : x), 'closed');
              }}
            />
            {t('ctrl.closed')}
          </label>
        </Field>
        <NumField
          label={t('ctrl.filletAll')}
          hint={t('ctrl.filletHint')}
          field={`${geomField}.fillets`}
          min={0}
          value={allFillet}
          onchange={(v) => setGeom((x) => (x.type === 'curve' ? { ...x, fillets: x.points.map(() => v) } : x), 'fillets')}
        />
        {#if node != null}
          {@const i = node}
          <p class="sub">{t('ctrl.node', { n: i + 1 })}</p>
          <NumField label="X" value={g.points[i].x} onchange={(v) => setGeom((x) => (x.type === 'curve' ? { ...x, points: x.points.map((p, k) => (k === i ? { ...p, x: v } : p)) } : x), `n${i}x`)} />
          <NumField label="Y" value={g.points[i].y} onchange={(v) => setGeom((x) => (x.type === 'curve' ? { ...x, points: x.points.map((p, k) => (k === i ? { ...p, y: v } : p)) } : x), `n${i}y`)} />
          <NumField
            label={t('ctrl.fillet')}
            field={`${geomField}.fillets`}
            min={0}
            value={fillets[i] ?? 0}
            onchange={(v) =>
              setGeom((x) => (x.type === 'curve' ? { ...x, fillets: x.points.map((_, k) => (k === i ? v : (x.fillets?.[k] ?? 0))) } : x), `n${i}r`)}
          />
        {:else}
          <p class="muted">{t('ctrl.nodeHint')}</p>
        {/if}
        {#if g.closed && key.kind === 'ctrl'}
          <Field label={t('ctrl.convert')}>
            <div class="convert">
              <button class="btn" type="button" use:tip={t('ctrl.toCircle')} aria-label={t('ctrl.toCircle')} onclick={() => store.convertSelected('circle')}><Circle size={14} /></button>
              <button class="btn" type="button" use:tip={t('ctrl.toEllipse')} aria-label={t('ctrl.toEllipse')} onclick={() => store.convertSelected('ellipse')}><Ellipse size={14} /></button>
              <button class="btn" type="button" use:tip={t('ctrl.toPolygon')} aria-label={t('ctrl.toPolygon')} onclick={() => store.convertSelected('polygon')}><Hexagon size={14} /></button>
            </div>
          </Field>
        {/if}
      {:else if g.type === 'circle' && key.kind === 'feature'}
        <NumField label={t('ctrl.cx')} value={g.center.x} onchange={(v) => setGeom((x) => (x.type === 'circle' ? { ...x, center: { ...x.center, x: v } } : x), 'cx')} />
        <NumField label={t('ctrl.cy')} value={g.center.y} onchange={(v) => setGeom((x) => (x.type === 'circle' ? { ...x, center: { ...x.center, y: v } } : x), 'cy')} />
        <NumField label={t('plate.diameter')} field={`features.${key.id}.diameter`} min={0} value={g.radius * 2} onchange={(v) => setGeom((x) => (x.type === 'circle' ? { ...x, radius: v / 2 } : x), 'd')} />
      {:else if g.type === 'ring'}
        {@const field = key.kind === 'engrave' ? `engraving.${key.id}.mask` : ''}
        <NumField label={t('ctrl.cx')} value={g.center.x} onchange={(v) => setGeom((x) => (x.type === 'ring' ? { ...x, center: { ...x.center, x: v } } : x), 'cx')} />
        <NumField label={t('ctrl.cy')} value={g.center.y} onchange={(v) => setGeom((x) => (x.type === 'ring' ? { ...x, center: { ...x.center, y: v } } : x), 'cy')} />
        <NumField label={t('engrave.outer')} hint={t('engrave.outerHint')} field={`${field}.outer`} min={0} value={g.radius} onchange={(v) => setGeom((x) => (x.type === 'ring' ? { ...x, radius: v } : x), 'r')} />
        <NumField label={t('engrave.inner')} hint={t('engrave.innerHint')} field={`${field}.inner`} min={0} value={g.inner} onchange={(v) => setGeom((x) => (x.type === 'ring' ? { ...x, inner: v } : x), 'ri')} />
      {:else if g.type === 'rect'}
        <NumField label={t('ctrl.cx')} value={g.center.x} onchange={(v) => setGeom((x) => (x.type === 'rect' ? { ...x, center: { ...x.center, x: v } } : x), 'cx')} />
        <NumField label={t('ctrl.cy')} value={g.center.y} onchange={(v) => setGeom((x) => (x.type === 'rect' ? { ...x, center: { ...x.center, y: v } } : x), 'cy')} />
        <NumField label={t('plate.width')} field={`${geomField}.width`} min={0} value={g.width} onchange={(v) => setGeom((x) => (x.type === 'rect' ? { ...x, width: v } : x), 'w')} />
        <NumField label={t('plate.height')} field={`${geomField}.height`} min={0} value={g.height} onchange={(v) => setGeom((x) => (x.type === 'rect' ? { ...x, height: v } : x), 'h')} />
        <NumField label={t('plate.corner')} field={`${geomField}.corner`} min={0} value={g.corner} onchange={(v) => setGeom((x) => (x.type === 'rect' ? { ...x, corner: v } : x), 'r')} />
      {:else if g.type === 'circle'}
        <NumField label={t('ctrl.cx')} value={g.center.x} onchange={(v) => setGeom((x) => (x.type === 'circle' ? { ...x, center: { ...x.center, x: v } } : x), 'cx')} />
        <NumField label={t('ctrl.cy')} value={g.center.y} onchange={(v) => setGeom((x) => (x.type === 'circle' ? { ...x, center: { ...x.center, y: v } } : x), 'cy')} />
        <NumField label={t('ctrl.radius')} field={`controllers.${ctrl?.id}.geometry.radius`} min={0} value={g.radius} onchange={(v) => setGeom((x) => (x.type === 'circle' ? { ...x, radius: v } : x), 'r')} />
      {:else if g.type === 'ellipse'}
        <NumField label={t('ctrl.cx')} value={g.center.x} onchange={(v) => setGeom((x) => (x.type === 'ellipse' ? { ...x, center: { ...x.center, x: v } } : x), 'cx')} />
        <NumField label={t('ctrl.cy')} value={g.center.y} onchange={(v) => setGeom((x) => (x.type === 'ellipse' ? { ...x, center: { ...x.center, y: v } } : x), 'cy')} />
        <NumField label={t('ctrl.rx')} field={`${geomField}.rx`} min={0} value={g.rx} onchange={(v) => setGeom((x) => (x.type === 'ellipse' ? { ...x, rx: v } : x), 'rx')} />
        <NumField label={t('ctrl.ry')} field={`${geomField}.ry`} min={0} value={g.ry} onchange={(v) => setGeom((x) => (x.type === 'ellipse' ? { ...x, ry: v } : x), 'ry')} />
        <NumField label={t('ctrl.angle')} kind="angle" value={g.angle} onchange={(v) => setGeom((x) => (x.type === 'ellipse' ? { ...x, angle: v } : x), 'a')} />
      {:else if g.type === 'polygon'}
        <NumField label={t('ctrl.cx')} value={g.center.x} onchange={(v) => setGeom((x) => (x.type === 'polygon' ? { ...x, center: { ...x.center, x: v } } : x), 'cx')} />
        <NumField label={t('ctrl.cy')} value={g.center.y} onchange={(v) => setGeom((x) => (x.type === 'polygon' ? { ...x, center: { ...x.center, y: v } } : x), 'cy')} />
        <NumField label={t('ctrl.radius')} field={`${geomField}.radius`} min={0} value={g.radius} onchange={(v) => setGeom((x) => (x.type === 'polygon' ? { ...x, radius: v } : x), 'r')} />
        <NumField label={t('shape.sides')} kind="count" field={`${geomField}.sides`} min={3} max={64} value={g.sides} onchange={(v) => setGeom((x) => (x.type === 'polygon' ? { ...x, sides: Math.round(v) } : x), 's')} />
        <NumField label={t('ctrl.angle')} kind="angle" value={g.angle} onchange={(v) => setGeom((x) => (x.type === 'polygon' ? { ...x, angle: v } : x), 'a')} />
      {:else if g.type === 'image'}
        <NumField label="X" value={g.at.x} onchange={(v) => setGeom((x) => (x.type === 'image' ? { ...x, at: { ...x.at, x: v } } : x), 'x')} />
        <NumField label="Y" value={g.at.y} onchange={(v) => setGeom((x) => (x.type === 'image' ? { ...x, at: { ...x.at, y: v } } : x), 'y')} />
        <NumField
          label={t('plate.width')}
          field={`${geomField}.width`}
          min={0.1}
          value={g.width}
          onchange={(v) => setGeom((x) => (x.type === 'image' ? { ...x, width: v, height: (x.height * v) / x.width } : x), 'w')}
        />
        <NumField
          label={t('plate.height')}
          field={`${geomField}.height`}
          min={0.1}
          value={g.height}
          onchange={(v) => setGeom((x) => (x.type === 'image' ? { ...x, height: v, width: (x.width * v) / x.height } : x), 'h')}
        />
        <p class="muted">{t('ctrl.imageInfo', { w: g.raster.width, h: g.raster.height })}</p>
      {:else if g.type === 'noise'}
        <p class="muted">{t('ctrl.noise.info')}</p>
        <NumField
          label={t('ctrl.noise.scale')}
          hint={t('ctrl.noise.scaleHint')}
          field={`controllers.${ctrl?.id}.geometry.scale`}
          min={0}
          value={g.scale}
          onchange={(v) => setGeom((x) => (x.type === 'noise' ? { ...x, scale: v } : x), 'scale')}
        />
        <NumField
          label={t('ctrl.noise.octaves')}
          hint={t('ctrl.noise.octavesHint')}
          kind="count"
          field={`controllers.${ctrl?.id}.geometry.octaves`}
          min={1}
          max={6}
          value={g.octaves}
          onchange={(v) => setGeom((x) => (x.type === 'noise' ? { ...x, octaves: Math.round(v) } : x), 'octaves')}
        />
        <Field label={t('ctrl.noise.seed')} hint={t('ctrl.noise.seedHint')}>
          <span class="val tabular">{g.seed}</span>
          <button
            class="btn quiet grow-right"
            type="button"
            use:tip={t('ctrl.reroll')}
            onclick={() => setGeom((x) => (x.type === 'noise' ? { ...x, seed: (x.seed % 99999) + 1 } : x), 'seed')}><Dices size={14} /> {t('ctrl.rerollShort')}</button
          >
        </Field>
        <NumField
          label={t('ctrl.noise.offsetX')}
          hint={t('ctrl.noise.offsetHint')}
          value={g.offset?.x ?? 0}
          onchange={(v) => setGeom((x) => (x.type === 'noise' ? { ...x, offset: { x: v, y: x.offset?.y ?? 0 } } : x), 'ox')}
        />
        <NumField
          label={t('ctrl.noise.offsetY')}
          hint={t('ctrl.noise.offsetHint')}
          value={g.offset?.y ?? 0}
          onchange={(v) => setGeom((x) => (x.type === 'noise' ? { ...x, offset: { x: x.offset?.x ?? 0, y: v } } : x), 'oy')}
        />
      {/if}

      {#if feat}
        <label class="check" use:tip={t('features.cutHint')}>
          <input
            type="checkbox"
            checked={feat.cut}
            onchange={(e) => {
              const on = (e.currentTarget as HTMLInputElement).checked;
              editFeature((f) => (f.cut = on), 'cut');
            }}
          />
          {t('features.cut')}
        </label>
        <NumField label={t('features.clearance')} hint={t('features.clearanceHint')} field={`features.${feat.id}.clearance`} min={0} value={feat.clearance} onchange={(v) => editFeature((f) => (f.clearance = v), 'clearance')} />
        {#if g.type === 'curve'}
          <button class="btn" type="button" use:tip={t('features.useAsOutlineHint')} onclick={() => store.useAsOutline()}><Frame size={14} /> {t('features.useAsOutline')}</button>
        {/if}
      {/if}
      {#if ctrl && isOpenPath(g)}
        <Segmented
          label={t('ctrl.side')}
          value={ctrl.side ?? 'both'}
          options={[
            { id: 'both', label: t('ctrl.sides.both'), hint: t('ctrl.sideHint') },
            { id: 'left', label: t('ctrl.sides.left'), hint: t('ctrl.sideHint') },
            { id: 'right', label: t('ctrl.sides.right'), hint: t('ctrl.sideHint') },
          ]}
          onchange={(v: Side) => editCtrl((c) => (c.side = v === 'both' ? undefined : v), 'side')}
        />
        <label class="check" use:tip={t('ctrl.extendHint')}>
          <input
            type="checkbox"
            checked={!!ctrl.extend}
            onchange={(e) => {
              const on = (e.currentTarget as HTMLInputElement).checked;
              editCtrl((c) => (c.extend = on || undefined), 'extend');
            }}
          />
          {t('ctrl.extend')}
        </label>
      {:else if ctrl && isClosed(g)}
        <label class="check" use:tip={t('ctrl.fillHint')}>
          <input
            type="checkbox"
            checked={!!ctrl.fill}
            onchange={(e) => {
              const on = (e.currentTarget as HTMLInputElement).checked;
              editCtrl((c) => (c.fill = on || undefined), 'fill');
            }}
          />
          {t('ctrl.fill')}
        </label>
      {/if}
      {#if ctrl}
        {@const id = ctrl.id}
        {@const chips = addableChannels(ctrl, (ch) => store.tabOff(ch))}
        {#if chips.length}
          <!-- Canaux où le contrôleur n'agit pas encore (R-048) : un clic
               l'y ajoute ; un canal sans objet reste atténué, la raison en
               infobulle (même règle que les onglets). -->
          <div class="also" role="group" aria-label={t('ctrl.alsoActOn')} data-also>
            <span class="also-label" use:tip={t('ctrl.alsoActOnHint')}>{t('ctrl.alsoActOn')}</span>
            {#each chips as c (c.ch)}
              {@const name = t(`channels.${c.ch}`)}
              <button
                type="button"
                class="chip"
                class:off={!!c.off}
                data-chip={c.ch}
                aria-disabled={c.off ? 'true' : undefined}
                aria-label={t('ctrl.addChannel', { channel: name })}
                use:tip={c.off ? `${t('ctrl.addChannel', { channel: name })}\n${store.tabOffText(c.ch)}` : t('ctrl.addChannel', { channel: name })}
                onclick={() => {
                  if (!c.off) void addChannel(id, c.ch);
                }}><Plus size={12} />{name}</button
              >
            {/each}
          </div>
        {/if}
      {/if}
    </Section>

    {#if ctrl}
      {#each activeChannels(ctrl) as ch (ch)}
        {@const inf = ctrl[ch]}
        {@const image = isField(ctrl.geometry)}
        {@const noise = ctrl.geometry.type === 'noise'}
        {@const off = store.tabOff(ch) ? store.tabOffText(ch) : null}
        {@const id = ctrl.id}
        <Section id={`controller.${ch}`} title={t(`channels.${ch}`)} reveal={revealed.ch === ch ? revealed.n : 0}>
          {#snippet actions()}
            {@const label = t('ctrl.removeChannel', { channel: t(`channels.${ch}`) })}
            <button class="btn quiet icon" type="button" data-remove-channel={ch} aria-label={label} use:tip={label} onclick={() => void removeChannel(id, ch)}><X size={14} /></button>
          {/snippet}
          {#if off}
            <!-- Canal sans objet pour la disposition : réglages gardés, sans effet. -->
            <p class="muted">{off}</p>
          {/if}
          {#if ch === 'spacing' && pitchLinked(store.p.layout)}
            <p class="muted">{t('channels.spacingLinkedTab')}</p>
          {/if}
          {#if inf && store.engraveFollowers(ch).length}
            <p class="muted engrave-too" use:tip={t('ctrl.engraveTooHint')}>{t(`ctrl.engraveToo.${ch}`, { layers: store.engraveFollowers(ch).join(', ') })}</p>
          {/if}
          {#if inf}
            {@const rep = image ? undefined : inf.repeat}
            {#if !image && !rep?.everywhere}
              <div class="with-action">
                <NumField label={t('ctrl.reach')} hint={t('ctrl.reachHint')} field={`controllers.${ctrl.id}.${ch}.reach`} min={0} value={inf.reach} onchange={(v) => editInf(ch, (i) => (i.reach = v), 'reach')} />
                <button class="btn quiet icon" type="button" aria-label={t('ctrl.unifyReach')} use:tip={t('ctrl.unifyReach')} onclick={() => store.unify(ch, 'reach', inf.reach)}><Equal size={14} /></button>
              </div>
            {/if}
            <div class="with-action">
              <NumField
                label={t(`ctrl.target.${ch}`)}
                hint={ch === 'size' && sizeIsPercent(store.p.layout) ? t('ctrl.targetHintOpen') : t(`ctrl.targetHint.${ch}`)}
                kind={ch === 'angle' ? 'angle' : ch === 'morph' ? 'percent' : ch === 'size' && sizeIsPercent(store.p.layout) ? 'plain' : 'length'}
                unit={ch === 'size' && sizeIsPercent(store.p.layout) ? '%' : undefined}
                field={`controllers.${ctrl.id}.${ch}.target`}
                min={ch === 'angle' ? -Infinity : 0}
                max={ch === 'morph' ? 1 : ch === 'size' && sizeIsPercent(store.p.layout) ? 100 : Infinity}
                value={inf.target}
                onchange={(v) => editInf(ch, (i) => (i.target = v), 'target')}
              />
              <button class="btn quiet icon" type="button" aria-label={t('ctrl.unifyTarget')} use:tip={t('ctrl.unifyTarget')} onclick={() => store.unify(ch, 'target', inf.target)}><Equal size={14} /></button>
            </div>
            {#if image && !noise}
              <p class="sub" use:tip={t('ctrl.image.sourceHint')}>{t('ctrl.image.source')}</p>
              <Segmented
                label={t('ctrl.image.source')}
                value={inf.edges ? 'edges' : 'luma'}
                options={[
                  { id: 'luma', label: t('ctrl.image.luma'), hint: t('ctrl.image.lumaHint') },
                  { id: 'edges', label: t('ctrl.image.edges'), hint: t('ctrl.image.edgesHint') },
                ]}
                onchange={(v: 'luma' | 'edges') =>
                  editInf(
                    ch,
                    (i) => {
                      i.edges = v === 'edges' ? { width: 2 } : undefined;
                    },
                    'edges',
                  )}
              />
              {#if inf.edges}
                <NumField
                  label={t('ctrl.image.width')}
                  hint={t('ctrl.image.widthHint')}
                  min={0}
                  field={`controllers.${ctrl.id}.${ch}.edges.width`}
                  value={inf.edges.width}
                  onchange={(v) =>
                    editInf(
                      ch,
                      (i) => {
                        if (i.edges) i.edges.width = v;
                      },
                      'edgesWidth',
                    )}
                />
              {/if}
            {/if}
            {#if image}
              <NumField
                label={t('ctrl.contrast')}
                hint={noise ? t('ctrl.noise.contrastHint') : t('ctrl.contrastHint')}
                kind="plain"
                step={0.1}
                min={0}
                max={20}
                field={`controllers.${ctrl.id}.${ch}.contrast`}
                value={inf.contrast ?? 1}
                onchange={(v) => editInf(ch, (i) => (i.contrast = v), 'contrast')}
              />
              <label class="check" use:tip={noise ? t('ctrl.noise.invertHint') : t('ctrl.invertHint')}>
                <input
                  type="checkbox"
                  checked={!!inf.invert}
                  onchange={(e) => {
                    const on = (e.currentTarget as HTMLInputElement).checked;
                    editInf(ch, (i) => (i.invert = on || undefined), 'invert');
                  }}
                />
                {t('ctrl.invert')}
              </label>
            {/if}
            {#if !rep?.everywhere}
              <label class="check" use:tip={noise ? t('ctrl.noise.thresholdHint') : image ? t('ctrl.thresholdHint') : rep ? t('ctrl.repeat.hardEdgeHint') : t('ctrl.hardEdgeHint')}>
                <input
                  type="checkbox"
                  checked={inf.hard_edge}
                  onchange={(e) => {
                    const on = (e.currentTarget as HTMLInputElement).checked;
                    editInf(ch, (i) => (i.hard_edge = on), 'hard');
                  }}
                />
                {noise ? t('ctrl.threshold') : image ? t('ctrl.image.allOrNothing') : t('ctrl.hardEdge')}
              </label>
            {/if}
            {#if image && !noise}
              {@const tuned = (inf.black ?? 0) !== 0 || (inf.white ?? 255) !== 255 || (inf.gamma ?? 1) !== 1 || (inf.threshold ?? 0) !== 0}
              <Disclosure id="ctrl.image.adjust" label={tuned ? `${t('ctrl.image.adjust')} · ${t('ctrl.image.tuned')}` : t('ctrl.image.adjust')}>
                <NumField
                  label={t('ctrl.image.black')}
                  hint={t('ctrl.image.levelsHint')}
                  kind="plain"
                  decimals={0}
                  min={0}
                  max={255}
                  field={`controllers.${ctrl.id}.${ch}.black`}
                  value={inf.black ?? 0}
                  onchange={(v) => editInf(ch, (i) => (i.black = v || undefined), 'black')}
                />
                <NumField
                  label={t('ctrl.image.white')}
                  hint={t('ctrl.image.levelsHint')}
                  kind="plain"
                  decimals={0}
                  min={0}
                  max={255}
                  field={`controllers.${ctrl.id}.${ch}.white`}
                  value={inf.white ?? 255}
                  onchange={(v) => editInf(ch, (i) => (i.white = v === 255 ? undefined : v), 'white')}
                />
                <NumField
                  label={t('ctrl.image.gamma')}
                  hint={t('ctrl.image.gammaHint')}
                  kind="plain"
                  step={0.1}
                  decimals={2}
                  min={0}
                  field={`controllers.${ctrl.id}.${ch}.gamma`}
                  value={inf.gamma ?? 1}
                  onchange={(v) => editInf(ch, (i) => (i.gamma = v === 1 ? undefined : v), 'gamma')}
                />
                <NumField
                  label={t('ctrl.image.threshold')}
                  hint={inf.edges ? t('ctrl.image.thresholdEdgesHint') : t('ctrl.image.thresholdHint')}
                  kind="plain"
                  decimals={0}
                  min={0}
                  max={255}
                  field={`controllers.${ctrl.id}.${ch}.threshold`}
                  value={inf.threshold ?? 0}
                  onchange={(v) => editInf(ch, (i) => (i.threshold = v || undefined), 'threshold')}
                />
              </Disclosure>
            {/if}
            {#if !image}
              <label class="check" use:tip={t('ctrl.repeat.hint')}>
                <input
                  type="checkbox"
                  checked={!!rep}
                  onchange={(e) => {
                    const on = (e.currentTarget as HTMLInputElement).checked;
                    editInf(ch, (i) => (i.repeat = on ? { period: Math.max(1, Math.round(i.reach / 3)) } : undefined), 'repeat');
                  }}
                />
                {t('ctrl.repeat.title')}
              </label>
              {#if rep}
                <NumField
                  label={t('ctrl.repeat.period')}
                  hint={t('ctrl.repeat.periodHint')}
                  min={0}
                  field={`controllers.${ctrl.id}.${ch}.repeat.period`}
                  value={rep.period}
                  onchange={(v) =>
                    editInf(
                      ch,
                      (i) => {
                        if (i.repeat) i.repeat.period = v;
                      },
                      'repeatPeriod',
                    )}
                />
                <Segmented
                  grid
                  label={t('ctrl.repeat.wave')}
                  value={rep.wave ?? 'sine'}
                  options={[
                    { id: 'sine', label: t('ctrl.repeat.waves.sine'), hint: t('ctrl.repeat.waves.sineHint') },
                    { id: 'triangle', label: t('ctrl.repeat.waves.triangle'), hint: t('ctrl.repeat.waves.triangleHint') },
                    { id: 'square', label: t('ctrl.repeat.waves.square'), hint: t('ctrl.repeat.waves.squareHint') },
                    { id: 'saw', label: t('ctrl.repeat.waves.saw'), hint: t('ctrl.repeat.waves.sawHint') },
                  ]}
                  onchange={(v: Wave) =>
                    editInf(
                      ch,
                      (i) => {
                        if (i.repeat) i.repeat.wave = v === 'sine' ? undefined : v;
                      },
                      'repeatWave',
                    )}
                />
                <NumField
                  label={t('ctrl.repeat.phase')}
                  hint={t('ctrl.repeat.phaseHint')}
                  kind="angle"
                  field={`controllers.${ctrl.id}.${ch}.repeat.phase`}
                  value={rep.phase ?? 0}
                  onchange={(v) =>
                    editInf(
                      ch,
                      (i) => {
                        if (i.repeat) i.repeat.phase = v || undefined;
                      },
                      'repeatPhase',
                    )}
                />
                <label class="check" use:tip={t('ctrl.repeat.everywhereHint')}>
                  <input
                    type="checkbox"
                    checked={!!rep.everywhere}
                    onchange={(e) => {
                      const on = (e.currentTarget as HTMLInputElement).checked;
                      editInf(
                        ch,
                        (i) => {
                          if (i.repeat) i.repeat.everywhere = on || undefined;
                        },
                        'repeatEverywhere',
                      );
                    }}
                  />
                  {t('ctrl.repeat.everywhere')}
                </label>
              {/if}
            {/if}
            {#if ch === 'angle'}
              <label class="check" use:tip={noise ? t('ctrl.noise.symmetricHint') : t('ctrl.symmetricHint')}>
                <input
                  type="checkbox"
                  checked={!!inf.symmetric}
                  onchange={(e) => {
                    const on = (e.currentTarget as HTMLInputElement).checked;
                    editInf(ch, (i) => (i.symmetric = on || undefined), 'sym');
                  }}
                />
                {t('ctrl.symmetric')}
              </label>
              <NumField label={t('ctrl.step')} hint={t('ctrl.stepHint')} kind="angle" field={`controllers.${ctrl.id}.angle.step`} min={0} max={180} value={inf.step ?? 0} onchange={(v) => editInf(ch, (i) => (i.step = v || undefined), 'step')} />
            {/if}
            {#if ch === 'size'}
              <label class="check" use:tip={t('ctrl.cullHint')}>
                <input
                  type="checkbox"
                  checked={!!inf.cull}
                  onchange={(e) => {
                    const on = (e.currentTarget as HTMLInputElement).checked;
                    editInf(ch, (i) => (i.cull = on ? { amount: 0.3, mode: 'center', seed: 1 } : undefined), 'cull');
                  }}
                />
                {t('ctrl.cull')}
              </label>
              {#if inf.cull}
                {@const cull = inf.cull}
                <NumField
                  label={t('ctrl.cullAmount')}
                  kind="percent"
                  min={0}
                  max={1}
                  decimals={0}
                  field={`controllers.${ctrl.id}.size.cull`}
                  value={cull.amount}
                  onchange={(v) =>
                    editInf(
                      ch,
                      (i) => {
                        if (i.cull) i.cull.amount = v;
                      },
                      'cullAmount',
                    )}
                />
                <Segmented
                  label={t('ctrl.cullMode')}
                  value={cull.mode}
                  options={[
                    { id: 'center', label: t('ctrl.cullModes.center'), hint: t('ctrl.cullModes.centerHint') },
                    { id: 'edge', label: t('ctrl.cullModes.edge'), hint: t('ctrl.cullModes.edgeHint') },
                    { id: 'uniform', label: t('ctrl.cullModes.uniform'), hint: t('ctrl.cullModes.uniformHint') },
                  ]}
                  onchange={(v: CullMode) =>
                    editInf(
                      ch,
                      (i) => {
                        if (i.cull) i.cull.mode = v;
                      },
                      'cullMode',
                    )}
                />
                <Field label={t('ctrl.cullSeed')}>
                  <span class="val tabular">{cull.seed}</span>
                  <button
                    class="btn quiet grow-right"
                    type="button"
                    use:tip={t('ctrl.reroll')}
                    onclick={() =>
                      editInf(
                        ch,
                        (i) => {
                          if (i.cull) i.cull.seed = (i.cull.seed % 9999) + 1;
                        },
                        'cullSeed',
                      )}><Dices size={14} /> {t('ctrl.rerollShort')}</button
                  >
                </Field>
              {/if}
            {/if}
          {/if}
        </Section>
      {/each}
    {/if}
  {:else if store.tab === 'plate'}
    <Section id="features" title={t('features.list')}>
      {#if store.items.length}
        <ul class="list">
          {#each store.items as it (it.key.kind === 'feature' ? it.key.id : -1)}
            {@const f = (store.p.features ?? []).find((x) => it.key.kind === 'feature' && x.id === it.key.id)}
            <li>
              <button type="button" class="row" onclick={() => store.select(it.key)}>
                <GeometryIcon type={it.geometry.type} size={13} />
                <span class="rname">{f?.cut ? t('features.hole') : t('features.reserved')} {f?.id}</span>
                {#if f?.shape.type === 'circle'}<span class="rval tabular">⌀ {fmtLen(f.shape.diameter, store.units)}</span>{/if}
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="muted">{t('canvas.empty.plate')}</p>
      {/if}
      <div class="adds">
        <button class="btn" type="button" onclick={() => addAtCenter('hole')}><Plus size={14} /> {t('features.addHole')}</button>
        <button class="btn" type="button" onclick={() => addAtCenter('rect')}><Square size={14} /> {t('features.addRect')}</button>
      </div>
    </Section>
  {:else if store.tab === 'engrave'}
    <Section id="engraveMasks" title={t('engrave.masksTitle')}>
      {#if store.engraveLayers.length}
        <ul class="list">
          {#each store.engraveLayers as l, n (l.id)}
            {@const it = store.items.find((x) => x.key.kind === 'engrave' && x.key.id === l.id)}
            <li>
              <button
                type="button"
                class="row"
                onclick={() => {
                  store.engraveSel = l.id;
                  store.select(it ? it.key : null);
                }}
              >
                <GeometryIcon type={l.mask.type === 'dial' ? 'ring' : l.mask.type === 'curve' ? 'curve' : 'rect'} size={13} />
                <span class="rname">{t('engrave.layerName', { n: n + 1 })}</span>
                <span class="rval">{l.visible === false ? t('engrave.hidden') : t(`engrave.masks.${l.mask.type}`)}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      <p class="muted">{t(ENGRAVE_HELP_KEY[engraveHelp(store.engraveLayers)])}</p>
    </Section>
  {:else if store.tab === 'path' && store.p.layout.mode === 'veins'}
    <Section id="roots" title={t('channels.roots')}>
      {#if store.items.length}
        <ul class="list">
          {#each store.items as it, n (n)}
            <li>
              <button type="button" class="row" onclick={() => store.select(it.key)}>
                <GeometryIcon type="point" size={13} />
                <span class="rname">{t('ctrl.rootName', { n: n + 1 })}</span>
                <span class="rval tabular">{it.geometry.type === 'point' ? `${fmtLen(it.geometry.at.x, store.units, 1)} · ${fmtLen(it.geometry.at.y, store.units, 1)}` : ''}</span>
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="muted">{t('canvas.empty.roots')}</p>
      {/if}
    </Section>
  {:else if store.tab === 'path'}
    <Section id="paths" title={t('channels.path')}>
      {#if store.items.length}
        <ul class="list">
          {#each store.items as it, n (n)}
            <li>
              <button type="button" class="row" onclick={() => store.select(it.key)}>
                <GeometryIcon type="curve" size={13} />
                <span class="rname">{t('ctrl.pathName', { n: n + 1 })}</span>
                <span class="rval tabular">{it.geometry.type === 'curve' ? t('ctrl.nodesCount', { n: it.geometry.points.length }) : ''}</span>
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="muted">{t('canvas.empty.path')}</p>
      {/if}
    </Section>
  {:else if store.channel}
    {@const ch = store.channel}
    <Section id={`channel.${ch}`} title={t(`channels.${ch}`)}>
      {#if ch === 'morph'}
        <p class="muted">{t(store.p.layout.mode === 'mesh' ? 'channels.morphMesh' : store.p.layout.mode === 'truchet' ? 'channels.morphTruchet' : 'channels.morphBase')}</p>
      {:else if ch === 'spacing' && pitchLinked(store.p.layout)}
        <p class="muted">{t('channels.spacingLinked')}</p>
      {:else}
      <NumField
          label={ch === 'size' && sizeIsPercent(store.p.layout) ? t('channels.baseOpen') : t(`channels.base.${ch}`)}
          hint={t('channels.baseHint')}
          kind={ch === 'angle' ? 'angle' : ch === 'size' && sizeIsPercent(store.p.layout) ? 'plain' : 'length'}
          unit={ch === 'size' && sizeIsPercent(store.p.layout) ? '%' : undefined}
          min={ch === 'angle' ? -Infinity : 0}
          max={ch === 'size' && sizeIsPercent(store.p.layout) ? 100 : Infinity}
          field={ch === 'size' ? baseSizeField(store.p.layout) : ch === 'angle' ? baseAngleField(store.p.layout) : baseSpacingField(store.p.layout)}
          value={baseOf(ch)}
          onchange={(v) => setBase(ch, v)}
        />
      {/if}
      {#if store.engraveFollowers(ch).length}
        <p class="muted engrave-too" use:tip={t('ctrl.engraveTooHint')}>{t(`ctrl.engraveToo.${ch}`, { layers: store.engraveFollowers(ch).join(', ') })}</p>
      {/if}
      {#if store.items.length}
        <ul class="list">
          {#each store.items as it, n (n)}
            {@const inf = it.influence!}
            <li>
              <button type="button" class="row" onclick={() => store.select(it.key)}>
                <GeometryIcon type={it.geometry.type} size={13} />
                <span class="rname">{it.key.kind === 'ctrl' ? controllerName({ id: it.key.id, name: it.name }, t(`ctrl.types.${it.geometry.type}`)) : t(`ctrl.types.${it.geometry.type}`)}</span>
                <span class="rval tabular">{ch === 'angle' ? `${num(inf.target, 0)}°` : ch === 'morph' ? pct(inf.target * 100) : ch === 'size' && sizeIsPercent(store.p.layout) ? pct(inf.target) : fmtLen(inf.target, store.units)}</span>
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="muted">{t(`canvas.empty.${ch}`)}</p>
      {/if}
    </Section>
  {/if}
  </div>

  <!-- Mesures, gravure et messages fixés en bas (R-045) : toujours visibles,
       repliables ; ils défilent à leur tour s'ils dépassent la moitié du panneau. -->
  <div class="pinned" data-inspector-pinned>
  <Section id="metrics" title={t('metrics.title')}>
    {#snippet actions()}
      <!-- Solveur dans l'en-tête (R-045) : les mesures fixées restent courtes,
           et il reste accessible section repliée. -->
      {#if m}
          <Popover label={t('solve.title')} width={280}>
            {#snippet trigger({ open, toggle })}
              <button class="btn quiet icon solve" class:open type="button" aria-label={t('solve.open')} use:tip={`${t('solve.open')}\n${t('solve.hint')}`} onclick={toggle}><Target size={14} /></button>
            {/snippet}
            {#snippet content({ close })}
              {@const link = pitchLink(store.p.layout)?.mode ?? 'free'}
              <div class="solver">
                {#if store.p.perforate === false}
                  <!-- Plaque sans perforation (R-038) : solveur désactivé, rien à régler. -->
                  <p class="muted">{t('solve.offNote')}</p>
                {:else}
                  <NumField label={t('solve.target')} kind="percent" decimals={1} min={0.001} max={0.99} value={solveTarget} onchange={(v) => (solveTarget = v)} />
                  {#if link === 'proportional'}
                    <!-- Pas proportionnel : le taux ne dépend pas de la taille. -->
                    <p class="muted">{t('solve.proportionalNote')}</p>
                  {:else if store.p.layout.mode === 'turing'}
                    <!-- Labyrinthe : le solveur corrige le taux visé, l'échelle ne règle pas le taux. -->
                    <p class="muted">{t('solve.turingNote')}</p>
                  {:else if store.p.layout.mode === 'veins'}
                    <!-- Nervures : pas de solveur (chaque essai refait la croissance). -->
                    <p class="muted">{t('solve.veinsNote')}</p>
                  {:else}
                    <p class="sub">{t('solve.vary')}</p>
                    <Segmented
                      label={t('solve.vary')}
                      value={solveParam}
                      options={[
                        { id: 'size', label: t('solve.size'), hint: t('solve.sizeHint') },
                        link === 'gap'
                          ? { id: 'spacing', label: t('solve.gap'), hint: t('solve.gapHint') }
                          : { id: 'spacing', label: t('solve.spacing'), hint: t('solve.spacingHint') },
                      ]}
                      onchange={(v: 'size' | 'spacing') => (solveParam = v)}
                    />
                  {/if}
                  <p class="muted">{t('solve.note')}</p>
                {/if}
                <button
                  class="btn primary"
                  type="button"
                  disabled={solving || store.p.layout.mode === 'veins' || store.p.perforate === false}
                  onclick={async () => {
                    solving = true;
                    await store.solveOpenRatio(solveTarget * 100, link === 'proportional' ? 'spacing' : store.p.layout.mode === 'turing' ? 'size' : solveParam);
                    solving = false;
                    close();
                  }}>{t('solve.run')}</button
                >
              </div>
            {/snippet}
          </Popover>
      {/if}
    {/snippet}
    {#if m}
      <dl class="metrics">
        <dt>{t('metrics.holes')}</dt>
        <dd class="tabular">{num(m.holes, 0)}</dd>
        <dt>{t('metrics.openRatio')}</dt>
        <dd class="tabular strong" use:tip={t('metrics.openRatioHint')}>{pct(m.open_ratio, 1)}</dd>
        <dt>{t('metrics.openArea')}</dt>
        <dd class="tabular">{fmtArea(m.open_area, store.units)}</dd>
        {#if sizeLine}
          <!-- Pas de « Taille » pour les cellules, labyrinthes, nervures et
               rubans (diamètre d'un disque de même aire, sans intérêt) ;
               largeur des fentes de Truchet. -->
          <dt use:tip={sizeLine === 'slot' ? t('metrics.slotHint') : undefined} data-metric={sizeLine}>{sizeLine === 'slot' ? t('metrics.slot') : t('metrics.size')}</dt>
          <dd class="tabular">
            {#if m.size_min != null && m.size_max != null}
              {m.size_max - m.size_min < 0.005 ? fmtLen(m.size_min, store.units) : `${fmtLen(m.size_min, store.units)} – ${fmtLen(m.size_max, store.units)}`}
            {:else}—{/if}
          </dd>
        {/if}
        {#if m.islands > 0}
          <dt>{t('metrics.islands')}</dt>
          <dd class="tabular warn">{num(m.islands, 0)}</dd>
        {/if}
        {#if report && report.stats.merged > 0}
          <dt>{t('metrics.merged')}</dt>
          <dd class="tabular">{num(report.stats.merged, 0)}</dd>
        {/if}
        <dt>{t('metrics.bridgeMin')}</dt>
        <dd class="tabular" class:warn={thin || m.overlaps > 0}>
          {#if m.overlaps > 0}{t('metrics.overlap')}{:else if m.bridge_min != null}{fmtLen(m.bridge_min, store.units)}{:else if m.holes === 0}—{:else}&gt; {fmtLen(m.bridge_search, store.units, 0)}{/if}
        </dd>
        {#if report && report.stats.removed_cull > 0}
          <dt>{t('metrics.culled')}</dt>
          <dd class="tabular">{num(report.stats.removed_cull, 0)}</dd>
        {/if}
      </dl>
    {:else}
      <p class="muted">{t('status.loading')}</p>
    {/if}
  </Section>

  {#if em && store.engraveLayers.length}
    <Section id="engraveMetrics" title={t('engrave.metrics.title')}>
      <dl class="metrics">
        <dt>{t('engrave.metrics.strokes')}</dt>
        <dd class="tabular">{num(em.strokes, 0)}</dd>
        <dt>{t('engrave.metrics.length')}</dt>
        <dd class="tabular">{fmtDistance(em.length, store.units)}</dd>
        <dt use:tip={t('engrave.metrics.travelHint')}>{t('engrave.metrics.travel')}</dt>
        <dd class="tabular">{fmtDistance(em.travel, store.units)}</dd>
        <dt use:tip={t('engrave.metrics.timeHint')}>{t('engrave.metrics.time')}</dt>
        <dd class="tabular strong">{em.strokes ? fmtDuration(em.time) : '—'}</dd>
      </dl>
      {#if em.layers === 0}<p class="muted">{t('engrave.metrics.none')}</p>{/if}
    </Section>
  {/if}

  {#if issues.length}
    <Section id="issues" title={t('issues.title')} reveal={store.revealId === 'issues' ? store.revealSeq : 0} flash>
      <ul class="issues">
        {#each issues as i, k (k)}
          <li class={i.severity}>
            {#if i.severity === 'error'}<CircleX size={14} />{:else if i.severity === 'warning'}<TriangleAlert size={14} />{:else}<Info size={14} />{/if}
            <span>{issueText(i)}</span>
          </li>
        {/each}
      </ul>
    </Section>
  {/if}
  <!-- Régions annoncées (toujours présentes, pour que leurs changements soient lus). -->
  <div class="sr-only" role="status" aria-live="polite" data-live="polite">{livePolite}</div>
  <div class="sr-only" role="alert" aria-live="assertive" data-live="assertive">{liveAssertive}</div>
  </div>
</aside>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    background: var(--bg-panel);
    border-left: 1px solid var(--border);
    min-height: 0;
  }

  .scroll {
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
  }

  /* Fixé en bas : un trait plus marqué le sépare de ce qui défile ; la
     dernière section n'a pas de trait sous elle. */
  .pinned {
    flex: none;
    max-height: 50%;
    overflow-y: auto;
    border-top: 1px solid var(--border);
  }

  .pinned > :global(.section:last-of-type) {
    border-bottom: 0;
  }

  .cname-row {
    cursor: text;
  }

  /* Nom du contrôleur modifiable sur place : sans cadre au repos, comme un
     titre ; cadre au survol, accent au focus. */
  .cname {
    flex: 1;
    min-width: 0;
    height: 24px;
    margin-left: -3px;
    padding: 0 3px;
    background: transparent;
    border: 1px solid transparent;
    border-radius: var(--radius);
    color: var(--text-primary);
    font: inherit;
    font-weight: 600;
  }

  .cname:hover {
    border-color: var(--border-control);
  }

  .cname:focus {
    border-color: var(--accent);
    background: var(--bg-control);
    outline: none;
  }

  .cname::placeholder {
    color: var(--text-primary);
    opacity: 1;
  }

  .also {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--s1);
    padding-top: var(--s1);
  }

  .also-label {
    margin-right: 2px;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
  }

  /* Puce « + Canal » : ajoute le canal en un clic. */
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    height: 22px;
    padding: 0 8px 0 6px;
    background: var(--bg-control);
    border: 1px solid var(--border-control);
    border-radius: 11px;
    color: var(--text-secondary);
    font-size: var(--fs-sm);
  }

  .chip:hover {
    border-color: var(--border-control-hover);
    color: var(--text-primary);
  }

  .chip.off {
    background: transparent;
    border-color: var(--border);
    color: var(--text-disabled);
    cursor: default;
  }

  .kind {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--text-primary);
    font-weight: 600;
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

  .grow-right {
    margin-left: auto;
  }

  input[type='checkbox'] {
    accent-color: var(--accent);
    margin: 0;
  }

  .val {
    color: var(--text-primary);
  }

  .muted {
    margin: 0;
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .engrave-too {
    padding-left: var(--s2);
    border-left: 2px solid var(--engrave-stroke);
  }

  .sub {
    margin: var(--s1) 0 0;
    font-size: var(--fs-xs);
    font-weight: 600;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--text-section);
  }

  .with-action {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 2px;
  }

  .with-action .btn.icon {
    width: 24px;
    height: 24px;
  }

  .adds {
    display: flex;
    flex-wrap: wrap;
    gap: var(--s1);
  }

  .convert {
    display: flex;
    gap: var(--s1);
  }

  .convert .btn {
    padding: 0 var(--s2);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .row {
    display: flex;
    align-items: center;
    gap: var(--s2);
    width: 100%;
    height: 26px;
    padding: 0 var(--s1);
    background: none;
    border: 0;
    border-radius: var(--radius);
    color: var(--text-secondary);
    text-align: left;
  }

  .row:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .rname {
    flex: 1;
  }

  .rval {
    color: var(--text-muted);
    font-size: var(--fs-sm);
  }

  .metrics {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 6px var(--s2);
    margin: 0;
  }

  dt {
    color: var(--text-secondary);
    font-size: var(--fs-sm);
  }

  dd {
    margin: 0;
    text-align: right;
  }

  dd.strong {
    font-weight: 600;
    font-size: var(--fs-lg);
  }

  dd.warn {
    color: var(--warning);
  }

  .solve.open {
    background: var(--bg-selected);
    color: var(--accent-text);
  }

  .solver {
    display: flex;
    flex-direction: column;
    gap: var(--s2);
    padding: var(--s2);
  }

  .issues {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .issues li {
    display: grid;
    grid-template-columns: 14px 1fr;
    gap: 6px;
    align-items: start;
    font-size: var(--fs-sm);
    color: var(--text-secondary);
  }

  .issues li :global(svg) {
    margin-top: 1px;
  }

  .issues li.error :global(svg) {
    color: var(--danger);
  }

  .issues li.error {
    color: var(--danger-text);
  }

  .issues li.warning :global(svg) {
    color: var(--warning);
  }

  .issues li.info :global(svg) {
    color: var(--info);
  }
</style>
