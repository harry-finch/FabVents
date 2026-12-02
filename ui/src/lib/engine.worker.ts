// Web Worker du moteur : charge le WebAssembly de `fabvents-wasm` et répond
// aux demandes du fil principal. Le calcul ne bloque jamais l'interface.

import init, { Engine, read_project, example_project, default_project, engine_version, import_outline, fan_template, import_shape, shape_preview, solve_open_ratio, script_example, controller_preview, controller_crests, gallery_ids, gallery_apply, gallery_thumbnail, layout_thumbnail, engrave_thumbnail, engrave_presets, engrave_preset, engrave_random, engrave_generator, engrave_mask_center, engrave_portrait, path_curves } from '../wasm/fabvents.js';

type Request =
  | { kind: 'compute'; id: number; project: string }
  | { kind: 'export'; id: number; format: 'svg' | 'dxf' | 'step' | 'engrave-svg' | 'engrave-dxf'; project: string; timestamp?: string }
  | { kind: 'export-zip'; id: number; project: string; timestamp: string }
  | { kind: 'read'; id: number; text: string }
  | { kind: 'import'; id: number; text: string }
  | { kind: 'template'; id: number; size: number }
  | { kind: 'import-shape'; id: number; text: string }
  | { kind: 'preview'; id: number; shape: string }
  | { kind: 'controller-preview'; id: number; controller: string; channel: string; x: number; y: number; width: number; height: number; cols: number; rows: number }
  | { kind: 'controller-crests'; id: number; controller: string; channel: string; width: number; height: number; cols: number; rows: number }
  | { kind: 'solve'; id: number; project: string; target: number; param: string }
  | { kind: 'gallery-apply'; id: number; project: string; motif: string }
  | { kind: 'gallery-thumbnail'; id: number; motif: string }
  | { kind: 'layout-thumbnail'; id: number; mode: string }
  | { kind: 'engrave-thumbnail'; id: number; generator: string }
  | { kind: 'engrave-generator'; id: number; project: string; layer: number; how: 'preset' | 'random' | 'kind' | 'center'; value: string }
  | { kind: 'engrave-portrait'; id: number; project: string; layer: number; image: number }
  | { kind: 'path-curves'; id: number; project: string };

let engine: Engine | null = null;

/** `postMessage` du worker (les types DOM ne connaissent que celui de `window`). */
const post = (msg: unknown, transfer: Transferable[] = []) => (self as unknown as Worker).postMessage(msg, transfer);

const ready = init().then(() => {
  engine = new Engine();
  post({ kind: 'ready', version: engine_version(), example: example_project(), blank: default_project(), script: script_example(), gallery: JSON.parse(gallery_ids()), engravePresets: JSON.parse(engrave_presets()) });
});
ready.catch((e) => post({ kind: 'failed', error: String(e) }));

/** Code d'erreur stable du moteur (message d'un `JsError`). */
const code = (e: unknown) => (e instanceof Error ? e.message : String(e));

onmessage = async (ev: MessageEvent<Request>) => {
  await ready;
  const req = ev.data;
  const e = engine!;
  try {
    if (req.kind === 'compute') {
      const t0 = performance.now();
      const d = e.compute(req.project);
      const circles = d.take_circles();
      const polyPoints = d.take_poly_points();
      const polyOffsets = d.take_poly_offsets();
      const outline = d.take_outline();
      const zonePoints = d.take_zone_points();
      const zoneOffsets = d.take_zone_offsets();
      const alertPoints = d.take_alert_points();
      const alertOffsets = d.take_alert_offsets();
      const tileCuts = d.take_tile_cuts();
      const engravePoints = d.take_engrave_points();
      const engraveOffsets = d.take_engrave_offsets();
      const engraveLayers = d.take_engrave_layers();
      const engraveClosed = d.take_engrave_closed();
      const report = JSON.parse(d.report());
      d.free();
      const ms = performance.now() - t0;
      const frame = { circles, polyPoints, polyOffsets, outline, zonePoints, zoneOffsets, alertPoints, alertOffsets, tileCuts, engravePoints, engraveOffsets, engraveLayers, engraveClosed, report, ms };
      post({ kind: 'frame', id: req.id, frame }, [
        circles.buffer as ArrayBuffer,
        polyPoints.buffer as ArrayBuffer,
        polyOffsets.buffer as ArrayBuffer,
        outline.buffer as ArrayBuffer,
        zonePoints.buffer as ArrayBuffer,
        zoneOffsets.buffer as ArrayBuffer,
        alertPoints.buffer as ArrayBuffer,
        alertOffsets.buffer as ArrayBuffer,
        tileCuts.buffer as ArrayBuffer,
        engravePoints.buffer as ArrayBuffer,
        engraveOffsets.buffer as ArrayBuffer,
        engraveLayers.buffer as ArrayBuffer,
        engraveClosed.buffer as ArrayBuffer,
      ]);
    } else if (req.kind === 'export') {
      const text =
        req.format === 'svg'
          ? e.export_svg(req.project)
          : req.format === 'dxf'
            ? e.export_dxf(req.project)
            : req.format === 'engrave-svg'
              ? e.export_engraving_svg(req.project)
              : req.format === 'engrave-dxf'
                ? e.export_engraving_dxf(req.project)
                : e.export_step(req.project, req.timestamp ?? '');
      post({ kind: 'result', id: req.id, ok: true, value: text });
    } else if (req.kind === 'export-zip') {
      const bytes = e.export_step_zip(req.project, req.timestamp);
      post({ kind: 'result', id: req.id, ok: true, value: bytes }, [bytes.buffer as ArrayBuffer]);
    } else if (req.kind === 'read') {
      post({ kind: 'result', id: req.id, ok: true, value: read_project(req.text) });
    } else if (req.kind === 'import') {
      post({ kind: 'result', id: req.id, ok: true, value: import_outline(req.text) });
    } else if (req.kind === 'template') {
      post({ kind: 'result', id: req.id, ok: true, value: fan_template(req.size) });
    } else if (req.kind === 'import-shape') {
      post({ kind: 'result', id: req.id, ok: true, value: import_shape(req.text) });
    } else if (req.kind === 'solve') {
      post({ kind: 'result', id: req.id, ok: true, value: solve_open_ratio(req.project, req.target, req.param) });
    } else if (req.kind === 'gallery-apply') {
      post({ kind: 'result', id: req.id, ok: true, value: gallery_apply(req.project, req.motif) });
    } else if (req.kind === 'gallery-thumbnail') {
      post({ kind: 'result', id: req.id, ok: true, value: gallery_thumbnail(req.motif) });
    } else if (req.kind === 'layout-thumbnail') {
      post({ kind: 'result', id: req.id, ok: true, value: layout_thumbnail(req.mode) });
    } else if (req.kind === 'engrave-thumbnail') {
      post({ kind: 'result', id: req.id, ok: true, value: engrave_thumbnail(req.generator) });
    } else if (req.kind === 'engrave-generator') {
      const value =
        req.how === 'preset'
          ? engrave_preset(req.project, req.layer, req.value)
          : req.how === 'random'
            ? engrave_random(req.project, req.layer, Number(req.value) >>> 0)
            : req.how === 'kind'
              ? engrave_generator(req.project, req.layer, req.value)
              : engrave_mask_center(req.project, req.layer);
      post({ kind: 'result', id: req.id, ok: true, value });
    } else if (req.kind === 'engrave-portrait') {
      post({ kind: 'result', id: req.id, ok: true, value: engrave_portrait(req.project, req.layer, req.image) });
    } else if (req.kind === 'path-curves') {
      post({ kind: 'result', id: req.id, ok: true, value: path_curves(req.project) });
    } else if (req.kind === 'preview') {
      post({ kind: 'result', id: req.id, ok: true, value: shape_preview(req.shape) });
    } else if (req.kind === 'controller-preview') {
      const levels = controller_preview(req.controller, req.channel, req.x, req.y, req.width, req.height, req.cols, req.rows);
      post({ kind: 'result', id: req.id, ok: true, value: levels }, [levels.buffer as ArrayBuffer]);
    } else if (req.kind === 'controller-crests') {
      const pts = controller_crests(req.controller, req.channel, 0, 0, req.width, req.height, req.cols, req.rows);
      post({ kind: 'result', id: req.id, ok: true, value: pts }, [pts.buffer as ArrayBuffer]);
    }
  } catch (err) {
    post({ kind: req.kind === 'compute' ? 'frame-error' : 'result', id: req.id, ok: false, error: code(err) });
  }
};
