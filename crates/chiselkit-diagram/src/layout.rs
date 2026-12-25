//! Turns a graph and whatever geometry already exists into a complete scene.
//! Geometry that is given stays where it is; only the gaps are filled.

use crate::board::{Board, Grid, PITCH};
use crate::check::{self, Violation, crossings};
use crate::geom::{Frame, PX, Rect, Unit, enters, length};
use crate::model::{Direction, Graph, Route, Scene, metrics};
use crate::place::{Placer, Spacing};
use crate::route::{BEND, CROSSING, Plan, Router, conflict};

/// Work allowed for one request, in expanded grid vertices.
pub const WORK_LIMIT: u64 = 60_000_000;
/// Improvement stops here, so a finished layout never fails for polish.
const POLISH_LIMIT: u64 = 12_000_000;
/// Most grid vertices held at once, about 60 bytes each.
const GRID_LIMIT: usize = 1_000_000;
/// Price of rerouting an existing edge, by whether it is attached to a node at the edit.
const DISPLACED: i64 = 1200 * PX as i64;
const DISPLACED_SIBLING: i64 = 300 * PX as i64;

/// Known geometry, in graph order. `None` asks the engine to choose.
#[derive(Clone, Debug)]
pub struct Partial {
    pub nodes: Vec<Option<Frame>>,
    pub groups: Vec<Option<Frame>>,
    pub routes: Vec<Option<Route>>,
    /// Where a missing node used to be, or ought to go.
    pub hints: Vec<Option<Frame>>,
}

impl Partial {
    /// A complete scene, ready to have parts taken out.
    pub fn known(s: &Scene) -> Partial {
        Partial {
            nodes: s.nodes.iter().copied().map(Some).collect(),
            groups: s.groups.iter().copied().map(Some).collect(),
            routes: s.edges.iter().cloned().map(Some).collect(),
            hints: vec![None; s.nodes.len()],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No admissible place or path for these items.
    Unsatisfied {
        nodes: Vec<usize>,
        edges: Vec<usize>,
        faults: Vec<Violation>,
    },
    WorkLimit,
    /// The scene spans more grid than fits in memory.
    TooLarge,
}

pub(crate) struct Solver<'a> {
    pub b: Board<'a>,
    pub r: Router,
    /// Cost of each route without its crossings.
    pub base: Vec<i64>,
    /// Routes that existed before this request, which are dear to change.
    pub given: Vec<Option<Route>>,
    /// Nodes at the edit: new ones, and the ends of every edge being routed.
    pub site: Vec<bool>,
}

impl Solver<'_> {
    pub fn over_budget(&self) -> bool {
        self.r.work > WORK_LIMIT
    }

    fn crossings(&self, e: usize, r: &Route) -> i64 {
        let others = self.b.routes.iter().enumerate().filter(|&(k, _)| k != e);
        others
            .filter_map(|(_, o)| o.as_ref())
            .map(|o| i64::from(crossings(r, o).0))
            .sum()
    }

    /// What it costs to change edge `f`.
    pub fn upheaval(&self, f: usize) -> i64 {
        if self.given[f].is_none() {
            return 0;
        }
        let (s, t) = self.b.ends[f];
        if self.site[s] || self.site[t] {
            DISPLACED_SIBLING
        } else {
            DISPLACED
        }
    }

    fn price(&self, e: usize, r: &Route) -> i64 {
        self.base[e] + self.crossings(e, r) * i64::from(CROSSING)
    }

    pub fn put(&mut self, e: usize, p: Plan) {
        self.base[e] = i64::from(p.cost) - self.crossings(e, &p.route) * i64::from(CROSSING);
        self.b.set_route(e, Some(p.route));
    }

    pub fn span(&self, e: usize) -> Unit {
        let (s, t) = self.b.ends[e];
        let (a, z) = (self.b.nodes[s].unwrap(), self.b.nodes[t].unwrap());
        length((a.x, a.y), (z.x, z.y))
    }

    /// Routes every listed edge, displacing others only when nothing else works.
    fn route_all(&mut self, mut edges: Vec<usize>) -> Result<Vec<usize>, Refusal> {
        edges.sort_by_key(|&e| (self.span(e), e));
        let mut touched = edges.clone();
        let mut queue: std::collections::VecDeque<usize> = edges.into();
        let mut forced = 0;
        let limit = 24 + 6 * queue.len();
        while let Some(e) = queue.pop_front() {
            if self.over_budget() {
                return Err(Refusal::WorkLimit);
            }
            if let Some(p) = self.r.route(&self.b, e) {
                self.put(e, p);
                continue;
            }
            forced += 1;
            let plan = if forced > limit {
                None
            } else {
                self.r.force(&self.b, e)
            };
            let Some(p) = plan else {
                return Err(Refusal::Unsatisfied {
                    nodes: vec![],
                    edges: vec![e],
                    faults: vec![],
                });
            };
            for k in 0..self.b.routes.len() {
                if k != e
                    && self.b.routes[k]
                        .as_ref()
                        .is_some_and(|o| conflict(&p.route, o))
                {
                    self.penalise(k);
                    self.b.set_route(k, None);
                    queue.push_back(k);
                    if !touched.contains(&k) {
                        touched.push(k);
                    }
                }
            }
            self.put(e, p);
        }
        Ok(touched)
    }

    /// Makes a contested route's current path dearer for later forced routes.
    fn penalise(&mut self, k: usize) {
        let g = &self.b.grid;
        for s in self.b.routes[k].as_ref().unwrap().points.windows(2) {
            let r = crate::geom::span(s[0], s[1]);
            for j in g.ys.partition_point(|&y| y < r.t)..g.ys.partition_point(|&y| y <= r.b) {
                for i in g.xs.partition_point(|&x| x < r.l)..g.xs.partition_point(|&x| x <= r.r) {
                    self.r.history[g.at(i, j)] += 24 * PX as u32;
                }
            }
        }
    }

    /// Reroutes edges, alone and in crossing pairs, while that lowers the total cost.
    pub fn improve(&mut self, edges: &[usize], passes: usize) {
        for _ in 0..passes {
            let mut better = false;
            for &e in edges {
                if self.r.work > POLISH_LIMIT {
                    return;
                }
                let Some(old) = self.b.set_route(e, None) else {
                    continue;
                };
                let (base, price) = (self.base[e], self.price(e, &old));
                match self.r.route(&self.b, e) {
                    Some(p) if i64::from(p.cost) < price => {
                        self.put(e, p);
                        better = true;
                    }
                    _ => {
                        self.b.set_route(e, Some(old));
                        self.base[e] = base;
                    }
                }
            }
            for &e in edges {
                for f in 0..self.b.routes.len() {
                    if self.r.work > POLISH_LIMIT {
                        return;
                    }
                    if f == e || f > e && edges.contains(&f) {
                        continue;
                    }
                    let (Some(a), Some(z)) = (&self.b.routes[e], &self.b.routes[f]) else {
                        continue;
                    };
                    if crossings(a, z).0 > 0 && self.swap(e, f) {
                        better = true;
                    }
                }
            }
            if !better {
                break;
            }
        }
    }

    fn swap(&mut self, e: usize, f: usize) -> bool {
        let olds = (
            self.b.set_route(e, None).unwrap(),
            self.b.set_route(f, None).unwrap(),
        );
        let bases = (self.base[e], self.base[f]);
        let mutual = i64::from(crossings(&olds.0, &olds.1).0 * CROSSING);
        let moved = self.given[f].as_ref() == Some(&olds.1);
        let toll = if moved { self.upheaval(f) } else { 0 };
        let before = self.price(e, &olds.0) + self.price(f, &olds.1) + mutual - toll;
        let mut best: Option<(i64, [(usize, Plan); 2])> = None;
        for (x, y) in [(e, f), (f, e)] {
            let Some(p) = self.r.route(&self.b, x) else {
                continue;
            };
            self.put(x, p.clone());
            if let Some(q) = self.r.route(&self.b, y) {
                let total = i64::from(p.cost) + i64::from(q.cost);
                if best.as_ref().is_none_or(|(b, _)| total < *b) {
                    best = Some((total, [(x, p), (y, q)]));
                }
            }
            self.b.set_route(x, None);
        }
        if let Some((total, plans)) = best
            && total < before
        {
            for (k, p) in plans {
                self.put(k, p);
            }
            return true;
        }
        self.b.set_route(e, Some(olds.0));
        self.b.set_route(f, Some(olds.1));
        (self.base[e], self.base[f]) = bases;
        false
    }

    fn scene(&self) -> Scene {
        Scene {
            nodes: self.b.nodes.iter().map(|f| f.unwrap()).collect(),
            groups: self.b.groups.iter().map(|f| f.unwrap()).collect(),
            edges: self.b.routes.iter().map(|r| r.clone().unwrap()).collect(),
        }
    }

    fn missing(&self) -> Vec<usize> {
        let b = &self.b;
        (0..b.routes.len())
            .filter(|&e| {
                b.routes[e].is_none()
                    && b.nodes[b.ends[e].0].is_some()
                    && b.nodes[b.ends[e].1].is_some()
            })
            .collect()
    }

    /// Cost of every route now on the board, and of every existing one that changed.
    pub fn total(&self) -> i64 {
        let mut sum = 0;
        for (e, r) in self.b.routes.iter().enumerate() {
            let Some(r) = r else { continue };
            sum += self.base[e];
            if self.given[e].as_ref() != Some(r) {
                sum += self.upheaval(e);
            }
            for o in self.b.routes[..e].iter().flatten() {
                sum += i64::from(crossings(r, o).0 * CROSSING);
            }
        }
        sum
    }
}

/// A node's box with the margin its group keeps around it.
pub(crate) fn room(r: Rect) -> Rect {
    Rect {
        l: r.l - 16 * PX,
        t: r.t - 32 * PX,
        r: r.r + 16 * PX,
        b: r.b + 16 * PX,
    }
}

pub(crate) fn blocks(o: &Route, r: Rect) -> bool {
    o.points.windows(2).any(|s| enters(s[0], s[1], r))
        || o.label.is_some_and(|l| l.rect().overlaps(r))
}

fn board<'a>(graph: &'a Graph, p: &Partial) -> Option<Board<'a>> {
    let known = p
        .nodes
        .iter()
        .chain(&p.groups)
        .chain(&p.hints)
        .flatten()
        .map(|f| f.rect());
    let lines = p.routes.iter().flatten().flat_map(|r| {
        r.points
            .iter()
            .map(|&q| crate::geom::span(q, q))
            .chain(r.label.map(|l| l.rect()))
    });
    let bounds = known.chain(lines).reduce(Rect::union).unwrap_or(Rect {
        l: 0,
        t: 0,
        r: 0,
        b: 0,
    });
    let mut margin = 160 * PX;
    for (n, _) in graph
        .nodes
        .iter()
        .zip(&p.nodes)
        .filter(|(_, f)| f.is_none())
    {
        margin += n.width.max(n.height);
    }
    for (e, _) in graph
        .edges
        .iter()
        .zip(&p.routes)
        .filter(|(_, r)| r.is_none())
    {
        margin = margin.max(e.label_width + 160 * PX);
    }
    let mut xs: Vec<Unit> = p
        .nodes
        .iter()
        .chain(&p.hints)
        .flatten()
        .map(|f| f.x)
        .collect();
    let mut ys: Vec<Unit> = p
        .nodes
        .iter()
        .chain(&p.hints)
        .flatten()
        .map(|f| f.y)
        .collect();
    for q in p.routes.iter().flatten().flat_map(|r| &r.points) {
        xs.push(q.0);
        ys.push(q.1);
    }
    Some(Board::new(
        graph,
        Grid::new(xs, ys, bounds.pad(margin), GRID_LIMIT)?,
    ))
}

/// Fills in everything `given` leaves open and checks the result.
pub fn complete(graph: &Graph, given: &Partial, polish: usize) -> Result<Scene, Refusal> {
    let b = board(graph, given).ok_or(Refusal::TooLarge)?;
    let cells = b.grid.bends.len();
    let mut s = Solver {
        b,
        r: Router::default(),
        base: vec![0; graph.edges.len()],
        given: given.routes.clone(),
        site: given.nodes.iter().map(|f| f.is_none()).collect(),
    };
    for (&(a, z), r) in s.b.ends.iter().zip(&given.routes) {
        if r.is_none() {
            (s.site[a], s.site[z]) = (true, true);
        }
    }
    for (base, r) in s.base.iter_mut().zip(&given.routes) {
        if let Some(r) = r {
            let run: Unit = r.points.windows(2).map(|p| length(p[0], p[1])).sum();
            *base = i64::from(run) + i64::from(BEND) * (r.points.len() as i64 - 2);
        }
    }
    s.r.history = vec![0; cells];
    for (g, f) in given.groups.iter().enumerate() {
        s.b.set_group(g, *f);
    }
    for (n, f) in given.nodes.iter().enumerate() {
        s.b.set_node(n, *f);
    }
    for (e, r) in given.routes.iter().enumerate() {
        s.b.set_route(e, r.clone());
    }
    let mut touched: Vec<usize> = (0..graph.edges.len())
        .filter(|&e| s.b.routes[e].is_none())
        .collect();
    loop {
        let open: Vec<usize> = (0..graph.nodes.len())
            .filter(|&n| s.b.nodes[n].is_none())
            .collect();
        let linked = |n: usize| {
            s.b.ends
                .iter()
                .any(|&(a, z)| a == n && s.b.nodes[z].is_some() || z == n && s.b.nodes[a].is_some())
        };
        let Some(&n) = open.iter().find(|&&n| linked(n)).or(open.first()) else {
            break;
        };
        s.settle(n, given.hints[n])?;
    }
    touched.extend(s.route_all(s.missing())?);
    touched.sort_unstable();
    touched.dedup();
    s.improve(&touched, polish);
    let scene = s.scene();
    let faults = check::violations(graph, &scene);
    if faults.is_empty() {
        return Ok(scene);
    }
    let mut nodes: Vec<usize> = faults.iter().flat_map(|f| f.nodes.clone()).collect();
    let mut edges: Vec<usize> = faults.iter().flat_map(|f| f.edges.clone()).collect();
    for v in [&mut nodes, &mut edges] {
        v.sort_unstable();
        v.dedup();
    }
    Err(Refusal::Unsatisfied {
        nodes,
        edges,
        faults,
    })
}

/// Lays the whole graph out from nothing.
pub fn fresh(graph: &Graph, placer: &dyn Placer) -> Result<Scene, Refusal> {
    let mut last = Refusal::Unsatisfied {
        nodes: vec![],
        edges: vec![],
        faults: vec![],
    };
    // Room between ranks for one more box of the usual size, so that a step
    // inserted later fits in reading order without moving anything.
    let ranks = match graph.direction {
        Direction::TopBottom | Direction::BottomTop => 104,
        Direction::LeftRight | Direction::RightLeft => 144,
    };
    for (nodes, ranks) in [(40, ranks), (56, ranks + 32), (80, ranks + 64)] {
        let Some(p) = placer.place(
            graph,
            Spacing {
                nodes: nodes * PX,
                ranks: ranks * PX,
            },
        ) else {
            continue;
        };
        let snap = |v: Unit| (v + PITCH / 2).div_euclid(PITCH) * PITCH;
        let frames: Vec<Frame> = p
            .nodes
            .iter()
            .zip(&graph.nodes)
            .map(|(f, n)| Frame {
                x: snap(f.x),
                y: snap(f.y),
                w: n.width,
                h: n.height,
            })
            .collect();
        let mut zones: Vec<Rect> = p.groups.iter().map(|f| f.rect()).collect();
        for (i, f) in frames.iter().enumerate() {
            if let Some(g) = graph.group_of(i) {
                zones[g] = zones[g].union(room(f.rect()));
            }
        }
        let groups = zones.iter().zip(&graph.groups).map(|(z, g)| {
            let min = metrics::header(&g.label).0 + 16 * PX;
            let f = Rect {
                l: z.l & !1,
                t: z.t & !1,
                r: (z.r + 1) & !1,
                b: (z.b + 1) & !1,
            }
            .frame();
            Some(Frame {
                w: f.w.max(min),
                h: f.h.max(32 * PX),
                ..f
            })
        });
        let given = Partial {
            groups: groups.collect(),
            nodes: frames.into_iter().map(Some).collect(),
            routes: vec![None; graph.edges.len()],
            hints: vec![None; graph.nodes.len()],
        };
        match complete(graph, &given, 6) {
            Ok(scene) => return Ok(scene),
            Err(e) => last = e,
        }
    }
    Err(last)
}
