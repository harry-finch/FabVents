//! Ordre de gravure : plus proche voisin depuis le coin bas gauche de la
//! plaque. Un trait ouvert peut être pris par l'un ou l'autre bout (sens
//! alterné), un trait fermé par n'importe lequel de ses sommets. Les
//! candidats (bouts, sommets des traits fermés) sont rangés dans une
//! grille ; à égalité, le plus petit indice gagne (ordre déterministe).

use super::{Polyline, Stroke};
use crate::geom::Vec2;

/// Longueur des déplacements à vide de traits pris dans l'ordre donné,
/// depuis `start`.
pub fn travel(strokes: &[Stroke], start: Vec2) -> f64 {
    let mut at = start;
    let mut t = 0.0;
    for s in strokes {
        if s.points.is_empty() {
            continue;
        }
        t += at.distance(s.start());
        at = s.end();
    }
    t
}

/// Candidat : point d'attaque possible d'un trait.
#[derive(Clone, Copy)]
struct Entry {
    p: Vec2,
    stroke: u32,
    /// Sommet d'attaque (trait fermé) ; pour un trait ouvert, 0 = début,
    /// 1 = fin (trait parcouru à l'envers).
    vertex: u32,
}

struct Grid {
    origin: Vec2,
    cell: f64,
    cols: usize,
    rows: usize,
    start: Vec<u32>,
    items: Vec<Entry>,
}

impl Grid {
    fn new(entries: Vec<Entry>) -> Grid {
        let mut lo = Vec2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for e in &entries {
            lo = Vec2::new(lo.x.min(e.p.x), lo.y.min(e.p.y));
            hi = Vec2::new(hi.x.max(e.p.x), hi.y.max(e.p.y));
        }
        let (w, h) = ((hi.x - lo.x).max(1e-6), (hi.y - lo.y).max(1e-6));
        let cell = (w * h / entries.len().max(1) as f64)
            .sqrt()
            .max(w.max(h) / 512.0)
            .max(1e-6);
        let cols = ((w / cell).floor() as usize + 1).min(1024);
        let rows = ((h / cell).floor() as usize + 1).min(1024);
        let mut g = Grid {
            origin: lo,
            cell,
            cols,
            rows,
            start: vec![0; cols * rows + 1],
            items: Vec::new(),
        };
        let mut count = vec![0u32; cols * rows];
        for e in &entries {
            count[g.index(e.p)] += 1;
        }
        for (i, n) in count.iter().enumerate() {
            g.start[i + 1] = g.start[i] + n;
        }
        let mut fill = g.start.clone();
        let mut items = vec![
            Entry {
                p: Vec2::ZERO,
                stroke: 0,
                vertex: 0
            };
            entries.len()
        ];
        for e in entries {
            let i = g.index(e.p);
            items[fill[i] as usize] = e;
            fill[i] += 1;
        }
        g.items = items;
        g
    }

    fn cr(&self, p: Vec2) -> (usize, usize) {
        let c = ((p.x - self.origin.x) / self.cell).floor();
        let r = ((p.y - self.origin.y) / self.cell).floor();
        (
            (c.max(0.0) as usize).min(self.cols - 1),
            (r.max(0.0) as usize).min(self.rows - 1),
        )
    }

    fn index(&self, p: Vec2) -> usize {
        let (c, r) = self.cr(p);
        r * self.cols + c
    }

    /// Candidat vivant le plus proche de `p`.
    fn nearest(&self, p: Vec2, done: &[bool]) -> Option<Entry> {
        let (pc, pr) = self.cr(p);
        let mut best: Option<(f64, Entry)> = None;
        // Au-delà, l'anneau sort de la grille.
        let max_ring = pc.max(self.cols - 1 - pc).max(pr).max(self.rows - 1 - pr);
        for ring in 0..=max_ring {
            if let Some((d, _)) = best {
                // Tout candidat de cet anneau est à plus de (ring - 1) cases.
                let bound = (ring as f64 - 1.0) * self.cell;
                if bound > d {
                    break;
                }
            }
            let (r0, r1) = (pr as i64 - ring as i64, pr as i64 + ring as i64);
            let (c0, c1) = (pc as i64 - ring as i64, pc as i64 + ring as i64);
            for r in r0..=r1 {
                if r < 0 || r >= self.rows as i64 {
                    continue;
                }
                let edge_row = r == r0 || r == r1;
                let mut c = c0;
                while c <= c1 {
                    if c >= 0 && c < self.cols as i64 {
                        let i = r as usize * self.cols + c as usize;
                        for e in &self.items[self.start[i] as usize..self.start[i + 1] as usize] {
                            if done[e.stroke as usize] {
                                continue;
                            }
                            let d = p.distance(e.p);
                            let better = match best {
                                None => true,
                                Some((bd, be)) => {
                                    d < bd
                                        || (d == bd
                                            && (e.stroke, e.vertex) < (be.stroke, be.vertex))
                                }
                            };
                            if better {
                                best = Some((d, *e));
                            }
                        }
                    }
                    // Lignes intermédiaires : seulement les deux bords.
                    c = if edge_row || c == c1 { c + 1 } else { c1 };
                }
            }
        }
        best.map(|(_, e)| e)
    }
}

/// Traits d'un calque ordonnés depuis `start` ; renvoie aussi le point où
/// l'outil termine.
pub fn order(lines: Vec<Polyline>, layer: usize, start: Vec2) -> (Vec<Stroke>, Vec2) {
    let n = lines.len();
    if n == 0 {
        return (Vec::new(), start);
    }
    let mut entries = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.closed {
            for (k, &p) in l.points.iter().enumerate() {
                entries.push(Entry {
                    p,
                    stroke: i as u32,
                    vertex: k as u32,
                });
            }
        } else {
            entries.push(Entry {
                p: l.points[0],
                stroke: i as u32,
                vertex: 0,
            });
            entries.push(Entry {
                p: l.points[l.points.len() - 1],
                stroke: i as u32,
                vertex: 1,
            });
        }
    }
    let grid = Grid::new(entries);
    let mut done = vec![false; n];
    let mut lines: Vec<Option<Polyline>> = lines.into_iter().map(Some).collect();
    let mut out = Vec::with_capacity(n);
    let mut at = start;
    for _ in 0..n {
        let Some(e) = grid.nearest(at, &done) else {
            break;
        };
        let i = e.stroke as usize;
        done[i] = true;
        let mut l = lines[i].take().expect("trait pris une seule fois");
        if l.closed {
            l.points.rotate_left(e.vertex as usize);
        } else if e.vertex == 1 {
            l.points.reverse();
        }
        let s = Stroke {
            points: l.points,
            closed: l.closed,
            layer,
        };
        at = s.end();
        out.push(s);
    }
    (out, at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: (f64, f64), b: (f64, f64)) -> Polyline {
        Polyline::open(vec![Vec2::new(a.0, a.1), Vec2::new(b.0, b.1)])
    }

    #[test]
    fn alternates_directions_and_picks_the_nearest() {
        let lines: Vec<Polyline> = (0..10)
            .map(|k| line((0.0, k as f64), (100.0, k as f64)))
            .collect();
        let raw: Vec<Stroke> = lines
            .iter()
            .map(|l| Stroke {
                points: l.points.clone(),
                closed: false,
                layer: 0,
            })
            .collect();
        let (ordered, end) = order(lines, 0, Vec2::ZERO);
        assert_eq!(ordered.len(), 10);
        // Sens alterné : 9 montées de 1 mm.
        assert!((travel(&ordered, Vec2::ZERO) - 9.0).abs() < 1e-9);
        assert!(travel(&raw, Vec2::ZERO) > 900.0);
        assert_eq!(end, Vec2::new(0.0, 9.0));
    }

    #[test]
    fn closed_loops_start_at_their_nearest_vertex() {
        let sq = Polyline {
            points: vec![
                Vec2::new(10.0, 10.0),
                Vec2::new(20.0, 10.0),
                Vec2::new(20.0, 20.0),
                Vec2::new(10.0, 20.0),
            ],
            closed: true,
        };
        let (o, end) = order(vec![sq], 0, Vec2::new(25.0, 25.0));
        assert_eq!(o[0].points[0], Vec2::new(20.0, 20.0));
        assert_eq!(end, Vec2::new(20.0, 20.0));
    }

    #[test]
    fn grid_search_matches_brute_force() {
        // Segments épars : le plus proche voisin de la grille est le vrai.
        let mut rng = crate::rng::Rng::new(7);
        let lines: Vec<Polyline> = (0..400)
            .map(|_| {
                let a = (rng.range(0.0, 300.0), rng.range(0.0, 200.0));
                let b = (a.0 + rng.range(-5.0, 5.0), a.1 + rng.range(-5.0, 5.0));
                line(a, b)
            })
            .collect();
        let (ordered, _) = order(lines.clone(), 0, Vec2::ZERO);
        // Ordre de référence par force brute.
        let mut left: Vec<Option<Polyline>> = lines.into_iter().map(Some).collect();
        let mut at = Vec2::ZERO;
        for s in &ordered {
            let mut best = (f64::INFINITY, 0usize, false);
            for (i, l) in left.iter().enumerate() {
                if let Some(l) = l {
                    for (rev, p) in [(false, l.points[0]), (true, l.points[1])] {
                        let d = at.distance(p);
                        if d < best.0 {
                            best = (d, i, rev);
                        }
                    }
                }
            }
            assert!((at.distance(s.start()) - best.0).abs() < 1e-12);
            left[best.1] = None;
            at = s.end();
        }
    }
}
