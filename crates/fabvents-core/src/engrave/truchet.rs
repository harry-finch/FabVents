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
    /// Réseau ajusté au masque (R-052) : nombre de tuiles entières
    /// (colonnes, rangées) sur la boîte du masque.
    pub fit: Option<(usize, usize)>,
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
            fit: None,
        })
    }

    /// Réseau du Truchet `t` sur la région `region` du masque (repère `f`) :
    /// ajusté au masque si `t.fit_mask` ([`Lattice::fitted`]), sinon
    /// [`Lattice::of`].
    pub fn in_region(t: &EngraveTruchet, f: &GenFrame, region: &[Vec<Vec2>]) -> Option<Lattice> {
        if t.fit_mask {
            Lattice::fitted(t, f, region)
        } else {
            Lattice::of(t, f)
        }
    }

    /// Réseau ajusté au masque (R-052) : dans le repère tourné de l'angle,
    /// la boîte de la région mesure L (la plus grande dimension) × l. Le
    /// nombre de tuiles n sur L est l'entier le plus proche de L / côté − r
    /// (r = 1 avec le bord fermé : une demi-tuile de réserve de chaque côté,
    /// 0 sinon ; au moins 1), et le côté réel vaut L / (n + r). Sur l : le
    /// plus grand nombre de tuiles entières qui tiennent avec la réserve
    /// (bord fermé), ou de quoi couvrir la boîte (sinon). Avec un miroir
    /// dans une direction, son nombre est pair (l'axe tombe entre deux
    /// tuiles). Le réseau est centré sur la boîte ; le décalage est sans
    /// effet. `None` : réseau démesuré.
    pub fn fitted(t: &EngraveTruchet, f: &GenFrame, region: &[Vec<Vec2>]) -> Option<Lattice> {
        let (cos, sin) = cos_sin_deg(t.angle);
        let at = f.center;
        let mut lo = Vec2::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Vec2::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in region.iter().flatten() {
            let d = *p - at;
            let q = Vec2::new(d.x * cos + d.y * sin, -d.x * sin + d.y * cos);
            lo = Vec2::new(lo.x.min(q.x), lo.y.min(q.y));
            hi = Vec2::new(hi.x.max(q.x), hi.y.max(q.y));
        }
        let ext = hi - lo;
        if !(ext.x.is_finite() && ext.y.is_finite() && ext.x.max(ext.y) > 0.0) {
            return None;
        }
        let reserve = if t.closed_edge { 1.0 } else { 0.0 };
        let (mv, mh) = t.symmetry.mirrors();
        let along_x = ext.x >= ext.y;
        let (big, small, even_big, even_small) = if along_x {
            (ext.x, ext.y, mv, mh)
        } else {
            (ext.y, ext.x, mh, mv)
        };
        let want = big / t.side - reserve;
        if !(want.is_finite() && want < MAX_POINTS as f64) {
            return None;
        }
        let n = if even_big {
            ((want / 2.0).round() * 2.0).max(2.0)
        } else {
            want.round().max(1.0)
        };
        let s = big / (n + reserve);
        let m = if t.closed_edge {
            let m = (small / s - reserve + 1e-9).floor().max(0.0);
            if even_small {
                (m / 2.0).floor() * 2.0
            } else {
                m
            }
        } else {
            let m = (small / s - 1e-9).ceil().max(1.0);
            if even_small {
                (m / 2.0).ceil() * 2.0
            } else {
                m
            }
        };
        let (cx, cy) = if along_x { (n, m) } else { (m, n) };
        // Nombre pair : l'origine (un coin de tuile) au centre de la boîte ;
        // impair : le centre d'une tuile.
        let half = |c: f64| if c % 2.0 == 1.0 { s / 2.0 } else { 0.0 };
        let mid = lo.lerp(hi, 0.5);
        let o = Vec2::new(mid.x - half(cx), mid.y - half(cy));
        let origin = at + Vec2::new(o.x * cos - o.y * sin, o.x * sin + o.y * cos);
        let (i0, i1) = (((lo.x - o.x) / s).floor(), ((hi.x - o.x) / s).ceil());
        let (j0, j1) = (((lo.y - o.y) / s).floor(), ((hi.y - o.y) / s).ceil());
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
            fit: Some((cx as usize, cy as usize)),
        })
    }

    /// Côté des tuiles (mm) : celui du calque, ou le côté réel d'un réseau
    /// ajusté au masque.
    pub fn side(&self) -> f64 {
        self.side
    }

    /// Point de la plaque dans le repère du réseau (mm).
    pub fn local(&self, p: Vec2) -> Vec2 {
        let d = p - self.origin;
        Vec2::new(
            d.x * self.cos + d.y * self.sin,
            -d.x * self.sin + d.y * self.cos,
        )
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
/// diagonale ou un segment). `turn` : arc de fermeture du bord (R-052),
/// nombre signé de quarts de tour de a vers b autour du coin (positif dans
/// le sens trigonométrique) ; 0 pour un quart de cercle de tuile (le plus
/// court chemin).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    pub a: usize,
    pub b: usize,
    pub corner: Option<(usize, usize)>,
    pub turn: i8,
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
                        turn: 0,
                    });
                    edges.push(Edge {
                        a: hn(i, j + 1),
                        b: vn(i + 1, j),
                        corner: Some((i + 1, j + 1)),
                        turn: 0,
                    });
                }
                (TruchetTile::Arcs, true) => {
                    edges.push(Edge {
                        a: hn(i, j),
                        b: vn(i + 1, j),
                        corner: Some((i + 1, j)),
                        turn: 0,
                    });
                    edges.push(Edge {
                        a: hn(i, j + 1),
                        b: vn(i, j),
                        corner: Some((i, j + 1)),
                        turn: 0,
                    });
                }
                (TruchetTile::Diagonals, false) => edges.push(Edge {
                    a: cn(i, j + 1),
                    b: cn(i + 1, j),
                    corner: None,
                    turn: 0,
                }),
                (TruchetTile::Diagonals, true) => edges.push(Edge {
                    a: cn(i, j),
                    b: cn(i + 1, j + 1),
                    corner: None,
                    turn: 0,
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

/// Tuiles entières du réseau qui tiennent dans la région (contours en
/// lecture pair-impair) avec une réserve de `reserve` mm (R-052) : la tuile
/// élargie d'un disque de ce rayon est dans la région, soit son centre
/// dedans et aucune arête de la région à moins de `reserve` du carré (à
/// 1 nm près, pour garder les tuiles posées exactement à la réserve par
/// l'ajustement). Rangées comme [`orientations`].
pub fn whole_tiles(l: &Lattice, region: &[Vec<Vec2>], reserve: f64) -> Vec<bool> {
    let (nx, ny) = (l.nx, l.ny);
    let s = l.side;
    let r = reserve - 1e-6;
    let mut near = vec![false; nx * ny];
    let (i0, j0) = (l.i0 as f64, l.j0 as f64);
    let index = |v: f64, base: f64, n: usize| -> i64 {
        let k = (v / s).floor() - base;
        k.clamp(-1.0, n as f64) as i64
    };
    for c in region {
        let n = c.len();
        if n < 2 {
            continue;
        }
        for k in 0..n {
            let (a, b) = (l.local(c[k]), l.local(c[(k + 1) % n]));
            let (ia, ib) = (
                index(a.x.min(b.x) - r, i0, nx).max(0),
                index(a.x.max(b.x) + r, i0, nx).min(nx as i64 - 1),
            );
            let (ja, jb) = (
                index(a.y.min(b.y) - r, j0, ny).max(0),
                index(a.y.max(b.y) + r, j0, ny).min(ny as i64 - 1),
            );
            for jj in ja..=jb {
                for ii in ia..=ib {
                    let t = jj as usize * nx + ii as usize;
                    if near[t] {
                        continue;
                    }
                    let lo = Vec2::new((i0 + ii as f64) * s, (j0 + jj as f64) * s);
                    let hi = Vec2::new(lo.x + s, lo.y + s);
                    if segment_box_distance(a, b, lo, hi) < r {
                        near[t] = true;
                    }
                }
            }
        }
    }
    let inside = super::clip::Clipper::new(region);
    let mut out = Vec::with_capacity(nx * ny);
    for jj in 0..ny {
        for ii in 0..nx {
            let c = l.tile_center(l.i0 + ii as i32, l.j0 + jj as i32);
            out.push(!near[jj * nx + ii] && inside.contains(c));
        }
    }
    out
}

/// Distance d'un segment à un carré plein [lo, hi] (0 s'ils se touchent) :
/// sans contact, elle est atteinte en un bout du segment ou en un coin du
/// carré.
fn segment_box_distance(a: Vec2, b: Vec2, lo: Vec2, hi: Vec2) -> f64 {
    // Liang-Barsky : le segment entre-t-il dans le carré ?
    let d = b - a;
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    let mut hits = true;
    for (p, q) in [
        (-d.x, a.x - lo.x),
        (d.x, hi.x - a.x),
        (-d.y, a.y - lo.y),
        (d.y, hi.y - a.y),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                hits = false;
                break;
            }
        } else {
            let r = q / p;
            if p < 0.0 {
                t0 = t0.max(r);
            } else {
                t1 = t1.min(r);
            }
            if t0 > t1 {
                hits = false;
                break;
            }
        }
    }
    if hits {
        return 0.0;
    }
    let to_box = |p: Vec2| {
        let dx = (lo.x - p.x).max(p.x - hi.x).max(0.0);
        let dy = (lo.y - p.y).max(p.y - hi.y).max(0.0);
        (dx * dx + dy * dy).sqrt()
    };
    let mut best = to_box(a).min(to_box(b));
    for c in [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)] {
        best = best.min(crate::geom::dist_point_segment(c, a, b));
    }
    best
}

/// Graphe des pièces d'un Truchet à bord fermé (R-052) : pièces des seules
/// tuiles gardées (`keep`, rangé comme `orient`), plus les fermetures du
/// bord de cet ensemble de tuiles. Numérotation des nœuds de [`graph`].
///
/// **Arcs.** Chaque côté du bord porte une extrémité d'arc en son milieu ;
/// ses deux bouts sont des sommets du réseau de parités contraires (i + j,
/// indices absolus). Les fermetures sont centrées sur les sommets du bord
/// d'une seule parité, la même partout : le long de chaque contour (en
/// escalier, trous et îlots compris), elles relient les extrémités deux par
/// deux, en alternance, et deux centres de fermeture ne sont jamais voisins
/// (leurs disques de rayon côté / 2 ne se touchent pas). Autour d'un sommet,
/// chaque suite de quarts vides entre deux tuiles gardées reçoit un arc de
/// rayon côté / 2 qui la traverse : demi-cercle sur un bord droit, quart de
/// cercle dans un coin rentrant (et deux quarts à un sommet où deux tuiles
/// ne se touchent que par le coin), trois quarts de cercle autour d'un coin
/// saillant (avec l'arc de la tuile s'il est centré sur ce sommet : un
/// cercle complet). Chaque fermeture part d'un milieu de côté dans la
/// direction de l'arc de tuile qui y arrive (tangente commune : même cercle
/// ou raccord en S), toujours du côté du dehors : un quart de cercle dans la
/// tuile d'un coin saillant ferait un rebroussement. La parité retenue est
/// celle qui fait le moins de cercles complets (à égalité : paire). Toutes
/// les fermetures sont hors des tuiles gardées, à moins d'une demi-tuile
/// d'elles, dans la réserve ; aucune ne croise un arc de tuile ni une autre
/// fermeture.
///
/// **Diagonales.** Les nœuds sont les coins. Chaque contour du bord est
/// parcouru (intérieur à gauche ; à un sommet où deux tuiles ne se touchent
/// que par le coin, le contour tourne autour de la même tuile), et des
/// côtés du bord sont ajoutés en segments pour rendre pair le degré de
/// chaque sommet du contour : les extrémités de diagonales au bord sont
/// reliées deux par deux, en alternance, par le chemin le long du contour.
/// Des deux choix possibles, celui qui trace le moins de côtés (à égalité :
/// le premier côté du parcours sans segment). Un contour qui porte un
/// nombre impair d'extrémités en garde une, au départ du parcours ; les
/// culs-de-sac intérieurs propres aux diagonales restent.
pub fn closed_graph(
    tile: TruchetTile,
    l: &Lattice,
    orient: &[bool],
    keep: &[bool],
) -> (Vec<Edge>, usize) {
    let (nx, ny) = (l.nx, l.ny);
    let (all, nodes) = graph(tile, nx, ny, orient);
    let per = match tile {
        TruchetTile::Arcs => 2,
        TruchetTile::Diagonals => 1,
    };
    let mut edges: Vec<Edge> = all
        .into_iter()
        .enumerate()
        .filter(|(k, _)| keep[k / per])
        .map(|(_, e)| e)
        .collect();
    let kept = |i: i64, j: i64| -> bool {
        i >= 0
            && j >= 0
            && (i as usize) < nx
            && (j as usize) < ny
            && keep[j as usize * nx + i as usize]
    };
    let b_of = |i: i64, j: i64| orient[j as usize * nx + i as usize];
    match tile {
        TruchetTile::Arcs => {
            let hn = |i: i64, j: i64| j as usize * nx + i as usize;
            let vn = |i: i64, j: i64| nx * (ny + 1) + j as usize * (nx + 1) + i as usize;
            // Quarts autour du sommet (vi, vj), dans le sens trigonométrique
            // depuis l'est : tuiles NE, NO, SO, SE.
            let quads = |vi: i64, vj: i64| [(vi, vj), (vi - 1, vj), (vi - 1, vj - 1), (vi, vj - 1)];
            // Milieu du côté qui part du sommet vers l'est, le nord,
            // l'ouest, le sud.
            let mid = |vi: i64, vj: i64, d: usize| match d % 4 {
                0 => hn(vi, vj),
                1 => vn(vi, vj),
                2 => hn(vi - 1, vj),
                _ => vn(vi, vj - 1),
            };
            // Coin saillant dont la tuile a un arc centré sur le sommet :
            // NE et SO en orientation A, NO et SE en B.
            let full = |vi: i64, vj: i64| -> bool {
                let q = quads(vi, vj);
                let on: Vec<usize> = (0..4).filter(|&k| kept(q[k].0, q[k].1)).collect();
                on.len() == 1 && b_of(q[on[0]].0, q[on[0]].1) == (on[0] % 2 == 1)
            };
            let parity =
                |vi: i64, vj: i64| ((l.i0 as i64 + vi + l.j0 as i64 + vj).rem_euclid(2)) as usize;
            let mut circles = [0usize; 2];
            for vj in 0..=ny as i64 {
                for vi in 0..=nx as i64 {
                    if full(vi, vj) {
                        circles[parity(vi, vj)] += 1;
                    }
                }
            }
            let p = usize::from(circles[1] < circles[0]);
            for vj in 0..=ny as i64 {
                for vi in 0..=nx as i64 {
                    if parity(vi, vj) != p {
                        continue;
                    }
                    let q = quads(vi, vj);
                    let on = [0, 1, 2, 3].map(|k| kept(q[k].0, q[k].1));
                    let count = on.iter().filter(|&&b| b).count();
                    if count == 0 || count == 4 {
                        continue;
                    }
                    let corner = Some((vi as usize, vj as usize));
                    // Suites de quarts vides, chacune entre deux tuiles (ou
                    // autour de la seule tuile d'un coin saillant).
                    for k in 0..4 {
                        if on[k] || !on[(k + 3) % 4] {
                            continue;
                        }
                        let run = (0..4).take_while(|&r| !on[(k + r) % 4]).count();
                        edges.push(Edge {
                            a: mid(vi, vj, k),
                            b: mid(vi, vj, k + run),
                            corner,
                            turn: run as i8,
                        });
                    }
                }
            }
        }
        TruchetTile::Diagonals => {
            let cn = |i: i64, j: i64| j as usize * (nx + 1) + i as usize;
            // La diagonale de la tuile (i, j) touche-t-elle le sommet ?
            let touches = |i: i64, j: i64, vi: i64, vj: i64| -> bool {
                if b_of(i, j) {
                    (vi, vj) == (i, j) || (vi, vj) == (i + 1, j + 1)
                } else {
                    (vi, vj) == (i, j + 1) || (vi, vj) == (i + 1, j)
                }
            };
            // Côtés du bord orientés (intérieur à gauche) : (départ, arrivée,
            // tuile).
            type Side = ((i64, i64), (i64, i64), (i64, i64));
            let mut sides: Vec<Side> = Vec::new();
            for j in 0..ny as i64 {
                for i in 0..nx as i64 {
                    if !kept(i, j) {
                        continue;
                    }
                    let t = (i, j);
                    if !kept(i, j - 1) {
                        sides.push(((i, j), (i + 1, j), t));
                    }
                    if !kept(i + 1, j) {
                        sides.push(((i + 1, j), (i + 1, j + 1), t));
                    }
                    if !kept(i, j + 1) {
                        sides.push(((i + 1, j + 1), (i, j + 1), t));
                    }
                    if !kept(i - 1, j) {
                        sides.push(((i, j + 1), (i, j), t));
                    }
                }
            }
            let mut out_of: Vec<Vec<usize>> = vec![Vec::new(); (nx + 1) * (ny + 1)];
            for (k, sd) in sides.iter().enumerate() {
                out_of[cn(sd.0 .0, sd.0 .1)].push(k);
            }
            let degree = |vi: i64, vj: i64| -> usize {
                [(vi, vj), (vi - 1, vj), (vi - 1, vj - 1), (vi, vj - 1)]
                    .iter()
                    .filter(|&&(i, j)| kept(i, j) && touches(i, j, vi, vj))
                    .count()
            };
            let mut used = vec![false; sides.len()];
            for start in 0..sides.len() {
                if used[start] {
                    continue;
                }
                // Parcours du contour : à gauche d'abord, puis tout droit,
                // puis à droite.
                let mut cycle = vec![start];
                used[start] = true;
                let mut cur = start;
                loop {
                    let (from, to, _) = sides[cur];
                    let din = (to.0 - from.0, to.1 - from.1);
                    let rank = |k: usize| {
                        let (f2, t2, _) = sides[k];
                        let d = (t2.0 - f2.0, t2.1 - f2.1);
                        if d == (-din.1, din.0) {
                            0
                        } else if d == din {
                            1
                        } else {
                            2
                        }
                    };
                    let next = out_of[cn(to.0, to.1)]
                        .iter()
                        .copied()
                        .filter(|&k| !used[k] || k == start)
                        .min_by_key(|&k| rank(k));
                    match next {
                        Some(k) if k == start => break,
                        Some(k) => {
                            used[k] = true;
                            cycle.push(k);
                            cur = k;
                        }
                        None => break,
                    }
                }
                let n = cycle.len();
                // Degré à rendre pair au départ de chaque côté du contour :
                // à un sommet touché deux fois (deux tuiles par le coin),
                // seule la tuile du passage compte.
                let d: Vec<usize> = cycle
                    .iter()
                    .map(|&k| {
                        let ((vi, vj), _, t) = sides[k];
                        if out_of[cn(vi, vj)].len() > 1 {
                            usize::from(touches(t.0, t.1, vi, vj))
                        } else {
                            degree(vi, vj)
                        }
                    })
                    .collect();
                let odd_sum = d.iter().sum::<usize>() % 2 == 1;
                let k0 = if odd_sum {
                    (0..n).find(|&k| d[k] % 2 == 1).unwrap_or(0)
                } else {
                    0
                };
                let solve = |c: usize| -> Vec<usize> {
                    let mut x = vec![0usize; n];
                    x[k0] = c;
                    for r in 1..n {
                        let k = (k0 + r) % n;
                        let prev = (k + n - 1) % n;
                        x[k] = (d[k] + x[prev]) % 2;
                    }
                    x
                };
                let (x0, x1) = (solve(0), solve(1));
                let x = if x1.iter().sum::<usize>() < x0.iter().sum::<usize>() {
                    x1
                } else {
                    x0
                };
                for (r, &k) in cycle.iter().enumerate() {
                    if x[r] == 1 {
                        let (f, t, _) = sides[k];
                        edges.push(Edge {
                            a: cn(f.0, f.1),
                            b: cn(t.0, t.1),
                            corner: None,
                            turn: 0,
                        });
                    }
                }
            }
        }
    }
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

/// Traits du Truchet `t` sur la région `region` du masque (repère `f`),
/// orientation par le canal Forme de `m` s'il est suivi. Bord fermé
/// (R-052) : tuiles entières dans la région avec une demi-tuile de réserve
/// ([`whole_tiles`]) et fermetures du bord ([`closed_graph`]). `Err(n)` :
/// `n` points (au moins) seraient échantillonnés, plus que [`MAX_POINTS`].
pub fn generate(
    t: &EngraveTruchet,
    f: &GenFrame,
    region: &[Vec<Vec2>],
    tol: f64,
    m: &dyn Modulation,
) -> Result<Vec<Polyline>, usize> {
    let Some(l) = Lattice::in_region(t, f, region) else {
        return Err(usize::MAX);
    };
    let h = l.side / 2.0;
    let per = match t.tile {
        TruchetTile::Arcs => 2 * arc_segments(h, tol),
        TruchetTile::Diagonals => 1,
    } as f64;
    // Bord fermé : les fermetures, au plus trois quarts de cercle par
    // sommet du réseau.
    let pieces = if t.closed_edge {
        (l.nx * l.ny + (l.nx + 1) * (l.ny + 1)) as f64 * 1.5
    } else {
        (l.nx * l.ny) as f64
    };
    let total = pieces * per + 1.0;
    if total > MAX_POINTS as f64 {
        return Err(total as usize);
    }
    let orient = orientations(t, &l, m);
    if t.closed_edge {
        let keep = whole_tiles(&l, region, h);
        return Ok(closed_polylines(t, &l, &orient, &keep, tol));
    }
    Ok(polylines(t, &l, &orient, tol))
}

/// Polylignes chaînées d'un Truchet à bord fermé (R-052) : avec des arcs,
/// toutes fermées.
pub fn closed_polylines(
    t: &EngraveTruchet,
    l: &Lattice,
    orient: &[bool],
    keep: &[bool],
    tol: f64,
) -> Vec<Polyline> {
    traces(t, l, closed_graph(t.tile, l, orient, keep), tol, true)
}

/// Polylignes chaînées d'un réseau aux orientations données.
pub fn polylines(t: &EngraveTruchet, l: &Lattice, orient: &[bool], tol: f64) -> Vec<Polyline> {
    traces(t, l, graph(t.tile, l.nx, l.ny, orient), tol, true)
}

/// Pièces isolées (un trait par quart de cercle ou diagonale, dans l'ordre
/// des tuiles), sans chaînage : la référence des déplacements à vide.
pub fn isolated(t: &EngraveTruchet, l: &Lattice, orient: &[bool], tol: f64) -> Vec<Polyline> {
    traces(t, l, graph(t.tile, l.nx, l.ny, orient), tol, false)
}

fn traces(
    t: &EngraveTruchet,
    l: &Lattice,
    (edges, nodes): (Vec<Edge>, usize),
    tol: f64,
    chained: bool,
) -> Vec<Polyline> {
    let (nx, ny) = (l.nx, l.ny);
    let s = l.side;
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
                let turn = edges[e].turn;
                let (sweep, n) = if turn == 0 {
                    let mut sweep = axis_angle(v) - a0;
                    if sweep > 180.0 {
                        sweep -= 360.0;
                    } else if sweep < -180.0 {
                        sweep += 360.0;
                    }
                    (sweep, segs)
                } else {
                    // Fermeture du bord (R-052) : sens et balayage donnés.
                    let q = if fwd { turn } else { -turn };
                    (90.0 * q as f64, segs * turn.unsigned_abs() as usize)
                };
                for q in 1..n {
                    let (co, si) = cos_sin_deg(a0 + sweep * q as f64 / n as f64);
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

    /// Région rectangulaire de la boîte d'un repère.
    fn rect(f: &GenFrame) -> Vec<Vec<Vec2>> {
        vec![vec![
            f.min,
            Vec2::new(f.max.x, f.min.y),
            f.max,
            Vec2::new(f.min.x, f.max.y),
        ]]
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
            let want = generate(&truchet(p, 1), &f, &rect(&f), 0.005, &Unmodulated).unwrap();
            for seed in 2..8 {
                let got = generate(&truchet(p, seed), &f, &rect(&f), 0.005, &Unmodulated).unwrap();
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
        let lines = generate(&t, &f, &rect(&f), 0.005, &Unmodulated).unwrap();
        assert_eq!(lines.len(), l.nx + l.ny - 1);
        for p in &lines {
            let d = p.points[p.points.len() - 1] - p.points[0];
            assert!((d.x - d.y).abs() < 1e-9);
        }
    }

    // --- Bord fermé (R-052)

    /// Réseau de `nx` × `ny` tuiles de côté 1, d'origine (0, 0).
    fn unit_lattice(nx: usize, ny: usize) -> Lattice {
        Lattice {
            origin: Vec2::ZERO,
            cos: 1.0,
            sin: 0.0,
            side: 1.0,
            i0: 0,
            j0: 0,
            nx,
            ny,
            fit: None,
        }
    }

    fn degrees(edges: &[Edge], nodes: usize) -> Vec<usize> {
        let mut d = vec![0; nodes];
        for e in edges {
            d[e.a] += 1;
            d[e.b] += 1;
        }
        d
    }

    #[test]
    fn closing_arcs_close_every_curve_of_any_tile_set() {
        // Ensembles de tuiles tirés au hasard (îlots, trous, tuiles qui ne
        // se touchent que par le coin) : chaque nœud a le degré 0 ou 2.
        let mut r = crate::rng::Rng::new(5);
        for _ in 0..200 {
            let (nx, ny) = (7, 6);
            let keep: Vec<bool> = (0..nx * ny).map(|_| r.unit() < 0.6).collect();
            let orient: Vec<bool> = (0..nx * ny).map(|_| r.unit() < 0.5).collect();
            let l = unit_lattice(nx, ny);
            let (edges, nodes) = closed_graph(TruchetTile::Arcs, &l, &orient, &keep);
            let d = degrees(&edges, nodes);
            assert!(d.iter().all(|&k| k == 0 || k == 2), "{d:?}");
            // Une fermeture par extrémité de bord : chacun de ses nœuds
            // porte aussi un arc de tuile ; centres jamais voisins.
            let tile_edges = edges.iter().filter(|e| e.turn == 0).count();
            assert_eq!(tile_edges, 2 * keep.iter().filter(|&&k| k).count());
            let closing: Vec<&Edge> = edges.iter().filter(|e| e.turn != 0).collect();
            let td = degrees(
                &edges
                    .iter()
                    .filter(|e| e.turn == 0)
                    .copied()
                    .collect::<Vec<_>>(),
                nodes,
            );
            for e in &closing {
                assert_eq!((td[e.a], td[e.b]), (1, 1));
                assert!((1..=3).contains(&e.turn));
            }
            for a in &closing {
                for b in &closing {
                    let (ca, cb) = (a.corner.unwrap(), b.corner.unwrap());
                    let dist = ca.0.abs_diff(cb.0) + ca.1.abs_diff(cb.1);
                    assert!(dist != 1, "fermetures voisines {ca:?} {cb:?}");
                }
            }
            // Toutes les polylignes sont fermées.
            let t = EngraveTruchet {
                side: 1.0,
                closed_edge: true,
                ..EngraveTruchet::default()
            };
            for p in closed_polylines(&t, &l, &orient, &keep, 0.005) {
                assert!(p.closed);
            }
        }
    }

    #[test]
    fn closing_arcs_are_half_tile_circles_around_their_vertex() {
        // Une tuile seule : les fermetures entourent de trois quarts de
        // cercle les deux coins sans arc (la parité qui ne fait pas de
        // cercle complet) : avec les deux arcs de la tuile, une seule boucle
        // à quatre lobes.
        let l = unit_lattice(1, 1);
        let t = EngraveTruchet {
            side: 1.0,
            closed_edge: true,
            ..EngraveTruchet::default()
        };
        for b in [false, true] {
            let lines = closed_polylines(&t, &l, &[b], &[true], 0.001);
            assert_eq!(lines.len(), 1, "{b}");
            for p in &lines {
                assert!(p.closed);
                // Tous les points à 0,5 d'un coin de la tuile.
                for q in &p.points {
                    let near = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
                        .iter()
                        .map(|&(x, y)| (q.distance(Vec2::new(x, y)) - 0.5).abs())
                        .fold(f64::INFINITY, f64::min);
                    assert!(near < 1e-9, "{near}");
                }
            }
        }
    }

    #[test]
    fn whole_tiles_keep_half_a_tile_from_the_edge() {
        let t = EngraveTruchet {
            side: 5.0,
            closed_edge: true,
            ..EngraveTruchet::default()
        };
        let f = frame(30.0, 20.0);
        let l = Lattice::of(&t, &f).unwrap();
        let keep = whole_tiles(&l, &rect(&f), 2.5);
        // Tuiles dans [2,5 ; 27,5] × [2,5 ; 17,5], bords à 15 + 5k et 10 + 5k.
        assert_eq!(keep.iter().filter(|&&k| k).count(), 4 * 2);
        // Ajusté : 30 = (5 + 1) × 5, et 3 rangées sur 20.
        let t = EngraveTruchet {
            fit_mask: true,
            ..t
        };
        let l = Lattice::in_region(&t, &f, &rect(&f)).unwrap();
        assert_eq!(l.fit, Some((5, 3)));
        assert!((l.side() - 5.0).abs() < 1e-12);
        let keep = whole_tiles(&l, &rect(&f), 2.5);
        assert_eq!(keep.iter().filter(|&&k| k).count(), 15);
    }

    #[test]
    fn closed_diagonals_join_their_edge_ends_along_the_contour() {
        // Un seul contour (rectangle plein) : au plus une extrémité de
        // diagonale reste seule sur le bord.
        let mut r = crate::rng::Rng::new(3);
        for _ in 0..50 {
            let (nx, ny) = (6, 5);
            let keep = vec![true; nx * ny];
            let orient: Vec<bool> = (0..nx * ny).map(|_| r.unit() < 0.5).collect();
            let l = unit_lattice(nx, ny);
            let (edges, nodes) = closed_graph(TruchetTile::Diagonals, &l, &orient, &keep);
            let d = degrees(&edges, nodes);
            let on_edge = |n: usize| {
                let (i, j) = (n % (nx + 1), n / (nx + 1));
                i == 0 || j == 0 || i == nx || j == ny
            };
            let odd = (0..nodes).filter(|&n| on_edge(n) && d[n] % 2 == 1).count();
            assert!(odd <= 1, "{odd}");
            // Les segments ajoutés sont des côtés du bord.
            for e in edges.iter().skip(nx * ny) {
                assert!(on_edge(e.a) && on_edge(e.b));
            }
        }
    }
}
