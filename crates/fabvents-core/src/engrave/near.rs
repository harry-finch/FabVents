//! Traits voisins trop proches : plus petite distance entre deux traits
//! d'un calque qui ne se croisent pas, quand elle est sous l'épaisseur
//! d'outil (les traits s'y confondraient à la gravure).
//!
//! Les traits sont regroupés par courbe d'origine (la courbe du générateur
//! dont la découpe les a tirés). Deux courbes qui se croisent dans le
//! masque (grain d'orge, moiré, clous de Paris, copies d'un spirographe) se
//! touchent par construction : leurs rapprochements ne comptent pas, même
//! quand le croisement tombe sous une perforation. Les croisements sont
//! cherchés sur les courbes entières, avant la découpe ([`crossings`]).
//! Une courbe se compare aussi à elle-même (spires d'une spirale), hors des
//! voisinages immédiats le long d'un même trait, sauf si elle se recoupe.
//! Un bout de trait coupé par la région (bord du masque, garde d'une
//! perforation) ne compte pas non plus.
//!
//! Mesure : les segments, recoupés en morceaux d'au plus une maille, sont
//! rangés par leur milieu dans une grille ; chaque morceau n'est comparé
//! qu'aux morceaux des mailles voisines (comme la mesure des nervures).

use super::Polyline;
use crate::geom::{dist_point_segment, dist_segment_segment, Vec2};
use std::collections::{HashMap, HashSet};

/// Distance sous laquelle deux morceaux se croisent (mm).
const CROSS: f64 = 1e-9;

/// Maille de la recherche des croisements (mm).
const CROSS_CELL: f64 = 1.0;

/// D'où vient un trait : indice de la courbe du générateur dont la
/// découpe l'a tiré, et bouts (début, fin) coupés par la région.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Trace {
    pub origin: u32,
    pub cut: [bool; 2],
}

struct Piece {
    a: Vec2,
    b: Vec2,
    /// `a`, `b` sont des bouts coupés.
    cut: [bool; 2],
    stroke: u32,
    origin: u32,
    /// Rang du morceau le long de son trait.
    rank: u32,
    /// Abscisse curviligne du début du morceau le long de son trait.
    s: f64,
    len: f64,
}

/// Morceaux d'au plus `cell` des traits, et (longueur, fermé, nombre de
/// morceaux) de chaque trait.
type Pieces = (Vec<Piece>, Vec<(f64, bool, u32)>);

fn pieces(lines: &[Polyline], traces: &[Trace], cell: f64) -> Pieces {
    let mut out: Vec<Piece> = Vec::new();
    let mut totals = Vec::with_capacity(lines.len());
    for (k, l) in lines.iter().enumerate() {
        let tr = traces.get(k).copied().unwrap_or(Trace {
            origin: k as u32,
            cut: [false, false],
        });
        let n = l.points.len();
        let mut s = 0.0;
        let mut rank = 0;
        let segs = if l.closed && n > 2 {
            n
        } else {
            n.saturating_sub(1)
        };
        for i in 0..segs {
            let (a, b) = (l.points[i], l.points[(i + 1) % n]);
            let len = a.distance(b);
            let parts = (len / cell).ceil().max(1.0) as usize;
            for j in 0..parts {
                let pl = len / parts as f64;
                out.push(Piece {
                    a: a.lerp(b, j as f64 / parts as f64),
                    b: a.lerp(b, (j + 1) as f64 / parts as f64),
                    cut: [
                        !l.closed && tr.cut[0] && i == 0 && j == 0,
                        !l.closed && tr.cut[1] && i + 1 == segs && j + 1 == parts,
                    ],
                    stroke: k as u32,
                    origin: tr.origin,
                    rank,
                    s,
                    len: pl,
                });
                s += pl;
                rank += 1;
            }
        }
        totals.push((s, l.closed, rank));
    }
    (out, totals)
}

fn key(p: Vec2, cell: f64) -> (i64, i64) {
    ((p.x / cell).floor() as i64, (p.y / cell).floor() as i64)
}

/// Grille des morceaux, par la maille de leur milieu.
fn grid(pieces: &[Piece], cell: f64) -> HashMap<(i64, i64), Vec<u32>> {
    let mut g: HashMap<(i64, i64), Vec<u32>> = HashMap::new();
    for (i, p) in pieces.iter().enumerate() {
        g.entry(key(p.a.lerp(p.b, 0.5), cell))
            .or_default()
            .push(i as u32);
    }
    g
}

/// Chaque paire de morceaux (i < j) dont les milieux sont à `reach`
/// mailles au plus.
fn each_pair(
    pieces: &[Piece],
    grid: &HashMap<(i64, i64), Vec<u32>>,
    cell: f64,
    reach: i64,
    mut f: impl FnMut(&Piece, &Piece),
) {
    for (i, p) in pieces.iter().enumerate() {
        let (cx, cy) = key(p.a.lerp(p.b, 0.5), cell);
        for gx in cx - reach..=cx + reach {
            for gy in cy - reach..=cy + reach {
                let Some(list) = grid.get(&(gx, gy)) else {
                    continue;
                };
                for &j in list {
                    if (j as usize) > i {
                        f(p, &pieces[j as usize]);
                    }
                }
            }
        }
    }
}

fn pair(p: &Piece, q: &Piece) -> (u32, u32) {
    if p.origin <= q.origin {
        (p.origin, q.origin)
    } else {
        (q.origin, p.origin)
    }
}

/// Paires (triées) de courbes du générateur qui se croisent ou se
/// touchent (à `touch` près) en un point où `inside` est vrai ; (k, k) :
/// la courbe k se recoupe. `curves` : les courbes entières, simplifiées à
/// `touch / 2` près (deux courbes qui se croisent sous un angle très
/// faible peuvent ne plus se croiser une fois simplifiées, mais restent à
/// `touch` l'une de l'autre).
pub fn crossings(
    curves: &[Polyline],
    touch: f64,
    inside: &dyn Fn(Vec2) -> bool,
) -> Vec<(u32, u32)> {
    let (pieces, totals) = pieces(curves, &[], CROSS_CELL);
    let g = grid(&pieces, CROSS_CELL);
    let mut out: HashSet<(u32, u32)> = HashSet::new();
    each_pair(&pieces, &g, CROSS_CELL, 1, |p, q| {
        if p.stroke == q.stroke {
            // Morceaux qui se suivent : ils se touchent par leur bout.
            let gap = p.rank.abs_diff(q.rank);
            let (_, closed, n) = totals[p.stroke as usize];
            if gap <= 1 || (closed && gap + 1 >= n) {
                return;
            }
        }
        let pr = pair(p, q);
        if !out.contains(&pr)
            && dist_segment_segment(p.a, p.b, q.a, q.b) <= touch.max(CROSS)
            && inside(p.a.lerp(p.b, 0.5))
        {
            out.insert(pr);
        }
    });
    let mut v: Vec<(u32, u32)> = out.into_iter().collect();
    v.sort_unstable();
    v
}

/// Plus petite distance (< `limit`) entre deux traits voisins dont les
/// courbes d'origine ne se croisent pas (`crossing`, paires triées, voir
/// [`crossings`] ; un croisement entre traits découpés s'y ajoute), hors
/// des bouts coupés (`traces` : une par trait) ; `None` si aucune n'est
/// sous `limit`.
pub fn closest(
    lines: &[Polyline],
    traces: &[Trace],
    crossing: &[(u32, u32)],
    limit: f64,
) -> Option<f64> {
    if limit.is_nan() || limit <= 0.0 || lines.is_empty() {
        return None;
    }
    let cell = (4.0 * limit).max(0.25);
    let (pieces, totals) = pieces(lines, traces, cell);
    let g = grid(&pieces, cell);
    // Deux morceaux à moins de `limit` ont leurs milieux à moins de
    // limit + une maille.
    let reach = ((limit + cell) / cell).ceil() as i64;
    let crosses = |pr: &(u32, u32)| crossing.binary_search(pr).is_ok();
    let mut found: HashSet<(u32, u32)> = HashSet::new();
    let mut near: HashMap<(u32, u32), f64> = HashMap::new();
    each_pair(&pieces, &g, cell, reach, |p, q| {
        let pr = pair(p, q);
        if crosses(&pr) {
            return;
        }
        if p.stroke == q.stroke {
            // Écart le long du trait entre les deux morceaux.
            let (lo, hi) = if p.s <= q.s { (p, q) } else { (q, p) };
            let mut gap = hi.s - (lo.s + lo.len);
            let (total, closed, _) = totals[p.stroke as usize];
            if closed {
                gap = gap.min(total - (hi.s + hi.len) + lo.s);
            }
            if gap <= 2.0 * limit + 1e-9 {
                return;
            }
        }
        // Nulle à l'arrondi près : les traits se croisent (un croisement
        // peut tomber entre deux morceaux).
        if dist_segment_segment(p.a, p.b, q.a, q.b) <= CROSS {
            found.insert(pr);
            return;
        }
        // Sans croisement, la distance est celle d'un bout à l'autre
        // morceau : les bouts coupés sont écartés.
        let mut d = f64::INFINITY;
        for (x, cut, (u, v)) in [
            (p.a, p.cut[0], (q.a, q.b)),
            (p.b, p.cut[1], (q.a, q.b)),
            (q.a, q.cut[0], (p.a, p.b)),
            (q.b, q.cut[1], (p.a, p.b)),
        ] {
            if !cut {
                d = d.min(dist_point_segment(x, u, v));
            }
        }
        if d < limit {
            let e = near.entry(pr).or_insert(d);
            if d < *e {
                *e = d;
            }
        }
    });
    near.into_iter()
        .filter(|(pr, _)| !found.contains(pr))
        .map(|(_, d)| d)
        .reduce(f64::min)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tr(origins: &[u32]) -> Vec<Trace> {
        origins
            .iter()
            .map(|&origin| Trace {
                origin,
                cut: [false, false],
            })
            .collect()
    }

    fn line(a: (f64, f64), b: (f64, f64)) -> Polyline {
        Polyline::open(vec![Vec2::new(a.0, a.1), Vec2::new(b.0, b.1)])
    }

    #[test]
    fn parallel_strokes_report_their_gap() {
        let lines = vec![
            line((0.0, 0.0), (10.0, 0.0)),
            line((0.0, 0.08), (10.0, 0.08)),
        ];
        let d = closest(&lines, &tr(&[0, 1]), &[], 0.1).unwrap();
        assert!((d - 0.08).abs() < 1e-12);
        assert_eq!(closest(&lines, &tr(&[0, 1]), &[], 0.05), None);
    }

    #[test]
    fn crossing_strokes_do_not_count() {
        let lines = vec![
            line((0.0, 0.0), (10.0, 0.0)),
            line((0.0, -0.5), (10.0, 0.5)),
        ];
        assert_eq!(closest(&lines, &tr(&[0, 1]), &[], 0.1), None);
        // Morceaux de deux courbes qui se croisent ailleurs : ignorés.
        let cut = vec![
            line((0.0, 0.0), (4.95, 0.0)),
            line((5.0, 0.03), (10.0, 0.03)),
        ];
        assert!(closest(&cut, &tr(&[0, 1]), &[], 0.1).is_some());
        assert_eq!(closest(&cut, &tr(&[0, 1]), &[(0, 1)], 0.1), None);
        let mut both = cut.clone();
        both.push(line((20.0, -1.0), (20.0, 1.0)));
        both.push(line((19.0, 0.0), (21.0, 0.0)));
        assert_eq!(closest(&both, &tr(&[0, 1, 0, 1]), &[], 0.1), None);
        // Bouts coupés côte à côte.
        let ends = vec![line((0.0, 0.0), (5.0, 0.0)), line((5.05, 0.0), (5.05, 5.0))];
        assert!(closest(&ends, &tr(&[0, 1]), &[], 0.1).is_some());
        let cut = [
            Trace {
                origin: 0,
                cut: [false, true],
            },
            Trace {
                origin: 1,
                cut: [true, false],
            },
        ];
        assert_eq!(closest(&ends, &cut, &[], 0.1), None);
    }

    #[test]
    fn crossings_are_found_inside_the_mask_only() {
        let curves = vec![
            line((0.0, 0.0), (10.0, 0.0)),
            line((5.0, -1.0), (5.0, 1.0)),
            line((0.0, 3.0), (10.0, 3.0)),
            line((20.0, -1.0), (20.0, 5.0)),
            line((0.0, 4.0), (30.0, 4.0)),
        ];
        let all = crossings(&curves, 0.0, &|_| true);
        assert_eq!(all, vec![(0, 1), (3, 4)]);
        let left = crossings(&curves, 0.0, &|p| p.x < 10.0);
        assert_eq!(left, vec![(0, 1)]);
        // Courbes qui se frôlent à la tolérance près : elles se touchent.
        let graze = vec![
            line((0.0, 0.0), (10.0, 0.0)),
            line((0.0, 0.008), (10.0, 0.008)),
        ];
        assert!(crossings(&graze, 0.0, &|_| true).is_empty());
        assert_eq!(crossings(&graze, 0.01, &|_| true), vec![(0, 1)]);
        // Boucle en huit : se recoupe.
        let eight = Polyline::open(vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(4.0, 4.0),
            Vec2::new(4.0, 0.0),
            Vec2::new(0.0, 4.0),
        ]);
        assert_eq!(crossings(&[eight], 0.0, &|_| true), vec![(0, 0)]);
    }

    #[test]
    fn a_stroke_folding_back_on_itself_counts() {
        // Épingle : aller et retour à 0,05 mm.
        let pin = Polyline::open(vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 0.05),
            Vec2::new(0.0, 0.05),
        ]);
        let d = closest(&[pin], &tr(&[0]), &[], 0.1).unwrap();
        assert!((d - 0.05).abs() < 1e-12);
        // Un cercle seul : rien.
        let circle = Polyline {
            points: (0..200)
                .map(|i| Vec2::from_angle(i as f64 * std::f64::consts::TAU / 200.0) * 3.0)
                .collect(),
            closed: true,
        };
        assert_eq!(closest(&[circle], &tr(&[0]), &[], 0.1), None);
    }
}
