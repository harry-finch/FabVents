//! Nervures de feuille (R-022, ADR-0016) : arborescences calculées par
//! colonisation de l'espace (Runions et al., 2005), puis tracées en fentes
//! effilées, une découpe par racine.
//!
//! 1. **Attracteurs** : points Poisson-disc au pas du canal Espacement
//!    (`spacing`), gardés dans la zone utile, chacun avec la probabilité
//!    `coverage` (tirage attaché à sa position et à la graine).
//! 2. **Croissance** : à chaque pas, chaque attracteur vivant tire vers le
//!    nœud le plus proche à moins de sa distance d'influence ; un nœud tiré
//!    pousse d'un pas `step` dans la direction moyenne, infléchie vers la
//!    direction privilégiée (canal Angle, force `bias`). Un attracteur
//!    atteint (distance de destruction) disparaît. Une pousse refusée
//!    (profondeur, fourche trop fermée, bord, écart) bannit ce nœud pour
//!    ses attracteurs : la branche s'arrête là.
//! 3. **Lissage** des chaînes (Laplacien, fourches, racines et pointes
//!    fixes), puis **largeurs** : de la largeur au tronc à la largeur aux
//!    pointes, selon la longueur restante jusqu'à la pointe la plus lointaine
//!    (`h / H`), × canal Taille.
//! 4. **Élagage exact** : un nœud hors de la zone utile (avec sa
//!    demi-largeur), ou deux segments trop proches (écart entre leurs bords
//!    sous la nervure minimale, hors du voisinage d'une même fourche), et la
//!    branche la plus jeune s'arrête avant ; on recommence jusqu'à ce que
//!    tout soit respecté. Les garanties ne dépendent donc que de cette étape.
//! 5. **Contours** : un ruban effilé par chaîne (`flow::ribbon_widths`,
//!    bouts ronds), réunis en une découpe par racine (`i_overlay`).
//!
//! Tout est déterministe : ordre de parcours fixé, aléatoire tiré de la
//! graine, sans fonction transcendante dans la croissance (direction
//! privilégiée par `turing::cos_sin_deg`).

use crate::boolean::cut;
use crate::field::ChannelField;
use crate::flow::{ribbon_widths, Bounds};
use crate::geom::{dist_segment_segment, signed_area, Vec2};
use crate::issue::{Issue, Severity};
use crate::project::{Feature, FlowEnds, Plate, VeinRoots, Veins};
use crate::region::Region;
use crate::rng::hash_unit;
use std::collections::HashMap;

/// Profondeur de ramification maximale acceptée.
pub const MAX_DEPTH: u32 = 16;
/// Nœuds au plus (toutes racines comprises).
pub const MAX_NODES: usize = 400_000;
/// Cosinus de l'angle minimal entre deux branches d'une fourche (40°).
const FORK_COS: f64 = 0.766_044_443_118_978;
/// Voisinage le long de l'arbre où l'écart ne s'applique pas : deux points
/// à moins de `NEAR × écart requis` l'un de l'autre en suivant les branches
/// bordent la même fourche (avec 40° entre les branches, la matière entre
/// elles atteint l'écart requis avant ce voisinage : 1 / sin 20° = 2,92).
pub const NEAR: f64 = 3.2;
/// Distance de destruction d'un attracteur, en part de l'écart local.
const KILL: f64 = 0.6;
/// Distance d'influence d'un attracteur, en part de l'écart local (divisée
/// par la racine de la couverture).
const INFLUENCE: f64 = 2.5;
/// Longueur minimale d'une ramification, en part de l'écart local.
const TWIG: f64 = 1.0;
/// Marge ajoutée à la nervure minimale, pour la facettisation des rubans.
const SLACK: f64 = 0.01;
/// Passes de lissage au plus (lissage = 1).
const SMOOTH_PASSES: f64 = 12.0;
const NONE: u32 = u32::MAX;

/// Arborescences des nervures : nœuds, parents et largeurs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Skeleton {
    pub pos: Vec<Vec2>,
    /// Parent de chaque nœud (`u32::MAX` pour une racine).
    pub parent: Vec<u32>,
    /// Racine de chaque nœud (rang de l'arbre).
    pub tree: Vec<u32>,
    /// Largeur de la fente en chaque nœud (mm).
    pub width: Vec<f64>,
    /// Ordre de ramification (0 : branche issue de la racine).
    pub order: Vec<u32>,
    /// Longueur depuis la racine en suivant les branches.
    pub dist: Vec<f64>,
    /// Écart requis entre les bords de deux branches (nervure minimale).
    pub gap: f64,
    /// Racines qui n'ont rien donné (hors de la zone utile, ou sans place).
    pub blocked: usize,
    /// Nœuds retirés par l'élagage exact.
    pub pruned: usize,
}

impl Skeleton {
    pub fn len(&self) -> usize {
        self.pos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pos.is_empty()
    }

    /// Chemin le long de l'arbre entre `a` et `b`, s'il ne dépasse pas
    /// `cap`, et leur plus proche ancêtre commun.
    pub fn path(&self, a: u32, b: u32, cap: f64) -> Option<(f64, u32)> {
        path_dist(&self.parent, &self.dist, a, b, cap)
    }
}

/// Chemin entre deux nœuds par leur ancêtre commun (`None` au-delà de
/// `cap`, ou entre deux arbres).
fn path_dist(parent: &[u32], dist: &[f64], a: u32, b: u32, cap: f64) -> Option<(f64, u32)> {
    let (mut x, mut y) = (a, b);
    let (da, db) = (dist[a as usize], dist[b as usize]);
    while x != y {
        if dist[x as usize] >= dist[y as usize] {
            let px = parent[x as usize];
            if px == NONE {
                return None;
            }
            x = px;
        } else {
            y = parent[y as usize];
        }
        if (da - dist[x as usize]) + (db - dist[y as usize]) > cap {
            return None;
        }
    }
    Some((da + db - 2.0 * dist[x as usize], x))
}

/// Grille de répartition (cases carrées), parcourue dans un ordre fixe.
struct Grid {
    cell: f64,
    map: HashMap<(i64, i64), Vec<u32>>,
}

impl Grid {
    fn new(cell: f64) -> Self {
        Self {
            cell,
            map: HashMap::new(),
        }
    }

    fn key(&self, p: Vec2) -> (i64, i64) {
        (
            (p.x / self.cell).floor() as i64,
            (p.y / self.cell).floor() as i64,
        )
    }

    fn insert(&mut self, p: Vec2, id: u32) {
        let k = self.key(p);
        self.map.entry(k).or_default().push(id);
    }

    /// Identifiants rangés dans les cases que touche le disque `(p, r)`.
    fn near(&self, p: Vec2, r: f64, mut f: impl FnMut(u32)) {
        let (x0, y0) = self.key(p - Vec2::new(r, r));
        let (x1, y1) = self.key(p + Vec2::new(r, r));
        for gy in y0..=y1 {
            for gx in x0..=x1 {
                if let Some(v) = self.map.get(&(gx, gy)) {
                    for &id in v {
                        f(id);
                    }
                }
            }
        }
    }
}

struct Attractor {
    pos: Vec2,
    kill: f64,
    reach: f64,
    alive: bool,
    best: u32,
    best_d: f64,
    banned: Vec<u32>,
}

/// Entrées de la croissance.
pub struct Inputs<'a> {
    pub veins: &'a Veins,
    pub plate: &'a Plate,
    pub features: &'a [Feature],
    pub min_bridge: f64,
    pub spacing: &'a ChannelField<'a>,
    pub angle: &'a ChannelField<'a>,
    pub size: &'a ChannelField<'a>,
}

/// Arborescences des nervures (croissance, lissage, largeurs, élagage).
pub fn grow(inp: &Inputs) -> Result<Skeleton, Issue> {
    let v = inp.veins;
    let plate = inp.plate;
    let region = plate.region();
    let zone = plate.zone_region();
    let keepouts: Vec<(Region, f64)> = inp
        .features
        .iter()
        .map(|f| (crate::pipeline::feature_region(f), f.clearance))
        .collect();
    let bounds = Bounds {
        plate: &region,
        margin: plate.margin,
        zone: zone.as_ref(),
        keepouts: &keepouts,
    };
    let gap = inp.min_bridge.max(0.0) + SLACK;
    let (lo, hi) = inp.spacing.bounds(v.spacing);
    let lo = lo.max(crate::layout::MIN_SPACING);
    let hi = hi.max(lo);
    let spacing = |p: Vec2| inp.spacing.value(v.spacing, p).clamp(lo, hi);
    // Facteur du canal Taille (largeur locale), 1 sans contrôleur.
    let factor = |p: Vec2| (inp.size.value(v.trunk, p) / v.trunk).max(0.0);
    let cov = (v.coverage / 100.0).clamp(1e-6, 1.0);
    let step = (lo / 6.0).clamp(0.15, 0.8);
    // Largeur supposée pendant la croissance (l'élagage exact suit).
    let w_grow = |p: Vec2| 0.5 * (v.tip + v.trunk) * factor(p);

    // Racines.
    let ext = plate.extent();
    let w_root = |p: Vec2| v.trunk * factor(p);
    let mut roots: Vec<Vec2> = Vec::new();
    let mut blocked = 0usize;
    let usable = usable_box(plate);
    match v.roots {
        VeinRoots::Points if !v.points.is_empty() => {
            for &q in &v.points {
                if bounds.free(q, w_root(q) / 2.0) {
                    roots.push(q);
                } else {
                    blocked += 1;
                }
            }
        }
        VeinRoots::Points => {
            if let Some((a, b)) = usable {
                match lowest_free(0.5 * (a.x + b.x), &bounds, ext.y, &w_root) {
                    Some(q) => roots.push(q),
                    None => blocked += 1,
                }
            }
        }
        VeinRoots::Bottom => {
            if let Some((a, b)) = usable {
                let gapx = 6.0 * v.spacing;
                let c = 0.5 * (a.x + b.x);
                let n = ((0.5 * (b.x - a.x)) / gapx).floor() as i64;
                for k in -n..=n {
                    if let Some(q) = lowest_free(c + k as f64 * gapx, &bounds, ext.y, &w_root) {
                        roots.push(q);
                    }
                }
            }
        }
    }

    // Attracteurs.
    let mut attractors: Vec<Attractor> = Vec::new();
    let salt = v.seed ^ 0x7E1A_5EED_0000_0022;
    for p in crate::layout::poisson(v.spacing, v.seed, plate, inp.spacing)? {
        if !bounds.free(p, 0.5 * v.tip * factor(p)) || hash_unit(salt, p) >= cov {
            continue;
        }
        let s = spacing(p);
        attractors.push(Attractor {
            pos: p,
            kill: KILL * s,
            reach: INFLUENCE * s / cov.sqrt(),
            alive: true,
            best: NONE,
            best_d: f64::INFINITY,
            banned: Vec::new(),
        });
    }
    let reach_max = INFLUENCE * hi / cov.sqrt();
    let mut agrid = Grid::new((reach_max / 2.0).max(0.5));
    for (i, a) in attractors.iter().enumerate() {
        agrid.insert(a.pos, i as u32);
    }

    // Croissance.
    let mut g = Growth {
        pos: Vec::new(),
        parent: Vec::new(),
        tree: Vec::new(),
        order: Vec::new(),
        dist: Vec::new(),
        wg: Vec::new(),
        wg_max: 0.0,
        children: Vec::new(),
        grid: Grid::new(hi.max(1.0)),
    };
    let add = |g: &mut Growth,
               attractors: &mut [Attractor],
               p: Vec2,
               parent: u32,
               tree: u32,
               order: u32,
               wg: f64| {
        let id = g.pos.len() as u32;
        let dist = if parent == NONE {
            0.0
        } else {
            g.dist[parent as usize] + p.distance(g.pos[parent as usize])
        };
        g.pos.push(p);
        g.parent.push(parent);
        g.tree.push(tree);
        g.order.push(order);
        g.dist.push(dist);
        g.wg.push(wg);
        g.wg_max = g.wg_max.max(wg);
        g.children.push(Vec::new());
        if parent != NONE {
            g.children[parent as usize].push(id);
        }
        g.grid.insert(p, id);
        agrid.near(p, reach_max, |ai| {
            let a = &mut attractors[ai as usize];
            if !a.alive {
                return;
            }
            let d = a.pos.distance(p);
            if d < a.kill {
                a.alive = false;
            } else if d < a.reach && d < a.best_d {
                a.best = id;
                a.best_d = d;
            }
        });
    };
    for (t, &r) in roots.iter().enumerate() {
        add(&mut g, &mut attractors, r, NONE, t as u32, 0, w_grow(r));
    }

    loop {
        // Votes : (nœud, somme des directions, attracteurs).
        let mut votes: HashMap<u32, (Vec2, Vec<u32>)> = HashMap::new();
        for (i, a) in attractors.iter().enumerate() {
            if a.alive && a.best != NONE {
                let n = g.pos[a.best as usize];
                let e = votes.entry(a.best).or_insert((Vec2::ZERO, Vec::new()));
                e.0 += (a.pos - n).normalized();
                e.1.push(i as u32);
            }
        }
        if votes.is_empty() {
            break;
        }
        let mut list: Vec<(u32, Vec2, Vec<u32>)> =
            votes.into_iter().map(|(k, (s, a))| (k, s, a)).collect();
        list.sort_unstable_by_key(|x| x.0);
        for (n, sum, voters) in list {
            let accepted = propose(
                &g,
                n,
                sum,
                voters.len(),
                v,
                inp,
                &bounds,
                gap,
                step,
                &w_grow,
            );
            match accepted {
                Some((q, order)) => {
                    if g.pos.len() >= MAX_NODES {
                        return Err(Issue::new("layout.too_many_holes", Severity::Error)
                            .field("layout.spacing")
                            .count(g.pos.len()));
                    }
                    let tree = g.tree[n as usize];
                    add(&mut g, &mut attractors, q, n, tree, order, w_grow(q));
                }
                None => {
                    // La branche s'arrête : ces attracteurs cherchent un
                    // autre nœud.
                    for ai in voters {
                        let a = &mut attractors[ai as usize];
                        a.banned.push(n);
                        a.best = NONE;
                        a.best_d = f64::INFINITY;
                        let (pos, reach) = (a.pos, a.reach);
                        let mut best = (NONE, f64::INFINITY);
                        g.grid.near(pos, reach, |id| {
                            let d = g.pos[id as usize].distance(pos);
                            if d < reach
                                && (d < best.1 || (d == best.1 && id < best.0))
                                && !attractors[ai as usize].banned.contains(&id)
                            {
                                best = (id, d);
                            }
                        });
                        let a = &mut attractors[ai as usize];
                        a.best = best.0;
                        a.best_d = best.1;
                    }
                }
            }
        }
    }

    let mut sk = Skeleton {
        pos: g.pos,
        parent: g.parent,
        tree: g.tree,
        width: Vec::new(),
        order: g.order,
        dist: g.dist,
        gap,
        blocked,
        pruned: 0,
    };
    smooth(&mut sk, &g.children, v.smoothing);
    prune(&mut sk, v, &bounds, &factor, &spacing);
    // Racines sans branche : rien à découper.
    let mut grown = vec![false; roots.len()];
    for i in 0..sk.len() {
        if sk.parent[i] != NONE {
            grown[sk.tree[i] as usize] = true;
        }
    }
    sk.blocked += grown.iter().filter(|g| !**g).count();
    Ok(sk)
}

struct Growth {
    pos: Vec<Vec2>,
    parent: Vec<u32>,
    tree: Vec<u32>,
    order: Vec<u32>,
    dist: Vec<f64>,
    wg: Vec<f64>,
    wg_max: f64,
    children: Vec<Vec<u32>>,
    grid: Grid,
}

/// Pousse proposée par le nœud `n` : position et ordre, ou `None` si la
/// branche doit s'arrêter.
#[allow(clippy::too_many_arguments)]
fn propose(
    g: &Growth,
    n: u32,
    sum: Vec2,
    count: usize,
    v: &Veins,
    inp: &Inputs,
    bounds: &Bounds,
    gap: f64,
    step: f64,
    w_grow: &dyn Fn(Vec2) -> f64,
) -> Option<(Vec2, u32)> {
    let ni = n as usize;
    let p = g.pos[ni];
    let mean = sum * (1.0 / count as f64);
    let (c, s) = crate::turing::cos_sin_deg(inp.angle.value(v.angle, p));
    let dir = mean.normalized() + Vec2::new(c, s) * v.bias;
    if mean.length() < 1e-9 || dir.length() < 1e-9 {
        return None;
    }
    let dir = dir.normalized();
    // Profondeur : la première pousse continue la branche, les suivantes
    // ouvrent une ramification (toutes les branches d'une racine sont d'ordre 0).
    let root = g.parent[ni] == NONE;
    let order = if root || g.children[ni].is_empty() {
        g.order[ni]
    } else {
        g.order[ni] + 1
    };
    if order > v.depth {
        return None;
    }
    // Fourche assez ouverte, et pas de retour sur la branche.
    for &c in &g.children[ni] {
        if dir.dot((g.pos[c as usize] - p).normalized()) > FORK_COS {
            return None;
        }
    }
    if !root && dir.dot((g.pos[g.parent[ni] as usize] - p).normalized()) > FORK_COS {
        return None;
    }
    let q = p + dir * step;
    let wq = w_grow(q);
    if !bounds.free(q, wq / 2.0) {
        return None;
    }
    // Écart aux autres branches (largeurs supposées).
    let reach = gap + 0.5 * (wq + g.wg_max);
    let tree = g.tree[ni];
    let mut ok = true;
    g.grid.near(q, reach, |m| {
        if !ok {
            return;
        }
        let mi = m as usize;
        let need = gap + 0.5 * (wq + g.wg[mi]);
        let d = g.pos[mi].distance(q);
        if d >= need {
            return;
        }
        if g.tree[mi] == tree && path_dist(&g.parent, &g.dist, n, m, NEAR * need - step).is_some() {
            return;
        }
        ok = false;
    });
    ok.then_some((q, order))
}

/// Lissage laplacien des chaînes : racines, fourches et pointes fixes.
fn smooth(sk: &mut Skeleton, children: &[Vec<u32>], amount: f64) {
    let passes = (amount.clamp(0.0, 1.0) * SMOOTH_PASSES).round() as usize;
    let movable: Vec<usize> = (0..sk.len())
        .filter(|&i| sk.parent[i] != NONE && children[i].len() == 1)
        .collect();
    for _ in 0..passes {
        let old = sk.pos.clone();
        for &i in &movable {
            let a = old[sk.parent[i] as usize];
            let b = old[children[i][0] as usize];
            sk.pos[i] = old[i] * 0.5 + (a + b) * 0.25;
        }
    }
    for i in 0..sk.len() {
        let p = sk.parent[i];
        if p != NONE {
            sk.dist[i] = sk.dist[p as usize] + sk.pos[i].distance(sk.pos[p as usize]);
        }
    }
}

/// Largeurs : de `trunk` (racine) à `tip` (pointes) selon la longueur
/// restante jusqu'à la pointe la plus lointaine, × canal Taille. Rend aussi
/// cette longueur restante.
fn widths(
    sk: &Skeleton,
    alive: &[bool],
    v: &Veins,
    factor: &dyn Fn(Vec2) -> f64,
) -> (Vec<f64>, Vec<f64>) {
    let n = sk.len();
    let mut h = vec![0.0f64; n];
    // Les enfants ont un rang plus grand que leur parent.
    for i in (0..n).rev() {
        let p = sk.parent[i];
        if alive[i] && p != NONE {
            let len = sk.pos[i].distance(sk.pos[p as usize]);
            h[p as usize] = h[p as usize].max(h[i] + len);
        }
    }
    let mut root_h: HashMap<u32, f64> = HashMap::new();
    for i in 0..n {
        if alive[i] && sk.parent[i] == NONE {
            root_h.insert(sk.tree[i], h[i]);
        }
    }
    let w = (0..n)
        .map(|i| {
            let top = root_h.get(&sk.tree[i]).copied().unwrap_or(0.0);
            let t = if top > 0.0 {
                (h[i] / top).min(1.0)
            } else {
                1.0
            };
            (v.tip + (v.trunk - v.tip) * t) * factor(sk.pos[i])
        })
        .collect();
    (w, h)
}

/// Élagage exact : retire, jusqu'à ce que tout soit respecté, les branches
/// qui sortent de la zone utile ou passent trop près d'une autre.
fn prune(
    sk: &mut Skeleton,
    v: &Veins,
    bounds: &Bounds,
    factor: &dyn Fn(Vec2) -> f64,
    spacing: &dyn Fn(Vec2) -> f64,
) {
    let n = sk.len();
    let mut alive = vec![true; n];
    let gap = sk.gap;
    loop {
        let (w, h) = widths(sk, &alive, v, factor);
        let mut victims: Vec<u32> = Vec::new();
        for i in 0..n {
            if alive[i] && (w[i] <= 1e-3 || !bounds.free(sk.pos[i], w[i] / 2.0)) {
                victims.push(i as u32);
            }
        }
        // Segments (parent, enfant) repérés par l'enfant.
        let segs: Vec<u32> = (0..n)
            .filter(|&i| alive[i] && sk.parent[i] != NONE)
            .map(|i| i as u32)
            .collect();
        let wseg = |i: u32| w[i as usize].max(w[sk.parent[i as usize] as usize]);
        let w_max = segs.iter().map(|&i| wseg(i)).fold(0.0, f64::max);
        let r = gap + w_max;
        let mut grid = Grid::new(r.max(0.5));
        for &i in &segs {
            let (a, b) = (sk.pos[i as usize], sk.pos[sk.parent[i as usize] as usize]);
            grid.insert((a + b) * 0.5, i);
        }
        let half = segs
            .iter()
            .map(|&i| 0.5 * sk.pos[i as usize].distance(sk.pos[sk.parent[i as usize] as usize]))
            .fold(0.0, f64::max);
        let rank = |i: u32| (sk.order[i as usize], -h[i as usize], i);
        for &i in &segs {
            let (a, b) = (sk.pos[i as usize], sk.pos[sk.parent[i as usize] as usize]);
            grid.near((a + b) * 0.5, r + 2.0 * half, |j| {
                if j <= i {
                    return;
                }
                if seg_conflict(sk, &w, i, j) {
                    victims.push(if rank(i) > rank(j) { i } else { j });
                }
            });
        }
        if victims.is_empty() {
            victims = short_twigs(sk, &alive, spacing);
        }
        if victims.is_empty() {
            break;
        }
        victims.sort_unstable();
        victims.dedup();
        for vic in victims {
            alive[vic as usize] = false;
        }
        // Descendants des nœuds retirés.
        for i in 0..n {
            let p = sk.parent[i];
            if alive[i] && p != NONE && !alive[p as usize] {
                alive[i] = false;
            }
        }
    }
    let (w, _) = widths(sk, &alive, v, factor);
    // Compactage.
    let mut remap = vec![NONE; n];
    let mut out = Skeleton {
        gap,
        blocked: sk.blocked,
        pruned: alive.iter().filter(|a| !**a).count(),
        ..Skeleton::default()
    };
    for i in 0..n {
        if !alive[i] {
            continue;
        }
        remap[i] = out.pos.len() as u32;
        out.pos.push(sk.pos[i]);
        let p = sk.parent[i];
        out.parent
            .push(if p == NONE { NONE } else { remap[p as usize] });
        out.tree.push(sk.tree[i]);
        out.width.push(w[i]);
        out.order.push(sk.order[i]);
        out.dist.push(sk.dist[i]);
    }
    *sk = out;
}

/// Ramifications courtes (d'une fourche à une pointe, plus courtes que
/// `TWIG` × l'écart local) : ergots laissés par un attracteur atteint de
/// justesse, ou par une branche arrêtée tôt. Rend le premier nœud de chacune.
fn short_twigs(sk: &Skeleton, alive: &[bool], spacing: &dyn Fn(Vec2) -> f64) -> Vec<u32> {
    let n = sk.len();
    let mut kids = vec![0u32; n];
    for (&p, _) in sk
        .parent
        .iter()
        .zip(alive)
        .filter(|(p, a)| **a && **p != NONE)
    {
        kids[p as usize] += 1;
    }
    let mut out = Vec::new();
    for tip in 0..n {
        if !alive[tip] || kids[tip] != 0 || sk.parent[tip] == NONE {
            continue;
        }
        let mut k = tip;
        loop {
            let p = sk.parent[k] as usize;
            if kids[p] >= 2 {
                let len = sk.dist[tip] - sk.dist[p];
                if len < TWIG * spacing(sk.pos[p]) {
                    out.push(k as u32);
                }
                break;
            }
            if sk.parent[p] == NONE {
                break;
            }
            k = p;
        }
    }
    out
}

/// Les segments `(parent(i), i)` et `(parent(j), j)` sont-ils trop proches
/// (écart entre leurs bords sous `gap`, hors du voisinage d'une même
/// fourche) ?
pub fn seg_conflict(sk: &Skeleton, w: &[f64], i: u32, j: u32) -> bool {
    let (iu, ju) = (i as usize, j as usize);
    let (pi, pj) = (sk.parent[iu], sk.parent[ju]);
    let wi = w[iu].max(w[pi as usize]);
    let wj = w[ju].max(w[pj as usize]);
    let need = sk.gap + 0.5 * (wi + wj);
    let d = dist_segment_segment(
        sk.pos[iu],
        sk.pos[pi as usize],
        sk.pos[ju],
        sk.pos[pj as usize],
    );
    if d >= need {
        return false;
    }
    if sk.tree[iu] == sk.tree[ju] {
        // Chemin entre les segments : entre leurs bouts les plus proches.
        let li = sk.pos[iu].distance(sk.pos[pi as usize]);
        let lj = sk.pos[ju].distance(sk.pos[pj as usize]);
        let cap = NEAR * need + li + lj;
        if let Some((p, lca)) = sk.path(i, j, cap) {
            let p = p - if lca != i { li } else { 0.0 } - if lca != j { lj } else { 0.0 };
            if p <= NEAR * need {
                return false;
            }
        }
    }
    true
}

/// Boîte de la zone perforable (plaque réduite de la marge ∩ zone).
fn usable_box(plate: &Plate) -> Option<(Vec2, Vec2)> {
    let polys = plate.perforable();
    let mut it = polys.iter().flatten();
    let first = *it.next()?;
    let (mut a, mut b) = (first, first);
    for &q in it {
        a = Vec2::new(a.x.min(q.x), a.y.min(q.y));
        b = Vec2::new(b.x.max(q.x), b.y.max(q.y));
    }
    Some((a, b))
}

/// Point le plus bas de la verticale `x` où une racine tient (disque de la
/// largeur au tronc libre), à 0,001 mm près.
fn lowest_free(x: f64, bounds: &Bounds, height: f64, w: &dyn Fn(Vec2) -> f64) -> Option<Vec2> {
    let free = |y: f64| {
        let q = Vec2::new(x, y);
        bounds.free(q, w(q) / 2.0)
    };
    let step = 0.25;
    let mut y = 0.0;
    while y <= height {
        if free(y) {
            let (mut lo, mut hi) = (y - step, y);
            if y == 0.0 {
                return Some(Vec2::new(x, y));
            }
            while hi - lo > 0.001 {
                let mid = 0.5 * (lo + hi);
                if free(mid) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            return Some(Vec2::new(x, hi));
        }
        y += step;
    }
    None
}

/// Découpe d'une racine : contour extérieur et îlots de matière.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub tree: u32,
    pub outer: Vec<Vec2>,
    pub islands: Vec<Vec<Vec2>>,
}

/// Rubans des chaînes (d'une racine ou d'une fourche à la fourche ou la
/// pointe suivante), réunis par racine.
pub fn outlines(sk: &Skeleton) -> Vec<Outline> {
    let n = sk.len();
    let mut children: Vec<Vec<u32>> = vec![Vec::new(); n];
    for i in 0..n {
        let p = sk.parent[i];
        if p != NONE {
            children[p as usize].push(i as u32);
        }
    }
    // Rubans par arbre, dans l'ordre des racines.
    let mut per_tree: Vec<(u32, Vec<Vec<Vec2>>)> = Vec::new();
    for start in 0..n {
        let is_root = sk.parent[start] == NONE;
        if !(is_root || children[start].len() >= 2) {
            continue;
        }
        if is_root {
            per_tree.push((sk.tree[start], Vec::new()));
        }
        // La branche principale (la plus large) garde la largeur de la
        // fourche ; une ramification part de sa propre largeur, dans le
        // ruban du parent.
        let main = children[start].iter().copied().max_by(|a, b| {
            sk.width[*a as usize]
                .total_cmp(&sk.width[*b as usize])
                .then(b.cmp(a))
        });
        for &c in &children[start] {
            let mut line = vec![sk.pos[start]];
            let mut ws = vec![if is_root || Some(c) == main {
                sk.width[start]
            } else {
                sk.width[c as usize]
            }];
            let mut k = c as usize;
            loop {
                line.push(sk.pos[k]);
                ws.push(sk.width[k]);
                if children[k].len() != 1 {
                    break;
                }
                k = children[k][0] as usize;
            }
            if let Some(r) = ribbon_widths(&line, &ws, FlowEnds::Round) {
                let t = sk.tree[start];
                if let Some(e) = per_tree.iter_mut().rev().find(|e| e.0 == t) {
                    e.1.push(r);
                }
            }
        }
    }
    let mut out = Vec::new();
    for (tree, ribbons) in per_tree {
        if ribbons.is_empty() {
            continue;
        }
        let (mut lo, mut hi) = (ribbons[0][0], ribbons[0][0]);
        for q in ribbons.iter().flatten() {
            lo = Vec2::new(lo.x.min(q.x), lo.y.min(q.y));
            hi = Vec2::new(hi.x.max(q.x), hi.y.max(q.y));
        }
        let frame = vec![
            lo - Vec2::new(1.0, 1.0),
            Vec2::new(hi.x + 1.0, lo.y - 1.0),
            hi + Vec2::new(1.0, 1.0),
            Vec2::new(lo.x - 1.0, hi.y + 1.0),
        ];
        for c in cut(&ribbons, &[frame], &[]) {
            let mut outer = c.outer;
            if signed_area(&outer) < 0.0 {
                outer.reverse();
            }
            out.push(Outline {
                tree,
                outer,
                islands: c.islands,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::Field;
    use crate::geom::dist_point_segment;
    use crate::pipeline::Pipeline;
    use crate::project::{
        Channel, Controller, FeatureShape, Geometry, Influence, Layout, Outline as PlateOutline,
        Project,
    };

    fn project(w: f64, h: f64) -> Project {
        Project {
            plate: Plate {
                outline: PlateOutline::Rectangle,
                width: w,
                height: h,
                corner_radius: 0.0,
                margin: 4.0,
                ..Plate::default()
            },
            layout: Layout::Veins(Veins::default()),
            ..Project::default()
        }
    }

    fn veins(p: &mut Project) -> &mut Veins {
        match &mut p.layout {
            Layout::Veins(v) => v,
            _ => unreachable!(),
        }
    }

    /// Squelette et contours d'un projet, comme le pipeline les calcule.
    fn run(p: &Project) -> (Skeleton, Vec<Outline>) {
        let Layout::Veins(v) = &p.layout else {
            unreachable!()
        };
        let field = Field::new(&p.controllers);
        let (s, a, z) = (
            field.channel(Channel::Spacing),
            field.channel(Channel::Angle),
            field.channel(Channel::Size),
        );
        let sk = grow(&Inputs {
            veins: v,
            plate: &p.plate,
            features: &p.features,
            min_bridge: p.fabrication.min_bridge,
            spacing: &s,
            angle: &a,
            size: &z,
        })
        .unwrap();
        let o = outlines(&sk);
        (sk, o)
    }

    fn children(sk: &Skeleton) -> Vec<Vec<usize>> {
        let mut c = vec![Vec::new(); sk.len()];
        for i in 0..sk.len() {
            if sk.parent[i] != NONE {
                c[sk.parent[i] as usize].push(i);
            }
        }
        c
    }

    fn dist_to_outline(p: Vec2, poly: &[Vec2]) -> f64 {
        (0..poly.len())
            .map(|i| dist_point_segment(p, poly[i], poly[(i + 1) % poly.len()]))
            .fold(f64::INFINITY, f64::min)
    }

    /// Ancêtres d'un nœud (lui compris) et leur longueur depuis la racine.
    fn ancestors(sk: &Skeleton, mut i: usize) -> Vec<usize> {
        let mut out = vec![i];
        while sk.parent[i] != NONE {
            i = sk.parent[i] as usize;
            out.push(i);
        }
        out
    }

    /// Écart entre les bords de deux branches, vérifié sur toutes les paires
    /// de segments, indépendamment de la grille de l'élagage : pour deux
    /// segments d'arbres différents, ou éloignés le long de l'arbre de plus
    /// de `NEAR` × l'écart requis (hors du voisinage d'une même fourche),
    /// distance entre axes − demi-largeurs ≥ nervure minimale.
    fn check_gaps(sk: &Skeleton, min_bridge: f64) -> f64 {
        let segs: Vec<usize> = (0..sk.len()).filter(|&i| sk.parent[i] != NONE).collect();
        let anc: Vec<Vec<usize>> = (0..sk.len()).map(|i| ancestors(sk, i)).collect();
        let mut worst = f64::INFINITY;
        for (x, &i) in segs.iter().enumerate() {
            let pi = sk.parent[i] as usize;
            let wi = sk.width[i].max(sk.width[pi]);
            for &j in &segs[x + 1..] {
                let pj = sk.parent[j] as usize;
                let wj = sk.width[j].max(sk.width[pj]);
                let d = dist_segment_segment(sk.pos[i], sk.pos[pi], sk.pos[j], sk.pos[pj]);
                let edge = d - 0.5 * (wi + wj);
                // Paires assez proches pour compter (la plus fine est rendue).
                if edge >= min_bridge + 2.0 {
                    continue;
                }
                if sk.tree[i] == sk.tree[j] {
                    let lca = *anc[i].iter().find(|a| anc[j].contains(a)).unwrap();
                    // Chemin entre les bouts les plus proches des deux segments.
                    let end = |k: usize, p: usize| if lca == k { k } else { p };
                    let path = sk.dist[end(i, pi)] + sk.dist[end(j, pj)] - 2.0 * sk.dist[lca];
                    if path <= NEAR * (0.5 * (wi + wj) + sk.gap) {
                        continue;
                    }
                }
                worst = worst.min(edge);
            }
        }
        assert!(worst >= min_bridge, "écart {worst} < {min_bridge}");
        worst
    }

    #[test]
    fn no_island_over_twenty_seeds_and_three_coverages() {
        for coverage in [30.0, 60.0, 100.0] {
            for seed in 1..=20 {
                let mut p = project(90.0, 70.0);
                let v = veins(&mut p);
                v.coverage = coverage;
                v.seed = seed;
                v.spacing = 5.0;
                let mut pl = Pipeline::new();
                let f = pl.compute(&p);
                assert!(!f.has_errors(), "{:?}", f.issues);
                assert_eq!(f.metrics.islands, 0, "couverture {coverage}, graine {seed}");
                assert!(!f.issues.iter().any(|i| i.code == "holes.islands"));
                assert!(!f.holes.is_empty());
                // Arborescences : autant de segments que de nœuds hors racines,
                // chaque nœud relié à sa racine.
                let (sk, o) = run(&p);
                assert!(o.iter().all(|o| o.islands.is_empty()));
                for i in 0..sk.len() {
                    let r = *ancestors(&sk, i).last().unwrap();
                    assert_eq!(sk.tree[r], sk.tree[i]);
                }
            }
        }
    }

    #[test]
    fn branches_keep_the_minimum_bridge() {
        for (seed, min_bridge, roots) in [
            (1, 1.0, vec![]),
            (2, 1.5, vec![Vec2::new(20.0, 20.0), Vec2::new(70.0, 50.0)]),
            (3, 0.8, vec![Vec2::new(45.0, 35.0), Vec2::new(52.0, 35.0)]),
        ] {
            let mut p = project(90.0, 70.0);
            p.fabrication.min_bridge = min_bridge;
            let v = veins(&mut p);
            v.seed = seed;
            v.spacing = 4.0;
            v.coverage = 100.0;
            v.points = roots;
            let (sk, _) = run(&p);
            let worst = check_gaps(&sk, min_bridge);
            eprintln!(
                "graine {seed} : écart le plus fin {worst:.3} mm, {} nœuds, {} élagués",
                sk.len(),
                sk.pruned
            );
            // Entre deux découpes (arbres), sur les contours réels.
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert_eq!(f.metrics.thin_bridges, 0);
            assert_eq!(f.metrics.overlaps, 0);
            if let Some(b) = f.metrics.bridge_min {
                assert!(b >= min_bridge, "{b}");
            }
        }
    }

    #[test]
    fn trunk_and_tip_widths_are_exact() {
        let mut p = project(100.0, 80.0);
        let v = veins(&mut p);
        v.trunk = 4.0;
        v.tip = 1.2;
        let (sk, o) = run(&p);
        let c = children(&sk);
        let outer = &o[0].outer;
        let mut tips = 0;
        for (i, ci) in c.iter().enumerate() {
            if sk.parent[i] == NONE {
                assert!((sk.width[i] - 4.0).abs() < 1e-9);
                let d = dist_to_outline(sk.pos[i], outer);
                assert!((d - 2.0).abs() <= 0.01, "tronc : {d}");
            } else if ci.is_empty() {
                tips += 1;
                assert!((sk.width[i] - 1.2).abs() < 1e-9);
                let d = dist_to_outline(sk.pos[i], outer);
                assert!((d - 0.6).abs() <= 0.01, "pointe : {d}");
            } else {
                assert!(sk.width[i] < 4.0 + 1e-9 && sk.width[i] > 1.2 - 1e-9);
            }
        }
        assert!(tips > 10, "{tips}");
    }

    #[test]
    fn same_seed_same_geometry() {
        let mut p = project(90.0, 70.0);
        veins(&mut p).spacing = 5.0;
        let a = Pipeline::new().compute(&p).fingerprint();
        let b = Pipeline::new().compute(&p).fingerprint();
        assert_eq!(a, b);
        veins(&mut p).seed = 2;
        assert_ne!(Pipeline::new().compute(&p).fingerprint(), a);
    }

    /// Empreintes figées (natif et WebAssembly, ADR-0016).
    #[test]
    fn fingerprints_are_stable() {
        for (json, fp) in [
            (
                r#"{"format":"fabvents.project","version":6,"plate":{"outline":"rectangle","width":90,"height":70,"margin":4},"layout":{"mode":"veins"}}"#,
                "ff1ee12736c328de",
            ),
            (
                r#"{"format":"fabvents.project","version":6,"plate":{"outline":"circle","width":80,"margin":3},"layout":{"mode":"veins","roots":"points","points":[{"x":40,"y":40}],"spacing":4,"coverage":60,"depth":4,"bias":0.5,"angle":30,"seed":7},"controllers":[{"id":1,"geometry":{"type":"point","at":{"x":60,"y":40}},"angle":{"reach":30,"target":120},"spacing":{"reach":25,"target":6},"size":{"reach":20,"target":5}}],"features":[{"id":1,"shape":{"type":"circle","center":{"x":20,"y":40},"diameter":6},"cut":true,"clearance":2}]}"#,
                "30ca1754172024f2",
            ),
        ] {
            let p = Project::from_json(json).unwrap();
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(!f.has_errors(), "{:?}", f.issues);
            eprintln!("{}", f.fingerprint());
            if !fp.is_empty() {
                assert_eq!(f.fingerprint(), fp, "{json}");
            }
        }
    }

    #[test]
    fn branches_stop_before_margin_and_features() {
        let mut p = project(100.0, 80.0);
        p.features.push(crate::project::Feature {
            id: 1,
            shape: FeatureShape::Circle {
                center: Vec2::new(50.0, 45.0),
                diameter: 8.0,
            },
            cut: true,
            clearance: 2.5,
        });
        p.features.push(crate::project::Feature {
            id: 2,
            shape: FeatureShape::Rectangle {
                center: Vec2::new(25.0, 60.0),
                width: 20.0,
                height: 10.0,
                corner: 1.0,
            },
            cut: false,
            clearance: 1.5,
        });
        veins(&mut p).spacing = 4.0;
        let (sk, o) = run(&p);
        let hole = Vec2::new(50.0, 45.0);
        let region = p.plate.region();
        for i in 0..sk.len() {
            let (q, r) = (sk.pos[i], sk.width[i] / 2.0);
            assert!(region.sdf(q) <= -(4.0 + r) + 1e-9);
            assert!(q.distance(hole) >= 4.0 + 2.5 + r - 1e-9);
        }
        // Contours : à la facettisation près.
        for q in o.iter().flat_map(|o| o.outer.iter()) {
            assert!(region.sdf(*q) <= -4.0 + 0.01, "{q:?}");
            assert!(q.distance(hole) >= 6.5 - 0.01, "{q:?}");
            let rect = crate::pipeline::feature_region(&p.features[1]);
            assert!(rect.sdf(*q) >= 1.5 - 0.01, "{q:?}");
        }
        // Rien n'est retiré ni découpé au bord.
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(f.complex.iter().all(|c| !c));
        assert_eq!(f.stats.removed_edge, 0);
    }

    #[test]
    fn one_cut_per_root_and_bottom_roots() {
        let mut p = project(120.0, 80.0);
        let v = veins(&mut p);
        v.points = vec![Vec2::new(30.0, 40.0), Vec2::new(90.0, 40.0)];
        v.spacing = 5.0;
        let (sk, o) = run(&p);
        assert_eq!(o.len(), 2);
        assert_ne!(o[0].tree, o[1].tree);
        assert_eq!(sk.blocked, 0);
        // Sans point : une racine au milieu du bas de la zone utile.
        veins(&mut p).points.clear();
        let (sk, _) = run(&p);
        let roots: Vec<Vec2> = (0..sk.len())
            .filter(|&i| sk.parent[i] == NONE)
            .map(|i| sk.pos[i])
            .collect();
        assert_eq!(roots.len(), 1);
        assert!((roots[0].x - 60.0).abs() < 1e-9);
        assert!(
            (roots[0].y - (4.0 + 3.5 / 2.0)).abs() < 0.002,
            "{:?}",
            roots[0]
        );
        // Bas de la zone utile : racines tous les six écarts, sur la marge.
        veins(&mut p).roots = VeinRoots::Bottom;
        let (sk, o) = run(&p);
        let roots: Vec<Vec2> = (0..sk.len())
            .filter(|&i| sk.parent[i] == NONE)
            .map(|i| sk.pos[i])
            .collect();
        assert_eq!(roots.len(), 3, "{roots:?}");
        assert!(roots.iter().all(|r| (r.y - 5.75).abs() < 0.002));
        assert_eq!(o.len(), 3);
    }

    #[test]
    fn blocked_roots_are_reported() {
        let mut p = project(80.0, 60.0);
        veins(&mut p).points = vec![Vec2::new(40.0, 30.0), Vec2::new(1.0, 1.0)];
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        let w = f
            .issues
            .iter()
            .find(|i| i.code == "layout.roots_blocked")
            .unwrap();
        assert_eq!(w.count, Some(1));
        assert_eq!(f.holes.len(), 1);
    }

    #[test]
    fn depth_limits_branching() {
        let mut p = project(90.0, 70.0);
        let v = veins(&mut p);
        v.depth = 0;
        v.spacing = 5.0;
        let (sk, _) = run(&p);
        let c = children(&sk);
        for (i, ci) in c.iter().enumerate() {
            assert_eq!(sk.order[i], 0);
            if sk.parent[i] != NONE {
                assert!(ci.len() <= 1);
            }
        }
        veins(&mut p).depth = 2;
        let (sk, _) = run(&p);
        assert!(sk.order.iter().all(|o| *o <= 2));
        assert!(sk.order.contains(&2));
    }

    /// Direction moyenne des segments (|dx|, |dy|), pondérée par leur longueur.
    fn spread(sk: &Skeleton) -> (f64, f64) {
        let (mut x, mut y) = (0.0, 0.0);
        for i in 0..sk.len() {
            if sk.parent[i] != NONE {
                let d = sk.pos[i] - sk.pos[sk.parent[i] as usize];
                x += d.x.abs();
                y += d.y.abs();
            }
        }
        (x, y)
    }

    #[test]
    fn channels_steer_the_veins() {
        // Angle : une forte préférence horizontale ou verticale.
        let mut p = project(100.0, 100.0);
        let v = veins(&mut p);
        v.points = vec![Vec2::new(50.0, 50.0)];
        v.bias = 1.0;
        v.angle = 0.0;
        let (sk, _) = run(&p);
        let (x, y) = spread(&sk);
        assert!(x > 1.3 * y, "{x} {y}");
        p.controllers.push(Controller {
            angle: Some(Influence::new(500.0, 90.0)),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(50.0, 50.0),
                },
            )
        });
        let (sk, _) = run(&p);
        let (x, y) = spread(&sk);
        assert!(y > 1.3 * x, "{x} {y}");

        // Espacement : deux fois plus serré à gauche, plus de branches.
        let mut p = project(120.0, 60.0);
        let v = veins(&mut p);
        v.roots = VeinRoots::Bottom;
        v.coverage = 100.0;
        p.controllers.push(Controller {
            spacing: Some(Influence {
                hard_edge: true,
                ..Influence::new(60.0, 3.0)
            }),
            ..Controller::new(
                1,
                Geometry::Line {
                    a: Vec2::new(0.0, 0.0),
                    b: Vec2::new(0.0, 60.0),
                },
            )
        });
        let (sk, _) = run(&p);
        let length = |left: bool| -> f64 {
            (0..sk.len())
                .filter(|&i| sk.parent[i] != NONE && (sk.pos[i].x < 60.0) == left)
                .map(|i| sk.pos[i].distance(sk.pos[sk.parent[i] as usize]))
                .sum()
        };
        assert!(
            length(true) > 1.4 * length(false),
            "{} {}",
            length(true),
            length(false)
        );

        // Taille : largeur locale doublée.
        let mut p = project(100.0, 80.0);
        let (base, _) = run(&p);
        p.controllers.push(Controller {
            size: Some(Influence {
                hard_edge: true,
                ..Influence::new(500.0, 7.0)
            }),
            ..Controller::new(
                1,
                Geometry::Point {
                    at: Vec2::new(50.0, 40.0),
                },
            )
        });
        let (sk, _) = run(&p);
        let root = (0..sk.len()).find(|&i| sk.parent[i] == NONE).unwrap();
        assert!((sk.width[root] - 7.0).abs() < 1e-9);
        assert!(sk.width.iter().all(|w| *w >= 2.0 - 1e-9));
        assert!(base.width.iter().all(|w| *w <= 3.5 + 1e-9));
    }

    #[test]
    fn invalid_values_are_errors() {
        for (edit, field) in [
            (
                Box::new(|v: &mut Veins| v.coverage = 0.0) as Box<dyn Fn(&mut Veins)>,
                "layout.coverage",
            ),
            (
                Box::new(|v: &mut Veins| v.coverage = 120.0),
                "layout.coverage",
            ),
            (
                Box::new(|v: &mut Veins| v.depth = MAX_DEPTH + 1),
                "layout.depth",
            ),
            (Box::new(|v: &mut Veins| v.tip = 0.0), "layout.tip"),
            (Box::new(|v: &mut Veins| v.trunk = -1.0), "layout.trunk"),
            (Box::new(|v: &mut Veins| v.spacing = 0.0), "layout.spacing"),
            (
                Box::new(|v: &mut Veins| v.smoothing = 1.5),
                "layout.smoothing",
            ),
            (Box::new(|v: &mut Veins| v.bias = -0.1), "layout.bias"),
        ] {
            let mut p = project(60.0, 40.0);
            edit(veins(&mut p));
            let mut pl = Pipeline::new();
            let f = pl.compute(&p);
            assert!(f.has_errors());
            assert!(
                f.issues.iter().any(|i| i.field.as_deref() == Some(field)),
                "{field} : {:?}",
                f.issues
            );
        }
    }

    #[test]
    fn exports_dxf_and_step() {
        let mut p = project(60.0, 45.0);
        veins(&mut p).spacing = 4.0;
        let mut pl = Pipeline::new();
        let f = pl.compute(&p);
        assert!(!f.holes.is_empty());
        let d = crate::export::Drawing::new(&p, &f);
        let dxf = crate::export::dxf::dxf(&d);
        assert!(dxf.contains("\nPOLYLINE\n"));
        let step = crate::export::step::step_file(&p, &f, "2026-12-01T00:00:00").unwrap();
        assert!(step.contains("ADVANCED_FACE"));
    }
}
