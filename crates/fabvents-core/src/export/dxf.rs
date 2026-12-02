//! Export DXF R12 (AC1009), le format le plus largement lu (LightBurn,
//! Inkscape, FreeCAD, Fusion 360, VCarve, logiciels de jet d'eau). Unités en
//! millimètres (`$INSUNITS = 4`), calques dans l'ordre des opérations :
//!
//! - `ENGRAVE` (couleur 7, noir ou blanc selon le fond) : traits gravés,
//!   écrits en premier (gravés tant que la plaque est entière), en
//!   `POLYLINE` ouvertes ou fermées, dans l'ordre de gravure (arcs exacts
//!   d'un Truchet gravé en *bulge*) ; seulement s'il y a une gravure ;
//! - `CUT_INNER` (couleur 5, bleu) : perforations, à découper ensuite ;
//! - `CUT_OUTER` (couleur 1, rouge) : contour de la plaque, en dernier.
//!
//! Cercles en `CIRCLE`, autres contours en `POLYLINE` fermées dont les arcs
//! sont exacts (code 42, *bulge*).

use super::{num, Drawing};
use crate::contour::Contour;
use crate::engrave::Stroke;
use std::fmt::Write;

const DECIMALS: usize = 6;
pub const LAYER_INNER: &str = "CUT_INNER";
pub const LAYER_OUTER: &str = "CUT_OUTER";
pub const LAYER_ENGRAVE: &str = "ENGRAVE";

struct Dxf(String);

impl Dxf {
    fn pair(&mut self, code: u16, value: impl std::fmt::Display) {
        let _ = write!(self.0, "{code:>3}\n{value}\n");
    }

    fn real(&mut self, code: u16, v: f64) {
        let s = num(v, DECIMALS);
        // Un réel DXF garde son point décimal (`0.0`, `12.0`).
        if s.contains('.') {
            self.pair(code, s);
        } else {
            self.pair(code, format!("{s}.0"));
        }
    }

    fn contour(&mut self, layer: &str, c: &Contour) {
        match c {
            Contour::Circle { center, radius } => {
                self.pair(0, "CIRCLE");
                self.pair(8, layer);
                self.real(10, center.x);
                self.real(20, center.y);
                self.real(30, 0.0);
                self.real(40, *radius);
            }
            Contour::Path(v) if v.len() >= 2 => {
                self.pair(0, "POLYLINE");
                self.pair(8, layer);
                self.pair(66, 1);
                self.real(10, 0.0);
                self.real(20, 0.0);
                self.real(30, 0.0);
                self.pair(70, 1);
                for x in v {
                    self.pair(0, "VERTEX");
                    self.pair(8, layer);
                    self.real(10, x.p.x);
                    self.real(20, x.p.y);
                    self.real(30, 0.0);
                    if x.bulge != 0.0 {
                        self.real(42, x.bulge);
                    }
                }
                self.pair(0, "SEQEND");
                self.pair(8, layer);
            }
            Contour::Path(_) => {}
        }
    }

    /// Polyligne d'un trait gravé (ouverte ou fermée), segments droits, ou
    /// arcs exacts (`arcs` : sommets et *bulge*, Truchet R-051).
    fn stroke(&mut self, layer: &str, s: &Stroke, arcs: Option<&[crate::contour::Vertex]>) {
        if s.points.len() < 2 {
            return;
        }
        self.pair(0, "POLYLINE");
        self.pair(8, layer);
        self.pair(66, 1);
        self.real(10, 0.0);
        self.real(20, 0.0);
        self.real(30, 0.0);
        self.pair(70, u8::from(s.closed));
        let straight: Vec<crate::contour::Vertex>;
        let verts = match arcs {
            Some(v) => v,
            None => {
                straight = s
                    .points
                    .iter()
                    .map(|&p| crate::contour::Vertex { p, bulge: 0.0 })
                    .collect();
                &straight
            }
        };
        for x in verts {
            self.pair(0, "VERTEX");
            self.pair(8, layer);
            self.real(10, x.p.x);
            self.real(20, x.p.y);
            self.real(30, 0.0);
            if x.bulge != 0.0 {
                self.real(42, x.bulge);
            }
        }
        self.pair(0, "SEQEND");
        self.pair(8, layer);
    }
}

/// Plaque, gravure et perforations.
pub fn dxf(d: &Drawing) -> String {
    write(d, true)
}

/// Gravure seule (traceur, laser en gravure vectorielle), même repère que
/// [`dxf`].
pub fn dxf_engraving(d: &Drawing) -> String {
    write(d, false)
}

fn write(d: &Drawing, cuts: bool) -> String {
    let ext = d.project.plate.extent();
    let points: usize = d.engraving.iter().map(|s| s.points.len()).sum();
    let mut w = Dxf(String::with_capacity(
        1024 + d.holes.len() * 96 + points * 64,
    ));
    w.pair(999, format!("FabVents {}", crate::ENGINE_VERSION));

    w.pair(0, "SECTION");
    w.pair(2, "HEADER");
    w.pair(9, "$ACADVER");
    w.pair(1, "AC1009");
    w.pair(9, "$INSUNITS");
    w.pair(70, 4);
    w.pair(9, "$MEASUREMENT");
    w.pair(70, 1);
    w.pair(9, "$EXTMIN");
    w.real(10, 0.0);
    w.real(20, 0.0);
    w.pair(9, "$EXTMAX");
    w.real(10, ext.x);
    w.real(20, ext.y);
    w.pair(0, "ENDSEC");

    w.pair(0, "SECTION");
    w.pair(2, "TABLES");
    w.pair(0, "TABLE");
    w.pair(2, "LTYPE");
    w.pair(70, 1);
    w.pair(0, "LTYPE");
    w.pair(2, "CONTINUOUS");
    w.pair(70, 0);
    w.pair(3, "Solid line");
    w.pair(72, 65);
    w.pair(73, 0);
    w.real(40, 0.0);
    w.pair(0, "ENDTAB");
    let mut layers = Vec::new();
    if !d.engraving.is_empty() {
        layers.push((LAYER_ENGRAVE, 7));
    }
    if cuts {
        layers.extend([(LAYER_INNER, 5), (LAYER_OUTER, 1)]);
    }
    w.pair(0, "TABLE");
    w.pair(2, "LAYER");
    w.pair(70, layers.len());
    for (name, color) in layers {
        w.pair(0, "LAYER");
        w.pair(2, name);
        w.pair(70, 0);
        w.pair(62, color);
        w.pair(6, "CONTINUOUS");
    }
    w.pair(0, "ENDTAB");
    w.pair(0, "ENDSEC");

    w.pair(0, "SECTION");
    w.pair(2, "ENTITIES");
    for s in d.engraving {
        w.stroke(LAYER_ENGRAVE, s, d.stroke_arcs(s).as_deref());
    }
    if cuts {
        for c in d.inner_contours() {
            w.contour(LAYER_INNER, &c);
        }
        w.contour(LAYER_OUTER, &d.project.plate.contour());
    }
    w.pair(0, "ENDSEC");
    w.pair(0, "EOF");
    w.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::Pipeline;
    use crate::project::{Project, ShapeKind};

    fn export(p: &Project) -> (String, usize) {
        let mut pl = Pipeline::new();
        let f = pl.compute(p);
        (dxf(&Drawing::new(p, &f)), f.holes.len())
    }

    #[test]
    fn structure_and_units() {
        let (out, n) = export(&Project::example());
        assert!(out.contains("$INSUNITS\n 70\n4\n"));
        assert_eq!(out.matches("\nCIRCLE\n").count(), n);
        // Contour de la plaque : polyligne à 4 coins arrondis (8 sommets, 4 arcs).
        assert_eq!(out.matches("\nPOLYLINE\n").count(), 1);
        assert_eq!(out.matches("\n 42\n").count(), 4);
        assert!(out.ends_with("  0\nEOF\n"));
        // Chaque code est suivi d'une valeur : nombre de lignes pair.
        assert_eq!(out.lines().count() % 2, 0);
    }

    #[test]
    fn slots_have_exact_arcs() {
        let mut p = Project::example();
        p.shape.kind = ShapeKind::Slot { aspect: 0.4 };
        let (out, n) = export(&p);
        assert_eq!(out.matches("\nPOLYLINE\n").count(), n + 1);
        assert_eq!(out.matches("\n 42\n1.0\n").count(), 2 * n);
    }

    /// Polylignes du calque des perforations : sommets (x, y, bulge), et
    /// nombre de cercles.
    type Polyline = Vec<(f64, f64, f64)>;

    fn inner_polylines(out: &str) -> (Vec<Polyline>, usize) {
        let lines: Vec<&str> = out.lines().collect();
        let pairs: Vec<(u16, &str)> = lines
            .chunks(2)
            .map(|c| (c[0].trim().parse().unwrap(), c[1]))
            .collect();
        let (mut polys, mut circles) = (Vec::new(), 0);
        let mut i = 0;
        while i < pairs.len() {
            let entity = pairs[i];
            let layer = pairs.get(i + 1).map(|p| p.1);
            if entity == (0, "CIRCLE") && layer == Some(LAYER_INNER) {
                circles += 1;
            }
            if entity == (0, "POLYLINE") && layer == Some(LAYER_INNER) {
                let mut poly = Vec::new();
                i += 1;
                while pairs[i] != (0, "SEQEND") {
                    if pairs[i] == (0, "VERTEX") {
                        let (mut x, mut y, mut b) = (0.0, 0.0, 0.0);
                        i += 1;
                        while pairs[i].0 != 0 {
                            match pairs[i].0 {
                                10 => x = pairs[i].1.parse().unwrap(),
                                20 => y = pairs[i].1.parse().unwrap(),
                                42 => b = pairs[i].1.parse().unwrap(),
                                _ => {}
                            }
                            i += 1;
                        }
                        poly.push((x, y, b));
                    } else {
                        i += 1;
                    }
                }
                polys.push(poly);
            }
            i += 1;
        }
        (polys, circles)
    }

    fn single(kind: ShapeKind, size: f64) -> Project {
        let mut p = Project::default();
        p.plate.width = 120.0;
        p.plate.height = 120.0;
        p.shape.kind = kind;
        p.shape.size = size;
        if let crate::project::Layout::Grid(g) = &mut p.layout {
            g.pitch_x = 40.0;
            g.pitch_y = 40.0;
        }
        p
    }

    #[test]
    fn bridged_rings_are_arcs_only() {
        let p = single(
            ShapeKind::BridgedRing {
                width: 0.2,
                bridges: 4,
                bridge: 1.5,
            },
            30.0,
        );
        let (out, n) = export(&p);
        let (polys, circles) = inner_polylines(&out);
        assert!(n >= 4 && n % 4 == 0, "{n}");
        assert_eq!(circles, 0);
        assert_eq!(polys.len(), n);
        // Aucune facette : chaque côté est un arc (bulge non nul).
        for poly in &polys {
            assert_eq!(poly.len(), 4);
            assert!(poly.iter().all(|v| v.2 != 0.0), "{poly:?}");
        }
    }

    #[test]
    fn leaves_are_two_arcs_with_round_tips() {
        let p = single(
            ShapeKind::Leaf {
                aspect: 0.5,
                tip: 1.0,
            },
            30.0,
        );
        let (out, n) = export(&p);
        let (polys, _) = inner_polylines(&out);
        assert!(n > 0);
        assert_eq!(polys.len(), n);
        let (ac, bc) = (15.0 - 1.0, 7.5 - 1.0);
        let side = (ac * ac + bc * bc) / (2.0 * bc) + 1.0;
        for poly in &polys {
            assert_eq!(poly.len(), 4);
            let radii: Vec<f64> = (0..4)
                .map(|i| {
                    let (a, b) = (poly[i], poly[(i + 1) % 4]);
                    crate::geom::bulge_arc(
                        crate::Vec2::new(a.0, a.1),
                        crate::Vec2::new(b.0, b.1),
                        a.2,
                    )
                    .1
                })
                .collect();
            // Deux arcs de côté, deux pointes au rayon demandé (au micron :
            // coordonnées écrites à 6 décimales).
            assert_eq!(
                radii.iter().filter(|r| (*r - 1.0).abs() < 1e-4).count(),
                2,
                "{radii:?}"
            );
            assert_eq!(
                radii.iter().filter(|r| (*r - side).abs() < 1e-3).count(),
                2,
                "{radii:?}"
            );
        }
    }

    #[test]
    fn ellipses_stay_within_a_hundredth() {
        let p = single(ShapeKind::Ellipse { aspect: 0.4 }, 32.0);
        let (out, n) = export(&p);
        let (polys, _) = inner_polylines(&out);
        assert!(n > 0);
        assert_eq!(polys.len(), n);
        let (a, b) = (16.0, 6.4);
        for poly in &polys {
            let pts: Vec<crate::Vec2> = poly.iter().map(|v| crate::Vec2::new(v.0, v.1)).collect();
            let m = pts.len();
            // Centre : milieu de la boîte (l'ellipse est symétrique).
            let (mut lo, mut hi) = (pts[0], pts[0]);
            for q in &pts {
                lo = crate::Vec2::new(lo.x.min(q.x), lo.y.min(q.y));
                hi = crate::Vec2::new(hi.x.max(q.x), hi.y.max(q.y));
            }
            let c = lo.lerp(hi, 0.5);
            let arcs: Vec<crate::geom::Arc> = (0..m)
                .map(|i| crate::geom::Arc::from_bulge(pts[i], pts[(i + 1) % m], poly[i].2))
                .collect();
            // Ellipse vraie contre les arcs, et arcs contre l'ellipse vraie
            // (distance au premier ordre |F| / |∇F|).
            for k in 0..2000 {
                let t = std::f64::consts::TAU * k as f64 / 2000.0;
                let q = c + crate::Vec2::new(a * t.cos(), b * t.sin());
                let d = arcs
                    .iter()
                    .map(|e| crate::geom::dist_point_arc(q, e))
                    .fold(f64::INFINITY, f64::min);
                assert!(d <= 0.01, "{d}");
            }
            for e in &arcs {
                for j in 0..=20 {
                    let q = e.point(e.start + e.sweep * j as f64 / 20.0) - c;
                    let f = (q.x / a).powi(2) + (q.y / b).powi(2) - 1.0;
                    let g = 2.0 * ((q.x / (a * a)).powi(2) + (q.y / (b * b)).powi(2)).sqrt();
                    assert!((f / g).abs() <= 0.01, "{}", f / g);
                }
            }
        }
    }
}
