//! Couche de gravure (ADR-0021) : des calques de traits fins gravés sur la
//! plaque (fraise en V, laser en gravure vectorielle, stylo de traceur).
//!
//! Un calque passe par quatre étapes, chacune dans son module :
//!
//! ```text
//! générateur (generate)  polylignes fines couvrant la boîte du masque
//!   ─► région permise (region)  masque ∩ plaque réduite de la marge,
//!                               privé des perforations, trous de fixation
//!                               et zones réservées élargis de la garde
//!   ─► découpe (clip)          morceaux de polylignes dans la région
//!   ─► simplification          Ramer-Douglas-Peucker à la tolérance
//! ```
//!
//! puis les traits de tous les calques visibles sont ordonnés (`order`) pour
//! limiter les déplacements à vide, et mesurés (longueurs, temps estimé).
//! Le pipeline garde chaque calque en cache : un changement de gravure ne
//! recalcule ni les perforations, ni les autres calques.

pub mod clip;
pub mod generate;
pub mod modulate;
pub mod near;
pub mod order;
pub mod presets;
pub mod region;
pub mod source;
pub mod truchet;

use crate::contour::Contour;
use crate::field::Field;
use crate::geom::Vec2;
use crate::issue::Issue;
use crate::project::{
    Channel, EngraveLayer, EngraveMask, Engraving, Generator, HobnailCell, Nature, Plate,
    SpiralKind, Trochoid,
};
use crate::region::Region;
use serde::Serialize;

/// Flèche des contours des masques et des obstacles (mm). Les obstacles
/// sont élargis d'autant : un trait ne passe jamais plus près que la garde.
pub const TOL: f64 = 0.002;

/// Nombre maximal de points échantillonnés pour un calque.
pub const MAX_POINTS: usize = 4_000_000;

/// Tolérance de simplification minimale (mm).
pub const MIN_TOLERANCE: f64 = 0.0001;

/// Dents au plus de l'anneau et de la roue d'un spirographe.
pub const MAX_TEETH: f64 = 1000.0;

/// Polyligne ouverte ou fermée (le dernier point d'une polyligne fermée
/// n'est pas répété), en mm.
#[derive(Clone, Debug, PartialEq)]
pub struct Polyline {
    pub points: Vec<Vec2>,
    pub closed: bool,
}

impl Polyline {
    pub fn open(points: Vec<Vec2>) -> Self {
        Self {
            points,
            closed: false,
        }
    }

    /// Longueur parcourue (segment de fermeture compris).
    pub fn length(&self) -> f64 {
        path_length(&self.points, self.closed)
    }
}

pub(crate) fn path_length(pts: &[Vec2], closed: bool) -> f64 {
    let mut l: f64 = pts.windows(2).map(|w| w[0].distance(w[1])).sum();
    if closed && pts.len() > 2 {
        l += pts[pts.len() - 1].distance(pts[0]);
    }
    l
}

/// Un trait gravé, dans l'ordre de gravure : ses points dans le sens de
/// parcours, et l'indice de son calque dans `Engraving::layers`.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub points: Vec<Vec2>,
    pub closed: bool,
    pub layer: usize,
}

impl Stroke {
    pub fn length(&self) -> f64 {
        path_length(&self.points, self.closed)
    }

    /// Premier point (point d'attaque).
    pub fn start(&self) -> Vec2 {
        self.points[0]
    }

    /// Point où l'outil se relève : le départ pour un trait fermé.
    pub fn end(&self) -> Vec2 {
        if self.closed {
            self.points[0]
        } else {
            self.points[self.points.len() - 1]
        }
    }
}

/// Mesures de la gravure (calques visibles).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct EngraveMetrics {
    /// Calques gravés (visibles et sans erreur).
    pub layers: usize,
    /// Nombre de traits (levées d'outil).
    pub strokes: usize,
    /// Longueur totale des traits (mm).
    pub length: f64,
    /// Déplacements à vide, du coin bas gauche de la plaque au premier
    /// trait puis d'un trait au suivant (mm).
    pub travel: f64,
    /// Avance de l'outil (mm/min).
    pub feed: f64,
    /// Temps estimé (s) : (longueur + déplacements à vide) / avance.
    pub time: f64,
}

/// Gravure calculée : traits ordonnés de tous les calques visibles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Engraved {
    pub strokes: Vec<Stroke>,
    pub metrics: EngraveMetrics,
}

/// Point de départ de l'outil : coin bas gauche de la plaque (origine).
pub const START: Vec2 = Vec2::ZERO;

/// Temps estimé (s) pour une longueur gravée et une longueur à vide (mm) à
/// une avance (mm/min).
pub fn time(length: f64, travel: f64, feed: f64) -> f64 {
    if feed > 0.0 {
        60.0 * (length + travel) / feed
    } else {
        0.0
    }
}

/// Mesures de traits déjà ordonnés, depuis [`START`].
pub fn measure(strokes: &[Stroke], feed: f64, layers: usize) -> EngraveMetrics {
    let length: f64 = strokes.iter().map(Stroke::length).sum();
    let travel = order::travel(strokes, START);
    EngraveMetrics {
        layers,
        strokes: strokes.len(),
        length,
        travel,
        feed,
        time: time(length, travel, feed),
    }
}

/// Chemin du champ d'un calque dans les messages (`engraving.3.spacing`).
pub fn field(layer: &EngraveLayer, name: &str) -> String {
    if name.is_empty() {
        format!("engraving.{}", layer.id)
    } else {
        format!("engraving.{}.{name}", layer.id)
    }
}

/// Réglages communs : erreurs.
pub fn validate_common(e: &Engraving) -> Vec<Issue> {
    let mut out = Vec::new();
    if !(e.feed.is_finite() && e.feed > 0.0) {
        out.push(Issue::error("value.must_be_positive", "engraving.feed").value(e.feed));
    }
    if !(e.tolerance.is_finite() && e.tolerance >= MIN_TOLERANCE) {
        out.push(Issue::error("value.out_of_range", "engraving.tolerance").value(e.tolerance));
    }
    out
}

/// Réglages d'un calque : erreurs. Rien n'est corrigé.
pub fn validate_layer(l: &EngraveLayer) -> Vec<Issue> {
    let mut out = Vec::new();
    let positive = |v: f64, name: &str, out: &mut Vec<Issue>| {
        if !(v.is_finite() && v > 0.0) {
            out.push(Issue::error("value.must_be_positive", field(l, name)).value(v));
        }
    };
    let non_negative = |v: f64, name: &str, out: &mut Vec<Issue>| {
        if !(v.is_finite() && v >= 0.0) {
            out.push(Issue::error("value.must_be_non_negative", field(l, name)).value(v));
        }
    };
    non_negative(l.guard, "guard", &mut out);
    positive(l.tool, "tool", &mut out);
    if let Some(c) = l.center {
        if !(c.x.is_finite() && c.y.is_finite()) {
            out.push(Issue::error("value.must_be_finite", field(l, "center")));
        }
    }
    let at = |name: &str| field(l, name);
    validate_generator(&l.generator, &at, &mut out);
    // Mélange (canal Forme suivi) : second générateur présent, de même
    // nature, et valide (champs `blend.…`).
    if l.follow.morph
        && l.generator.follows(Channel::Morph)
        && l.generator.nature() != Nature::Tiles
    {
        match &l.blend {
            None => out.push(Issue::error("engraving.blend_missing", field(l, "blend"))),
            Some(b) if b.nature() != l.generator.nature() => out.push(Issue::error(
                "engraving.blend_incompatible",
                field(l, "blend"),
            )),
            Some(b) => validate_generator(b, &|name| field(l, &format!("blend.{name}")), &mut out),
        }
    }
    validate_mask(&l.mask, &at, &mut out);
    out
}

/// Réglages d'une source guillochée de la disposition Chemin (R-036) :
/// générateur, centre et masque, champs `layout.source.…`.
pub fn validate_source(src: &crate::project::GuillocheSource) -> Vec<Issue> {
    let mut out = Vec::new();
    let at = |name: &str| format!("layout.source.{name}");
    if let Some(c) = src.center {
        if !(c.x.is_finite() && c.y.is_finite()) {
            out.push(Issue::error("value.must_be_finite", at("center")));
        }
    }
    validate_generator(&src.generator, &at, &mut out);
    validate_mask(&src.mask, &at, &mut out);
    out
}

/// Réglages d'un générateur ; `path` donne le champ d'un réglage dans les
/// messages (`engraving.3.spacing`, `engraving.3.blend.spacing`,
/// `layout.source.spacing`).
fn validate_generator(g: &Generator, path: &dyn Fn(&str) -> String, out: &mut Vec<Issue>) {
    let positive = |v: f64, name: &str, out: &mut Vec<Issue>| {
        if !(v.is_finite() && v > 0.0) {
            out.push(Issue::error("value.must_be_positive", path(name)).value(v));
        }
    };
    let non_negative = |v: f64, name: &str, out: &mut Vec<Issue>| {
        if !(v.is_finite() && v >= 0.0) {
            out.push(Issue::error("value.must_be_non_negative", path(name)).value(v));
        }
    };
    let finite = |v: f64, name: &str, out: &mut Vec<Issue>| {
        if !v.is_finite() {
            out.push(Issue::error("value.must_be_finite", path(name)));
        }
    };
    let count = |v: u32, name: &str, out: &mut Vec<Issue>| {
        if v == 0 {
            out.push(Issue::error("value.must_be_positive", path(name)).value(0.0));
        }
    };
    let range = |v: f64, lo: f64, hi: f64, name: &str, out: &mut Vec<Issue>| {
        if !(v.is_finite() && v >= lo && v <= hi) {
            out.push(Issue::error("value.out_of_range", path(name)).value(v));
        }
    };
    match g {
        Generator::Waves(w) => {
            positive(w.spacing, "spacing", out);
            non_negative(w.amplitude, "amplitude", out);
            positive(w.wavelength, "wavelength", out);
            finite(w.phase, "phase", out);
            finite(w.angle, "angle", out);
            if let Some(d) = &w.distortion {
                non_negative(d.intensity, "distortion.intensity", out);
                positive(d.scale, "distortion.scale", out);
                range(
                    d.octaves as f64,
                    1.0,
                    crate::project::Distortion::MAX_OCTAVES as f64,
                    "distortion.octaves",
                    out,
                );
            }
        }
        Generator::Rosette(r) => {
            count(r.lobes, "lobes", out);
            non_negative(r.radius, "radius", out);
            positive(r.spacing, "spacing", out);
            non_negative(r.amplitude, "amplitude", out);
            finite(r.phase, "phase", out);
            range(r.damping, 0.0, 1.0, "damping", out);
            non_negative(r.harmonic, "harmonic", out);
            count(r.rank, "rank", out);
        }
        Generator::Barleycorn(b) => {
            count(b.lobes, "lobes", out);
            non_negative(b.radius, "radius", out);
            positive(b.spacing, "spacing", out);
            non_negative(b.amplitude, "amplitude", out);
            finite(b.phase, "phase", out);
        }
        Generator::Moire(o) => {
            count(o.lobes, "lobes", out);
            range(o.symmetry as f64, 1.0, 4.0, "symmetry", out);
            non_negative(o.radius, "radius", out);
            positive(o.spacing, "spacing", out);
            non_negative(o.amplitude, "amplitude", out);
            finite(o.phase, "phase", out);
        }
        Generator::Compass(c) => {
            count(c.lobes, "lobes", out);
            non_negative(c.radius, "radius", out);
            positive(c.spacing, "spacing", out);
            non_negative(c.amplitude, "amplitude", out);
            positive(c.sharpness, "sharpness", out);
            finite(c.rotation, "rotation", out);
        }
        Generator::Sunburst(b) => {
            count(b.rays, "rays", out);
            non_negative(b.radius, "radius", out);
            finite(b.twist, "twist", out);
            non_negative(b.amplitude, "amplitude", out);
            positive(b.wavelength, "wavelength", out);
            finite(b.rotation, "rotation", out);
        }
        Generator::Spirals(s) => {
            count(s.arms, "arms", out);
            match s.kind {
                SpiralKind::Archimedean => {
                    non_negative(s.radius, "radius", out);
                    positive(s.pitch, "pitch", out);
                }
                SpiralKind::Logarithmic => {
                    positive(s.radius, "radius", out);
                    if !(s.golden || s.growth.is_finite() && s.growth > 1.0) {
                        out.push(
                            Issue::error("value.out_of_range", path("growth")).value(s.growth),
                        );
                    }
                }
            }
            non_negative(s.amplitude, "amplitude", out);
            finite(s.rotation, "rotation", out);
        }
        Generator::Spirograph(s) => {
            range(s.p as f64, 1.0, MAX_TEETH, "p", out);
            range(s.q as f64, 1.0, MAX_TEETH, "q", out);
            if s.kind == Trochoid::Hypo && s.q >= s.p && s.p > 0 {
                out.push(Issue::error("engraving.wheel_too_large", path("q")).value(s.q as f64));
            }
            non_negative(s.pen, "pen", out);
            positive(s.radius, "radius", out);
            count(s.copies, "copies", out);
            non_negative(s.shrink, "shrink", out);
            finite(s.turn, "turn", out);
            finite(s.rotation, "rotation", out);
        }
        Generator::Hobnail(h) => {
            positive(h.spacing, "spacing", out);
            if h.cell == HobnailCell::Diamond
                && !(h.angle.is_finite() && h.angle > 0.0 && h.angle < 180.0)
            {
                out.push(Issue::error("value.out_of_range", path("angle")).value(h.angle));
            }
            finite(h.rotation, "rotation", out);
        }
        Generator::Truchet(t) => {
            positive(t.side, "side", out);
            finite(t.angle, "angle", out);
            finite(t.offset_x, "offset_x", out);
            finite(t.offset_y, "offset_y", out);
            range(t.proportion, 0.0, 1.0, "proportion", out);
        }
    }
}

/// Masque d'un calque ou d'une source guillochée (`field` : voir
/// [`validate_generator`]).
fn validate_mask(mask: &EngraveMask, field: &dyn Fn(&str) -> String, out: &mut Vec<Issue>) {
    let positive = |v: f64, name: &str, out: &mut Vec<Issue>| {
        if !(v.is_finite() && v > 0.0) {
            out.push(Issue::error("value.must_be_positive", field(name)).value(v));
        }
    };
    let non_negative = |v: f64, name: &str, out: &mut Vec<Issue>| {
        if !(v.is_finite() && v >= 0.0) {
            out.push(Issue::error("value.must_be_non_negative", field(name)).value(v));
        }
    };
    match mask {
        EngraveMask::Zone => {}
        EngraveMask::Dial {
            center,
            outer,
            inner,
        } => {
            if !(center.x.is_finite() && center.y.is_finite()) {
                out.push(Issue::error("value.must_be_finite", field("mask")));
            }
            positive(*outer, "mask.outer", out);
            non_negative(*inner, "mask.inner", out);
            if inner.is_finite() && outer.is_finite() && *inner >= *outer && *outer > 0.0 {
                out.push(
                    Issue::error("engraving.dial_inverted", field("mask.inner")).value(*inner),
                );
            }
        }
        EngraveMask::Curve(c) => {
            if !c.closed || c.points.len() < 3 {
                out.push(
                    Issue::error("controller.curve_too_short", field("mask")).count(c.points.len()),
                );
            }
            if c.points
                .iter()
                .any(|q| !(q.x.is_finite() && q.y.is_finite()))
            {
                out.push(Issue::error("value.must_be_finite", field("mask")));
            }
            if !c.fillets.is_empty() && c.fillets.len() != c.points.len() {
                out.push(Issue::error("controller.fillets_invalid", field("mask")));
            }
            if c.fillets.iter().any(|r| !(r.is_finite() && *r >= 0.0)) {
                out.push(Issue::error(
                    "value.must_be_non_negative",
                    field("mask.fillets"),
                ));
            }
        }
    }
}

/// Nombre de lignes de vagues qui traversent le masque du calque (R-050) :
/// lignes nominales k·d (sans ondulation, distorsion ni contrôleur) dont la
/// hauteur, mesurée perpendiculairement aux lignes depuis le centre du
/// générateur, tombe dans l'étendue du masque. `None` : autre générateur,
/// écart invalide ou masque vide.
pub fn line_count(layer: &EngraveLayer, plate: &Plate) -> Option<usize> {
    let Generator::Waves(w) = &layer.generator else {
        return None;
    };
    if !(w.spacing.is_finite() && w.spacing > 0.0 && w.angle.is_finite()) {
        return None;
    }
    let base = region::mask(&layer.mask, plate);
    let frame = generate::GenFrame::of(&base, &layer.mask, layer.center)?;
    let (c, s) = crate::trig::cos_sin_deg(w.angle);
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in base.iter().flatten() {
        let d = *p - frame.center;
        let h = -d.x * s + d.y * c;
        lo = lo.min(h);
        hi = hi.max(h);
    }
    let (k0, k1) = ((lo / w.spacing).ceil(), (hi / w.spacing).floor());
    if !(k0.is_finite() && k1.is_finite()) || k1 < k0 {
        return Some(0);
    }
    Some((k1 - k0 + 1.0).min(1e9) as usize)
}

/// Région qui découpe les traits d'un calque (avant les obstacles) : la
/// région `base` de son masque ; pour un Truchet à bord fermé (R-052), dont
/// les traits restent dans le masque par construction (et peuvent toucher
/// son bord), la boîte du masque élargie d'une tuile : le masque ne coupe
/// plus rien, seuls les obstacles coupent.
pub fn stroke_region(layer: &EngraveLayer, base: &[Vec<Vec2>]) -> Vec<Vec<Vec2>> {
    match &layer.generator {
        Generator::Truchet(t) if t.closed_edge => {
            let mut pts = base.iter().flatten();
            let Some(first) = pts.next() else {
                return Vec::new();
            };
            let (mut lo, mut hi) = (*first, *first);
            for p in pts {
                lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
                hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
            }
            let m = if t.side.is_finite() {
                t.side.abs().max(1.0)
            } else {
                1.0
            };
            let (lo, hi) = (lo - Vec2::new(m, m), hi + Vec2::new(m, m));
            vec![vec![lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)]]
        }
        _ => base.to_vec(),
    }
}

/// Réseau d'un Truchet ajusté au masque (R-052) : côté réel des tuiles
/// (mm) et nombre de tuiles entières (colonnes, rangées) sur la boîte du
/// masque, dans le repère du réseau.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct TileFit {
    pub side: f64,
    pub columns: usize,
    pub rows: usize,
}

/// Réseau ajusté d'un calque Truchet qui s'ajuste au masque ; `None` :
/// autre générateur, ajustement non demandé, réglages invalides ou masque
/// vide.
pub fn truchet_fit(layer: &EngraveLayer, plate: &Plate) -> Option<TileFit> {
    let Generator::Truchet(t) = &layer.generator else {
        return None;
    };
    if !(t.fit_mask && t.side.is_finite() && t.side > 0.0 && t.angle.is_finite()) {
        return None;
    }
    let base = region::mask(&layer.mask, plate);
    let frame = generate::GenFrame::of(&base, &layer.mask, layer.center)?;
    let l = truchet::Lattice::fitted(t, &frame, &base)?;
    let (columns, rows) = l.fit?;
    Some(TileFit {
        side: l.side(),
        columns,
        rows,
    })
}

/// Rayon des arcs d'un calque Truchet à arcs (mm) : la moitié du côté, réel
/// s'il est ajusté au masque ; `None` : autre générateur ou diagonales.
pub fn truchet_radius(layer: &EngraveLayer, plate: &Plate) -> Option<f64> {
    match &layer.generator {
        Generator::Truchet(t) if t.tile == crate::project::TruchetTile::Arcs => {
            Some(truchet_fit(layer, plate).map_or(t.side, |f| f.side) / 2.0)
        }
        _ => None,
    }
}

/// Avertissement : deux traits voisins du calque (qui ne se croisent pas)
/// sont à `distance` l'un de l'autre, moins que l'épaisseur d'outil.
pub fn too_close(layer: &EngraveLayer, distance: f64) -> Issue {
    Issue::warning("engraving.strokes_too_close")
        .field(field(layer, generate::density_field(&layer.generator)))
        .value(distance)
}

/// Toutes les erreurs de la couche de gravure.
pub fn validate(e: &Engraving) -> Vec<Issue> {
    let mut out = validate_common(e);
    for l in &e.layers {
        out.extend(validate_layer(l));
    }
    out
}

/// Obstacles que les traits évitent : contours exacts découpés dans la
/// plaque (perforations, découpes, trous de fixation) et zones réservées.
pub struct Obstacles<'a> {
    pub cuts: &'a [Contour],
    pub reserved: &'a [Region],
}

/// Traits d'un calque, avant l'ordre de gravure.
#[derive(Clone, Debug, Default)]
pub struct LayerStrokes {
    /// Traits, dans l'ordre de génération.
    pub lines: Vec<Polyline>,
    /// Trace de chaque trait (courbe du générateur dont il est un morceau,
    /// bouts coupés).
    pub traces: Vec<near::Trace>,
    /// Paires de courbes du générateur qui se croisent dans le masque.
    pub crossings: Vec<(u32, u32)>,
    /// Messages, champ relatif au calque (`""`, `"spacing"`…, voir
    /// [`field`]).
    pub issues: Vec<Issue>,
}

impl LayerStrokes {
    /// Plus petite distance entre deux traits voisins qui ne se croisent
    /// pas, si elle est sous `tool` ([`near::closest`]).
    pub fn closest(&self, tool: f64) -> Option<f64> {
        near::closest(&self.lines, &self.traces, &self.crossings, tool)
    }
}

/// Canaux suivis que le générateur du calque ne sait pas suivre
/// (avertissement `engraving.follow_ignored`, champ `follow.<canal>`).
pub fn ignored_channels(layer: &EngraveLayer) -> Vec<Issue> {
    [
        (Channel::Size, "size"),
        (Channel::Spacing, "spacing"),
        (Channel::Angle, "angle"),
        (Channel::Morph, "morph"),
    ]
    .into_iter()
    .filter(|(ch, _)| layer.follow.channel(*ch) && !layer.generator.follows(*ch))
    .map(|(_, name)| Issue::warning("engraving.follow_ignored").field(format!("follow.{name}")))
    .collect()
}

/// Polylignes du générateur d'un calque sur la région `base` de son
/// masque, modulées s'il suit des contrôleurs, avant toute découpe,
/// échantillonnées à `tolerance` / 4. `None` : rien à tracer (région
/// vide : info `engraving.layer_empty`) ou erreur (`engraving.too_dense`,
/// `engraving.spacing_not_positive`), poussée dans `issues` avec un champ
/// relatif au calque. L'avertissement `engraving.amplitude_bounded` y est
/// aussi poussé.
pub fn generate_lines(
    layer: &EngraveLayer,
    base: &[Vec<Vec2>],
    tolerance: f64,
    field: Option<&Field>,
    issues: &mut Vec<Issue>,
) -> Option<Vec<Polyline>> {
    let Some(frame) = generate::GenFrame::of(base, &layer.mask, layer.center) else {
        issues.push(Issue::info("engraving.layer_empty").field(""));
        return None;
    };
    // Canaux actifs : sans aucun, exactement les traits sans contrôleur.
    let controls = field
        .map(|f| modulate::Controls::of(layer, f))
        .filter(|c| !c.is_empty());
    // Vagues distordues (R-050) : par les familles modulées (grille de
    // colonnes, traits ordonnés), contrôleurs suivis ou non.
    let controls = match controls {
        None if modulate::distortion(&layer.generator).is_some() => {
            Some(modulate::Controls::none())
        }
        c => c,
    };
    let generated = match (&controls, &layer.generator) {
        // Truchet (R-051, R-052) : sur la région même du masque (tuiles
        // entières du bord fermé, ajustement au masque).
        (None, Generator::Truchet(t)) => {
            truchet::generate(t, &frame, base, tolerance, &generate::Unmodulated)
        }
        (Some(c), Generator::Truchet(t)) => truchet::generate(t, &frame, base, tolerance, c),
        (None, _) => generate::generate(&layer.generator, &frame, tolerance),
        (Some(c), _) => {
            let d = modulate::base_spacing(&layer.generator);
            let low = c.spacing_min(d);
            if c.spacing.is_some() && !(low.is_finite() && low > 0.0) {
                // Écart piloté nul ou négatif (cible symétrique) : refusé.
                issues.push(
                    Issue::error("engraving.spacing_not_positive", "follow.spacing").value(low),
                );
                return None;
            }
            match layer.generator.nature() {
                Nature::Lines | Nature::Rings => {
                    modulate::families(&layer.generator, &frame, tolerance, layer.tool, c).map(
                        |f| {
                            if f.bounded > 0 {
                                // Distorsion : la borne vient du bruit et fait le
                                // resserrement voulu des lignes, d'où une simple
                                // information ; avec les contrôleurs, c'est un
                                // avertissement (la consigne n'est pas tenue).
                                let issue = if modulate::distortion(&layer.generator).is_some() {
                                    Issue::info("engraving.amplitude_bounded")
                                        .field("distortion.intensity")
                                } else {
                                    Issue::warning("engraving.amplitude_bounded").field("follow")
                                };
                                issues.push(issue.count(f.bounded));
                            }
                            f.lines
                        },
                    )
                }
                _ => generate::generate_with(&layer.generator, &frame, tolerance, c),
            }
        }
    };
    match generated {
        Ok(r) => Some(r),
        Err(n) => {
            issues.push(
                Issue::error(
                    "engraving.too_dense",
                    generate::density_field(&layer.generator),
                )
                .count(n),
            );
            None
        }
    }
}

/// Traits d'un calque. Le calque doit être valide ([`validate_layer`]) ;
/// `avoid` : contours des obstacles élargis de la garde du calque
/// ([`region::obstacles`]) ; `field` : contrôleurs du projet, pour un
/// calque qui les suit (R-035).
pub fn layer_strokes(
    layer: &EngraveLayer,
    plate: &Plate,
    avoid: &[Vec<Vec2>],
    tolerance: f64,
    field: Option<&Field>,
) -> LayerStrokes {
    let mut out = LayerStrokes::default();
    out.issues.extend(ignored_channels(layer));
    let base = region::mask(&layer.mask, plate);
    let Some(raw) = generate_lines(layer, &base, tolerance, field, &mut out.issues) else {
        return out;
    };
    let allowed = region::subtract(&stroke_region(layer, &base), avoid);
    let mut clipper = clip::Clipper::new(&allowed);
    let mut simple = Vec::with_capacity(raw.len());
    for (k, line) in raw.iter().enumerate() {
        for piece in clipper.clip(line) {
            let s = simplify(&piece, tolerance);
            if s.points.len() >= 2 {
                // Bouts coupés par la région (bord du masque, garde d'un
                // obstacle) : tout bout d'une boucle ouverte, ou un bout
                // qui n'est pas celui de la courbe.
                let cut = if s.closed {
                    [false, false]
                } else if line.closed {
                    [true, true]
                } else {
                    [
                        s.points[0] != line.points[0],
                        s.points[s.points.len() - 1] != line.points[line.points.len() - 1],
                    ]
                };
                out.lines.push(s);
                out.traces.push(near::Trace {
                    origin: k as u32,
                    cut,
                });
            }
        }
        simple.push(simplify(line, tolerance));
    }
    if out.lines.is_empty() {
        out.issues
            .push(Issue::info("engraving.layer_empty").field(""));
    } else {
        // Croisements des courbes entières, dans le masque (sous les
        // perforations comprises) ; simplifiées à la tolérance, deux
        // courbes qui se croisent restent à deux tolérances au plus.
        let in_mask = clip::Clipper::new(&base);
        out.crossings = near::crossings(&simple, 2.0 * tolerance, &|p| in_mask.contains(p));
    }
    out
}

/// Polyligne simplifiée à `tol` près (Ramer-Douglas-Peucker itératif) :
/// extrémités gardées, une polyligne fermée reste fermée.
pub fn simplify(line: &Polyline, tol: f64) -> Polyline {
    let pts = &line.points;
    if !line.closed {
        return Polyline::open(simplify_open(pts, tol));
    }
    if pts.len() < 3 {
        return line.clone();
    }
    // Fermée : coupée au point le plus éloigné du départ, chaque moitié
    // simplifiée.
    let far = (1..pts.len())
        .max_by(|&a, &b| {
            pts[a]
                .distance(pts[0])
                .total_cmp(&pts[b].distance(pts[0]))
                .then(b.cmp(&a))
        })
        .unwrap_or(1);
    let mut first = simplify_open(&pts[..=far], tol);
    let mut chain: Vec<Vec2> = pts[far..].to_vec();
    chain.push(pts[0]);
    let second = simplify_open(&chain, tol);
    first.pop();
    first.extend_from_slice(&second[..second.len() - 1]);
    if first.len() < 3 {
        return Polyline {
            points: first,
            closed: false,
        };
    }
    Polyline {
        points: first,
        closed: true,
    }
}

/// Ramer-Douglas-Peucker sur une chaîne ouverte, extrémités gardées, sans
/// récursion (chaînes de plusieurs centaines de milliers de points).
pub fn simplify_open(pts: &[Vec2], tol: f64) -> Vec<Vec2> {
    let n = pts.len();
    if n <= 2 {
        return pts.to_vec();
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut stack = vec![(0usize, n - 1)];
    while let Some((a, b)) = stack.pop() {
        if b <= a + 1 {
            continue;
        }
        let (mut far, mut idx) = (0.0, 0);
        for (k, &p) in pts.iter().enumerate().take(b).skip(a + 1) {
            let d = crate::geom::dist_point_segment(p, pts[a], pts[b]);
            if d > far {
                far = d;
                idx = k;
            }
        }
        if far > tol {
            keep[idx] = true;
            stack.push((a, idx));
            stack.push((idx, b));
        }
    }
    pts.iter()
        .zip(keep)
        .filter(|(_, k)| *k)
        .map(|(p, _)| *p)
        .collect()
}

/// Empreinte des traits au micromètre près (FNV-1a 64 bits), séparée de
/// celle des perforations.
pub fn fingerprint(strokes: &[Stroke]) -> String {
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    let mut eat = |v: f64| {
        let q = (v * 1e3).round() as i64;
        for b in q.to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
        }
    };
    eat(strokes.len() as f64);
    for s in strokes {
        eat(s.points.len() as f64);
        eat(if s.closed { 1.0 } else { 0.0 });
        for p in &s.points {
            eat(p.x);
            eat(p.y);
        }
    }
    format!("{h:016x}")
}

#[cfg(test)]
mod tests;
