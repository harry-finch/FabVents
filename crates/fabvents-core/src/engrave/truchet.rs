//! Truchet gravé (R-051, ADR-0027) : réseau de tuiles carrées, chacune
//! porte deux quarts de cercle de rayon `côté / 2` centrés sur deux coins
//! opposés (ou une diagonale), dans l'une de ses deux orientations. En
//! gravure rien ne tombe : le motif est tracé complet, et les arcs qui se
//! raccordent d'une tuile à l'autre sont **chaînés** en un seul trait.
//!
//! ```text
//! tuile (i, j) : [i·s, (i + 1)·s] × [j·s, (j + 1)·s], repère tourné de
//!                l'angle, origine = centre du générateur + décalage
//! orientation  : canal Forme suivi → B au-dessus de 0,5 ; sinon tirage par
//!                indices (graine, proportion, R-023), avec symétrie
//! graphe       : arcs → nœuds = milieux des côtés (degré ≤ 2 : chemins et
//!                cycles disjoints) ; diagonales → nœuds = coins
//! chaînage     : depuis chaque nœud de degré impair (bords du réseau),
//!                puis les cycles restants (boucles fermées) ; aux coins des
//!                diagonales, le trait continue tout droit s'il le peut
//! ```
//!
//! Les extrémités d'un arc sont les nœuds eux-mêmes, calculés une seule
//! fois à partir de leurs indices entiers : deux arcs qui se raccordent ont
//! la même extrémité, au bit près. Les points intermédiaires suivent le
//! cercle exact (trigonométrie déterministe de [`crate::trig`]) avec une
//! flèche d'au plus `tolérance / 4`. Symétrie : miroir autour des axes du
//! réseau passant par son origine (bord commun des tuiles −1 et 0) ; une
//! tuile reflétée change d'orientation (A ↔ B, pour les arcs comme pour la
//! diagonale).

use super::generate::{GenFrame, Modulation};
use super::{Polyline, MAX_POINTS};
use crate::geom::Vec2;
use crate::project::{EngraveTruchet, TruchetTile};
use crate::trig::cos_sin_deg;

/// Réseau de tuiles qui couvre la boîte du masque.
#[derive(Clone, Copy, Debug)]
pub struct Lattice {
    origin: Vec2,
    cos: f64,
    sin: f64,
    side: f64,
    /// Indices de la première tuile.
    pub i0: i32,
    pub j0: i32,
    /// Nombre de tuiles en largeur et en hauteur.
    pub nx: usize,
    pub ny: usize,
}

impl Lattice {
    /// Réseau du Truchet `t` sur la boîte du repère `f` (`None` : réseau
    /// vide ou démesuré, voir [`tile_count`]).
    pub fn of(t: &EngraveTruchet, f: &GenFrame) -> Option<Lattice> {
        let origin = f.center + Vec2::new(t.offset_x, t.offset_y);
        let (cos, sin) = cos_sin_deg(t.angle);
        let s = t.side;
        let corners = [
            f.min,
            Vec2::new(f.max.x, f.min.y),
            f.max,
            Vec2::new(f.min.x, f.max.y),
        ];
        let mut lo = Vec2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in corners {
            let d = p - origin;
            let q = Vec2::new(d.x * cos + d.y * sin, -d.x * sin + d.y * cos);
            lo = Vec2::new(lo.x.min(q.x), lo.y.min(q.y));
            hi = Vec2::new(hi.x.max(q.x), hi.y.max(q.y));
        }
        let (i0, i1) = ((lo.x / s).floor(), (hi.x / s).ceil());
        let (j0, j1) = ((lo.y / s).floor(), (hi.y / s).ceil());
        let (nx, ny) = ((i1 - i0).max(1.0), (j1 - j0).max(1.0));
        if !(nx * ny).is_finite() || nx * ny > MAX_POINTS as f64 || i0.abs() > 1e9 || j0.abs() > 1e9
        {
            return None;
        }
        Some(Lattice {
            origin,
            cos,
            sin,
            side: s,
            i0: i0 as i32,
            j0: j0 as i32,
            nx: nx as usize,
            ny: ny as usize,
        })
    }

    /// Point du repère du réseau (mm) sur la plaque.
    fn world(&self, q: Vec2) -> Vec2 {
        self.origin
            + Vec2::new(
                q.x * self.cos - q.y * self.sin,
                q.x * self.sin + q.y * self.cos,
            )
    }

    /// Centre de la tuile (i, j) (indices du réseau, pas de la plage).
    pub fn tile_center(&self, i: i32, j: i32) -> Vec2 {
        self.world(Vec2::new(
            (i as f64 + 0.5) * self.side,
            (j as f64 + 0.5) * self.side,
        ))
    }
}

/// Orientation B de la tuile d'indices (i, j) : canal Forme au-dessus de
/// 0,5 s'il est suivi (`morph`), sinon tirage par indices, reflété par la
/// symétrie (une tuile reflétée change d'orientation).
pub fn orientation(t: &EngraveTruchet, i: i32, j: i32, morph: Option<f64>) -> bool {
    if let Some(v) = morph {
        return v > 0.5;
    }
    let (mv, mh) = t.symmetry.mirrors();
    let (ci, fi) = if mv && i < 0 {
        (-1 - i, true)
    } else {
        (i, false)
    };
    let (cj, fj) = if mh && j < 0 {
        (-1 - j, true)
    } else {
        (j, false)
    };
    crate::truchet::draw_b(t.seed, t.proportion, [ci, cj]) ^ fi ^ fj
}

/// Orientations de toutes les tuiles du réseau, rangée par rangée
/// (`[jj * nx + ii]`, ii et jj comptés depuis la première tuile).
pub fn orientations(t: &EngraveTruchet, l: &Lattice, m: &dyn Modulation) -> Vec<bool> {
    let mut out = Vec::with_capacity(l.nx * l.ny);
    for jj in 0..l.ny {
        for ii in 0..l.nx {
            let (i, j) = (l.i0 + ii as i32, l.j0 + jj as i32);
            out.push(orientation(t, i, j, m.morph(l.tile_center(i, j))));
        }
    }
    out
}

/// Une pièce de tuile : arête du graphe entre deux nœuds, et coin du
/// centre de l'arc (indices de coin de la plage ; aucun pour une
/// diagonale).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub a: usize,
    pub b: usize,
    pub corner: Option<(usize, usize)>,
}

/// Graphe des pièces d'un réseau `nx` × `ny` d'orientations `orient`.
/// Arcs : nœuds = milieux des côtés, horizontaux `j·nx + i` (i < nx,
/// j ≤ ny) puis verticaux `nx·(ny + 1) + j·(nx + 1) + i` (i ≤ nx, j < ny) ;
/// diagonales : nœuds = coins `j·(nx + 1) + i`. Rend (arêtes, nœuds).
pub fn graph(tile: TruchetTile, nx: usize, ny: usize, orient: &[bool]) -> (Vec<Edge>, usize) {
    let hn = |i: usize, j: usize| j * nx + i;
    let vn = |i: usize, j: usize| nx * (ny + 1) + j * (nx + 1) + i;
    let cn = |i: usize, j: usize| j * (nx + 1) + i;
    let mut edges = Vec::with_capacity(nx * ny * 2);
    for j in 0..ny {
        for i in 0..nx {
            let b = orient[j * nx + i];
            match (tile, b) {
                (TruchetTile::Arcs, false) => {
                    edges.push(Edge {
                        a: hn(i, j),
                        b: vn(i, j),
                        corner: Some((i, j)),
                    });
                    edges.push(Edge {
                        a: hn(i, j + 1),
                        b: vn(i + 1, j),
                        corner: Some((i + 1, j + 1)),
                    });
                }
                (TruchetTile::Arcs, true) => {
                    edges.push(Edge {
                        a: hn(i, j),
                        b: vn(i + 1, j),
                        corner: Some((i + 1, j)),
                    });
                    edges.push(Edge {
                        a: hn(i, j + 1),
                        b: vn(i, j),
                        corner: Some((i, j + 1)),
                    });
                }
                (TruchetTile::Diagonals, false) => edges.push(Edge {
                    a: cn(i, j + 1),
                    b: cn(i + 1, j),
                    corner: None,
                }),
                (TruchetTile::Diagonals, true) => edges.push(Edge {
                    a: cn(i, j),
                    b: cn(i + 1, j + 1),
                    corner: None,
                }),
            }
        }
    }
    let nodes = match tile {
        TruchetTile::Arcs => nx * (ny + 1) + (nx + 1) * ny,
        TruchetTile::Diagonals => (nx + 1) * (ny + 1),
    };
    (edges, nodes)
}

/// Une chaîne : nœud de départ, arêtes parcourues (indice, sens direct
/// a → b), et fermeture (retour au départ).
#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    pub start: usize,
    pub steps: Vec<(usize, bool)>,
    pub closed: bool,
}

/// Chaînage des arêtes en traits continus : d'abord depuis les nœuds de
/// degré impair (dans l'ordre des nœuds), puis les cycles restants (dans
/// l'ordre des arêtes). `dir(e, forward)` : direction d'une arête parcourue
/// (le trait continue tout droit s'il le peut). Chaque arête est prise une
/// fois.
pub fn chain(edges: &[Edge], nodes: usize, dir: &dyn Fn(usize, bool) -> (i8, i8)) -> Vec<Chain> {
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); nodes];
    for (k, e) in edges.iter().enumerate() {
        adj[e.a].push(k);
        if e.b != e.a {
            adj[e.b].push(k);
        }
    }
    let mut used = vec![false; edges.len()];
    let mut left: Vec<usize> = adj.iter().map(Vec::len).collect();
    let mut out = Vec::new();
    let walk = |start: usize, first: Option<usize>, used: &mut Vec<bool>, left: &mut Vec<usize>| {
        let mut at = start;
        let mut steps: Vec<(usize, bool)> = Vec::new();
        let mut last: Option<(i8, i8)> = None;
        loop {
            let pick = match (steps.is_empty(), first) {
                (true, Some(e)) => Some(e),
                _ => {
                    let free = adj[at].iter().copied().filter(|&e| !used[e]);
                    let mut best = None;
                    for e in free {
                        let fwd = edges[e].a == at;
                        if best.is_none() {
                            best = Some(e);
                        }
                        if last.is_some() && Some(dir(e, fwd)) == last {
                            best = Some(e);
                            break;
                        }
                    }
                    best
                }
            };
            let Some(e) = pick else { break };
            used[e] = true;
            let fwd = edges[e].a == at;
            let next = if fwd { edges[e].b } else { edges[e].a };
            left[at] -= 1;
            left[next] -= 1;
            last = Some(dir(e, fwd));
            steps.push((e, fwd));
            at = next;
        }
        Chain {
            start,
            closed: at == start && steps.len() > 1,
            steps,
        }
    };
    for n in 0..nodes {
        while left[n] % 2 == 1 {
            out.push(walk(n, None, &mut used, &mut left));
        }
    }
    for k in 0..edges.len() {
        if !used[k] {
            out.push(walk(edges[k].a, Some(k), &mut used, &mut left));
        }
    }
    out
}

/// Segments par quart de cercle de rayon `h` pour une flèche d'au plus
/// `tol / 4` (au moins 2).
fn arc_segments(h: f64, tol: f64) -> usize {
    let e = (tol / 4.0).max(1e-6);
    let phi = (8.0 * e / h).sqrt();
    (std::f64::consts::FRAC_PI_2 / phi).ceil().clamp(2.0, 1e5) as usize
}

/// Traits du Truchet `t` sur la boîte du repère `f`, orientation par le
/// canal Forme de `m` s'il est suivi. `Err(n)` : `n` points (au moins)
/// seraient échantillonnés, plus que [`MAX_POINTS`].
pub fn generate(
    t: &EngraveTruchet,
    f: &GenFrame,
    tol: f64,
    m: &dyn Modulation,
) -> Result<Vec<Polyline>, usize> {
    let Some(l) = Lattice::of(t, f) else {
        return Err(usize::MAX);
    };
    let h = t.side / 2.0;
    let per = match t.tile {
        TruchetTile::Arcs => 2 * arc_segments(h, tol),
        TruchetTile::Diagonals => 1,
    } as f64;
    let total = (l.nx * l.ny) as f64 * per + 1.0;
    if total > MAX_POINTS as f64 {
        return Err(total as usize);
    }
    let orient = orientations(t, &l, m);
    Ok(polylines(t, &l, &orient, tol))
}

/// Polylignes chaînées d'un réseau aux orientations données.
pub fn polylines(t: &EngraveTruchet, l: &Lattice, orient: &[bool], tol: f64) -> Vec<Polyline> {
    traces(t, l, orient, tol, true)
}

/// Pièces isolées (un trait par quart de cercle ou diagonale, dans l'ordre
/// des tuiles), sans chaînage : la référence des déplacements à vide.
pub fn isolated(t: &EngraveTruchet, l: &Lattice, orient: &[bool], tol: f64) -> Vec<Polyline> {
    traces(t, l, orient, tol, false)
}

fn traces(
    t: &EngraveTruchet,
    l: &Lattice,
    orient: &[bool],
    tol: f64,
    chained: bool,
) -> Vec<Polyline> {
    let (nx, ny) = (l.nx, l.ny);
    let (edges, nodes) = graph(t.tile, nx, ny, orient);
    let s = t.side;
    let (i0, j0) = (l.i0 as f64, l.j0 as f64);
    // Position d'un nœud dans le repère du réseau.
    let local = |n: usize| -> Vec2 {
        match t.tile {
            TruchetTile::Arcs => {
                let hcount = nx * (ny + 1);
                if n < hcount {
                    let (i, j) = (n % nx, n / nx);
                    Vec2::new((i0 + i as f64 + 0.5) * s, (j0 + j as f64) * s)
                } else {
                    let k = n - hcount;
                    let (i, j) = (k % (nx + 1), k / (nx + 1));
                    Vec2::new((i0 + i as f64) * s, (j0 + j as f64 + 0.5) * s)
                }
            }
            TruchetTile::Diagonals => {
                let (i, j) = (n % (nx + 1), n / (nx + 1));
                Vec2::new((i0 + i as f64) * s, (j0 + j as f64) * s)
            }
        }
    };
    let corner = |(i, j): (usize, usize)| Vec2::new((i0 + i as f64) * s, (j0 + j as f64) * s);
    let points: Vec<Vec2> = (0..nodes).map(|n| l.world(local(n))).collect();
    // Direction d'une arête parcourue, en demi-côtés (diagonales : ±1, ±1).
    let dir = |e: usize, fwd: bool| -> (i8, i8) {
        let (a, b) = if fwd {
            (edges[e].a, edges[e].b)
        } else {
            (edges[e].b, edges[e].a)
        };
        let d = local(b) - local(a);
        (d.x.signum() as i8, d.y.signum() as i8)
    };
    let h = s / 2.0;
    let segs = arc_segments(h, tol);
    let mut out = Vec::new();
    let chains = if chained {
        chain(&edges, nodes, &dir)
    } else {
        (0..edges.len())
            .map(|k| Chain {
                start: edges[k].a,
                steps: vec![(k, true)],
                closed: false,
            })
            .collect()
    };
    for c in chains {
        let mut pts = Vec::with_capacity(c.steps.len() * segs + 1);
        pts.push(points[c.start]);
        let mut at = c.start;
        for &(e, fwd) in &c.steps {
            let next = if fwd { edges[e].b } else { edges[e].a };
            if let Some(k) = edges[e].corner {
                let cc = corner(k);
                let (u, v) = (local(at) - cc, local(next) - cc);
                let a0 = axis_angle(u);
                let mut sweep = axis_angle(v) - a0;
                if sweep > 180.0 {
                    sweep -= 360.0;
                } else if sweep < -180.0 {
                    sweep += 360.0;
                }
                for q in 1..segs {
                    let (co, si) = cos_sin_deg(a0 + sweep * q as f64 / segs as f64);
                    pts.push(l.world(Vec2::new(cc.x + h * co, cc.y + h * si)));
                }
            }
            pts.push(points[next]);
            at = next;
        }
        if c.closed {
            pts.pop();
            if pts.len() >= 3 {
                out.push(Polyline {
                    points: pts,
                    closed: true,
                });
            }
        } else if pts.len() >= 2 {
            out.push(Polyline::open(pts));
        }
    }
    out
}

/// Angle (degrés) d'un vecteur parallèle à un axe : 0, 90, 180 ou 270.
fn axis_angle(u: Vec2) -> f64 {
    if u.x.abs() >= u.y.abs() {
        if u.x >= 0.0 {
            0.0
        } else {
            180.0
        }
    } else if u.y >= 0.0 {
        90.0
    } else {
        270.0
    }
}

/// Rayon des arcs d'un Truchet gravé (mm) : la moitié du côté.
pub fn arc_radius(t: &EngraveTruchet) -> f64 {
    t.side / 2.0
}

/// Balayage au plus d'un arc retrouvé (degrés) : un quart de cercle, plus
/// la marge des points découpés au bord.
const MAX_SWEEP: f64 = 100.0;

/// Arcs exacts d'un trait de Truchet pour l'export (DXF, SVG) : les suites
/// d'au moins trois sommets qui tiennent sur un cercle de rayon `radius`
/// passant par leurs bouts (à `tol / 4` près) deviennent un seul arc
/// (*bulge* = tan(balayage / 4), positif dans le sens trigonométrique),
/// les autres segments restent droits. Les sommets du trait sont des points
/// du cercle exact (ou, au bord du masque, à `tol / 4` au plus) : l'arc
/// passe par eux. Trait fermé : le dernier sommet porte le segment de
/// fermeture.
pub fn arcs(points: &[Vec2], closed: bool, radius: f64, tol: f64) -> Vec<crate::contour::Vertex> {
    use crate::contour::Vertex;
    let mut seq: Vec<Vec2> = points.to_vec();
    if closed && !points.is_empty() {
        seq.push(points[0]);
    }
    let m = seq.len();
    let mut out: Vec<Vertex> = Vec::with_capacity(m);
    let max_chord = 2.0 * radius * crate::trig::cos_sin_deg(MAX_SWEEP / 2.0).1;
    // Écart admis d'un sommet au cercle : les sommets échantillonnés sont
    // sur le cercle, un bout découpé par le masque à `tol / 4` au plus.
    let near = tol / 4.0 + 1e-9;
    // (bulge, centre, sens) d'un arc de a à b.
    let fits = |a: usize, b: usize| -> Option<(f64, Vec2, f64)> {
        let (pa, pb) = (seq[a], seq[b]);
        let pm = seq[(a + b) / 2];
        let chord = pa.distance(pb);
        if chord > max_chord || chord <= 0.0 {
            return None;
        }
        // Sens de rotation ; centre du cercle de rayon exact par les deux
        // bouts, du côté où le trait tourne.
        let turn = (pm - pa).cross(pb - pm);
        if turn == 0.0 {
            return None;
        }
        let half = chord / 2.0;
        let d = (radius * radius - half * half).max(0.0).sqrt();
        let ab = pb - pa;
        let left = Vec2::new(-ab.y, ab.x) * (1.0 / chord);
        let c = pa.lerp(pb, 0.5) + left * (turn.signum() * d);
        for k in a..b {
            let (u, v) = (seq[k] - c, seq[k + 1] - c);
            if (u.length() - radius).abs() > near || u.cross(v) * turn <= 0.0 {
                return None;
            }
        }
        // Bulge = 2·flèche / corde (arc mineur).
        Some((turn.signum() * 2.0 * (radius - d) / chord, c, turn.signum()))
    };
    // Bulge d'un arc de rayon `radius`, de sens `sign`, de p à q.
    let bulge_of = |p: Vec2, q: Vec2, sign: f64| {
        let chord = p.distance(q);
        let half = chord / 2.0;
        let d = (radius * radius - half * half).max(0.0).sqrt();
        if chord > 0.0 {
            sign * 2.0 * (radius - d) / chord
        } else {
            0.0
        }
    };
    // Arc (centre, sens) du segment qui part de chaque sommet émis.
    let mut arc_of: Vec<Option<(Vec2, f64)>> = Vec::with_capacity(m);
    let mut a = 0;
    while a + 1 < m {
        let mut best: Option<(usize, (f64, Vec2, f64))> = None;
        let mut b = a + 2;
        while b < m {
            match fits(a, b) {
                Some(f) => {
                    best = Some((b, f));
                    b += 1;
                }
                None => break,
            }
        }
        match best {
            Some((b, (bulge, c, sign))) => {
                out.push(Vertex { p: seq[a], bulge });
                arc_of.push(Some((c, sign)));
                a = b;
            }
            None => {
                out.push(Vertex {
                    p: seq[a],
                    bulge: 0.0,
                });
                arc_of.push(None);
                a += 1;
            }
        }
    }
    if !closed && m > 0 {
        out.push(Vertex {
            p: seq[m - 1],
            bulge: 0.0,
        });
        arc_of.push(None);
    }
    // Raccord en S : un segment droit entre deux arcs de cercles tangents
    // (centres à 2·rayon, sens contraires) passe par leur point de contact,
    // retiré par la simplification ; il redevient deux arcs.
    let n = out.len();
    let mut fixed: Vec<Vertex> = Vec::with_capacity(n + n / 4);
    for i in 0..n {
        fixed.push(out[i]);
        let segs = if closed { n } else { n.saturating_sub(1) };
        if i >= segs || arc_of[i].is_some() {
            continue;
        }
        let prev = if i > 0 {
            arc_of[i - 1]
        } else if closed {
            arc_of[n - 1]
        } else {
            None
        };
        let next = if i + 1 < n {
            arc_of[i + 1]
        } else if closed {
            arc_of[0]
        } else {
            None
        };
        let (Some((c1, s1)), Some((c2, s2))) = (prev, next) else {
            continue;
        };
        if s1 == s2 || (c1.distance(c2) - 2.0 * radius).abs() > tol {
            continue;
        }
        let (p, q) = (out[i].p, out[(i + 1) % n].p);
        let j = c1.lerp(c2, 0.5);
        if p.distance(j) > max_chord || q.distance(j) > max_chord {
            continue;
        }
        let last = fixed.len() - 1;
        fixed[last].bulge = bulge_of(p, j, s1);
        fixed.push(Vertex {
            p: j,
            bulge: bulge_of(j, q, s2),
        });
    }
    fixed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engrave::generate::Unmodulated;
    use crate::project::TruchetSymmetry;

    fn frame(w: f64, h: f64) -> GenFrame {
        GenFrame {
            min: Vec2::ZERO,
            max: Vec2::new(w, h),
            center: Vec2::new(w / 2.0, h / 2.0),
            r_in: 0.0,
            r_out: Vec2::new(w, h).length() / 2.0,
        }
    }

    fn truchet(proportion: f64, seed: u64) -> EngraveTruchet {
        EngraveTruchet {
            side: 5.0,
            proportion,
            seed,
            ..EngraveTruchet::default()
        }
    }

    #[test]
    fn a_ring_of_four_tiles_closes_a_circle() {
        // 2 × 2 tuiles A B / B A (rangée du bas d'abord) : les quatre arcs
        // autour du coin central forment un cercle, les quatre autres
        // restent des arcs isolés aux coins.
        let orient = [false, true, true, false];
        let (edges, nodes) = graph(TruchetTile::Arcs, 2, 2, &orient);
        let chains = chain(&edges, nodes, &|_, _| (0, 0));
        assert_eq!(chains.len(), 5);
        let closed: Vec<&Chain> = chains.iter().filter(|c| c.closed).collect();
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0].steps.len(), 4);
        assert!(chains
            .iter()
            .filter(|c| !c.closed)
            .all(|c| c.steps.len() == 1));
        // Un seul côté de tuile : deux arcs ouverts.
        let (edges, nodes) = graph(TruchetTile::Arcs, 1, 1, &[true]);
        assert_eq!(chain(&edges, nodes, &|_, _| (0, 0)).len(), 2);
    }

    #[test]
    fn neighbouring_arcs_join_and_chains_cover_every_arc_once() {
        let t = truchet(0.5, 7);
        let f = frame(60.0, 40.0);
        let l = Lattice::of(&t, &f).unwrap();
        let orient = orientations(&t, &l, &Unmodulated);
        let (edges, nodes) = graph(t.tile, l.nx, l.ny, &orient);
        let chains = chain(&edges, nodes, &|_, _| (0, 0));
        // Chaque arc une fois ; un méandre ouvert relie deux milieux du
        // bord du réseau : autant de méandres que de demi-périmètre.
        let steps: usize = chains.iter().map(|c| c.steps.len()).sum();
        assert_eq!(steps, edges.len());
        assert_eq!(steps, 2 * l.nx * l.ny);
        let open = chains.iter().filter(|c| !c.closed).count();
        assert_eq!(open, l.nx + l.ny);
        assert!(chains.iter().any(|c| c.closed));
        // Polylignes continues : aucun saut plus long qu'une corde, et
        // chaque arc finit exactement au nœud où le suivant commence.
        let lines = polylines(&t, &l, &orient, 0.005);
        assert_eq!(lines.len(), chains.len());
        let h = t.side / 2.0;
        let chord = h * std::f64::consts::FRAC_PI_2 / arc_segments(h, 0.005) as f64 * 1.001;
        for p in &lines {
            for w in p.points.windows(2) {
                assert!(w[0].distance(w[1]) <= chord, "{}", w[0].distance(w[1]));
            }
            if p.closed {
                let (a, b) = (p.points[0], p.points[p.points.len() - 1]);
                assert!(a.distance(b) <= chord);
            }
        }
        // Extrémités communes : chaque milieu de côté intérieur est un point
        // d'un trait (deux arcs s'y raccordent), à 0,001 mm près.
        let l2 = l;
        let s = t.side;
        for jj in 0..l2.ny {
            for ii in 1..l2.nx {
                let q = l2.world(Vec2::new(
                    (l2.i0 + ii as i32) as f64 * s,
                    ((l2.j0 + jj as i32) as f64 + 0.5) * s,
                ));
                let hits = lines
                    .iter()
                    .flat_map(|p| &p.points)
                    .filter(|p| p.distance(q) <= 0.001)
                    .count();
                assert_eq!(hits, 1, "{ii} {jj}");
            }
        }
    }

    #[test]
    fn arc_points_lie_on_their_circle() {
        let t = truchet(0.3, 2);
        let f = frame(30.0, 30.0);
        let l = Lattice::of(&t, &f).unwrap();
        let orient = orientations(&t, &l, &Unmodulated);
        let lines = polylines(&t, &l, &orient, 0.005);
        let h = t.side / 2.0;
        // Chaque point est à h d'un coin du réseau (tourné nulle part ici).
        let o = f.center;
        for p in lines.iter().flat_map(|p| &p.points) {
            let q = *p - o;
            let near = (0..4)
                .map(|k| {
                    let c = Vec2::new(
                        ((q.x / t.side).floor() + (k % 2) as f64) * t.side,
                        ((q.y / t.side).floor() + (k / 2) as f64) * t.side,
                    );
                    (q.distance(c) - h).abs()
                })
                .fold(f64::INFINITY, f64::min);
            assert!(near < 1e-9, "{near}");
        }
    }

    #[test]
    fn proportion_zero_or_one_is_regular_whatever_the_seed() {
        let f = frame(50.0, 50.0);
        for p in [0.0, 1.0] {
            let want = generate(&truchet(p, 1), &f, 0.005, &Unmodulated).unwrap();
            for seed in 2..8 {
                let got = generate(&truchet(p, seed), &f, 0.005, &Unmodulated).unwrap();
                assert_eq!(got, want, "{p} {seed}");
            }
            let l = Lattice::of(&truchet(p, 1), &f).unwrap();
            assert!(orientations(&truchet(p, 3), &l, &Unmodulated)
                .iter()
                .all(|&b| b == (p == 1.0)));
        }
    }

    #[test]
    fn mirror_symmetry_reflects_the_draw() {
        for (sym, mv, mh) in [
            (TruchetSymmetry::Vertical, true, false),
            (TruchetSymmetry::Horizontal, false, true),
            (TruchetSymmetry::Both, true, true),
        ] {
            let t = EngraveTruchet {
                symmetry: sym,
                ..truchet(0.5, 11)
            };
            for i in -6..6 {
                for j in -6..6 {
                    let b = orientation(&t, i, j, None);
                    if mv {
                        assert_eq!(orientation(&t, -1 - i, j, None), !b, "{sym:?} {i} {j}");
                    }
                    if mh {
                        assert_eq!(orientation(&t, i, -1 - j, None), !b, "{sym:?} {i} {j}");
                    }
                }
            }
        }
        // Sans symétrie, le tirage n'est pas reflété.
        let t = truchet(0.5, 11);
        let flips = (0..6)
            .flat_map(|i| (0..6).map(move |j| (i, j)))
            .filter(|&(i, j)| orientation(&t, -1 - i, j, None) != orientation(&t, i, j, None))
            .count();
        assert!(flips > 5 && flips < 31, "{flips}");
    }

    #[test]
    fn diagonals_continue_straight_through_the_corners() {
        // Toutes les tuiles en B : des diagonales de bas gauche à haut
        // droit, chacune d'un seul trait droit.
        let t = EngraveTruchet {
            tile: TruchetTile::Diagonals,
            ..truchet(1.0, 1)
        };
        let f = frame(30.0, 20.0);
        let l = Lattice::of(&t, &f).unwrap();
        let lines = generate(&t, &f, 0.005, &Unmodulated).unwrap();
        assert_eq!(lines.len(), l.nx + l.ny - 1);
        for p in &lines {
            let d = p.points[p.points.len() - 1] - p.points[0];
            assert!((d.x - d.y).abs() < 1e-9);
        }
    }
}
