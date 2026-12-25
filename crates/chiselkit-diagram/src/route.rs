//! Orthogonal routing for one edge at a time: A* over the board's grid, then a
//! label slot beside the path. Costs are integers in scene units.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::board::{Board, LABEL_PAD, PITCH};
use crate::geom::{Frame, Meet, PX, Point, Rect, Unit, arrow, length, meet, span};
use crate::model::{Direction, Route, Shape};

pub const BEND: u32 = 32 * PX as u32;
pub const CROSSING: u32 = 400 * PX as u32;
const CONFLICT: u32 = 160 * PX as u32;
/// Label positions tried when a path has no slot beside it; four times as many
/// before giving up.
const LABEL_TRIALS: usize = 24;
const EXIT: Unit = 8 * PX;
const ENTRY: Unit = 16 * PX;

/// Sides of a box, and headings: right, down, left, up.
type Side = usize;
const HEADINGS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

pub fn downstream(d: Direction) -> Side {
    match d {
        Direction::LeftRight => 0,
        Direction::TopBottom => 1,
        Direction::RightLeft => 2,
        Direction::BottomTop => 3,
    }
}

fn opposite(s: Side) -> Side {
    (s + 2) % 4
}

/// How far `b` lies from `a` in the reading direction.
pub fn progress(d: Direction, a: Frame, b: Frame) -> Unit {
    let (x, y) = HEADINGS[downstream(d)];
    (b.x - a.x) * x + (b.y - a.y) * y
}

pub fn depth(d: Direction, f: Frame) -> Unit {
    if matches!(d, Direction::TopBottom | Direction::BottomTop) {
        f.h
    } else {
        f.w
    }
}

/// A grid vertex where a path leaves or reaches the space around a box.
#[derive(Clone, Copy, Debug)]
struct Terminal {
    vertex: usize,
    heading: Side,
    contact: Point,
    cost: u32,
}

/// One side of a box, and what it costs to leave or enter there.
#[derive(Clone, Copy)]
struct Approach {
    side: Side,
    base: u32,
    entry: bool,
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub route: Route,
    pub cost: u32,
}

#[derive(Default)]
pub struct Router {
    best: Vec<u32>,
    from: Vec<u32>,
    stamp: Vec<u32>,
    epoch: u32,
    /// Extra cost per vertex, raised where routes keep competing.
    pub history: Vec<u32>,
    /// Vertices expanded so far.
    pub work: u64,
    /// Paths costing this much or more are not worth finishing.
    pub cap: Option<u32>,
}

impl Router {
    fn terminals(
        &self,
        b: &Board,
        n: usize,
        Approach { side, base, entry }: Approach,
        soft: bool,
        out: &mut Vec<Terminal>,
    ) {
        let f = b.nodes[n].unwrap();
        let r = f.rect();
        let g = &b.grid;
        let nx = g.xs.len();
        let vertical = side % 2 == 1;
        let diamond = b.shape(n) == Shape::Diamond;
        let (centre, half, along, lines) = if vertical {
            (f.x, f.w / 2, &g.xs, &g.ys)
        } else {
            (f.y, f.h / 2, &g.ys, &g.xs)
        };
        let reach = if diamond {
            half / 2
        } else {
            (half - 12 * PX).max(0)
        };
        let border = [r.r, r.b, r.l, r.t][side];
        let sign = if side < 2 { 1 } else { -1 };
        let clear = if entry { ENTRY } else { EXIT };
        // The stub ends on the first line at least `clear` away from the border.
        let end = if sign > 0 {
            lines.partition_point(|&v| v < border + clear)
        } else {
            lines
                .partition_point(|&v| v <= border - clear)
                .wrapping_sub(1)
        };
        if end >= lines.len() {
            return;
        }
        let edges = if sign > 0 {
            lines.partition_point(|&v| v <= border).saturating_sub(1)..end
        } else {
            end..lines.partition_point(|&v| v < border).min(lines.len() - 1)
        };
        let lo = along.partition_point(|&v| v < centre - reach);
        let hi = along.partition_point(|&v| v <= centre + reach);
        let spot = |i: usize, k: usize| if vertical { k * nx + i } else { i * nx + k };
        let axis = usize::from(vertical);
        // What a new arrowhead here must not touch: others at this box, and labels.
        let heads = b.ends.iter().zip(&b.routes).filter(|(e, _)| e.1 == n);
        let heads = heads.filter_map(|(_, r)| r.as_ref().map(|r| arrow(&r.points)));
        let labels = b
            .routes
            .iter()
            .flatten()
            .filter_map(|r| r.label.map(|l| l.rect()));
        let near = r.pad(ENTRY);
        let keep_off: Vec<Rect> = heads.chain(labels.filter(|l| l.overlaps(near))).collect();
        'port: for i in lo..hi {
            let off = (along[i] - centre).abs();
            let mut cost = base + off as u32 * if diamond { 2 } else { 1 };
            for k in edges.clone() {
                let v = spot(i, k);
                let own = u16::from(
                    lines[k] < border.max(border + sign * 8 * PX)
                        && lines[k + 1] > border.min(border + sign * 8 * PX),
                );
                if g.solid[axis][v] > own {
                    continue 'port;
                }
                if g.taken[axis][v] > 0 {
                    if !soft {
                        continue 'port;
                    }
                    cost += CONFLICT;
                }
                // The vertex between this gap and the box.
                let mid = if sign > 0 { k } else { k + 1 };
                let outside = (lines[mid] - border) * sign > 0;
                let w = spot(i, mid);
                if outside && mid != end && g.bends[w] + g.through[1 - axis][w] > 0 {
                    if soft {
                        cost += CONFLICT;
                    } else if entry || g.bends[w] > 0 {
                        continue 'port;
                    } else {
                        cost += CROSSING * g.through[1 - axis][w] as u32;
                    }
                }
            }
            for k in [i.wrapping_sub(1), i + 1] {
                let near = along.get(k).is_some_and(|&v| (v - along[i]).abs() <= PITCH);
                if near && g.through[axis][spot(k, end)] > 0 {
                    cost += 24 * PX as u32;
                }
            }
            let depth = if diamond {
                (half_across(f, vertical) as i64 * (half - off) as i64 / half as i64) as Unit
            } else {
                half_across(f, vertical)
            };
            let c = if vertical { f.y } else { f.x } + sign * depth;
            let contact = if vertical {
                (along[i], c)
            } else {
                (c, along[i])
            };
            if entry {
                let head = arrow(&[
                    (
                        contact.0 + sign * i32::from(!vertical) * ENTRY,
                        contact.1 + sign * i32::from(vertical) * ENTRY,
                    ),
                    contact,
                ]);
                let crowded = keep_off.iter().filter(|h| h.overlaps(head)).count() as u32;
                if crowded > 0 && !soft {
                    continue;
                }
                cost += crowded * CONFLICT;
            }
            out.push(Terminal {
                vertex: spot(i, end),
                heading: if entry { opposite(side) } else { side },
                contact,
                cost,
            });
        }
    }

    fn both_ends(&self, b: &Board, e: usize, soft: bool) -> (Vec<Terminal>, Vec<Terminal>) {
        let (s, t) = b.ends[e];
        let (mut starts, mut goals) = (Vec::new(), Vec::new());
        let flow = downstream(b.graph.direction);
        if s == t {
            let side = (flow + 3) % 4;
            for (entry, out) in [(false, &mut starts), (true, &mut goals)] {
                self.terminals(
                    b,
                    s,
                    Approach {
                        side,
                        base: 0,
                        entry,
                    },
                    soft,
                    out,
                );
                let far = Approach {
                    side: opposite(side),
                    base: 64 * PX as u32,
                    entry,
                };
                self.terminals(b, s, far, soft, out);
            }
            let ahead = |p: Point| {
                let f = b.nodes[s].unwrap();
                (p.0 - f.x) * HEADINGS[flow].0 + (p.1 - f.y) * HEADINGS[flow].1
            };
            starts.retain(|t| ahead(t.contact) > 0);
            goals.retain(|t| ahead(t.contact) < 0);
            return (starts, goals);
        }
        let (a, z) = (b.nodes[s].unwrap(), b.nodes[t].unwrap());
        let d = b.graph.direction;
        let forward = progress(d, a, z) >= (depth(d, a) + depth(d, z)) / 2;
        for side in 0..4 {
            let px = |v: i32| (v * PX) as u32;
            let lateral = side % 2 != flow % 2;
            let turn = |n: usize| {
                if b.shape(n) == Shape::Diamond {
                    px(20)
                } else {
                    px(56)
                }
            };
            let (out, into) = match (forward, lateral) {
                (true, true) => (turn(s), turn(t)),
                (true, false) if side == flow => (0, px(240)),
                (true, false) => (px(240), 0),
                (false, true) => (0, 0),
                (false, false) => (px(48), px(48)),
            };
            self.terminals(
                b,
                s,
                Approach {
                    side,
                    base: out,
                    entry: false,
                },
                soft,
                &mut starts,
            );
            self.terminals(
                b,
                t,
                Approach {
                    side,
                    base: into,
                    entry: true,
                },
                soft,
                &mut goals,
            );
        }
        (starts, goals)
    }

    /// The cheapest path between two sets of terminals. `avoid` is an extra
    /// rectangle the path may not enter.
    fn search(
        &mut self,
        b: &Board,
        starts: &[Terminal],
        goals: &[Terminal],
        avoid: Option<Rect>,
        soft: bool,
    ) -> Option<(Vec<Point>, u32)> {
        if starts.is_empty() || goals.is_empty() {
            return None;
        }
        let g = &b.grid;
        let (nx, ny) = (g.xs.len(), g.ys.len());
        let states = nx * ny * 4;
        if self.best.len() < states {
            self.best.resize(states, 0);
            self.from.resize(states, 0);
            self.stamp.resize(states, 0);
        }
        if self.history.len() != nx * ny {
            self.history = vec![0; nx * ny];
        }
        self.epoch += 1;
        let epoch = self.epoch;
        let mut goals: Vec<Terminal> = goals.to_vec();
        goals.sort_by_key(|t| t.vertex);
        let target = goals
            .iter()
            .map(|t| g.point(t.vertex))
            .map(|p| span(p, p))
            .reduce(Rect::union)
            .unwrap();
        let floor = goals.iter().map(|t| t.cost).min().unwrap();
        // Never more than the true cost: the distance left and the turns it must take.
        let guess = |v: usize, heading: Side| {
            let (x, y) = g.point(v);
            let gap = |v: Unit, lo: Unit, hi: Unit| (lo - v).max(0) + (hi - v).min(0);
            let (dx, dy) = (gap(x, target.l, target.r), gap(y, target.t, target.b));
            let (along, across) = match heading {
                0 => (dx, dy),
                1 => (dy, dx),
                2 => (-dx, dy),
                _ => (-dy, dx),
            };
            let turns = if along < 0 { 2 } else { u32::from(across != 0) };
            (dx.abs() + dy.abs()) as u32 + turns * BEND + floor
        };
        let mut heap = BinaryHeap::new();
        const ROOT: u32 = u32::MAX;
        for t in starts {
            let s = t.vertex * 4 + t.heading;
            if self.stamp[s] != epoch || self.best[s] > t.cost {
                self.stamp[s] = epoch;
                self.best[s] = t.cost;
                self.from[s] = ROOT;
                heap.push(Reverse((t.cost + guess(t.vertex, t.heading), s as u32)));
            }
        }
        let mut done: Option<(u32, usize, u32)> = None;
        while let Some(Reverse((f, s))) = heap.pop() {
            if done.is_some_and(|(best, ..)| best <= f) || self.cap.is_some_and(|c| c <= f) {
                break;
            }
            let (v, dir) = (s as usize / 4, s as usize % 4);
            let cost = self.best[s as usize];
            if f != cost + guess(v, dir) {
                continue;
            }
            self.work += 1;
            let axis = dir % 2;
            let over = g.through[1 - axis][v] as u32 * CROSSING;
            let free = g.bends[v] == 0;
            let open = free && g.through[0][v] == 0 && g.through[1][v] == 0;
            let start = goals.partition_point(|t| t.vertex < v);
            for (k, t) in goals
                .iter()
                .enumerate()
                .skip(start)
                .take_while(|(_, t)| t.vertex == v)
            {
                let step = if t.heading == dir {
                    over + if free {
                        0
                    } else if soft {
                        CONFLICT
                    } else {
                        continue;
                    }
                } else if t.heading == opposite(dir) {
                    continue;
                } else {
                    BEND + if open {
                        0
                    } else if soft {
                        CONFLICT
                    } else {
                        continue;
                    }
                };
                let total = cost + step + t.cost;
                if done.is_none_or(|(best, ..)| total < best) {
                    done = Some((total, k, s));
                }
            }
            for next in [dir, (dir + 1) % 4, (dir + 3) % 4] {
                let mut c = cost;
                if next == dir {
                    c += over;
                    if !free {
                        if !soft {
                            continue;
                        }
                        c += CONFLICT;
                    }
                } else {
                    c += BEND;
                    if !open {
                        if !soft {
                            continue;
                        }
                        c += CONFLICT;
                    }
                }
                let (i, j) = (v % nx, v / nx);
                let (w, edge) = match next {
                    0 if i + 1 < nx => (v + 1, v),
                    1 if j + 1 < ny => (v + nx, v),
                    2 if i > 0 => (v - 1, v - 1),
                    3 if j > 0 => (v - nx, v - nx),
                    _ => continue,
                };
                let axis = next % 2;
                if g.solid[axis][edge] > 0 {
                    continue;
                }
                if g.taken[axis][edge] > 0 {
                    if !soft {
                        continue;
                    }
                    c += CONFLICT;
                }
                let (p, q) = (g.point(v), g.point(w));
                if avoid.is_some_and(|r| crate::geom::enters(p, q, r)) {
                    continue;
                }
                c += length(p, q) as u32;
                if soft {
                    c += self.history[w];
                }
                let t = w * 4 + next;
                if self.stamp[t] != epoch || self.best[t] > c {
                    self.stamp[t] = epoch;
                    self.best[t] = c;
                    self.from[t] = s;
                    heap.push(Reverse((c + guess(w, next), t as u32)));
                }
            }
        }
        let (cost, k, mut s) = done.filter(|d| self.cap.is_none_or(|c| d.0 < c))?;
        let mut points = vec![goals[k].contact, g.point(goals[k].vertex)];
        loop {
            points.push(g.point(s as usize / 4));
            let up = self.from[s as usize];
            if up == ROOT {
                break;
            }
            s = up;
        }
        let first = starts
            .iter()
            .filter(|t| t.vertex * 4 + t.heading == s as usize)
            .min_by_key(|t| t.cost)?;
        points.push(first.contact);
        points.reverse();
        Some((simplify(points), cost))
    }

    /// The best path and label slot that leave everything else in place.
    pub fn route(&mut self, b: &Board, e: usize) -> Option<Plan> {
        let (starts, goals) = self.both_ends(b, e, false);
        let (points, cost) = self.search(b, &starts, &goals, None, false)?;
        if folds(&points) {
            return None;
        }
        if b.graph.edges[e].label.is_empty() {
            return Some(Plan {
                route: Route {
                    points,
                    label: None,
                },
                cost,
            });
        }
        let plain = label_slot(b, e, &points, false).map(|(label, extra)| Plan {
            route: Route {
                points,
                label: Some(label),
            },
            cost: cost + extra,
        });
        match plain {
            Some(p) => Some(p),
            None => self.around_label(b, e, &starts, &goals),
        }
    }

    /// Chooses free space for the label first, then routes past it.
    fn around_label(
        &mut self,
        b: &Board,
        e: usize,
        starts: &[Terminal],
        goals: &[Terminal],
    ) -> Option<Plan> {
        let edge = &b.graph.edges[e];
        let g = &b.grid;
        let (s, t) = b.ends[e];
        let (a, z) = (b.nodes[s]?, b.nodes[t]?);
        let area = a.rect().union(z.rect()).pad(edge.label_width / 2 + 64 * PX);
        let mut spots = Vec::new();
        for (j, &y) in
            g.ys.iter()
                .enumerate()
                .filter(|(_, y)| (area.t..=area.b).contains(y))
        {
            for (i, &x) in
                g.xs.iter()
                    .enumerate()
                    .filter(|(_, x)| (area.l..=area.r).contains(x))
            {
                if x % (2 * PITCH) != 0 || y % (2 * PITCH) != 0 {
                    continue;
                }
                let v = g.at(i, j);
                if g.bends[v] + g.through[0][v] + g.through[1][v] > 0 {
                    continue;
                }
                // A path through here is at least this long.
                let reach = |f: Frame| {
                    let r = f.rect();
                    ((r.l - x).max(x - r.r).max(0) + (r.t - y).max(y - r.b).max(0)) as u32
                };
                let least = reach(a) + reach(z);
                let centred =
                    ((x - a.x).abs() + (y - a.y).abs() + (x - z.x).abs() + (y - z.y).abs()) as u32;
                for (heading, step) in HEADINGS.iter().enumerate() {
                    for side in [-1, 1] {
                        let (lw, lh) = (edge.label_width, edge.label_height);
                        let c = if heading % 2 == 0 {
                            (x, y + side * (lh / 2 + LABEL_PAD))
                        } else {
                            (x + side * (lw / 2 + LABEL_PAD), y)
                        };
                        let toward = (z.x - a.x) * step.0 + (z.y - a.y) * step.1;
                        let bias = if toward < 0 { 200 * PX as u32 } else { 0 };
                        spots.push((
                            least + centred / 4 + bias,
                            v,
                            heading,
                            side,
                            least,
                            Frame {
                                x: c.0,
                                y: c.1,
                                w: lw,
                                h: lh,
                            },
                        ));
                    }
                }
            }
        }
        spots.sort_by_key(|&(c, v, h, s, ..)| (c, v, h, s));
        let mut best: Option<Plan> = None;
        let mut tried: Vec<(Side, Frame)> = Vec::new();
        let cap = self.cap;
        for (_, vertex, heading, _, least, label) in spots {
            if tried.len()
                >= if best.is_some() {
                    LABEL_TRIALS
                } else {
                    4 * LABEL_TRIALS
                }
            {
                break;
            }
            let bound = best.as_ref().map(|p| p.cost).or(cap);
            let close = |&(h, f): &(Side, Frame)| {
                h == heading && (f.x - label.x).abs().max((f.y - label.y).abs()) < 3 * PITCH
            };
            if bound.is_some_and(|c| c <= least)
                || tried.iter().any(close)
                || !slot_free(b, e, label.rect(), &[])
            {
                continue;
            }
            tried.push((heading, label));
            let mid = [Terminal {
                vertex,
                heading,
                contact: g.point(vertex),
                cost: 0,
            }];
            let block = Some(label.rect().pad(LABEL_PAD - 1));
            self.cap = best.as_ref().map(|p| p.cost).or(cap);
            let Some((head, c1)) = self.search(b, starts, &mid, block, false) else {
                continue;
            };
            self.cap = self.cap.map(|c| c - c1);
            let Some((tail, c2)) = self.search(b, &mid, goals, block, false) else {
                continue;
            };
            let points = simplify(head.into_iter().chain(tail).collect());
            if folds(&points) || !slot_free(b, e, label.rect(), &points) {
                continue;
            }
            best = Some(Plan {
                route: Route {
                    points,
                    label: Some(label),
                },
                cost: c1 + c2,
            });
        }
        self.cap = cap;
        best
    }

    /// A path that may displace other routes, for when none is free.
    pub fn force(&mut self, b: &Board, e: usize) -> Option<Plan> {
        let (starts, goals) = self.both_ends(b, e, true);
        let (points, cost) = self.search(b, &starts, &goals, None, true)?;
        if folds(&points) {
            return None;
        }
        let label = if b.graph.edges[e].label.is_empty() {
            None
        } else {
            Some(label_slot(b, e, &points, true)?.0)
        };
        Some(Plan {
            route: Route { points, label },
            cost,
        })
    }
}

fn half_across(f: Frame, vertical: bool) -> Unit {
    if vertical { f.h / 2 } else { f.w / 2 }
}

fn simplify(points: Vec<Point>) -> Vec<Point> {
    let mut out: Vec<Point> = Vec::with_capacity(points.len());
    for p in points {
        if out.last() == Some(&p) {
            continue;
        }
        if let [.., a, b] = out[..]
            && (b.0 - a.0).signum() == (p.0 - b.0).signum()
            && (b.1 - a.1).signum() == (p.1 - b.1).signum()
        {
            out.pop();
        }
        out.push(p);
    }
    out
}

/// Whether a path doubles back or meets itself anywhere but at consecutive bends.
fn folds(points: &[Point]) -> bool {
    let segs: Vec<_> = points.windows(2).map(|s| (s[0], s[1])).collect();
    segs.is_empty()
        || segs
            .windows(2)
            .any(|s| (s[0].0.0 == s[0].1.0) == (s[1].0.0 == s[1].1.0))
        || (2..segs.len()).any(|i| {
            segs[..i - 1]
                .iter()
                .any(|&s| meet(s, segs[i]) != Meet::Apart)
        })
}

/// Whether a label box clears everything but lines it may displace.
fn slot_clear(b: &Board, r: Rect) -> bool {
    let near = r.pad(LABEL_PAD);
    b.nodes.iter().flatten().all(|f| !near.overlaps(f.rect()))
        && b.titles().all(|t| !near.overlaps(t))
}

fn hits(points: &[Point], r: Rect) -> bool {
    points
        .windows(2)
        .any(|s| crate::geom::enters(s[0], s[1], r))
}

fn blocks_label(other: &Route, r: Rect) -> bool {
    let near = r.pad(LABEL_PAD - 1);
    hits(&other.points, near)
        || near.overlaps(arrow(&other.points))
        || other.label.is_some_and(|l| near.overlaps(l.rect()))
}

fn slot_free(b: &Board, e: usize, r: Rect, own: &[Point]) -> bool {
    slot_clear(b, r)
        && (own.is_empty() || !hits(own, r.pad(LABEL_PAD - 1)) && !r.pad(PX).overlaps(arrow(own)))
        && b.routes
            .iter()
            .enumerate()
            .all(|(k, o)| k == e || o.as_ref().is_none_or(|o| !blocks_label(o, r)))
}

/// The best place for a label beside a path.
pub fn label_slot(b: &Board, e: usize, points: &[Point], soft: bool) -> Option<(Frame, u32)> {
    let edge = &b.graph.edges[e];
    let (w, h) = (edge.label_width, edge.label_height);
    let total: Unit = points.windows(2).map(|s| length(s[0], s[1])).sum();
    let wish = if b.shape(b.ends[e].0) == Shape::Diamond {
        (total / 2).min(48 * PX)
    } else {
        total / 2
    };
    let mut best: Option<(Frame, u32)> = None;
    let mut walked = 0;
    for s in points.windows(2) {
        let (p, q) = (s[0], s[1]);
        let len = length(p, q);
        let flat = p.1 == q.1;
        let size = if flat { w } else { h };
        let mut at = vec![len / 2];
        if len > size {
            let mut k = size / 2;
            while k <= len - size / 2 {
                at.push(k);
                k += PITCH;
            }
        } else {
            at.extend([0, len]);
        }
        let step = |d: Unit| {
            if flat {
                (p.0 + (q.0 - p.0).signum() * d, p.1)
            } else {
                (p.0, p.1 + (q.1 - p.1).signum() * d)
            }
        };
        for d in at {
            let c = step(d);
            for side in [1, -1] {
                let (f, bias) = if flat {
                    (
                        Frame {
                            x: c.0,
                            y: c.1 - side * (h / 2 + LABEL_PAD),
                            w,
                            h,
                        },
                        if side > 0 { 0 } else { 6 },
                    )
                } else {
                    (
                        Frame {
                            x: c.0 + side * (w / 2 + LABEL_PAD),
                            y: c.1,
                            w,
                            h,
                        },
                        if side > 0 { 0 } else { 6 },
                    )
                };
                let short = if len < size { 24 } else { 0 };
                let mut cost = ((walked + d - wish).abs() / 4 + (bias + short) * PX) as u32;
                if best.as_ref().is_some_and(|(_, c)| *c <= cost) {
                    continue;
                }
                let r = f.rect();
                if !slot_clear(b, r)
                    || hits(points, r.pad(LABEL_PAD - 1))
                    || r.pad(PX).overlaps(arrow(points))
                {
                    continue;
                }
                let others = || {
                    b.routes
                        .iter()
                        .enumerate()
                        .filter(|(k, _)| *k != e)
                        .filter_map(|(_, o)| o.as_ref())
                };
                let blocked = others().filter(|o| blocks_label(o, r)).count() as u32;
                if blocked > 0 && !soft {
                    continue;
                }
                cost += blocked * CONFLICT;
                cost += others().filter(|o| hits(&o.points, r.pad(12 * PX))).count() as u32
                    * 24
                    * PX as u32;
                for z in b.groups.iter().flatten().map(|f| f.rect()) {
                    if z.overlaps(r) && !z.contains(r) {
                        cost += 80 * PX as u32;
                    }
                }
                if best.as_ref().is_none_or(|(_, c)| cost < *c) {
                    best = Some((f, cost));
                }
            }
        }
        walked += len;
    }
    best
}

/// Whether two finished routes cannot both stay where they are.
pub fn conflict(a: &Route, b: &Route) -> bool {
    let close = |a: &Route, b: &Route| {
        a.points.windows(2).any(|s| {
            b.points.windows(2).any(|t| {
                let (p, q) = (span(s[0], s[1]), span(t[0], t[1]));
                let (sh, th) = (p.t == p.b, q.t == q.b);
                if sh == th {
                    if sh {
                        (p.t - q.t).abs() < PITCH && p.l < q.r + PITCH && q.l < p.r + PITCH
                    } else {
                        (p.l - q.l).abs() < PITCH && p.t < q.b + PITCH && q.t < p.b + PITCH
                    }
                } else {
                    meet((s[0], s[1]), (t[0], t[1])) == Meet::Touch
                }
            })
        })
    };
    close(a, b)
        || hits(&a.points, arrow(&b.points).pad(PX))
        || hits(&b.points, arrow(&a.points).pad(PX))
        || arrow(&a.points).overlaps(arrow(&b.points))
        || a.label.is_some_and(|l| blocks_label(b, l.rect()))
        || b.label.is_some_and(|l| blocks_label(a, l.rect()))
}
