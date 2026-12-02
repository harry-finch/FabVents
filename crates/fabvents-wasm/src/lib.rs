//! Moteur FabVents pour l'interface : appelé depuis un Web Worker, il reçoit
//! le projet en JSON et renvoie la géométrie à dessiner en tableaux plats
//! (transférables sans copie vers le fil principal) et un rapport JSON
//! (mesures, statistiques, messages).
//!
//! Les erreurs de lecture de projet sont renvoyées par leur code stable
//! (`project.not_fabvents`…), traduit par l'interface.

use fabvents_core::engrave::{presets, source};
use fabvents_core::project::EngraveLayer;
use fabvents_core::{export, Contour, Pipeline, Project};
use serde_json::json;
use wasm_bindgen::prelude::*;

/// Flèche maximale des arcs dessinés à l'écran (mm).
const DISPLAY_TOLERANCE: f64 = 0.02;

#[wasm_bindgen]
pub struct Engine {
    pipeline: Pipeline,
}

/// Géométrie d'un calcul, prête à dessiner.
#[wasm_bindgen]
pub struct Drawing {
    circles: Vec<f64>,
    poly_points: Vec<f64>,
    poly_offsets: Vec<u32>,
    outline: Vec<f64>,
    zone_points: Vec<f64>,
    zone_offsets: Vec<u32>,
    alert_points: Vec<f64>,
    alert_offsets: Vec<u32>,
    tile_cuts: Vec<f64>,
    engrave_points: Vec<f64>,
    engrave_offsets: Vec<u32>,
    engrave_layers: Vec<u32>,
    engrave_closed: Vec<u8>,
    report: String,
}

#[wasm_bindgen]
impl Drawing {
    /// Cercles : `x, y, r` à la suite.
    pub fn take_circles(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.circles)
    }

    /// Sommets des autres contours : `x, y` à la suite.
    pub fn take_poly_points(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.poly_points)
    }

    /// Début de chaque contour dans `poly_points` (en sommets), plus la fin.
    pub fn take_poly_offsets(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.poly_offsets)
    }

    /// Contour de la plaque : `x, y` à la suite.
    pub fn take_outline(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.outline)
    }

    /// Contours de la zone perforable : `x, y` à la suite.
    pub fn take_zone_points(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.zone_points)
    }

    /// Début de chaque contour de zone dans `zone_points`, plus la fin.
    pub fn take_zone_offsets(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.zone_offsets)
    }

    /// Perforations en cause pour l'export STEP (dépouille) : `x, y` à la suite.
    pub fn take_alert_points(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.alert_points)
    }

    /// Début de chaque contour en cause dans `alert_points`, plus la fin.
    pub fn take_alert_offsets(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.alert_offsets)
    }

    /// Lignes de coupe des dalles : nombre de coupes en x, puis les x, puis les y.
    pub fn take_tile_cuts(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.tile_cuts)
    }

    /// Traits gravés, dans l'ordre de gravure : `x, y` à la suite.
    pub fn take_engrave_points(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.engrave_points)
    }

    /// Début de chaque trait dans `engrave_points` (en points), plus la fin.
    pub fn take_engrave_offsets(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.engrave_offsets)
    }

    /// Calque de chaque trait (indice dans `engraving.layers`).
    pub fn take_engrave_layers(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.engrave_layers)
    }

    /// Trait fermé (1) ou ouvert (0).
    pub fn take_engrave_closed(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.engrave_closed)
    }

    /// Mesures, statistiques et messages (JSON).
    pub fn report(&self) -> String {
        self.report.clone()
    }
}

/// Nombre de lignes de chaque calque de vagues sur son masque (R-050) :
/// `{"<id du calque>": n}`.
fn line_counts(project: &Project) -> serde_json::Value {
    let mut m = serde_json::Map::new();
    for l in &project.engraving.layers {
        if let Some(n) = fabvents_core::engrave::line_count(l, &project.plate) {
            m.insert(l.id.to_string(), json!(n));
        }
    }
    serde_json::Value::Object(m)
}

/// Réseau de chaque calque Truchet ajusté au masque (R-052) :
/// `{"<id du calque>": {"side": mm, "columns": n, "rows": m}}`.
fn tile_fits(project: &Project) -> serde_json::Value {
    let mut m = serde_json::Map::new();
    for l in &project.engraving.layers {
        if let Some(f) = fabvents_core::engrave::truchet_fit(l, &project.plate) {
            m.insert(l.id.to_string(), json!(f));
        }
    }
    serde_json::Value::Object(m)
}

fn read(project_json: &str) -> Result<Project, JsError> {
    Project::from_json(project_json).map_err(|e| JsError::new(e.code()))
}

fn push_points(out: &mut Vec<f64>, c: &Contour) {
    let mut pts = Vec::new();
    c.tessellate(DISPLAY_TOLERANCE, &mut pts);
    for p in pts {
        out.push(p.x);
        out.push(p.y);
    }
}

impl Default for Engine {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Engine {
        Engine {
            pipeline: Pipeline::new(),
        }
    }

    pub fn compute(&mut self, project_json: &str) -> Result<Drawing, JsError> {
        let project = read(project_json)?;
        let frame = self.pipeline.compute(&project);
        let mut circles = Vec::new();
        let mut poly_points = Vec::new();
        let mut poly_offsets = vec![0u32];
        let add =
            |c: Contour, circles: &mut Vec<f64>, pts: &mut Vec<f64>, off: &mut Vec<u32>| match c {
                Contour::Circle { center, radius } => circles.extend([center.x, center.y, radius]),
                c => {
                    push_points(pts, &c);
                    off.push((pts.len() / 2) as u32);
                }
            };
        // Trous exacts, découpes (contours et îlots : remplissage pair-impair),
        // trous de fixation.
        for c in export::Drawing::new(&project, &frame).inner_contours() {
            add(c, &mut circles, &mut poly_points, &mut poly_offsets);
        }
        let mut zone_points = Vec::new();
        let mut zone_offsets = vec![0u32];
        for c in project.plate.perforable() {
            for p in c {
                zone_points.extend([p.x, p.y]);
            }
            zone_offsets.push((zone_points.len() / 2) as u32);
        }
        let mut outline = Vec::new();
        push_points(&mut outline, &project.plate.contour());
        let mut alert_points = Vec::new();
        let mut alert_offsets = vec![0u32];
        for c in &frame.plan.alerts {
            for p in c {
                alert_points.extend([p.x, p.y]);
            }
            alert_offsets.push((alert_points.len() / 2) as u32);
        }
        let mut tile_cuts = vec![frame.plan.cuts_x.len() as f64];
        tile_cuts.extend(&frame.plan.cuts_x);
        tile_cuts.extend(&frame.plan.cuts_y);
        let mut engrave_points = Vec::new();
        let mut engrave_offsets = vec![0u32];
        let mut engrave_layers = Vec::new();
        let mut engrave_closed = Vec::new();
        for st in &frame.engraving.strokes {
            for p in &st.points {
                engrave_points.extend([p.x, p.y]);
            }
            engrave_offsets.push((engrave_points.len() / 2) as u32);
            engrave_layers.push(st.layer as u32);
            engrave_closed.push(u8::from(st.closed));
        }
        let report = json!({
            "metrics": frame.metrics,
            "stats": frame.stats,
            "issues": frame.issues,
            "sliders": frame.sliders,
            "fingerprint": frame.fingerprint(),
            "engraving": {
                "metrics": frame.engraving.metrics,
                "fingerprint": fabvents_core::engrave::fingerprint(&frame.engraving.strokes),
                "recomputed": self.pipeline.engraved_run,
                "lines": line_counts(&project),
                "tiles": tile_fits(&project),
            },
            "stages": self.pipeline.last_runs,
        })
        .to_string();
        Ok(Drawing {
            circles,
            poly_points,
            poly_offsets,
            outline,
            zone_points,
            zone_offsets,
            alert_points,
            alert_offsets,
            tile_cuts,
            engrave_points,
            engrave_offsets,
            engrave_layers,
            engrave_closed,
            report,
        })
    }

    fn drawing_export(
        &mut self,
        project_json: &str,
        f: fn(&export::Drawing) -> String,
    ) -> Result<String, JsError> {
        let project = read(project_json)?;
        let frame = self.pipeline.compute(&project);
        if frame.has_errors() {
            return Err(JsError::new("export.invalid_project"));
        }
        Ok(f(&export::Drawing::new(&project, &frame)))
    }

    pub fn export_svg(&mut self, project_json: &str) -> Result<String, JsError> {
        self.drawing_export(project_json, export::svg::svg)
    }

    pub fn export_dxf(&mut self, project_json: &str) -> Result<String, JsError> {
        self.drawing_export(project_json, export::dxf::dxf)
    }

    /// Gravure seule en SVG (traceur) ; `export.no_engraving` sans trait.
    pub fn export_engraving_svg(&mut self, project_json: &str) -> Result<String, JsError> {
        self.engraving_export(project_json, export::svg::svg_engraving)
    }

    /// Gravure seule en DXF (calque `ENGRAVE`).
    pub fn export_engraving_dxf(&mut self, project_json: &str) -> Result<String, JsError> {
        self.engraving_export(project_json, export::dxf::dxf_engraving)
    }

    fn engraving_export(
        &mut self,
        project_json: &str,
        f: fn(&export::Drawing) -> String,
    ) -> Result<String, JsError> {
        let project = read(project_json)?;
        let frame = self.pipeline.compute(&project);
        if frame.has_errors() {
            return Err(JsError::new("export.invalid_project"));
        }
        if frame.engraving.strokes.is_empty() {
            return Err(JsError::new("export.no_engraving"));
        }
        Ok(f(&export::Drawing::new(&project, &frame)))
    }

    /// STEP de toute la plaque (une pièce par dalle). `timestamp` : date ISO
    /// 8601 de l'en-tête.
    pub fn export_step(&mut self, project_json: &str, timestamp: &str) -> Result<String, JsError> {
        let project = read(project_json)?;
        let frame = self.pipeline.compute(&project);
        export::step::step_file(&project, &frame, timestamp).map_err(JsError::new)
    }

    /// Archive ZIP d'un STEP par dalle.
    pub fn export_step_zip(
        &mut self,
        project_json: &str,
        timestamp: &str,
    ) -> Result<Vec<u8>, JsError> {
        let project = read(project_json)?;
        let frame = self.pipeline.compute(&project);
        export::step::step_zip(&project, &frame, timestamp).map_err(JsError::new)
    }
}

/// Lit un projet `.fabvents.json` ou un SVG exporté par FabVents ; renvoie
/// le projet normalisé (champs manquants complétés, version courante).
#[wasm_bindgen]
pub fn read_project(text: &str) -> Result<String, JsError> {
    let trimmed = text.trim_start();
    let project = if trimmed.starts_with('<') {
        match export::project_from_svg(text) {
            Some(r) => r,
            None => return Err(JsError::new("project.svg_without_project")),
        }
    } else {
        Project::from_json(text)
    };
    project
        .map(|p| p.to_json())
        .map_err(|e| JsError::new(e.code()))
}

/// Contour importé d'un SVG ou d'un DXF : `{ outer, inner, width, height }`
/// (points `{x, y}` en mm, coin bas gauche à l'origine).
#[wasm_bindgen]
pub fn import_outline(text: &str) -> Result<String, JsError> {
    let r = fabvents_core::import::import_outline(text).map_err(|e| JsError::new(e.code()))?;
    let pts = |c: &[fabvents_core::Vec2]| {
        c.iter()
            .map(|p| json!({ "x": p.x, "y": p.y }))
            .collect::<Vec<_>>()
    };
    Ok(json!({
        "outer": pts(&r.outer),
        "inner": r.inner.iter().map(|c| pts(c)).collect::<Vec<_>>(),
        "width": r.width,
        "height": r.height,
    })
    .to_string())
}

/// Forme dessinée depuis un SVG ou un DXF (JSON `CustomShape` : contour
/// extérieur en union, contours intérieurs en soustraction, taille 1).
#[wasm_bindgen]
pub fn import_shape(text: &str) -> Result<String, JsError> {
    let r = fabvents_core::import::import_outline(text).map_err(|e| JsError::new(e.code()))?;
    serde_json::to_string(&fabvents_core::shape::shape_from_import(&r))
        .map_err(|e| JsError::new(&e.to_string()))
}

/// Aperçu de l'atelier de formes, en unités de taille autour du pivot :
/// `{ result: [[x, y]…], layers: [[[x, y]…]…], dropped }` — contour obtenu
/// (calques combinés, symétries comprises) et contour de chaque calque.
#[wasm_bindgen]
pub fn shape_preview(shape_json: &str) -> Result<String, JsError> {
    let shape: fabvents_core::project::Shape =
        serde_json::from_str(shape_json).map_err(|e| JsError::new(&e.to_string()))?;
    let prepared = fabvents_core::shape::PreparedShape::new(&shape);
    let g = prepared.geometry(1.0, 0.0, 0.0, fabvents_core::Vec2::ZERO);
    let result: Vec<[f64; 2]> = g
        .contour()
        .tessellated(0.002)
        .into_iter()
        .map(|p| [p.x, p.y])
        .collect();
    let layers: Vec<Vec<[f64; 2]>> = match &shape.kind {
        fabvents_core::project::ShapeKind::Custom(c) => c
            .layers
            .iter()
            .map(|l| {
                if l.nodes.len() < 3 {
                    return Vec::new();
                }
                fabvents_core::shape::flatten_layer(l, 0.002)
                    .into_iter()
                    .map(|p| [p.x - c.pivot.x, p.y - c.pivot.y])
                    .collect()
            })
            .collect(),
        _ => Vec::new(),
    };
    Ok(
        json!({ "result": result, "layers": layers, "dropped": prepared.dropped_parts() })
            .to_string(),
    )
}

/// Aperçu d'un contrôleur sans portée (bruit, image traitée : niveaux,
/// gamma, seuil ou contours) sur un canal : `cols × rows` niveaux de 0 à 1
/// (ligne du haut d'abord) sur le rectangle de coin bas gauche (`x`, `y`)
/// et de `width` × `height` mm. Vide si le contrôleur n'agit pas sur le canal.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn controller_preview(
    controller_json: &str,
    channel: &str,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    cols: u32,
    rows: u32,
) -> Result<Vec<f32>, JsError> {
    use fabvents_core::project::Controller;
    let ctrl: Controller =
        serde_json::from_str(controller_json).map_err(|e| JsError::new(&e.to_string()))?;
    let ch = parse_channel(channel);
    // Au plus 512 × 512 échantillons.
    let (cols, rows) = (cols.clamp(1, 512) as usize, rows.clamp(1, 512) as usize);
    Ok(fabvents_core::field::preview(
        &ctrl,
        ch,
        fabvents_core::Vec2::new(x, y),
        fabvents_core::Vec2::new(width, height),
        cols,
        rows,
    ))
}

/// Crêtes de la répétition d'un contrôleur sur un canal (aperçu du
/// canevas), dans le rectangle de coin bas gauche (`x`, `y`) : polylignes
/// `x, y, x, y…` séparées par une paire `NaN, NaN`. Vide sans répétition.
/// Distance échantillonnée sur au plus 512 × 512 cases.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn controller_crests(
    controller_json: &str,
    channel: &str,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    cols: u32,
    rows: u32,
) -> Result<Vec<f64>, JsError> {
    use fabvents_core::project::Controller;
    let ctrl: Controller =
        serde_json::from_str(controller_json).map_err(|e| JsError::new(&e.to_string()))?;
    let (cols, rows) = (cols.clamp(1, 512) as usize, rows.clamp(1, 512) as usize);
    let lines = fabvents_core::field::crests(
        &ctrl,
        parse_channel(channel),
        fabvents_core::Vec2::new(x, y),
        fabvents_core::Vec2::new(width, height),
        cols,
        rows,
    );
    let mut out = Vec::new();
    for (n, l) in lines.iter().enumerate() {
        if n > 0 {
            out.extend([f64::NAN, f64::NAN]);
        }
        for p in l {
            out.extend([p.x, p.y]);
        }
    }
    Ok(out)
}

fn parse_channel(channel: &str) -> fabvents_core::project::Channel {
    use fabvents_core::project::Channel;
    match channel {
        "spacing" => Channel::Spacing,
        "angle" => Channel::Angle,
        "morph" => Channel::Morph,
        _ => Channel::Size,
    }
}

/// Script de départ d'une disposition scriptée.
#[wasm_bindgen]
pub fn script_example() -> String {
    fabvents_core::script::EXAMPLE.to_string()
}

/// Solveur de taux d'ouverture : `{ project, solution }` (projet réglé et
/// bilan). `param` : `size` ou `spacing` ; `target` en %.
#[wasm_bindgen]
pub fn solve_open_ratio(project_json: &str, target: f64, param: &str) -> Result<String, JsError> {
    let project = read(project_json)?;
    let param = match param {
        "spacing" => fabvents_core::solve::SolveParam::Spacing,
        _ => fabvents_core::solve::SolveParam::Size,
    };
    let (p, s) =
        fabvents_core::solve::solve_open_ratio(&project, target, param).map_err(JsError::new)?;
    Ok(format!(
        "{{\"project\":{},\"solution\":{}}}",
        p.to_json(),
        serde_json::to_string(&s).map_err(|e| JsError::new(&e.to_string()))?
    ))
}

/// Gabarit de grille de ventilateur (40, 60, 80, 92, 120 ou 140 mm).
#[wasm_bindgen]
pub fn fan_template(size: u32) -> Result<String, JsError> {
    fabvents_core::templates::fan_grill(size)
        .map(|p| p.to_json())
        .ok_or_else(|| JsError::new("template.unknown_size"))
}

/// Identifiants des motifs de la galerie, dans l'ordre d'affichage (JSON).
#[wasm_bindgen]
pub fn gallery_ids() -> String {
    let ids: Vec<&str> = fabvents_core::gallery::MOTIFS
        .iter()
        .map(|m| m.id)
        .collect();
    serde_json::to_string(&ids).unwrap_or_default()
}

fn motif(id: &str) -> Result<&'static fabvents_core::gallery::Motif, JsError> {
    fabvents_core::gallery::find(id).ok_or_else(|| JsError::new("gallery.unknown"))
}

/// Motif de la galerie appliqué au projet (plaque, éléments de plaque et
/// fabrication gardés, motif adapté à la zone utile).
#[wasm_bindgen]
pub fn gallery_apply(project_json: &str, id: &str) -> Result<String, JsError> {
    let project = read(project_json)?;
    Ok(motif(id)?.apply(&project).to_json())
}

/// Vignette d'un motif : `{"width", "height", "path"}`, chemin SVG à
/// remplir en pair-impair, Y vers le bas, repère `0 0 width height`.
#[wasm_bindgen]
pub fn gallery_thumbnail(id: &str) -> Result<String, JsError> {
    let t = fabvents_core::gallery::thumbnail(motif(id)?);
    Ok(thumbnail_json(&t))
}

fn thumbnail_json(t: &fabvents_core::gallery::Thumbnail) -> String {
    json!({ "width": t.width, "height": t.height, "path": t.path }).to_string()
}

/// Vignette d'une disposition (R-046) : son projet de démonstration sur la
/// plaque des vignettes, `{"width", "height", "path"}` comme
/// [`gallery_thumbnail`]. Erreur `layout.unknown_mode`.
#[wasm_bindgen]
pub fn layout_thumbnail(mode: &str) -> Result<String, JsError> {
    fabvents_core::thumbs::layout_thumbnail(mode)
        .map(|t| thumbnail_json(&t))
        .ok_or_else(|| JsError::new("layout.unknown_mode"))
}

/// Vignette d'un générateur de gravure (R-046) : ses traits sur un petit
/// cadran, `{"width", "height", "path"}`, chemin à dessiner en trait (Y
/// vers le bas). Erreur `engraving.unknown_generator`.
#[wasm_bindgen]
pub fn engrave_thumbnail(kind: &str) -> Result<String, JsError> {
    fabvents_core::thumbs::engrave_thumbnail(kind)
        .map(|t| thumbnail_json(&t))
        .ok_or_else(|| JsError::new("engraving.unknown_generator"))
}

/// Préréglages de gravure, dans l'ordre d'affichage : JSON
/// `[{"id", "kind"}…]` (`kind` : type de leur générateur).
#[wasm_bindgen]
pub fn engrave_presets() -> String {
    let (layer, plate) = (
        EngraveLayer::default(),
        fabvents_core::project::Plate::default(),
    );
    let list: Vec<_> = presets::PRESETS
        .iter()
        .map(|p| json!({ "id": p.id, "kind": p.generator(&layer, &plate).kind() }))
        .collect();
    serde_json::Value::Array(list).to_string()
}

/// Calque visé et adaptation des préréglages : `layer` > 0, un calque de
/// gravure (adapté à son masque) ; 0, la source guillochée de la
/// disposition Chemin (R-036), adaptée à ses perforations (unité d'écart =
/// espacement le long du tracé).
fn engrave_target(project: &Project, layer: u32) -> Result<(EngraveLayer, presets::Fit), JsError> {
    if layer == 0 {
        return Ok(source::fit(project));
    }
    let l = project
        .engraving
        .layers
        .iter()
        .find(|l| l.id == layer)
        .ok_or_else(|| JsError::new("engraving.unknown_layer"))?;
    Ok((l.clone(), presets::Fit::of(l, &project.plate)))
}

fn generator_json(g: &fabvents_core::project::Generator) -> String {
    serde_json::to_string(g).unwrap_or_default()
}

/// Générateur d'un préréglage, adapté au masque du calque `layer` (0 : la
/// source guillochée du Chemin) (JSON du générateur).
#[wasm_bindgen]
pub fn engrave_preset(project_json: &str, layer: u32, id: &str) -> Result<String, JsError> {
    let project = read(project_json)?;
    let (_, fit) = engrave_target(&project, layer)?;
    let p = presets::find(id).ok_or_else(|| JsError::new("engraving.unknown_preset"))?;
    Ok(generator_json(&p.build(&fit)))
}

/// Tirage au hasard reproductible pour le calque `layer` (JSON du
/// générateur) : même graine, même masque → même générateur.
#[wasm_bindgen]
pub fn engrave_random(project_json: &str, layer: u32, seed: u32) -> Result<String, JsError> {
    let project = read(project_json)?;
    let (_, fit) = engrave_target(&project, layer)?;
    Ok(generator_json(&presets::random_fit(seed as u64, &fit)))
}

/// Générateur `kind` (`rosette`…) à ses réglages de départ, adaptés au
/// masque du calque `layer` (JSON du générateur).
#[wasm_bindgen]
pub fn engrave_generator(project_json: &str, layer: u32, kind: &str) -> Result<String, JsError> {
    let project = read(project_json)?;
    if layer == 0 {
        return source::for_kind(&project, kind)
            .map(|g| generator_json(&g))
            .ok_or_else(|| JsError::new("engraving.unknown_generator"));
    }
    let (_, fit) = engrave_target(&project, layer)?;
    presets::for_kind_fit(kind, &fit)
        .map(|g| generator_json(&g))
        .ok_or_else(|| JsError::new("engraving.unknown_generator"))
}

/// Centre du masque du calque `layer` (`{"x", "y"}`) : où se place le
/// centre d'un générateur qui n'en a pas.
#[wasm_bindgen]
pub fn engrave_mask_center(project_json: &str, layer: u32) -> Result<String, JsError> {
    let project = read(project_json)?;
    let (l, _) = engrave_target(&project, layer)?;
    let c = presets::mask_center(&l, &project.plate);
    Ok(json!({ "x": c.x, "y": c.y }).to_string())
}

/// Portrait guilloché (R-035) sur le calque `layer` avec l'image `image`
/// (identifiant d'un contrôleur image ; 0 : la première image) : projet
/// modifié (JSON). Erreurs `engraving.unknown_layer`,
/// `engraving.portrait_without_image`.
#[wasm_bindgen]
pub fn engrave_portrait(project_json: &str, layer: u32, image: u32) -> Result<String, JsError> {
    let mut project = read(project_json)?;
    let image = presets::portrait_image(&project, (image > 0).then_some(image))
        .ok_or_else(|| JsError::new("engraving.portrait_without_image"))?;
    presets::portrait(&mut project, layer, image).map_err(JsError::new)?;
    Ok(project.to_json())
}

/// « Convertir en tracés » (R-036) : courbes de la source guillochée du
/// Chemin, figées en tracés dessinés (JSON `{"paths": [Curve…], "nodes"}`).
/// Erreurs : code stable du moteur (`layout.not_path`,
/// `layout.path_drawn`, erreurs de la source).
#[wasm_bindgen]
pub fn path_curves(project_json: &str) -> Result<String, JsError> {
    let project = read(project_json)?;
    let q = source::freeze(&project).map_err(|e| JsError::new(e.code))?;
    let fabvents_core::project::Layout::Path(l) = &q.layout else {
        return Err(JsError::new("layout.not_path"));
    };
    Ok(json!({ "paths": l.paths, "nodes": source::nodes(&l.paths) }).to_string())
}

/// Projet vide (plaque et grille par défaut, aucun contrôleur).
#[wasm_bindgen]
pub fn default_project() -> String {
    Project::default().to_json()
}

/// Projet de démonstration.
#[wasm_bindgen]
pub fn example_project() -> String {
    Project::example().to_json()
}

#[wasm_bindgen]
pub fn engine_version() -> String {
    fabvents_core::ENGINE_VERSION.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_returns_flat_geometry_and_report() {
        let mut e = Engine::new();
        let mut d = e.compute(&example_project()).unwrap();
        let circles = d.take_circles();
        assert!(!circles.is_empty());
        assert_eq!(circles.len() % 3, 0);
        assert_eq!(d.take_poly_offsets(), vec![0]);
        assert!(d.take_outline().len() >= 8);
        let report: serde_json::Value = serde_json::from_str(&d.report()).unwrap();
        assert_eq!(
            report["metrics"]["holes"].as_u64().unwrap() as usize,
            circles.len() / 3
        );
        assert_eq!(
            report["stages"],
            serde_json::json!([true, true, true, true, false])
        );
        assert_eq!(d.take_zone_offsets().len(), 2);
    }

    #[test]
    fn step_exports_are_exposed() {
        let mut e = Engine::new();
        let step = e
            .export_step(&example_project(), "2026-11-06T00:00:00")
            .unwrap();
        assert!(step.contains("MANIFOLD_SOLID_BREP"));
        let zip = e
            .export_step_zip(&example_project(), "2026-11-06T00:00:00")
            .unwrap();
        assert_eq!(&zip[..2], b"PK");
        let mut d = e.compute(&example_project()).unwrap();
        assert_eq!(d.take_tile_cuts(), vec![0.0]);
        assert_eq!(d.take_alert_offsets(), vec![0]);
    }

    #[test]
    fn templates_and_import_are_exposed() {
        let p = Project::from_json(&fan_template(120).unwrap()).unwrap();
        assert_eq!(p.features.len(), 4);
        let mut e = Engine::new();
        let svg = e.export_svg(&p.to_json()).unwrap();
        let imported: serde_json::Value =
            serde_json::from_str(&import_outline(&svg).unwrap()).unwrap();
        assert!((imported["width"].as_f64().unwrap() - 120.0).abs() < 1e-3);
    }

    #[test]
    fn gallery_is_exposed() {
        let ids: Vec<String> = serde_json::from_str(&gallery_ids()).unwrap();
        assert!(ids.len() >= 12);
        assert_eq!(ids[0], "honeycomb");
        let fan = fan_template(120).unwrap();
        let p = Project::from_json(&gallery_apply(&fan, "truchet").unwrap()).unwrap();
        assert!(matches!(
            p.layout,
            fabvents_core::project::Layout::Truchet(_)
        ));
        assert_eq!(p.features.len(), 4);
        let t: serde_json::Value =
            serde_json::from_str(&gallery_thumbnail("honeycomb").unwrap()).unwrap();
        assert_eq!(t["width"], 120.0);
        assert!(t["path"].as_str().unwrap().starts_with('M'));
    }

    #[test]
    fn selector_thumbnails_are_exposed() {
        for mode in fabvents_core::thumbs::LAYOUT_MODES {
            let t: serde_json::Value =
                serde_json::from_str(&layout_thumbnail(mode).unwrap()).unwrap();
            assert_eq!(t["width"], 120.0, "{mode}");
            assert!(t["path"].as_str().unwrap().starts_with('M'), "{mode}");
        }
        for kind in fabvents_core::thumbs::GENERATOR_TYPES {
            let t: serde_json::Value =
                serde_json::from_str(&engrave_thumbnail(kind).unwrap()).unwrap();
            assert_eq!(t["width"], 64.0, "{kind}");
            assert!(t["path"].as_str().unwrap().starts_with('M'), "{kind}");
        }
    }

    #[test]
    fn report_carries_the_geometry_fingerprint() {
        let mut e = Engine::new();
        let d = e.compute(&example_project()).unwrap();
        let report: serde_json::Value = serde_json::from_str(&d.report()).unwrap();
        let mut pl = Pipeline::new();
        let p = Project::example();
        assert_eq!(report["fingerprint"], pl.compute(&p).fingerprint());
    }

    #[test]
    fn noise_preview_is_exposed() {
        let c = r#"{"id":1,"geometry":{"type":"noise","scale":20,"octaves":3,"seed":2},"size":{"reach":0,"target":7}}"#;
        let v = controller_preview(c, "size", 0.0, 0.0, 100.0, 50.0, 40, 20).unwrap();
        assert_eq!(v.len(), 800);
        assert!(v.iter().all(|x| (0.0..=1.0).contains(x)));
        assert!(
            controller_preview(c, "angle", 0.0, 0.0, 100.0, 50.0, 40, 20)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn processed_image_preview_is_exposed() {
        // 4 × 1 px : 0, 85, 170, 255 ; seuil 128 : deux niveaux seulement.
        let c = r#"{"id":1,"geometry":{"type":"image","at":{"x":10,"y":0},"width":40,"height":10,"raster":{"width":4,"height":1,"luma":"AFWq/w=="}},"size":{"reach":1,"target":7,"hard_edge":false,"threshold":128}}"#;
        let v = controller_preview(c, "size", 10.0, 0.0, 40.0, 10.0, 40, 2).unwrap();
        assert_eq!(v.len(), 80);
        assert!(v.iter().all(|x| *x == 0.0 || *x == 1.0));
        assert_eq!((v[0], v[39]), (1.0, 0.0));
        // Contours : le saut central ressort, les bords plats restent à 0.
        let e = c.replace(r#""threshold":128"#, r#""edges":{"width":0}"#);
        let v = controller_preview(&e, "size", 10.0, 0.0, 40.0, 10.0, 40, 1).unwrap();
        assert!(v.iter().any(|x| *x > 0.9));
    }

    #[test]
    fn crests_are_exposed() {
        let c = r#"{"id":1,"geometry":{"type":"point","at":{"x":50,"y":25}},"size":{"reach":40,"target":7,"hard_edge":false,"repeat":{"period":15}}}"#;
        let v = controller_crests(c, "size", 0.0, 0.0, 100.0, 50.0, 200, 100).unwrap();
        // Crêtes à 15 mm (anneau entier) et 30 mm (coupée en deux arcs par
        // le rectangle) : trois polylignes, deux paires NaN.
        assert_eq!(v.iter().filter(|x| x.is_nan()).count(), 4);
        assert!(v.len() > 100 && v.len() % 2 == 0);
        assert!(controller_crests(c, "angle", 0.0, 0.0, 100.0, 50.0, 40, 20)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn engraving_is_exposed() {
        let mut p = Project::example();
        p.engraving
            .layers
            .push(fabvents_core::project::EngraveLayer::default());
        let json = p.to_json();
        let mut e = Engine::new();
        let mut d = e.compute(&json).unwrap();
        let pts = d.take_engrave_points();
        let off = d.take_engrave_offsets();
        let layers = d.take_engrave_layers();
        assert!(layers.len() > 10);
        assert_eq!(off.len(), layers.len() + 1);
        assert_eq!(*off.last().unwrap() as usize * 2, pts.len());
        assert_eq!(d.take_engrave_closed().len(), layers.len());
        let report: serde_json::Value = serde_json::from_str(&d.report()).unwrap();
        assert_eq!(
            report["engraving"]["metrics"]["strokes"].as_u64().unwrap() as usize,
            layers.len()
        );
        assert!(e.export_engraving_dxf(&json).unwrap().contains("ENGRAVE"));
        assert!(e
            .export_engraving_svg(&json)
            .unwrap()
            .contains("id=\"engrave\""));
    }

    #[test]
    fn engraving_presets_are_exposed() {
        let mut p = Project::example();
        p.engraving.layers.push(EngraveLayer {
            id: 4,
            ..EngraveLayer::default()
        });
        let json = p.to_json();
        let list: serde_json::Value = serde_json::from_str(&engrave_presets()).unwrap();
        assert!(list.as_array().unwrap().len() >= 15);
        assert_eq!(list[0]["kind"], "barleycorn");
        let g = engrave_preset(&json, 4, list[0]["id"].as_str().unwrap()).unwrap();
        assert!(g.contains("\"type\":\"barleycorn\""), "{g}");
        assert_eq!(
            engrave_random(&json, 4, 12).unwrap(),
            engrave_random(&json, 4, 12).unwrap()
        );
        assert!(engrave_generator(&json, 4, "spirograph")
            .unwrap()
            .contains("spirograph"));
        let c: serde_json::Value =
            serde_json::from_str(&engrave_mask_center(&json, 4).unwrap()).unwrap();
        assert!(c["x"].as_f64().unwrap() > 0.0);
    }

    #[test]
    fn path_source_is_exposed() {
        // Source guillochée du Chemin (R-036) : calque 0 pour les
        // préréglages, adaptés à l'espacement des perforations.
        let mut p = Project::example();
        p.layout = fabvents_core::project::Layout::Path(fabvents_core::project::PathLayout {
            spacing: 6.0,
            source: fabvents_core::project::PathSource::Guilloche(Default::default()),
            ..Default::default()
        });
        let json = p.to_json();
        let g: serde_json::Value =
            serde_json::from_str(&engrave_generator(&json, 0, "rosette").unwrap()).unwrap();
        assert_eq!(g["type"], "rosette");
        assert!(g["spacing"].as_f64().unwrap() >= 3.0, "{g}");
        assert!(engrave_preset(&json, 0, "sunflower")
            .unwrap()
            .contains("spirals"));
        assert_eq!(
            engrave_random(&json, 0, 7).unwrap(),
            engrave_random(&json, 0, 7).unwrap()
        );
        let out: serde_json::Value = serde_json::from_str(&path_curves(&json).unwrap()).unwrap();
        let n = out["paths"].as_array().unwrap().len();
        assert!(n > 0 && out["nodes"].as_u64().unwrap() as usize > n);
    }

    #[test]
    fn engraving_portrait_is_exposed() {
        let mut p = Project::example();
        p.engraving.layers.push(EngraveLayer {
            id: 4,
            ..EngraveLayer::default()
        });
        let c = r#"{"id":9,"geometry":{"type":"image","at":{"x":10,"y":0},"width":40,"height":30,"raster":{"width":4,"height":1,"luma":"AFWq/w=="}}}"#;
        p.controllers.push(serde_json::from_str(c).unwrap());
        let q = Project::from_json(&engrave_portrait(&p.to_json(), 4, 0).unwrap()).unwrap();
        assert!(q.engraving.layers[0].follow.size);
        assert!(q.controllers[1].size.is_some());
        assert_eq!(
            q,
            Project::from_json(&engrave_portrait(&p.to_json(), 4, 9).unwrap()).unwrap()
        );
    }

    #[test]
    fn read_project_accepts_exported_svg() {
        let mut e = Engine::new();
        let svg = e.export_svg(&example_project()).unwrap();
        let back = read_project(&svg).unwrap();
        assert_eq!(Project::from_json(&back).unwrap(), Project::example());
    }
}
