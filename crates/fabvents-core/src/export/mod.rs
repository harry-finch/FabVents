//! Exports : SVG (découpe laser, projet embarqué), DXF R12 (laser, CNC).
//!
//! Conventions communes : millimètres, gravure sur le calque / la couleur
//! « gravure » (noir, écrite en premier : gravée avant toute découpe),
//! contour de la plaque sur « extérieur » (rouge, découpé en dernier),
//! perforations sur « intérieur » (bleu). Les cercles restent des cercles et
//! les arcs des arcs (voir `contour`), y compris les quarts de cercle d'un
//! Truchet gravé (R-051, [`Drawing::stroke_arcs`]). Chaque format a aussi un export de la
//! gravure seule (traceur).

pub mod dxf;
pub mod step;
pub mod svg;
pub mod zip;

use crate::contour::Contour;
use crate::engrave::Stroke;
use crate::pipeline::{feature_contour, CutContour, Frame, Hole};
use crate::project::{Project, ProjectError};

/// Formatage compact d'une coordonnée : au plus `decimals` décimales, sans
/// zéros inutiles, jamais `-0`.
pub(crate) fn num(v: f64, decimals: usize) -> String {
    let mut s = format!("{v:.decimals$}");
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" {
        s = "0".into();
    }
    s
}

/// Identifiant de la balise `<metadata>` qui porte le projet dans un SVG.
pub const SVG_METADATA_ID: &str = "fabvents-project";

/// Projet embarqué dans un SVG exporté par FabVents, s'il y en a un.
pub fn project_from_svg(svg: &str) -> Option<Result<Project, ProjectError>> {
    let tag = format!("<metadata id=\"{SVG_METADATA_ID}\">");
    let mut rest = &svg[svg.find(&tag)? + tag.len()..];
    let mut json = String::new();
    loop {
        rest = rest.trim_start();
        let Some(after) = rest.strip_prefix("<![CDATA[") else {
            break;
        };
        let end = after.find("]]>")?;
        json.push_str(&after[..end]);
        rest = &after[end + 3..];
    }
    Some(Project::from_json(&json))
}

/// Contours découpés à l'intérieur de la plaque : trous exacts, découpes
/// (contour et îlots), trous de fixation.
pub fn cut_contours(
    project: &Project,
    holes: &[Hole],
    complex: &[bool],
    cut_contours: &[CutContour],
) -> Vec<Contour> {
    let mut out: Vec<Contour> = holes
        .iter()
        .enumerate()
        .filter(|(i, _)| !complex.get(*i).copied().unwrap_or(false))
        .map(|(_, h)| h.contour())
        .collect();
    for c in cut_contours {
        out.push(c.outer.clone());
        out.extend(c.islands.iter().cloned());
    }
    out.extend(
        project
            .features
            .iter()
            .filter(|f| f.cut)
            .map(feature_contour),
    );
    out
}

/// Une plaque, ses perforations et sa gravure, prêtes à exporter.
pub struct Drawing<'a> {
    pub project: &'a Project,
    pub holes: &'a [Hole],
    /// Trous remplacés par les découpes (vide : aucun).
    pub complex: &'a [bool],
    pub cut_contours: &'a [CutContour],
    /// Traits gravés, dans l'ordre de gravure (vide : aucune gravure).
    pub engraving: &'a [Stroke],
    /// Rayon des arcs de chaque calque Truchet à arcs (R-051 ; côté réel
    /// d'un réseau ajusté au masque, R-052), rangé comme les calques.
    pub truchet_radii: Vec<Option<f64>>,
}

impl<'a> Drawing<'a> {
    pub fn new(project: &'a Project, frame: &Frame<'a>) -> Self {
        Self {
            project,
            holes: frame.holes,
            complex: frame.complex,
            cut_contours: frame.cut_contours,
            engraving: &frame.engraving.strokes,
            truchet_radii: project
                .engraving
                .layers
                .iter()
                .map(|l| crate::engrave::truchet_radius(l, &project.plate))
                .collect(),
        }
    }

    /// Contours à découper à l'intérieur de la plaque : trous exacts,
    /// découpes (contour et îlots), trous de fixation.
    pub fn inner_contours(&self) -> Vec<Contour> {
        cut_contours(self.project, self.holes, self.complex, self.cut_contours)
    }

    /// Épaisseur d'outil du calque d'un trait (mm).
    pub fn tool(&self, s: &Stroke) -> f64 {
        self.project
            .engraving
            .layers
            .get(s.layer)
            .map_or(0.1, |l| l.tool)
    }

    /// Sommets d'un trait dont les arcs sont exacts (*bulge*), pour un
    /// calque Truchet à arcs (R-051) ; `None` : polyligne droite.
    pub fn stroke_arcs(&self, s: &Stroke) -> Option<Vec<crate::contour::Vertex>> {
        let radius = (*self.truchet_radii.get(s.layer)?)?;
        Some(crate::engrave::truchet::arcs(
            &s.points,
            s.closed,
            radius,
            self.project.engraving.tolerance,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_numbers() {
        assert_eq!(num(12.5, 4), "12.5");
        assert_eq!(num(3.0, 4), "3");
        assert_eq!(num(-0.00001, 4), "0");
        assert_eq!(num(0.123456, 4), "0.1235");
    }
}
