//! Export SVG en millimètres (`width="200mm"`, `viewBox` en mm), traits fins
//! sans remplissage : noir pour la gravure (groupe `engrave`, en premier),
//! rouge pour le contour, bleu pour les perforations (couleurs reconnues
//! comme calques par LightBurn et la plupart des logiciels de découpe : une
//! couleur par opération). Le projet complet est embarqué dans `<metadata>` : rouvrir
//! le SVG dans FabVents redonne le motif modifiable.

use super::{num, Drawing, SVG_METADATA_ID};
use crate::contour::Contour;
use crate::geom::{bulge_angle, bulge_arc, Vec2};
use std::fmt::Write;

const DECIMALS: usize = 4;
pub const COLOR_OUTER: &str = "#ff0000";
pub const COLOR_INNER: &str = "#0000ff";
/// Couleur de fichier de la gravure (pas une couleur d'interface).
pub const COLOR_ENGRAVE: &str = "#000000";

/// Plaque, gravure et perforations.
pub fn svg(d: &Drawing) -> String {
    write(d, true)
}

/// Gravure seule (traceur, laser en gravure vectorielle), même repère que
/// [`svg`].
pub fn svg_engraving(d: &Drawing) -> String {
    write(d, false)
}

fn write(d: &Drawing, cuts: bool) -> String {
    let p = d.project;
    let ext = p.plate.extent();
    let h = ext.y;
    let mut s = String::with_capacity(128 + d.holes.len() * 64);
    let _ = writeln!(s, r#"<?xml version="1.0" encoding="UTF-8"?>"#);
    let _ = writeln!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}mm" height="{hh}mm" viewBox="0 0 {w} {hh}">"#,
        w = num(ext.x, DECIMALS),
        hh = num(h, DECIMALS)
    );
    let title = if p.name.trim().is_empty() {
        "FabVents"
    } else {
        p.name.trim()
    };
    let _ = writeln!(s, "  <title>{}</title>", escape(title));
    if cuts {
        let _ = writeln!(
            s,
            "  <desc>FabVents {} — {} perforations</desc>",
            crate::ENGINE_VERSION,
            d.holes.len()
        );
    } else {
        let _ = writeln!(
            s,
            "  <desc>FabVents {} — gravure, {} traits</desc>",
            crate::ENGINE_VERSION,
            d.engraving.len()
        );
    }
    let json = p.to_json().replace("]]>", "]]]]><![CDATA[>");
    let _ = writeln!(
        s,
        "  <metadata id=\"{SVG_METADATA_ID}\"><![CDATA[{json}]]></metadata>"
    );

    engraving(&mut s, d, h);
    if !cuts {
        s.push_str("</svg>\n");
        return s;
    }
    let _ = writeln!(
        s,
        r#"  <g id="cut-outer" fill="none" stroke="{COLOR_OUTER}" stroke-width="0.1">"#
    );
    contour(&mut s, &p.plate.contour(), h);
    let _ = writeln!(s, "  </g>");
    let _ = writeln!(
        s,
        r#"  <g id="cut-inner" fill="none" stroke="{COLOR_INNER}" stroke-width="0.1">"#
    );
    for c in d.inner_contours() {
        contour(&mut s, &c, h);
    }
    let _ = writeln!(s, "  </g>");
    s.push_str("</svg>\n");
    s
}

/// Groupe `engrave` : un sous-groupe par suite de traits d'un même calque
/// (épaisseur d'outil), un chemin par trait dans l'ordre de gravure.
fn engraving(s: &mut String, d: &Drawing, h: f64) {
    if d.engraving.is_empty() {
        return;
    }
    let _ = writeln!(
        s,
        r#"  <g id="engrave" fill="none" stroke="{COLOR_ENGRAVE}" stroke-linecap="round" stroke-linejoin="round">"#
    );
    let mut layer = usize::MAX;
    for st in d.engraving {
        if st.layer != layer {
            if layer != usize::MAX {
                let _ = writeln!(s, "    </g>");
            }
            layer = st.layer;
            let _ = writeln!(s, r#"    <g stroke-width="{}">"#, num(d.tool(st), DECIMALS));
        }
        let mut data = String::with_capacity(st.points.len() * 16);
        match d.stroke_arcs(st) {
            // Truchet gravé (R-051) : arcs exacts (commande A).
            Some(v) if v.len() >= 2 => {
                let pt = |p: Vec2| format!("{} {}", num(p.x, DECIMALS), num(h - p.y, DECIMALS));
                let _ = write!(data, "M{}", pt(v[0].p));
                let n = v.len();
                let last = if st.closed { n } else { n - 1 };
                for i in 0..last {
                    let (a, b) = (v[i], v[(i + 1) % n]);
                    if a.bulge == 0.0 {
                        if i + 1 < n {
                            let _ = write!(data, "L{}", pt(b.p));
                        }
                    } else {
                        let (_, r) = bulge_arc(a.p, b.p, a.bulge);
                        let rr = num(r, DECIMALS);
                        // Arc mineur ; Y retourné : sens trigonométrique → 0.
                        let sweep = u8::from(a.bulge < 0.0);
                        let _ = write!(data, "A{rr} {rr} 0 0 {sweep} {}", pt(b.p));
                    }
                }
            }
            _ => {
                for (i, p) in st.points.iter().enumerate() {
                    data.push(if i == 0 { 'M' } else { 'L' });
                    let _ = write!(data, "{} {}", num(p.x, DECIMALS), num(h - p.y, DECIMALS));
                }
            }
        }
        if st.closed {
            data.push('Z');
        }
        let _ = writeln!(s, r#"      <path d="{data}"/>"#);
    }
    let _ = writeln!(s, "    </g>");
    let _ = writeln!(s, "  </g>");
}

/// Un contour, Y retourné (le SVG a l'axe Y vers le bas).
fn contour(s: &mut String, c: &Contour, h: f64) {
    match c {
        Contour::Circle { center, radius } => {
            let _ = writeln!(
                s,
                r#"    <circle cx="{}" cy="{}" r="{}"/>"#,
                num(center.x, DECIMALS),
                num(h - center.y, DECIMALS),
                num(*radius, DECIMALS)
            );
        }
        c => {
            let mut d = String::new();
            path_data(&mut d, c, h, DECIMALS);
            if !d.is_empty() {
                let _ = writeln!(s, r#"    <path d="{d}"/>"#);
            }
        }
    }
}

/// Données de chemin SVG (`d`) d'un contour, Y retourné : arcs exacts, un
/// cercle en deux demi-cercles. Rien pour un chemin de moins de deux sommets.
pub fn path_data(d: &mut String, c: &Contour, h: f64, decimals: usize) {
    let pt = |v: Vec2| format!("{} {}", num(v.x, decimals), num(h - v.y, decimals));
    match c {
        Contour::Circle { center, radius } => {
            let r = num(*radius, decimals);
            let a = Vec2::new(center.x - radius, center.y);
            let b = Vec2::new(center.x + radius, center.y);
            let _ = write!(
                d,
                "M{}A{r} {r} 0 1 0 {}A{r} {r} 0 1 0 {}Z",
                pt(a),
                pt(b),
                pt(a)
            );
        }
        Contour::Path(v) if v.len() >= 2 => {
            let n = v.len();
            let _ = write!(d, "M{}", pt(v[0].p));
            for i in 0..n {
                let (a, b) = (v[i], v[(i + 1) % n]);
                if a.bulge == 0.0 {
                    if i + 1 < n {
                        let _ = write!(d, "L{}", pt(b.p));
                    }
                } else {
                    let (_, r) = bulge_arc(a.p, b.p, a.bulge);
                    let large = u8::from(bulge_angle(a.bulge).abs() > std::f64::consts::PI);
                    // Un arc trigonométrique (Y vers le haut) devient un arc de
                    // sens négatif une fois Y retourné : drapeau de balayage 0.
                    let sweep = u8::from(a.bulge < 0.0);
                    let rr = num(r, decimals);
                    let _ = write!(d, "A{rr} {rr} 0 {large} {sweep} {}", pt(b.p));
                }
            }
            d.push('Z');
        }
        Contour::Path(_) => {}
    }
}

/// Silhouette de la plaque en un seul chemin SVG (`d`, Y retourné, repère
/// `0 0 largeur hauteur`) : contour de la plaque puis contours intérieurs
/// (perforations, îlots, trous de fixation), à remplir en pair-impair
/// (`fill-rule="evenodd"`). Sert aux vignettes de la galerie.
pub fn silhouette(d: &Drawing, decimals: usize) -> String {
    let h = d.project.plate.extent().y;
    let mut out = String::new();
    path_data(&mut out, &d.project.plate.contour(), h, decimals);
    for c in d.inner_contours() {
        path_data(&mut out, &c, h, decimals);
    }
    out
}

fn escape(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::project_from_svg;
    use crate::pipeline::Pipeline;
    use crate::project::{Project, ShapeKind};

    #[test]
    fn svg_embeds_the_project() {
        let mut p = Project::example();
        p.name = "Grille <test> ]]> & co".into();
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let out = svg(&Drawing::new(&p, &f));
        assert!(out.contains(r#"width="200mm""#));
        assert!(out.contains("&lt;test&gt;"));
        let back = project_from_svg(&out).unwrap().unwrap();
        assert_eq!(back, p);
    }

    #[test]
    fn circles_stay_circles_and_slots_use_arcs() {
        let mut p = Project::example();
        let mut pl = Pipeline::new();
        let n = pl.compute(&p).holes.len();
        let f = pl.compute(&p);
        let out = svg(&Drawing::new(&p, &f));
        assert_eq!(out.matches("<circle").count(), n);
        p.shape.kind = ShapeKind::Slot { aspect: 0.4 };
        let f = pl.compute(&p);
        let out = svg(&Drawing::new(&p, &f));
        assert!(out.contains("A"));
        assert_eq!(out.matches("<path").count(), f.holes.len() + 1);
    }

    #[test]
    fn silhouette_is_one_even_odd_path() {
        let p = Project::example();
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let d = silhouette(&Drawing::new(&p, &f), 1);
        // Plaque + un sous-chemin par trou.
        assert_eq!(d.matches('M').count(), f.holes.len() + 1);
        assert!(d.starts_with('M'));
        assert!(!d.contains("NaN"));
    }

    #[test]
    fn foreign_svg_has_no_project() {
        assert!(project_from_svg("<svg></svg>").is_none());
    }
}
