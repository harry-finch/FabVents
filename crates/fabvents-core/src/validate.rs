//! Contrôle des valeurs du projet avant calcul. Rien n'est corrigé : une
//! valeur hors domaine donne une erreur (motif non calculé) ou un
//! avertissement qui dit ce que le moteur en fait.

use crate::geom::Vec2;
use crate::issue::Issue;
use crate::noise::MAX_OCTAVES;
use crate::project::{
    Curve, CustomShape, FeatureShape, Geometry, GridPattern, Influence, LayerRole, Layout, Outline,
    PathSource, PitchMode, Project, ShapeKind, SpiralKind, SpiralSpacing, Symmetry, Zone,
};
use crate::raster::Luma;

pub const MAX_POLYGON_SIDES: u32 = 64;
pub const MAX_PATH_ROWS: u32 = 50;
/// Copies au plus d'une symétrie radiale.
pub const MAX_RADIAL: u32 = 12;
/// Longueur au plus d'un script (caractères).
pub const MAX_SCRIPT: usize = 100_000;
/// Itérations de Lloyd au plus.
pub const MAX_RELAX: u32 = 20;
/// Dépouille maximale (degrés).
pub const MAX_DRAFT: f64 = 45.0;
/// Dalles au plus par direction.
pub const MAX_TILES: u32 = 20;
/// Angle aigu minimal du losange du maillage (degrés).
pub const MIN_RHOMBUS: f64 = 30.0;
/// Nombre de rayons de la disposition Rayons.
pub const MIN_SPOKES: u32 = 2;
pub const MAX_SPOKES: u32 = 360;
/// Côtés d'un anneau polygonal (disposition Concentrique).
pub const MIN_RING_SIDES: u32 = 3;
pub const MAX_RING_SIDES: u32 = 12;
/// Étirement maximal des cellules de Voronoï.
pub const MAX_STRETCH: f64 = 5.0;
/// Écart de direction maximal des lignes fluides (turbulence, ondulation,
/// composante vers le centre), en degrés.
pub const MAX_FLOW_DEVIATION: f64 = 90.0;
/// Ponts d'un anneau.
pub const MIN_BRIDGES: u32 = 2;
pub const MAX_BRIDGES: u32 = 12;

/// Erreurs et avertissements de saisie.
pub fn validate(p: &Project) -> Vec<Issue> {
    let mut out = Vec::new();

    // Plaque.
    let pl = &p.plate;
    positive(pl.width, "plate.width", &mut out);
    if pl.outline != Outline::Circle {
        positive(pl.height, "plate.height", &mut out);
    }
    if pl.outline == Outline::Custom && pl.custom.len() < 3 {
        out.push(Issue::error("plate.custom_missing", "plate.outline").count(pl.custom.len()));
    }
    match &pl.zone {
        Zone::Plate => {}
        Zone::Circle { center, diameter } => {
            point(*center, "plate.zone", &mut out);
            positive(*diameter, "plate.zone.diameter", &mut out);
        }
        Zone::Rectangle {
            center,
            width,
            height,
            corner,
        } => {
            point(*center, "plate.zone", &mut out);
            positive(*width, "plate.zone.width", &mut out);
            positive(*height, "plate.zone.height", &mut out);
            non_negative(*corner, "plate.zone.corner", &mut out);
        }
    }
    for f in &p.features {
        let base = format!("features.{}", f.id);
        non_negative(f.clearance, &format!("{base}.clearance"), &mut out);
        match &f.shape {
            FeatureShape::Circle { center, diameter } => {
                point(*center, &base, &mut out);
                positive(*diameter, &format!("{base}.diameter"), &mut out);
            }
            FeatureShape::Rectangle {
                center,
                width,
                height,
                corner,
            } => {
                point(*center, &base, &mut out);
                positive(*width, &format!("{base}.width"), &mut out);
                positive(*height, &format!("{base}.height"), &mut out);
                non_negative(*corner, &format!("{base}.corner"), &mut out);
            }
            FeatureShape::Curve(c) => {
                curve(c, &base, &mut out);
                if !c.closed {
                    out.push(Issue::error("controller.curve_too_short", base.clone()).count(0));
                }
            }
        }
    }
    positive(pl.thickness, "plate.thickness", &mut out);
    non_negative(pl.margin, "plate.margin", &mut out);
    if pl.outline == Outline::Rectangle {
        non_negative(pl.corner_radius, "plate.corner_radius", &mut out);
        let max = pl.width.min(pl.height) / 2.0;
        if pl.corner_radius > max && max > 0.0 {
            out.push(
                Issue::warning("plate.corner_limited")
                    .field("plate.corner_radius")
                    .value(max),
            );
        }
    }
    let ext = pl.extent();
    if pl.margin.is_finite() && ext.x > 0.0 && ext.y > 0.0 && 2.0 * pl.margin >= ext.x.min(ext.y) {
        out.push(Issue::error("plate.margin_too_large", "plate.margin").value(pl.margin));
    }

    // Disposition et forme : sans perforation (R-038), leurs réglages
    // sont gardés tels quels et ne sont pas contrôlés.
    if p.perforate {
        out.extend(pattern(p));
    }

    // Fabrication.
    non_negative(p.fabrication.min_size, "fabrication.min_size", &mut out);
    non_negative(p.fabrication.min_bridge, "fabrication.min_bridge", &mut out);
    let draft = p.fabrication.draft;
    if !(draft.is_finite() && draft.abs() <= MAX_DRAFT) {
        out.push(Issue::error("fabrication.draft_range", "fabrication.draft").value(MAX_DRAFT));
    }
    for (k, field) in ["fabrication.tiles_x", "fabrication.tiles_y"]
        .into_iter()
        .enumerate()
    {
        let n = p.fabrication.tiles[k];
        if !(1..=MAX_TILES).contains(&n) {
            out.push(Issue::error("fabrication.tiles_range", field).value(MAX_TILES as f64));
        }
    }

    // Contrôleurs.
    for c in &p.controllers {
        let base = format!("controllers.{}", c.id);
        let g = format!("{base}.geometry");
        // Image et bruit couvrent une surface : pas de portée.
        let image = c.geometry.is_field();
        let picture = matches!(c.geometry, Geometry::Image { .. });
        match &c.geometry {
            Geometry::Point { at } => point(*at, &g, &mut out),
            Geometry::Line { a, b } => {
                point(*a, &g, &mut out);
                point(*b, &g, &mut out);
            }
            Geometry::Curve(cv) => curve(cv, &g, &mut out),
            Geometry::Circle { center, radius } => {
                point(*center, &g, &mut out);
                positive(*radius, &format!("{g}.radius"), &mut out);
            }
            Geometry::Ellipse {
                center,
                rx,
                ry,
                angle,
            } => {
                point(*center, &g, &mut out);
                positive(*rx, &format!("{g}.rx"), &mut out);
                positive(*ry, &format!("{g}.ry"), &mut out);
                finite(*angle, &format!("{g}.angle"), &mut out);
            }
            Geometry::Polygon {
                center,
                radius,
                sides,
                angle,
            } => {
                point(*center, &g, &mut out);
                positive(*radius, &format!("{g}.radius"), &mut out);
                finite(*angle, &format!("{g}.angle"), &mut out);
                if !(3..=MAX_POLYGON_SIDES).contains(sides) {
                    out.push(
                        Issue::error("shape.sides_out_of_range", format!("{g}.sides"))
                            .value(*sides as f64),
                    );
                }
            }
            Geometry::Image {
                at,
                width,
                height,
                raster,
            } => {
                point(*at, &g, &mut out);
                positive(*width, &format!("{g}.width"), &mut out);
                positive(*height, &format!("{g}.height"), &mut out);
                if Luma::decode(raster).is_none() {
                    out.push(Issue::error("controller.image_invalid", g.clone()));
                }
            }
            Geometry::Noise {
                scale,
                octaves,
                offset,
                ..
            } => {
                positive(*scale, &format!("{g}.scale"), &mut out);
                if !(1..=MAX_OCTAVES).contains(octaves) {
                    out.push(
                        Issue::error("value.out_of_range", format!("{g}.octaves"))
                            .value(*octaves as f64),
                    );
                }
                point(*offset, &format!("{g}.offset"), &mut out);
            }
        }
        if let Some(i) = &c.size {
            influence(i, &format!("{base}.size"), image, picture, &mut out);
            non_negative(i.target, &format!("{base}.size.target"), &mut out);
            // Labyrinthe : la cible du canal Taille est un taux d'ouverture
            // local (%), au plus 100 (R-041 : plus de borne propre au champ).
            if p.perforate
                && matches!(p.layout, Layout::Turing(_))
                && i.target.is_finite()
                && i.target > 100.0
            {
                out.push(
                    Issue::error("value.out_of_range", format!("{base}.size.target"))
                        .value(i.target),
                );
            }
            if let Some(cull) = &i.cull {
                if !(cull.amount.is_finite() && (0.0..=1.0).contains(&cull.amount)) {
                    out.push(
                        Issue::error("value.out_of_range", format!("{base}.size.cull"))
                            .value(cull.amount),
                    );
                }
            }
        }
        if let Some(i) = &c.spacing {
            influence(i, &format!("{base}.spacing"), image, picture, &mut out);
            positive(i.target, &format!("{base}.spacing.target"), &mut out);
        }
        if let Some(i) = &c.angle {
            influence(i, &format!("{base}.angle"), image, picture, &mut out);
            finite(i.target, &format!("{base}.angle.target"), &mut out);
            non_negative(i.step, &format!("{base}.angle.step"), &mut out);
        }
        if let Some(i) = &c.morph {
            influence(i, &format!("{base}.morph"), image, picture, &mut out);
            if !(i.target.is_finite() && (0.0..=1.0).contains(&i.target)) {
                out.push(
                    Issue::error("value.out_of_range", format!("{base}.morph.target"))
                        .value(i.target),
                );
            }
            // Maillage : le canal Forme règle le congé ; Truchet : il oriente
            // les tuiles. Ni l'un ni l'autre n'a de forme cible. Un calque de
            // gravure qui suit la Forme (R-035) donne aussi un sens au canal.
            // Sans perforation (R-038), la forme ne compte pas : rien à dire.
            let engraved = p.engraving.layers.iter().any(|l| {
                l.visible && l.follow.morph && l.generator.follows(crate::project::Channel::Morph)
            });
            if p.perforate
                && p.shape.morph.is_none()
                && !engraved
                && !matches!(p.layout, Layout::Mesh(_) | Layout::Truchet(_))
            {
                out.push(Issue::warning("shape.morph_without_target").field("shape.morph"));
            }
        }
    }

    out
}

/// Réglages de la disposition et de la forme des perforations.
fn pattern(p: &Project) -> Vec<Issue> {
    let mut out = Vec::new();

    // Disposition.
    match &p.layout {
        Layout::Grid(g) => {
            positive(g.pitch_x, "layout.pitch_x", &mut out);
            if g.pattern != GridPattern::Hexagonal {
                positive(g.pitch_y, "layout.pitch_y", &mut out);
            }
            for (v, f) in [
                (g.angle, "layout.angle"),
                (g.offset_x, "layout.offset_x"),
                (g.offset_y, "layout.offset_y"),
                (g.row_twist, "layout.row_twist"),
                (g.col_twist, "layout.col_twist"),
            ] {
                finite(v, f, &mut out);
            }
            if let Some(a) = &g.alternate {
                for (v, f) in [
                    (a.rotation, "layout.alternate.rotation"),
                    (a.offset_x, "layout.alternate.offset_x"),
                    (a.offset_y, "layout.alternate.offset_y"),
                ] {
                    finite(v, f, &mut out);
                }
            }
            if let Some(w) = &g.wave {
                non_negative(w.amplitude, "layout.wave.amplitude", &mut out);
                positive(w.wavelength, "layout.wave.wavelength", &mut out);
                finite(w.phase, "layout.wave.phase", &mut out);
            }
        }
        Layout::Random(r) => positive(r.spacing, "layout.spacing", &mut out),
        Layout::Spiral(l) => {
            match l.kind {
                SpiralKind::Archimedean => positive(l.pitch, "layout.pitch", &mut out),
                SpiralKind::Logarithmic => positive(l.growth, "layout.growth", &mut out),
            }
            positive(l.spacing, "layout.spacing", &mut out);
            // Logarithmique ou espacement proportionnel : le rayon de départ
            // est un facteur (r = départ · …, espacement · r / départ).
            if l.kind == SpiralKind::Logarithmic || l.spacing_mode == SpiralSpacing::Proportional {
                positive(l.start, "layout.start", &mut out);
            } else {
                non_negative(l.start, "layout.start", &mut out);
            }
            finite(l.offset_x, "layout.offset_x", &mut out);
            finite(l.offset_y, "layout.offset_y", &mut out);
        }
        Layout::Concentric(l) => {
            positive(l.pitch, "layout.pitch", &mut out);
            positive(l.spacing, "layout.spacing", &mut out);
            non_negative(l.start, "layout.start", &mut out);
            finite(l.phase, "layout.phase", &mut out);
            finite(l.offset_x, "layout.offset_x", &mut out);
            finite(l.offset_y, "layout.offset_y", &mut out);
            if let Some(poly) = &l.polygon {
                if !(MIN_RING_SIDES..=MAX_RING_SIDES).contains(&poly.sides) {
                    out.push(
                        Issue::error("value.out_of_range", "layout.polygon.sides")
                            .value(poly.sides as f64),
                    );
                }
                finite(poly.rotation, "layout.polygon.rotation", &mut out);
            }
        }
        Layout::Fibonacci(l) => {
            positive(l.spacing, "layout.spacing", &mut out);
            finite(l.divergence, "layout.divergence", &mut out);
            finite(l.offset_x, "layout.offset_x", &mut out);
            finite(l.offset_y, "layout.offset_y", &mut out);
        }
        Layout::CrossHatch(l) => {
            positive(l.line_spacing, "layout.line_spacing", &mut out);
            positive(l.step, "layout.step", &mut out);
            finite(l.angle, "layout.angle", &mut out);
            finite(l.cross, "layout.cross", &mut out);
            finite(l.offset_x, "layout.offset_x", &mut out);
            finite(l.offset_y, "layout.offset_y", &mut out);
        }
        Layout::Voronoi(l) => {
            positive(l.spacing, "layout.spacing", &mut out);
            non_negative(l.rib, "layout.rib", &mut out);
            non_negative(l.fillet, "layout.fillet", &mut out);
            if l.relax > MAX_RELAX {
                out.push(Issue::error("value.out_of_range", "layout.relax").value(l.relax as f64));
            }
            if !(l.stretch.is_finite() && (1.0..=MAX_STRETCH).contains(&l.stretch)) {
                out.push(Issue::error("value.out_of_range", "layout.stretch").value(l.stretch));
            }
            finite(l.stretch_angle, "layout.stretch_angle", &mut out);
        }
        Layout::Mesh(l) => {
            positive(l.pitch, "layout.pitch", &mut out);
            non_negative(l.rib, "layout.rib", &mut out);
            non_negative(l.fillet, "layout.fillet", &mut out);
            finite(l.angle, "layout.angle", &mut out);
            finite(l.offset_x, "layout.offset_x", &mut out);
            finite(l.offset_y, "layout.offset_y", &mut out);
            if !(l.acute.is_finite() && (MIN_RHOMBUS..=90.0).contains(&l.acute)) {
                out.push(Issue::error("value.out_of_range", "layout.acute").value(l.acute));
            }
        }
        Layout::Polar(l) => {
            if !(MIN_SPOKES..=MAX_SPOKES).contains(&l.spokes) {
                out.push(
                    Issue::error("value.out_of_range", "layout.spokes").value(l.spokes as f64),
                );
            }
            positive(l.pitch, "layout.pitch", &mut out);
            non_negative(l.start, "layout.start", &mut out);
            finite(l.twist, "layout.twist", &mut out);
            finite(l.offset_x, "layout.offset_x", &mut out);
            finite(l.offset_y, "layout.offset_y", &mut out);
        }
        Layout::Script(l) => {
            if l.source.len() > MAX_SCRIPT {
                out.push(
                    Issue::error("value.out_of_range", "layout.source")
                        .value(l.source.len() as f64),
                );
            }
            for (k, v) in &l.params {
                finite(*v, &format!("layout.params.{k}"), &mut out);
            }
        }
        Layout::Flow(l) => {
            positive(l.spacing, "layout.spacing", &mut out);
            positive(l.width, "layout.width", &mut out);
            finite(l.angle, "layout.angle", &mut out);
            let deviation = |v: f64, lo: f64, field: &str, out: &mut Vec<Issue>| {
                if !(v.is_finite() && (lo..=MAX_FLOW_DEVIATION).contains(&v)) {
                    out.push(Issue::error("value.out_of_range", field).value(v));
                }
            };
            if let Some(t) = &l.turbulence {
                deviation(t.amplitude, 0.0, "layout.turbulence.amplitude", &mut out);
                positive(t.scale, "layout.turbulence.scale", &mut out);
            }
            if let Some(w) = &l.wave {
                deviation(w.amplitude, 0.0, "layout.wave.amplitude", &mut out);
                positive(w.wavelength, "layout.wave.wavelength", &mut out);
            }
            if let Some(s) = &l.swirl {
                point(s.center, "layout.swirl.center", &mut out);
                deviation(
                    s.inward,
                    -MAX_FLOW_DEVIATION,
                    "layout.swirl.inward",
                    &mut out,
                );
            }
        }
        Layout::Turing(l) => {
            positive(l.scale, "layout.scale", &mut out);
            if !(l.open.is_finite() && l.open > 0.0 && l.open < 100.0) {
                out.push(Issue::error("value.out_of_range", "layout.open").value(l.open));
            }
            if !(l.smoothing.is_finite() && (0.0..=1.0).contains(&l.smoothing)) {
                out.push(Issue::error("value.out_of_range", "layout.smoothing").value(l.smoothing));
            }
            finite(l.angle, "layout.angle", &mut out);
        }
        Layout::Veins(l) => {
            positive(l.spacing, "layout.spacing", &mut out);
            if !(l.coverage.is_finite() && l.coverage > 0.0 && l.coverage <= 100.0) {
                out.push(Issue::error("value.out_of_range", "layout.coverage").value(l.coverage));
            }
            if l.depth > crate::veins::MAX_DEPTH {
                out.push(Issue::error("value.out_of_range", "layout.depth").value(l.depth as f64));
            }
            positive(l.trunk, "layout.trunk", &mut out);
            positive(l.tip, "layout.tip", &mut out);
            if !(l.smoothing.is_finite() && (0.0..=1.0).contains(&l.smoothing)) {
                out.push(Issue::error("value.out_of_range", "layout.smoothing").value(l.smoothing));
            }
            if !(l.bias.is_finite() && (0.0..=1.0).contains(&l.bias)) {
                out.push(Issue::error("value.out_of_range", "layout.bias").value(l.bias));
            }
            finite(l.angle, "layout.angle", &mut out);
            for (i, q) in l.points.iter().enumerate() {
                if !(q.x.is_finite() && q.y.is_finite()) {
                    out.push(Issue::error(
                        "value.must_be_finite",
                        format!("layout.points.{i}"),
                    ));
                }
            }
        }
        Layout::Truchet(l) => {
            positive(l.side, "layout.side", &mut out);
            positive(l.width, "layout.width", &mut out);
            positive(l.bridge, "layout.bridge", &mut out);
            if !(l.proportion.is_finite() && (0.0..=1.0).contains(&l.proportion)) {
                out.push(
                    Issue::error("value.out_of_range", "layout.proportion").value(l.proportion),
                );
            }
            finite(l.angle, "layout.angle", &mut out);
            finite(l.offset_x, "layout.offset_x", &mut out);
            finite(l.offset_y, "layout.offset_y", &mut out);
            // Fente et pont qui ne laissent pas d'arc (ou de diagonale) dans la tuile.
            let min = crate::truchet::min_side(l.tile, l.width, l.bridge);
            if l.side > 0.0 && l.width > 0.0 && l.bridge > 0.0 && l.side <= min * (1.0 + 1e-9) {
                out.push(Issue::error("layout.tile_too_small", "layout.side").value(min));
            }
            // Pont plus étroit que la nervure minimale.
            if l.bridge > 0.0 && l.bridge < p.fabrication.min_bridge {
                out.push(
                    Issue::warning("layout.bridge_thin")
                        .field("layout.bridge")
                        .value(p.fabrication.min_bridge),
                );
            }
        }
        Layout::Contour(l) => {
            positive(l.pitch, "layout.pitch", &mut out);
            positive(l.spacing, "layout.spacing", &mut out);
            if let Some(start) = l.start {
                non_negative(start, "layout.start", &mut out);
            }
        }
        Layout::Path(l) => {
            positive(l.spacing, "layout.spacing", &mut out);
            non_negative(l.row_gap, "layout.row_gap", &mut out);
            if !(1..=MAX_PATH_ROWS).contains(&l.rows) {
                out.push(Issue::error("value.out_of_range", "layout.rows").value(l.rows as f64));
            }
            if l.source == PathSource::Drawn {
                for (i, c) in l.paths.iter().enumerate() {
                    curve(c, &format!("layout.paths.{i}"), &mut out);
                }
            } else {
                // Source guillochée (R-036) : ses réglages, ou le calque lié.
                out.extend(crate::engrave::source::validate(&l.source, &p.engraving));
            }
        }
    }

    // Pas lié à la taille : facteur > 0, écart ≥ 0 (la valeur « entre les
    // lignes » seulement si la disposition en a une).
    if let Some(link) = p.layout.pitch_link() {
        let across = match &p.layout {
            Layout::Grid(g) => g.pattern != GridPattern::Hexagonal,
            Layout::Spiral(l) => l.kind == SpiralKind::Archimedean,
            Layout::CrossHatch(_)
            | Layout::Concentric(_)
            | Layout::Path(_)
            | Layout::Contour(_) => true,
            _ => false,
        };
        match link.mode {
            PitchMode::Free => {}
            PitchMode::Proportional => {
                positive(link.factor, "layout.pitch_link.factor", &mut out);
                if across {
                    positive(
                        link.factor_across,
                        "layout.pitch_link.factor_across",
                        &mut out,
                    );
                }
            }
            PitchMode::Gap => {
                non_negative(link.gap, "layout.pitch_link.gap", &mut out);
                if across {
                    non_negative(link.gap_across, "layout.pitch_link.gap_across", &mut out);
                }
            }
        }
    }

    // Forme.
    let s = &p.shape;
    positive(s.size, "shape.size", &mut out);
    finite(s.rotation, "shape.rotation", &mut out);
    shape_kind(&s.kind, s.size, "shape", &mut out);
    if let Some(m) = &s.morph {
        shape_kind(m, s.size, "shape.morph", &mut out);
        // Anneau à ponts : plusieurs pièces, rien à déformer.
        if s.kind.is_multipart() || m.is_multipart() {
            out.push(Issue::error("shape.morph_multipart", "shape.morph"));
        }
    }
    // Pont d'anneau plus étroit que la nervure minimale.
    if let ShapeKind::BridgedRing { bridge, .. } = s.kind {
        if !p.layout.shapes_holes() && bridge > 0.0 && bridge < p.fabrication.min_bridge {
            out.push(
                Issue::warning("shape.bridge_thin")
                    .field("shape.bridge")
                    .value(p.fabrication.min_bridge),
            );
        }
    }
    // Dispersion : une taille ne peut pas varier de 100 % ou plus (trou nul ou négatif).
    let sc = &s.scatter;
    if !(sc.size.is_finite() && (0.0..1.0).contains(&sc.size)) {
        out.push(Issue::error("value.out_of_range", "shape.scatter.size").value(sc.size));
    }
    non_negative(sc.angle, "shape.scatter.angle", &mut out);
    non_negative(sc.position, "shape.scatter.position", &mut out);

    out
}

/// `image` : contrôleur sans portée (image, bruit) ; `picture` : image
/// (réglages de niveaux, gamma, seuil et contours).
fn influence(i: &Influence, base: &str, image: bool, picture: bool, out: &mut Vec<Issue>) {
    if picture {
        image_adjustments(i, base, out);
    } else if !i.image_is_neutral() {
        out.push(Issue::warning("controller.image_options_ignored").field(base.to_string()));
    }
    let everywhere = i.repeat.as_ref().is_some_and(|r| r.everywhere);
    if !image && !everywhere {
        positive(i.reach, &format!("{base}.reach"), out);
    }
    non_negative(i.contrast, &format!("{base}.contrast"), out);
    if let Some(r) = &i.repeat {
        if image {
            // Image, bruit : pas de distance au contrôleur, rien à répéter.
            out.push(Issue::warning("controller.repeat_ignored").field(format!("{base}.repeat")));
        } else {
            positive(r.period, &format!("{base}.repeat.period"), out);
            finite(r.phase, &format!("{base}.repeat.phase"), out);
        }
    }
}

/// Réglages d'une image : niveaux 0 ≤ noir < blanc ≤ 255, gamma > 0,
/// seuil 0 à 255, épaisseur des contours ≥ 0.
fn image_adjustments(i: &Influence, base: &str, out: &mut Vec<Issue>) {
    for (v, name) in [
        (i.black, "black"),
        (i.white, "white"),
        (i.threshold, "threshold"),
    ] {
        if !(v.is_finite() && (0.0..=255.0).contains(&v)) {
            out.push(Issue::error("value.out_of_range", format!("{base}.{name}")).value(v));
        }
    }
    if i.black.is_finite() && i.white.is_finite() && i.black >= i.white {
        out.push(
            Issue::error("controller.levels_inverted", format!("{base}.white")).value(i.black),
        );
    }
    positive(i.gamma, &format!("{base}.gamma"), out);
    if let Some(e) = &i.edges {
        non_negative(e.width, &format!("{base}.edges.width"), out);
    }
}

fn point(p: Vec2, field: &str, out: &mut Vec<Issue>) {
    if !(p.x.is_finite() && p.y.is_finite()) {
        out.push(Issue::error("value.must_be_finite", field));
    }
}

/// Tracé : au moins 2 nœuds (3 s'il est fermé), congés positifs, un par nœud.
fn curve(c: &Curve, field: &str, out: &mut Vec<Issue>) {
    let min = if c.closed { 3 } else { 2 };
    if c.points.len() < min {
        out.push(Issue::error("controller.curve_too_short", field).count(c.points.len()));
    }
    for &q in &c.points {
        point(q, field, out);
    }
    if !c.fillets.is_empty() && c.fillets.len() != c.points.len() {
        out.push(Issue::error("controller.fillets_invalid", field));
    }
    if let Some(&r) = c.fillets.iter().find(|r| !(r.is_finite() && **r >= 0.0)) {
        out.push(Issue::error("value.must_be_non_negative", format!("{field}.fillets")).value(r));
    }
}

/// Paramètres d'une forme (la forme, ou la cible du morphing).
fn shape_kind(kind: &ShapeKind, size: f64, prefix: &str, out: &mut Vec<Issue>) {
    match *kind {
        ShapeKind::Circle => {}
        ShapeKind::Rectangle { aspect, corner } => {
            positive(aspect, &format!("{prefix}.aspect"), out);
            non_negative(corner, &format!("{prefix}.corner"), out);
            let max = size.min(size * aspect) / 2.0;
            if corner > max && max > 0.0 {
                out.push(
                    Issue::warning("shape.corner_limited")
                        .field(format!("{prefix}.corner"))
                        .value(max),
                );
            }
        }
        ShapeKind::Polygon { sides } => {
            if !(3..=MAX_POLYGON_SIDES).contains(&sides) {
                out.push(
                    Issue::error("shape.sides_out_of_range", format!("{prefix}.sides"))
                        .value(sides as f64),
                );
            }
        }
        ShapeKind::Star { points, inner } => {
            if !(3..=MAX_POLYGON_SIDES).contains(&points) {
                out.push(
                    Issue::error("shape.sides_out_of_range", format!("{prefix}.points"))
                        .value(points as f64),
                );
            }
            if !(inner.is_finite() && inner > 0.0 && inner < 1.0) {
                out.push(
                    Issue::error("shape.ratio_out_of_range", format!("{prefix}.inner"))
                        .value(inner),
                );
            }
        }
        ShapeKind::Custom(ref c) => custom_shape(c, prefix, out),
        ShapeKind::Slot { aspect } => {
            if !(aspect.is_finite() && aspect > 0.0 && aspect <= 1.0) {
                out.push(
                    Issue::error("shape.ratio_out_of_range", format!("{prefix}.aspect"))
                        .value(aspect),
                );
            }
        }
        ShapeKind::BridgedRing {
            width,
            bridges,
            bridge,
        } => {
            let mut ok = true;
            if !(width.is_finite() && width > 0.0 && width < 0.5) {
                out.push(
                    Issue::error("shape.ratio_out_of_range", format!("{prefix}.width"))
                        .value(width),
                );
                ok = false;
            }
            if !(MIN_BRIDGES..=MAX_BRIDGES).contains(&bridges) {
                out.push(
                    Issue::error("value.out_of_range", format!("{prefix}.bridges"))
                        .value(bridges as f64),
                );
                ok = false;
            }
            if !(bridge.is_finite() && bridge > 0.0) {
                out.push(
                    Issue::error("value.must_be_positive", format!("{prefix}.bridge"))
                        .value(bridge),
                );
                ok = false;
            }
            if ok && size > 0.0 && crate::shape::ring_layout(width, bridges, bridge, size).is_none()
            {
                out.push(
                    Issue::error("shape.bridges_too_wide", format!("{prefix}.bridge"))
                        .value(crate::shape::ring_max_bridge(width, bridges, size).max(0.0)),
                );
            }
        }
        ShapeKind::Diamond { aspect, corner } => {
            positive(aspect, &format!("{prefix}.aspect"), out);
            non_negative(corner, &format!("{prefix}.corner"), out);
            if aspect.is_finite() && aspect > 0.0 {
                let (a, b) = (size / 2.0, size * aspect / 2.0);
                corner_limit(corner, a * b / a.hypot(b), prefix, out);
            }
        }
        ShapeKind::Cross { arm, corner } => {
            non_negative(corner, &format!("{prefix}.corner"), out);
            if !(arm.is_finite() && arm > 0.0 && arm < 1.0) {
                out.push(
                    Issue::error("shape.ratio_out_of_range", format!("{prefix}.arm")).value(arm),
                );
            } else {
                corner_limit(corner, size * arm / 2.0, prefix, out);
            }
        }
        ShapeKind::Chevron {
            opening,
            thickness,
            corner,
        } => {
            non_negative(corner, &format!("{prefix}.corner"), out);
            if !(opening.is_finite() && opening > 0.0 && opening < 180.0) {
                out.push(
                    Issue::error("value.out_of_range", format!("{prefix}.opening")).value(opening),
                );
            } else {
                // Au-delà, l'encoche disparaît : un triangle, plus un chevron.
                let max = (opening / 2.0 * crate::geom::DEG).cos() / 2.0;
                if !(thickness.is_finite() && thickness > 0.0) {
                    out.push(
                        Issue::error("value.must_be_positive", format!("{prefix}.thickness"))
                            .value(thickness),
                    );
                } else if thickness >= max {
                    out.push(
                        Issue::error("shape.too_thick", format!("{prefix}.thickness")).value(max),
                    );
                } else {
                    let poly = crate::shape::chevron_polygon(size, opening, thickness);
                    corner_limit(corner, crate::shape::fillet_limit(&poly), prefix, out);
                }
            }
        }
        ShapeKind::Ellipse { aspect } => positive(aspect, &format!("{prefix}.aspect"), out),
        ShapeKind::Leaf { aspect, tip } => {
            non_negative(tip, &format!("{prefix}.tip"), out);
            if !(aspect.is_finite() && aspect > 0.0 && aspect <= 1.0) {
                out.push(
                    Issue::error("shape.ratio_out_of_range", format!("{prefix}.aspect"))
                        .value(aspect),
                );
            } else {
                let max = size * aspect / 2.0;
                if tip > max && max > 0.0 {
                    out.push(
                        Issue::warning("shape.corner_limited")
                            .field(format!("{prefix}.tip"))
                            .value(max),
                    );
                }
            }
        }
    }
}

/// Congé plus grand que la forme ne l'admet : borné, et signalé.
fn corner_limit(corner: f64, max: f64, prefix: &str, out: &mut Vec<Issue>) {
    if corner > max && max > 0.0 {
        out.push(
            Issue::warning("shape.corner_limited")
                .field(format!("{prefix}.corner"))
                .value(max),
        );
    }
}

/// Forme dessinée : au moins un calque en union, calques d'au moins trois
/// nœuds, valeurs finies, symétrie radiale de 2 à 12.
fn custom_shape(c: &CustomShape, prefix: &str, out: &mut Vec<Issue>) {
    if !c
        .layers
        .iter()
        .any(|l| l.role == LayerRole::Union && l.nodes.len() >= 3)
    {
        out.push(Issue::error(
            "shape.custom_empty",
            format!("{prefix}.layers"),
        ));
    }
    point(c.pivot, &format!("{prefix}.pivot"), out);
    for (i, l) in c.layers.iter().enumerate() {
        let f = format!("{prefix}.layers.{i}");
        if l.nodes.len() < 3 {
            out.push(Issue::error("shape.layer_too_short", f.clone()).count(l.nodes.len()));
        }
        finite(l.response, &format!("{f}.response"), out);
        if let Symmetry::Radial { count } = l.symmetry {
            if !(2..=MAX_RADIAL).contains(&count) {
                out.push(
                    Issue::error("value.out_of_range", format!("{f}.symmetry")).value(count as f64),
                );
            }
        }
        for (j, n) in l.nodes.iter().enumerate() {
            point(n.at, &format!("{f}.nodes.{j}"), out);
            non_negative(n.fillet, &format!("{f}.nodes.{j}.fillet"), out);
            for h in [n.handle_in, n.handle_out].into_iter().flatten() {
                point(h, &format!("{f}.nodes.{j}"), out);
            }
        }
    }
}

fn positive(v: f64, field: &str, out: &mut Vec<Issue>) {
    if !(v.is_finite() && v > 0.0) {
        out.push(Issue::error("value.must_be_positive", field).value(v));
    }
}

fn non_negative(v: f64, field: &str, out: &mut Vec<Issue>) {
    if !(v.is_finite() && v >= 0.0) {
        out.push(Issue::error("value.must_be_non_negative", field).value(v));
    }
}

fn finite(v: f64, field: &str, out: &mut Vec<Issue>) {
    if !v.is_finite() {
        out.push(Issue::error("value.must_be_finite", field));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_v1_3_settings_out_of_range_are_errors() {
        use crate::project::{Flow, FlowSwirl, FlowTurbulence, FlowWave};
        let mut p = Project {
            layout: Layout::Flow(Flow {
                turbulence: Some(FlowTurbulence {
                    amplitude: 95.0,
                    scale: 0.0,
                    seed: 1,
                }),
                wave: Some(FlowWave {
                    amplitude: -1.0,
                    wavelength: -5.0,
                }),
                swirl: Some(FlowSwirl {
                    center: Vec2::new(f64::NAN, 0.0),
                    inward: -91.0,
                }),
                ..Flow::default()
            }),
            ..Project::default()
        };
        let fields: Vec<String> = validate(&p)
            .into_iter()
            .filter(|i| i.severity == crate::issue::Severity::Error)
            .filter_map(|i| i.field)
            .collect();
        for f in [
            "layout.turbulence.amplitude",
            "layout.turbulence.scale",
            "layout.wave.amplitude",
            "layout.wave.wavelength",
            "layout.swirl.center",
            "layout.swirl.inward",
        ] {
            assert!(fields.iter().any(|x| x == f), "{f}: {fields:?}");
        }
        // Bornes comprises.
        p.layout = Layout::Flow(Flow {
            turbulence: Some(FlowTurbulence {
                amplitude: 90.0,
                ..FlowTurbulence::default()
            }),
            wave: Some(FlowWave {
                amplitude: 0.0,
                ..FlowWave::default()
            }),
            swirl: Some(FlowSwirl {
                center: Vec2::ZERO,
                inward: -90.0,
            }),
            ..Flow::default()
        });
        assert!(validate(&p).is_empty(), "{:?}", validate(&p));
    }
    use crate::issue::Severity;
    use crate::project::{Grid, Shape};

    #[test]
    fn labyrinth_size_target_is_an_open_ratio_up_to_100() {
        let mut p: Project = serde_json::from_str(
            r#"{"format":"fabvents.project","version":6,"plate":{"outline":"circle","width":80,"height":80,"margin":3},"layout":{"mode":"turing","preset":"labyrinth","scale":3,"open":45,"smoothing":0.5,"angle":0,"seed":7},"controllers":[{"id":4,"geometry":{"type":"point","at":{"x":40,"y":40}},"size":{"reach":30,"target":100}}]}"#,
        )
        .unwrap();
        assert!(validate(&p).is_empty(), "{:?}", validate(&p));
        p.controllers[0].size.as_mut().unwrap().target = 120.0;
        let issues = validate(&p);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].code, "value.out_of_range");
        assert_eq!(
            issues[0].field.as_deref(),
            Some("controllers.4.size.target")
        );
        assert_eq!(issues[0].value, Some(120.0));
        // Une autre disposition : la cible est une longueur, sans maximum.
        p.layout = Project::default().layout;
        assert!(validate(&p).is_empty(), "{:?}", validate(&p));
    }

    #[test]
    fn negative_fillet_reports_its_value() {
        let mut p = Project::default();
        p.controllers.push(serde_json::from_str(
            r#"{"id":2,"geometry":{"type":"curve","points":[{"x":10,"y":10},{"x":50,"y":10},{"x":30,"y":40}],"closed":true,"fillets":[0,-3,0]},"size":{"reach":10,"target":3}}"#,
        ).unwrap());
        let issues = validate(&p);
        assert!(
            issues.iter().any(|i| i.code == "value.must_be_non_negative"
                && i.field.as_deref() == Some("controllers.2.geometry.fillets")
                && i.value == Some(-3.0)),
            "{issues:?}"
        );
    }

    #[test]
    fn example_is_valid() {
        assert!(validate(&Project::example()).is_empty());
    }

    #[test]
    fn zero_pitch_is_an_error_not_a_clamp() {
        let mut p = Project::example();
        p.layout = Layout::Grid(Grid {
            pitch_x: 0.0,
            ..Grid::default()
        });
        let issues = validate(&p);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].severity, Severity::Error);
        assert_eq!(issues[0].field.as_deref(), Some("layout.pitch_x"));
    }

    /// Réglages de l'image (R-027) : hors domaine = erreur, jamais bornés ;
    /// sur un contrôleur qui n'est pas une image, ignorés et signalés.
    #[test]
    fn image_adjustments_are_checked() {
        use crate::project::{Controller, Edges, Raster};
        let image = Geometry::Image {
            at: Vec2::ZERO,
            width: 10.0,
            height: 10.0,
            raster: Raster {
                width: 2,
                height: 1,
                luma: "AP8=".into(),
            },
        };
        let check = |geometry: Geometry, inf: Influence| -> Vec<(&'static str, String)> {
            let mut p = Project::example();
            p.controllers = vec![Controller {
                size: Some(inf),
                ..Controller::new(1, geometry)
            }];
            validate(&p)
                .into_iter()
                .map(|i| (i.code, i.field.unwrap_or_default()))
                .collect()
        };
        let ok = Influence {
            black: 10.0,
            white: 240.0,
            gamma: 2.2,
            threshold: 128.0,
            edges: Some(Edges { width: 2.0 }),
            ..Influence::new(1.0, 5.0)
        };
        assert!(check(image.clone(), ok.clone()).is_empty());
        let bad = Influence {
            black: 200.0,
            white: 300.0,
            gamma: 0.0,
            threshold: -1.0,
            edges: Some(Edges { width: -1.0 }),
            ..Influence::new(1.0, 5.0)
        };
        let codes = check(image.clone(), bad);
        for (code, field) in [
            ("value.out_of_range", "controllers.1.size.white"),
            ("value.out_of_range", "controllers.1.size.threshold"),
            ("value.must_be_positive", "controllers.1.size.gamma"),
            (
                "value.must_be_non_negative",
                "controllers.1.size.edges.width",
            ),
        ] {
            assert!(codes.contains(&(code, field.into())), "{code} {codes:?}");
        }
        let inverted = Influence {
            black: 180.0,
            white: 90.0,
            ..Influence::new(1.0, 5.0)
        };
        assert_eq!(
            check(image, inverted),
            [(
                "controller.levels_inverted",
                "controllers.1.size.white".into()
            )]
        );
        let noise = Geometry::Noise {
            scale: 20.0,
            octaves: 1,
            seed: 0,
            offset: Vec2::ZERO,
        };
        assert_eq!(
            check(noise, ok),
            [(
                "controller.image_options_ignored",
                "controllers.1.size".into()
            )]
        );
    }

    #[test]
    fn new_controllers_are_checked() {
        use crate::project::{Controller, Raster};
        let mut p = Project::example();
        p.controllers.push(Controller {
            spacing: Some(Influence::new(10.0, 0.0)),
            ..Controller::new(
                2,
                Geometry::Curve(Curve {
                    points: vec![Vec2::ZERO, Vec2::new(1.0, 0.0)],
                    closed: true,
                    fillets: vec![1.0],
                }),
            )
        });
        p.controllers.push(Controller {
            size: Some(Influence::new(0.0, 4.0)),
            ..Controller::new(
                3,
                Geometry::Image {
                    at: Vec2::ZERO,
                    width: 10.0,
                    height: 10.0,
                    raster: Raster {
                        width: 3,
                        height: 3,
                        luma: "AAAA".into(),
                    },
                },
            )
        });
        let codes: Vec<(&str, String)> = validate(&p)
            .into_iter()
            .map(|i| (i.code, i.field.unwrap_or_default()))
            .collect();
        assert!(codes.contains(&(
            "controller.curve_too_short",
            "controllers.2.geometry".into()
        )));
        assert!(codes.contains(&(
            "controller.fillets_invalid",
            "controllers.2.geometry".into()
        )));
        assert!(codes.contains(&(
            "value.must_be_positive",
            "controllers.2.spacing.target".into()
        )));
        assert!(codes.contains(&("controller.image_invalid", "controllers.3.geometry".into())));
        // Une image n'a pas de portée : 0 est accepté.
        assert!(!codes.iter().any(|(_, f)| f == "controllers.3.size.reach"));
    }

    #[test]
    fn oversized_corner_is_reported() {
        let mut p = Project::example();
        p.shape = Shape {
            kind: ShapeKind::Rectangle {
                aspect: 0.5,
                corner: 4.0,
            },
            size: 10.0,
            rotation: 0.0,
            morph: None,
            ..Shape::default()
        };
        let issues = validate(&p);
        assert_eq!(issues[0].code, "shape.corner_limited");
        assert_eq!(issues[0].value, Some(2.5));
    }

    #[test]
    fn repeat_period_must_be_positive() {
        use crate::project::{Controller, Repeat, Wave};
        let mut p = Project::example();
        let rep = |period: f64, everywhere: bool| Repeat {
            period,
            wave: Wave::Sine,
            phase: 0.0,
            everywhere,
        };
        p.controllers[0].size.as_mut().unwrap().repeat = Some(rep(0.0, false));
        let issues = validate(&p);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].code, "value.must_be_positive");
        assert_eq!(issues[0].severity, Severity::Error);
        assert_eq!(
            issues[0].field.as_deref(),
            Some("controllers.1.size.repeat.period")
        );
        p.controllers[0].size.as_mut().unwrap().repeat = Some(rep(-3.0, false));
        assert_eq!(validate(&p)[0].code, "value.must_be_positive");
        // Partout : la portée est ignorée, donc pas contrôlée.
        let inf = p.controllers[0].size.as_mut().unwrap();
        inf.repeat = Some(rep(12.0, true));
        inf.reach = 0.0;
        assert!(validate(&p).is_empty());
        // Sur un bruit, la répétition est signalée comme ignorée.
        p.controllers.push(Controller {
            angle: Some(Influence {
                repeat: Some(rep(10.0, false)),
                ..Influence::new(0.0, 30.0)
            }),
            ..Controller::new(
                2,
                Geometry::Noise {
                    scale: 20.0,
                    octaves: 1,
                    seed: 0,
                    offset: Vec2::ZERO,
                },
            )
        });
        let issues = validate(&p);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].code, "controller.repeat_ignored");
        assert_eq!(issues[0].severity, Severity::Warning);
    }

    #[test]
    fn alternate_values_must_be_finite() {
        use crate::project::Alternate;
        let mut p = Project::example();
        p.layout = Layout::Grid(Grid {
            alternate: Some(Alternate {
                rotation: f64::NAN,
                ..Alternate::default()
            }),
            ..Grid::default()
        });
        let issues = validate(&p);
        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].field.as_deref(),
            Some("layout.alternate.rotation")
        );
    }

    fn layout_errors(l: Layout) -> Vec<(&'static str, Option<String>)> {
        let mut p = Project::example();
        p.layout = l;
        validate(&p)
            .into_iter()
            .map(|i| (i.code, i.field))
            .collect()
    }

    #[test]
    fn contour_layout_values_are_checked() {
        use crate::project::ContourLayout;
        assert!(layout_errors(Layout::Contour(ContourLayout::default())).is_empty());
        let e = layout_errors(Layout::Contour(ContourLayout {
            pitch: 0.0,
            spacing: -1.0,
            start: Some(-2.0),
            ..ContourLayout::default()
        }));
        for f in ["layout.pitch", "layout.spacing"] {
            assert!(
                e.contains(&("value.must_be_positive", Some(f.into()))),
                "{e:?}"
            );
        }
        assert!(
            e.contains(&("value.must_be_non_negative", Some("layout.start".into()))),
            "{e:?}"
        );
    }

    #[test]
    fn linked_pitch_values_are_checked_only_in_their_mode() {
        use crate::project::{PitchLink, PitchMode, Random};
        let grid = |mode, factor: f64, gap: f64, pattern| {
            Layout::Grid(Grid {
                pattern,
                pitch_link: PitchLink {
                    mode,
                    factor,
                    factor_across: factor,
                    gap,
                    gap_across: gap,
                },
                ..Grid::default()
            })
        };
        let err = |code, field: &str| vec![(code, Some(field.to_string()))];
        use GridPattern::{Hexagonal, Square};
        // Valeurs hors domaine d'un autre mode : rien.
        assert_eq!(
            layout_errors(grid(PitchMode::Free, 0.0, -1.0, Square)),
            vec![]
        );
        assert_eq!(
            layout_errors(grid(PitchMode::Gap, -1.0, 0.0, Square)),
            vec![]
        );
        assert_eq!(
            layout_errors(grid(PitchMode::Proportional, 1.0, -1.0, Square)),
            vec![]
        );
        // Facteur ≤ 0, écart < 0 : erreurs ; la valeur « entre » seulement
        // si la disposition en a une (pas en hexagonal).
        assert_eq!(
            layout_errors(grid(PitchMode::Proportional, 0.0, 1.0, Hexagonal)),
            err("value.must_be_positive", "layout.pitch_link.factor")
        );
        assert_eq!(
            layout_errors(grid(PitchMode::Proportional, -2.0, 1.0, Square)),
            vec![
                (
                    "value.must_be_positive",
                    Some("layout.pitch_link.factor".into())
                ),
                (
                    "value.must_be_positive",
                    Some("layout.pitch_link.factor_across".into())
                )
            ]
        );
        assert_eq!(
            layout_errors(grid(PitchMode::Gap, 1.0, -0.5, Hexagonal)),
            err("value.must_be_non_negative", "layout.pitch_link.gap")
        );
        let random = Layout::Random(Random {
            pitch_link: PitchLink {
                mode: PitchMode::Gap,
                gap: f64::NAN,
                gap_across: -1.0,
                ..PitchLink::default()
            },
            ..Random::default()
        });
        assert_eq!(
            layout_errors(random),
            err("value.must_be_non_negative", "layout.pitch_link.gap")
        );
    }

    #[test]
    fn log_spiral_polygon_rings_and_wave_are_checked() {
        use crate::project::{Concentric, GridWave, RingPolygon, Spiral};
        let err = |code: &'static str, field: &str| vec![(code, Some(field.to_string()))];
        let log = Spiral {
            kind: SpiralKind::Logarithmic,
            start: 10.0,
            ..Spiral::default()
        };
        assert_eq!(layout_errors(Layout::Spiral(log.clone())), vec![]);
        assert_eq!(
            layout_errors(Layout::Spiral(Spiral {
                start: 0.0,
                ..log.clone()
            })),
            err("value.must_be_positive", "layout.start")
        );
        for growth in [0.0, -0.2] {
            assert_eq!(
                layout_errors(Layout::Spiral(Spiral {
                    growth,
                    ..log.clone()
                })),
                err("value.must_be_positive", "layout.growth")
            );
        }
        // Le pas des spires ne compte pas pour la logarithmique.
        assert_eq!(
            layout_errors(Layout::Spiral(Spiral { pitch: 0.0, ..log })),
            vec![]
        );
        // Espacement proportionnel : départ non nul, même en Archimède.
        assert_eq!(
            layout_errors(Layout::Spiral(Spiral {
                spacing_mode: SpiralSpacing::Proportional,
                ..Spiral::default()
            })),
            err("value.must_be_positive", "layout.start")
        );
        for (sides, ok) in [(2, false), (3, true), (12, true), (13, false)] {
            let issues = layout_errors(Layout::Concentric(Concentric {
                polygon: Some(RingPolygon {
                    sides,
                    ..RingPolygon::default()
                }),
                ..Concentric::default()
            }));
            if ok {
                assert!(issues.is_empty(), "{sides}");
            } else {
                assert_eq!(issues, err("value.out_of_range", "layout.polygon.sides"));
            }
        }
        let wave = |amplitude: f64, wavelength: f64| {
            layout_errors(Layout::Grid(Grid {
                wave: Some(GridWave {
                    amplitude,
                    wavelength,
                    ..GridWave::default()
                }),
                ..Grid::default()
            }))
        };
        assert!(wave(0.0, 40.0).is_empty());
        assert_eq!(
            wave(-1.0, 40.0),
            err("value.must_be_non_negative", "layout.wave.amplitude")
        );
        assert_eq!(
            wave(2.0, 0.0),
            err("value.must_be_positive", "layout.wave.wavelength")
        );
    }

    use std::f64::consts::PI;

    fn shape_issues(kind: ShapeKind) -> Vec<(&'static str, Severity, Option<String>, Option<f64>)> {
        let mut p = Project::example();
        p.shape = Shape {
            kind,
            size: 10.0,
            ..Shape::default()
        };
        validate(&p)
            .into_iter()
            .map(|i| (i.code, i.severity, i.field, i.value))
            .collect()
    }

    #[test]
    fn new_shapes_are_checked() {
        let ok = [
            ShapeKind::BridgedRing {
                width: 0.2,
                bridges: 4,
                bridge: 1.5,
            },
            ShapeKind::Diamond {
                aspect: 2.0,
                corner: 0.5,
            },
            ShapeKind::Cross {
                arm: 0.3,
                corner: 0.5,
            },
            ShapeKind::Chevron {
                opening: 90.0,
                thickness: 0.2,
                corner: 0.3,
            },
            ShapeKind::Ellipse { aspect: 2.0 },
            ShapeKind::Leaf {
                aspect: 0.5,
                tip: 0.5,
            },
        ];
        for k in ok {
            assert!(shape_issues(k.clone()).is_empty(), "{k:?}");
        }
        let err = |k: ShapeKind, code: &str, field: &str| {
            let issues = shape_issues(k);
            assert!(
                issues.iter().any(|i| i.0 == code
                    && i.1 == Severity::Error
                    && i.2.as_deref() == Some(field)),
                "{issues:?}"
            );
        };
        let ring = |width: f64, bridges: u32, bridge: f64| ShapeKind::BridgedRing {
            width,
            bridges,
            bridge,
        };
        err(ring(0.5, 4, 1.0), "shape.ratio_out_of_range", "shape.width");
        err(ring(0.2, 1, 1.0), "value.out_of_range", "shape.bridges");
        err(ring(0.2, 13, 0.5), "value.out_of_range", "shape.bridges");
        err(ring(0.2, 4, 0.0), "value.must_be_positive", "shape.bridge");
        // Anneau de 10 mm, 4 ponts : au plus 2 × 4 × sin 45° − 2 ≈ 3,66 mm.
        let issues = shape_issues(ring(0.2, 4, 4.0));
        let max = 8.0 * (PI / 4.0).sin() - 2.0;
        assert!(issues
            .iter()
            .any(|i| i.0 == "shape.bridges_too_wide" && (i.3.unwrap() - max).abs() < 1e-9));
        err(
            ShapeKind::Cross {
                arm: 1.0,
                corner: 0.0,
            },
            "shape.ratio_out_of_range",
            "shape.arm",
        );
        err(
            ShapeKind::Chevron {
                opening: 180.0,
                thickness: 0.1,
                corner: 0.0,
            },
            "value.out_of_range",
            "shape.opening",
        );
        // Chevron à 90° : épaisseur sous cos 45° / 2 ≈ 0,354.
        let issues = shape_issues(ShapeKind::Chevron {
            opening: 90.0,
            thickness: 0.36,
            corner: 0.0,
        });
        assert!(issues
            .iter()
            .any(|i| i.0 == "shape.too_thick"
                && (i.3.unwrap() - (PI / 4.0).cos() / 2.0).abs() < 1e-9));
        err(
            ShapeKind::Leaf {
                aspect: 1.2,
                tip: 0.0,
            },
            "shape.ratio_out_of_range",
            "shape.aspect",
        );
        err(
            ShapeKind::Ellipse { aspect: 0.0 },
            "value.must_be_positive",
            "shape.aspect",
        );
        // Congés trop grands : bornés et signalés.
        let warn = |k: ShapeKind, field: &str, max: f64| {
            let issues = shape_issues(k);
            assert!(
                issues.iter().any(|i| i.0 == "shape.corner_limited"
                    && i.1 == Severity::Warning
                    && i.2.as_deref() == Some(field)
                    && (i.3.unwrap() - max).abs() < 1e-9),
                "{issues:?}"
            );
        };
        warn(
            ShapeKind::Diamond {
                aspect: 1.0,
                corner: 9.0,
            },
            "shape.corner",
            25.0 / 50f64.sqrt(),
        );
        warn(
            ShapeKind::Cross {
                arm: 0.3,
                corner: 2.0,
            },
            "shape.corner",
            1.5,
        );
        warn(
            ShapeKind::Leaf {
                aspect: 0.4,
                tip: 3.0,
            },
            "shape.tip",
            2.0,
        );
    }

    #[test]
    fn bridged_ring_and_morph_are_exclusive() {
        let mut p = Project::example();
        p.shape.kind = ShapeKind::BridgedRing {
            width: 0.2,
            bridges: 3,
            bridge: 0.5,
        };
        p.shape.morph = Some(Box::new(ShapeKind::Circle));
        let issues = validate(&p);
        assert!(issues.iter().any(|i| i.code == "shape.morph_multipart"
            && i.severity == Severity::Error
            && i.field.as_deref() == Some("shape.morph")));
        // Pont plus fin que la nervure minimale : avertissement.
        p.shape.morph = None;
        p.fabrication.min_bridge = 1.0;
        let issues = validate(&p);
        assert!(issues
            .iter()
            .any(|i| i.code == "shape.bridge_thin" && i.value == Some(1.0)));
    }
}
