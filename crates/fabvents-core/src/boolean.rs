//! Booléens 2D (`i_overlay`) : décalage d'un contour, et découpe des
//! perforations qui se chevauchent ou dépassent de la zone perforée.

use crate::geom::{signed_area, Vec2};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::overlay::FloatOverlay;
use i_overlay::mesh::float::outline::offset::OutlineOffset;
use i_overlay::mesh::float::style::{LineJoin, OutlineStyle};

type P = [f64; 2];

fn to_p(pts: &[Vec2]) -> Vec<P> {
    pts.iter().map(|v| [v.x, v.y]).collect()
}

fn from_p(pts: &[P]) -> Vec<Vec2> {
    pts.iter().map(|p| Vec2::new(p[0], p[1])).collect()
}

/// Angle maximal d'un segment d'arc (rad) pour les jonctions arrondies.
const ROUND_JOIN: f64 = 0.08;

/// Contours décalés de `d` mm (négatif : vers l'intérieur), jonctions
/// arrondies. Renvoie les contours extérieurs obtenus.
pub fn offset(contours: &[Vec<Vec2>], d: f64) -> Vec<Vec<Vec2>> {
    if d == 0.0 {
        return contours.to_vec();
    }
    let shape: Vec<Vec<P>> = contours.iter().map(|c| to_p(c)).collect();
    let style = OutlineStyle::new(d).line_join(LineJoin::Round(ROUND_JOIN));
    shape
        .outline(&style)
        .into_iter()
        .filter_map(|s| s.into_iter().next())
        .map(|c| from_p(&c))
        .collect()
}

/// Pas angulaire le plus fin des jonctions arrondies d'`i_overlay` (rad) :
/// flèche de `r · 1,2·10⁻⁴` sur un arc de rayon `r`.
const FINE_JOIN: f64 = 0.01 * std::f64::consts::PI;

/// Écart toléré (mm) en retirant les sommets presque alignés d'un contour
/// avant une érosion.
const SIMPLIFY: f64 = 0.002;

/// Région `area` (contours, règle non nulle) privée de `keepouts`, en
/// formes orientées : contour extérieur dans le sens trigonométrique, trous
/// dans le sens horaire.
pub fn region(area: &[Vec<Vec2>], keepouts: &[Vec<Vec2>]) -> Shapes {
    let subj: Vec<Vec<P>> = area.iter().map(|c| to_p(c)).collect();
    let clip: Vec<Vec<P>> = keepouts.iter().map(|c| to_p(c)).collect();
    FloatOverlay::with_subj_and_clip(&subj, &clip)
        .overlay(OverlayRule::Difference, FillRule::NonZero)
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(|s| s.into_iter().map(|c| from_p(&c)).collect())
        .collect()
}

/// Région `shapes` (formes orientées, voir [`region`]) érodée de `d` mm
/// (`d` ≥ 0) : son bord est à exactement `d` du bord de départ, coins
/// rentrants arrondis (pas angulaire le plus fin). Mêmes orientations que
/// [`region`] : la région est à gauche de chaque contour. Vide quand la
/// région disparaît.
///
/// Le coût croît vite avec `d` rapporté à la longueur des arêtes (les
/// bandes de décalage des arêtes voisines se recouvrent) : une érosion
/// profonde se fait par pas successifs ; l'érosion par des disques se
/// compose exactement (`R ⊖ B(a) ⊖ B(b) = R ⊖ B(a + b)`).
pub fn inset(shapes: &Shapes, d: f64) -> Shapes {
    if d <= 0.0 {
        return shapes.clone();
    }
    // Sommets superflus retirés (alignés à `SIMPLIFY` près) : les jonctions
    // arrondies d'une érosion en ajoutent à chaque pas.
    let subj: Vec<Vec<Vec<P>>> = shapes
        .iter()
        .map(|s| {
            s.iter()
                .map(|c| {
                    let mut closed = c.clone();
                    closed.push(c[0]);
                    let simple = crate::fit::simplify(&closed, SIMPLIFY);
                    to_p(if simple.len() >= 3 { &simple } else { c })
                })
                .collect()
        })
        .collect();
    let style = OutlineStyle::new(-d).line_join(LineJoin::Round(FINE_JOIN));
    subj.outline(&style)
        .into_iter()
        .map(|s| {
            s.into_iter()
                .filter(|c| c.len() >= 3)
                .map(|c| from_p(&c))
                .collect::<Vec<_>>()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

/// Une découpe : contour extérieur et îlots de matière qu'il entoure.
#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub outer: Vec<Vec2>,
    pub islands: Vec<Vec<Vec2>>,
}

impl Cut {
    pub fn area(&self) -> f64 {
        signed_area(&self.outer).abs()
            - self
                .islands
                .iter()
                .map(|c| signed_area(c).abs())
                .sum::<f64>()
    }
}

/// Union des perforations, coupée par la zone (`zone` : contours d'une
/// forme, extérieur puis trous) et privée des régions `keepouts`.
pub fn cut(holes: &[Vec<Vec2>], zone: &[Vec<Vec2>], keepouts: &[Vec<Vec2>]) -> Vec<Cut> {
    if holes.is_empty() {
        return Vec::new();
    }
    let subj: Vec<Vec<P>> = holes.iter().map(|c| to_p(c)).collect();
    let clip: Vec<Vec<P>> = zone.iter().map(|c| to_p(c)).collect();
    let mut shapes = FloatOverlay::with_subj_and_clip(&subj, &clip)
        .overlay(OverlayRule::Intersect, FillRule::NonZero);
    if !keepouts.is_empty() && !shapes.is_empty() {
        let k: Vec<Vec<P>> = keepouts.iter().map(|c| to_p(c)).collect();
        shapes = FloatOverlay::with_subj_and_clip(&shapes, &k)
            .overlay(OverlayRule::Difference, FillRule::NonZero);
    }
    shapes
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(|s| {
            let mut it = s.into_iter();
            let outer = from_p(&it.next().unwrap());
            Cut {
                outer,
                islands: it.map(|c| from_p(&c)).collect(),
            }
        })
        .collect()
}

/// Formes (contour extérieur puis trous), comme les rend `i_overlay`.
pub type Shapes = Vec<Vec<Vec<Vec2>>>;

/// Ajoute (`add`) ou retire les contours `layer` (règle non nulle) des
/// formes `acc`.
pub fn combine(acc: &Shapes, layer: &[Vec<Vec2>], add: bool) -> Shapes {
    let subj: Vec<Vec<Vec<P>>> = acc
        .iter()
        .map(|s| s.iter().map(|c| to_p(c)).collect())
        .collect();
    let clip: Vec<Vec<P>> = layer.iter().map(|c| to_p(c)).collect();
    let rule = if add {
        OverlayRule::Union
    } else {
        OverlayRule::Difference
    };
    FloatOverlay::with_subj_and_clip(&subj, &clip)
        .overlay(rule, FillRule::NonZero)
        .into_iter()
        .filter(|s| !s.is_empty())
        .map(|s| s.into_iter().map(|c| from_p(&c)).collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, s: f64) -> Vec<Vec2> {
        vec![
            Vec2::new(x, y),
            Vec2::new(x + s, y),
            Vec2::new(x + s, y + s),
            Vec2::new(x, y + s),
        ]
    }

    #[test]
    fn overlapping_holes_merge() {
        let r = cut(
            &[square(0.0, 0.0, 2.0), square(1.0, 0.0, 2.0)],
            &[square(-10.0, -10.0, 20.0)],
            &[],
        );
        assert_eq!(r.len(), 1);
        assert!((r[0].area() - 6.0).abs() < 1e-6);
    }

    #[test]
    fn holes_are_clipped_by_the_zone() {
        let r = cut(&[square(-1.0, -1.0, 2.0)], &[square(0.0, 0.0, 10.0)], &[]);
        assert!((r[0].area() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_ring_of_holes_leaves_an_island() {
        let ring = [square(0.0, 0.0, 6.0)];
        let inner = square(2.0, 2.0, 2.0);
        // Anneau = carré 6 × 6 moins carré 2 × 2 (même forme, trou à l'envers).
        let mut hole = inner.clone();
        hole.reverse();
        let r = cut(&[ring[0].clone(), hole], &[square(-10.0, -10.0, 30.0)], &[]);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].islands.len(), 1);
        assert!((r[0].area() - 32.0).abs() < 1e-6);
    }

    #[test]
    fn keepouts_are_removed() {
        let r = cut(
            &[square(0.0, 0.0, 10.0)],
            &[square(-10.0, -10.0, 30.0)],
            &[square(0.0, 0.0, 5.0)],
        );
        let total: f64 = r.iter().map(Cut::area).sum();
        assert!((total - 75.0).abs() < 1e-6);
    }

    #[test]
    fn layers_add_and_subtract() {
        let a = combine(&Vec::new(), &[square(0.0, 0.0, 4.0)], true);
        let b = combine(&a, &[square(2.0, 0.0, 4.0)], true);
        assert_eq!(b.len(), 1);
        assert!((signed_area(&b[0][0]).abs() - 24.0).abs() < 1e-6);
        let c = combine(&b, &[square(1.0, 1.0, 2.0)], false);
        let area: f64 = c[0].iter().map(|r| signed_area(r)).sum::<f64>();
        assert!((area.abs() - 20.0).abs() < 1e-6, "{area}");
    }

    #[test]
    fn insets_keep_holes_and_split() {
        // Carré 20 × 20 percé d'un carré 4 × 4 : la boucle du trou grandit.
        let r = region(&[square(0.0, 0.0, 20.0)], &[square(8.0, 8.0, 4.0)]);
        let loops: Vec<Vec<Vec2>> = inset(&r, 2.0).into_iter().flatten().collect();
        assert_eq!(loops.len(), 2);
        let outer = loops.iter().find(|c| signed_area(c) > 0.0).unwrap();
        assert!((signed_area(outer) - 256.0).abs() < 1e-3);
        let hole = loops.iter().find(|c| signed_area(c) < 0.0).unwrap();
        // Carré 8 × 8 aux coins arrondis de rayon 2.
        let a = 64.0 - (4.0 - std::f64::consts::PI) * 4.0;
        assert!(
            (signed_area(hole).abs() - a).abs() < 0.01,
            "{}",
            signed_area(hole)
        );
        // Haltère : deux carrés reliés par un col de 2 mm, scindée.
        let mut dumbbell = square(0.0, 0.0, 10.0);
        dumbbell.splice(
            2..2,
            [
                Vec2::new(10.0, 4.0),
                Vec2::new(20.0, 4.0),
                Vec2::new(20.0, 0.0),
                Vec2::new(30.0, 0.0),
                Vec2::new(30.0, 10.0),
                Vec2::new(20.0, 10.0),
                Vec2::new(20.0, 6.0),
                Vec2::new(10.0, 6.0),
            ],
        );
        let r = region(&[dumbbell], &[]);
        assert_eq!(r.len(), 1);
        assert_eq!(inset(&r, 2.0).len(), 2);
        assert!(inset(&r, 6.0).is_empty());
        // Par pas successifs : même résultat.
        let area = |s: Shapes| s.iter().flatten().map(|c| signed_area(c)).sum::<f64>();
        let (a, b) = (area(inset(&inset(&r, 0.5), 1.5)), area(inset(&r, 2.0)));
        assert!((a - b).abs() < 1e-2, "{a} {b}");
    }

    #[test]
    fn negative_offset_shrinks() {
        let o = offset(&[square(0.0, 0.0, 10.0)], -1.0);
        assert!((signed_area(&o[0]).abs() - 64.0).abs() < 1e-3);
        let g = offset(&[square(0.0, 0.0, 10.0)], 1.0);
        assert!(signed_area(&g[0]).abs() > 100.0 + 40.0 - 1e-6);
    }
}
