//! Découpe de polylignes par une région (contours en lecture pair-impair) :
//! seuls restent les morceaux à l'intérieur, dans le sens et l'ordre de la
//! polyligne, avec ses sommets d'origine et les points de coupe exacts.
//!
//! Les arêtes de la région sont rangées dans une grille. Les points de
//! coupe sont les intersections des segments avec les arêtes ; chaque
//! intervalle entre deux coupes est jugé par son premier milieu de segment
//! (rayon horizontal, règle des demi-ouverts), ce qui reste juste quand un
//! trait passe par un sommet ou longe une arête.

use super::Polyline;
use crate::geom::Vec2;

/// Morceau plus court que cela (mm) : écarté (contact tangent).
const MIN_PIECE: f64 = 1e-3;

pub struct Clipper {
    edges: Vec<(Vec2, Vec2)>,
    origin: Vec2,
    cell: f64,
    cols: usize,
    rows: usize,
    /// Début des arêtes de chaque case dans `items` (format CSR).
    start: Vec<u32>,
    items: Vec<u32>,
    /// Dernière requête qui a vu chaque arête (dédoublonnage).
    stamp: Vec<u32>,
    tick: u32,
}

impl Clipper {
    /// Région donnée par ses contours fermés (pair-impair).
    pub fn new(contours: &[Vec<Vec2>]) -> Clipper {
        let mut edges = Vec::new();
        for c in contours {
            let n = c.len();
            if n < 3 {
                continue;
            }
            for i in 0..n {
                let (a, b) = (c[i], c[(i + 1) % n]);
                if a != b {
                    edges.push((a, b));
                }
            }
        }
        let mut lo = Vec2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for &(a, b) in &edges {
            for p in [a, b] {
                lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
                hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
            }
        }
        if edges.is_empty() {
            return Clipper {
                edges,
                origin: Vec2::ZERO,
                cell: 1.0,
                cols: 0,
                rows: 0,
                start: vec![0],
                items: Vec::new(),
                stamp: Vec::new(),
                tick: 0,
            };
        }
        let (w, h) = ((hi.x - lo.x).max(1e-9), (hi.y - lo.y).max(1e-9));
        let cell = (2.0 * (w * h / edges.len() as f64).sqrt())
            .max(w.max(h) / 1024.0)
            .max(1e-6);
        let cols = ((w / cell).ceil() as usize).max(1);
        let rows = ((h / cell).ceil() as usize).max(1);
        let mut c = Clipper {
            edges,
            origin: lo,
            cell,
            cols,
            rows,
            start: Vec::new(),
            items: Vec::new(),
            stamp: Vec::new(),
            tick: 0,
        };
        let mut count = vec![0u32; cols * rows + 1];
        for &(a, b) in &c.edges {
            let (c0, c1, r0, r1) = c.span(a, b);
            for r in r0..=r1 {
                for k in c0..=c1 {
                    count[r * cols + k] += 1;
                }
            }
        }
        let mut start = vec![0u32; cols * rows + 1];
        for i in 0..cols * rows {
            start[i + 1] = start[i] + count[i];
        }
        let mut fill = start.clone();
        let mut items = vec![0u32; start[cols * rows] as usize];
        for (e, &(a, b)) in c.edges.iter().enumerate() {
            let (c0, c1, r0, r1) = c.span(a, b);
            for r in r0..=r1 {
                for k in c0..=c1 {
                    let i = r * cols + k;
                    items[fill[i] as usize] = e as u32;
                    fill[i] += 1;
                }
            }
        }
        c.stamp = vec![0; c.edges.len()];
        c.start = start;
        c.items = items;
        c
    }

    fn col(&self, x: f64) -> usize {
        (((x - self.origin.x) / self.cell).floor().max(0.0) as usize).min(self.cols - 1)
    }

    fn row(&self, y: f64) -> usize {
        (((y - self.origin.y) / self.cell).floor().max(0.0) as usize).min(self.rows - 1)
    }

    /// Cases couvertes par la boîte du segment.
    fn span(&self, a: Vec2, b: Vec2) -> (usize, usize, usize, usize) {
        (
            self.col(a.x.min(b.x)),
            self.col(a.x.max(b.x)),
            self.row(a.y.min(b.y)),
            self.row(a.y.max(b.y)),
        )
    }

    fn cell_edges(&self, r: usize, k: usize) -> &[u32] {
        let i = r * self.cols + k;
        &self.items[self.start[i] as usize..self.start[i + 1] as usize]
    }

    /// Point dans la région (pair-impair) : rayon vers les x croissants,
    /// chaque traversée comptée dans la case où elle tombe.
    pub fn contains(&self, p: Vec2) -> bool {
        if self.edges.is_empty() {
            return false;
        }
        let hi_y = self.origin.y + self.rows as f64 * self.cell;
        let hi_x = self.origin.x + self.cols as f64 * self.cell;
        if p.y < self.origin.y || p.y > hi_y || p.x > hi_x {
            return false;
        }
        let r = self.row(p.y);
        let c0 = self.col(p.x);
        let mut inside = false;
        for k in c0..self.cols {
            for &e in self.cell_edges(r, k) {
                let (a, b) = self.edges[e as usize];
                if (a.y > p.y) != (b.y > p.y) {
                    let x = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
                    if x > p.x && self.col(x) == k {
                        inside = !inside;
                    }
                }
            }
        }
        inside
    }

    /// Paramètres (0 à 1) des intersections du segment `[a, b]` avec les
    /// arêtes de la région.
    fn crossings(&mut self, a: Vec2, b: Vec2, out: &mut Vec<f64>) {
        out.clear();
        if self.edges.is_empty() {
            return;
        }
        self.tick = self.tick.wrapping_add(1);
        if self.tick == 0 {
            self.stamp.iter_mut().for_each(|s| *s = 0);
            self.tick = 1;
        }
        let r = b - a;
        let len = r.length();
        // Long segment : boîtes de morceaux d'au plus huit cases.
        let chunks = ((len / (8.0 * self.cell)).ceil() as usize).max(1);
        for j in 0..chunks {
            let p0 = a + r * (j as f64 / chunks as f64);
            let p1 = a + r * ((j + 1) as f64 / chunks as f64);
            let (c0, c1, r0, r1) = self.span(p0, p1);
            for row in r0..=r1 {
                for k in c0..=c1 {
                    let i = row * self.cols + k;
                    for idx in self.start[i]..self.start[i + 1] {
                        let e = self.items[idx as usize] as usize;
                        if self.stamp[e] == self.tick {
                            continue;
                        }
                        self.stamp[e] = self.tick;
                        let (p, q) = self.edges[e];
                        let s = q - p;
                        let den = r.cross(s);
                        if den.abs() <= 1e-18 * (len * s.length()).max(1e-300) {
                            continue;
                        }
                        let ap = p - a;
                        let t = ap.cross(s) / den;
                        let u = ap.cross(r) / den;
                        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                            out.push(t);
                        }
                    }
                }
            }
        }
        out.sort_by(f64::total_cmp);
    }

    /// Morceaux de la polyligne dans la région, dans son ordre et son sens.
    /// Une polyligne fermée entièrement dedans reste fermée ; coupée, ses
    /// morceaux sont ouverts (le morceau qui passe par le départ est
    /// d'un seul tenant).
    pub fn clip(&mut self, line: &Polyline) -> Vec<Polyline> {
        let mut pts = line.points.clone();
        if pts.len() < 2 {
            return Vec::new();
        }
        if line.closed {
            pts.push(pts[0]);
        }
        // Suite des points (sommets et coupes) et indices des coupes.
        let mut seq: Vec<Vec2> = Vec::with_capacity(pts.len() + 8);
        let mut cuts: Vec<usize> = Vec::new();
        let mut ts = Vec::new();
        seq.push(pts[0]);
        let mark = |cuts: &mut Vec<usize>, i: usize| {
            if cuts.last() != Some(&i) {
                cuts.push(i);
            }
        };
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            if a == b {
                continue;
            }
            self.crossings(a, b, &mut ts);
            let mut at_b = false;
            for &t in &ts {
                if t <= 1e-12 {
                    mark(&mut cuts, seq.len() - 1);
                } else if t >= 1.0 - 1e-12 {
                    at_b = true;
                } else {
                    let q = a + (b - a) * t;
                    if q != *seq.last().unwrap() {
                        seq.push(q);
                    }
                    mark(&mut cuts, seq.len() - 1);
                }
            }
            if b != *seq.last().unwrap() {
                seq.push(b);
            }
            if at_b {
                mark(&mut cuts, seq.len() - 1);
            }
        }
        let last = seq.len() - 1;
        let mut bounds = Vec::with_capacity(cuts.len() + 2);
        bounds.push(0);
        for &c in &cuts {
            if c != *bounds.last().unwrap() {
                bounds.push(c);
            }
        }
        if *bounds.last().unwrap() != last {
            bounds.push(last);
        }
        let mut pieces: Vec<Vec<Vec2>> = Vec::new();
        let mut cur: Option<Vec<Vec2>> = None;
        let (mut first_in, mut last_in) = (false, false);
        for (n, w) in bounds.windows(2).enumerate() {
            let (s, e) = (w[0], w[1]);
            let mid = (s..e)
                .find(|&j| seq[j] != seq[j + 1])
                .map(|j| seq[j].lerp(seq[j + 1], 0.5));
            let Some(mid) = mid else { continue };
            let inside = self.contains(mid);
            if n == 0 {
                first_in = inside;
            }
            if e == last {
                last_in = inside;
            }
            if inside {
                match &mut cur {
                    Some(c) => c.extend_from_slice(&seq[s + 1..=e]),
                    None => cur = Some(seq[s..=e].to_vec()),
                }
            } else if let Some(c) = cur.take() {
                pieces.push(c);
            }
        }
        if let Some(c) = cur.take() {
            pieces.push(c);
        }
        let mut out: Vec<Polyline> = Vec::new();
        if line.closed && first_in && last_in && !pieces.is_empty() {
            if pieces.len() == 1 {
                // Toute la boucle est dedans.
                let mut p = pieces.pop().unwrap();
                p.pop();
                if p.len() >= 3 {
                    out.push(Polyline {
                        points: p,
                        closed: true,
                    });
                }
                return out;
            }
            // Le dernier morceau rejoint le premier à travers le départ.
            let first = pieces.remove(0);
            let tail = pieces.last_mut().unwrap();
            tail.extend_from_slice(&first[1..]);
        }
        for p in pieces {
            if super::path_length(&p, false) >= MIN_PIECE {
                out.push(Polyline::open(p));
            }
        }
        out
    }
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
    fn a_line_through_a_square_with_a_hole() {
        let mut c = Clipper::new(&[square(0.0, 0.0, 10.0), square(4.0, 4.0, 2.0)]);
        assert!(c.contains(Vec2::new(1.0, 1.0)));
        assert!(!c.contains(Vec2::new(5.0, 5.0)));
        assert!(!c.contains(Vec2::new(11.0, 5.0)));
        let line = Polyline::open(vec![Vec2::new(-1.0, 5.0), Vec2::new(12.0, 5.0)]);
        let out = c.clip(&line);
        assert_eq!(out.len(), 2);
        assert_eq!(
            out[0].points,
            vec![Vec2::new(0.0, 5.0), Vec2::new(4.0, 5.0)]
        );
        assert_eq!(
            out[1].points,
            vec![Vec2::new(6.0, 5.0), Vec2::new(10.0, 5.0)]
        );
        // Sens gardé.
        let back = Polyline::open(vec![Vec2::new(12.0, 5.0), Vec2::new(-1.0, 5.0)]);
        let out = c.clip(&back);
        assert_eq!(out[0].points[0], Vec2::new(10.0, 5.0));
    }

    #[test]
    fn vertices_and_edges_on_the_boundary() {
        let mut c = Clipper::new(&[square(0.0, 0.0, 10.0)]);
        // Passe par deux coins (diagonale).
        let out = c.clip(&Polyline::open(vec![
            Vec2::new(-2.0, -2.0),
            Vec2::new(12.0, 12.0),
        ]));
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].points.first(), Some(&Vec2::new(0.0, 0.0)));
        assert_eq!(out[0].points.last(), Some(&Vec2::new(10.0, 10.0)));
        // Tangente à un coin : rien.
        let out = c.clip(&Polyline::open(vec![
            Vec2::new(-5.0, 5.0),
            Vec2::new(0.0, 0.0),
            Vec2::new(5.0, -5.0),
        ]));
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn closed_loops_stay_closed_or_join_through_their_start() {
        let mut c = Clipper::new(&[square(0.0, 0.0, 10.0)]);
        let inside = Polyline {
            points: square(2.0, 2.0, 3.0),
            closed: true,
        };
        let out = c.clip(&inside);
        assert_eq!(out, vec![inside]);
        // Boucle qui déborde à droite, départ dedans : un seul morceau.
        let over = Polyline {
            points: square(5.0, 2.0, 10.0),
            closed: true,
        };
        let out = c.clip(&over);
        assert_eq!(out.len(), 1);
        assert!(!out[0].closed);
        assert_eq!(
            out[0].points,
            vec![
                Vec2::new(5.0, 10.0),
                Vec2::new(5.0, 2.0),
                Vec2::new(10.0, 2.0)
            ]
        );
    }
}
