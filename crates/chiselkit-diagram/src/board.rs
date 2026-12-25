//! The routing board: a grid of candidate lines over the current geometry, with
//! exact occupancy counts so routes can be added and removed one at a time.

use crate::geom::{Frame, PX, Point, Rect, Unit, arrow};
use crate::model::{Graph, Route, Shape, header};

/// Grid pitch, which is also the least distance between parallel lines.
pub const PITCH: Unit = 8 * PX;
const NODE_PAD: Unit = 8 * PX;
const HEADER_PAD: Unit = 4 * PX;
pub const LABEL_PAD: Unit = 4 * PX;
const ARROW_PAD: Unit = 2 * PX;

pub struct Grid {
    pub xs: Vec<Unit>,
    pub ys: Vec<Unit>,
    /// Boxes and titles blocking the grid edge that leaves a vertex to the right or down.
    pub solid: [Vec<u16>; 2],
    /// Other routes, arrowheads and labels in the way of the same grid edge.
    pub taken: [Vec<u16>; 2],
    /// Horizontal and vertical lines passing through a vertex.
    pub through: [Vec<u16>; 2],
    /// Bends and ends on a vertex.
    pub bends: Vec<u16>,
}

fn lines(mut extra: Vec<Unit>, lo: Unit, hi: Unit) -> Vec<Unit> {
    let mut v = lo.div_euclid(PITCH) * PITCH;
    while v <= hi + PITCH {
        extra.push(v);
        v += PITCH;
    }
    extra.sort_unstable();
    extra.dedup();
    extra
}

/// Intervals between neighbouring lines that overlap the open range (a, b).
fn gaps(lines: &[Unit], a: Unit, b: Unit) -> std::ops::Range<usize> {
    let lo = lines.partition_point(|&v| v <= a).saturating_sub(1);
    let hi = lines.partition_point(|&v| v < b).min(lines.len() - 1);
    lo..hi.max(lo)
}

/// Lines strictly inside (a, b).
fn within(lines: &[Unit], a: Unit, b: Unit) -> std::ops::Range<usize> {
    let lo = lines.partition_point(|&v| v <= a);
    lo..lines.partition_point(|&v| v < b).max(lo)
}

fn bump(v: &mut u16, on: bool) {
    if on { *v += 1 } else { *v -= 1 }
}

impl Grid {
    /// `None` when the area needs more than `limit` vertices.
    pub fn new(xs: Vec<Unit>, ys: Vec<Unit>, bounds: Rect, limit: usize) -> Option<Grid> {
        let xs = lines(xs, bounds.l, bounds.r);
        let ys = lines(ys, bounds.t, bounds.b);
        let n = xs.len() * ys.len();
        if n > limit {
            return None;
        }
        let zero = || vec![0u16; n];
        Some(Grid {
            solid: [zero(), zero()],
            taken: [zero(), zero()],
            through: [zero(), zero()],
            bends: zero(),
            xs,
            ys,
        })
    }
    pub fn at(&self, i: usize, j: usize) -> usize {
        j * self.xs.len() + i
    }
    pub fn point(&self, v: usize) -> Point {
        (self.xs[v % self.xs.len()], self.ys[v / self.xs.len()])
    }
    fn block(&mut self, solid: bool, r: Rect, on: bool) {
        let nx = self.xs.len();
        let layer = if solid {
            &mut self.solid
        } else {
            &mut self.taken
        };
        let [across, down] = layer;
        for j in within(&self.ys, r.t, r.b) {
            for i in gaps(&self.xs, r.l, r.r) {
                bump(&mut across[j * nx + i], on);
            }
        }
        for j in gaps(&self.ys, r.t, r.b) {
            for i in within(&self.xs, r.l, r.r) {
                bump(&mut down[j * nx + i], on);
            }
        }
    }
    fn line(&mut self, p: Point, q: Point, on: bool) {
        let nx = self.xs.len();
        if p.1 == q.1 {
            let (a, b) = (p.0.min(q.0), p.0.max(q.0));
            for j in within(&self.ys, p.1 - PITCH, p.1 + PITCH) {
                for i in gaps(&self.xs, a - PITCH, b + PITCH) {
                    bump(&mut self.taken[0][j * nx + i], on);
                }
            }
            if let Ok(j) = self.ys.binary_search(&p.1) {
                for i in within(&self.xs, a - 1, b + 1) {
                    bump(&mut self.through[0][j * nx + i], on);
                }
            }
        } else {
            let (a, b) = (p.1.min(q.1), p.1.max(q.1));
            for j in gaps(&self.ys, a - PITCH, b + PITCH) {
                for i in within(&self.xs, p.0 - PITCH, p.0 + PITCH) {
                    bump(&mut self.taken[1][j * nx + i], on);
                }
            }
            if let Ok(i) = self.xs.binary_search(&p.0) {
                for j in within(&self.ys, a - 1, b + 1) {
                    bump(&mut self.through[1][j * nx + i], on);
                }
            }
        }
    }
    fn route(&mut self, r: &Route, on: bool) {
        for s in r.points.windows(2) {
            self.line(s[0], s[1], on);
        }
        for p in &r.points {
            if let (Ok(i), Ok(j)) = (self.xs.binary_search(&p.0), self.ys.binary_search(&p.1)) {
                let v = self.at(i, j);
                bump(&mut self.bends[v], on);
            }
        }
        self.block(false, arrow(&r.points).pad(ARROW_PAD), on);
        if let Some(l) = r.label {
            self.block(false, l.rect().pad(LABEL_PAD), on);
        }
    }
}

pub struct Board<'a> {
    pub graph: &'a Graph,
    pub ends: Vec<(usize, usize)>,
    pub grid: Grid,
    pub nodes: Vec<Option<Frame>>,
    pub groups: Vec<Option<Frame>>,
    pub routes: Vec<Option<Route>>,
}

impl<'a> Board<'a> {
    pub fn new(graph: &'a Graph, grid: Grid) -> Board<'a> {
        Board {
            ends: (0..graph.edges.len()).map(|e| graph.ends(e)).collect(),
            nodes: vec![None; graph.nodes.len()],
            groups: vec![None; graph.groups.len()],
            routes: vec![None; graph.edges.len()],
            graph,
            grid,
        }
    }
    pub fn set_node(&mut self, n: usize, f: Option<Frame>) -> Option<Frame> {
        let old = std::mem::replace(&mut self.nodes[n], f);
        if let Some(f) = old {
            self.grid.block(true, f.rect().pad(NODE_PAD), false);
        }
        if let Some(f) = f {
            self.grid.block(true, f.rect().pad(NODE_PAD), true);
        }
        old
    }
    pub fn set_group(&mut self, g: usize, f: Option<Frame>) -> Option<Frame> {
        let old = std::mem::replace(&mut self.groups[g], f);
        let group = &self.graph.groups[g];
        if let Some(f) = old {
            self.grid
                .block(true, header(group, f).pad(HEADER_PAD), false);
        }
        if let Some(f) = f {
            self.grid
                .block(true, header(group, f).pad(HEADER_PAD), true);
        }
        old
    }
    pub fn set_route(&mut self, e: usize, r: Option<Route>) -> Option<Route> {
        if let Some(r) = &self.routes[e] {
            self.grid.route(r, false);
        }
        if let Some(r) = &r {
            self.grid.route(r, true);
        }
        std::mem::replace(&mut self.routes[e], r)
    }
    pub fn shape(&self, n: usize) -> Shape {
        self.graph.nodes[n].shape
    }
    pub fn titles(&self) -> impl Iterator<Item = Rect> + '_ {
        self.graph
            .groups
            .iter()
            .zip(&self.groups)
            .filter_map(|(g, f)| f.map(|f| header(g, f)))
    }
}
