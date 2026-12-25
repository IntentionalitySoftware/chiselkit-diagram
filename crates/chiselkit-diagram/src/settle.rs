//! Finds a home for one new or resized node. Free spots near its neighbours come
//! first; nudging boxes aside is a priced alternative, never a global shift.

use crate::board::PITCH;
use crate::geom::{Frame, PX, Rect, Unit, length};
use crate::layout::{Refusal, Solver, blocks, room};
use crate::model::{Direction, Route, header};
use crate::route::{CROSSING, depth, progress};

/// Least distance between boxes: an arrowhead, its stem and a line's clearance.
const GAP: Unit = 24 * PX;
/// Spots routed in full before the best are compared.
const TRIALS: usize = 24;
/// Candidates that are polished and compared by total cost.
const FINALISTS: usize = 5;
/// Most boxes one insertion may nudge.
const MAX_SHOVES: usize = 8;
const SHOVE: i64 = 4000 * PX as i64;
const SHOVE_AT_SITE: i64 = 300 * PX as i64;
const REGROUP: i64 = 200 * PX as i64;
const BACKWARD: i64 = 120 * PX as i64;

/// A placement to try: the node, and any boxes that make way for it.
#[derive(Clone, Debug)]
struct Site {
    at: Frame,
    shoves: Vec<(usize, Frame)>,
}

/// An edge from the node being placed to one that is already down.
#[derive(Clone, Copy, Debug)]
struct Link {
    edge: usize,
    peer: usize,
    incoming: bool,
}

struct Undo {
    nodes: Vec<(usize, Option<Frame>)>,
    groups: Vec<(usize, Option<Frame>)>,
    routes: Vec<(usize, Option<Route>, i64)>,
}

struct Trial {
    cost: i64,
    /// The part of the cost that is not in any route.
    fixed: i64,
    undo: Undo,
}

/// A box measured along and across the reading direction.
#[derive(Clone, Copy)]
struct Lane {
    start: Unit,
    end: Unit,
    left: Unit,
    right: Unit,
}

impl Lane {
    fn of(d: Direction, f: Frame) -> Lane {
        let r = f.rect();
        let (start, end, left, right) = match d {
            Direction::TopBottom => (r.t, r.b, r.l, r.r),
            Direction::BottomTop => (-r.b, -r.t, r.l, r.r),
            Direction::LeftRight => (r.l, r.r, r.t, r.b),
            Direction::RightLeft => (-r.r, -r.l, r.t, r.b),
        };
        Lane {
            start,
            end,
            left,
            right,
        }
    }
    fn near(self, o: Lane) -> bool {
        self.start < o.end + GAP
            && o.start < self.end + GAP
            && self.left < o.right + GAP
            && o.left < self.right + GAP
    }
    fn middle(self) -> Unit {
        self.start / 2 + self.end / 2
    }
}

/// Moves a box so it starts at or after `start`, with its centre on the grid.
fn begin(d: Direction, f: Frame, start: Unit) -> Frame {
    let up =
        |v: Unit| v.div_euclid(PITCH) * PITCH + if v.rem_euclid(PITCH) > 0 { PITCH } else { 0 };
    let c = up(start + depth(d, f) / 2);
    match d {
        Direction::TopBottom => Frame { y: c, ..f },
        Direction::BottomTop => Frame { y: -c, ..f },
        Direction::LeftRight => Frame { x: c, ..f },
        Direction::RightLeft => Frame { x: -c, ..f },
    }
}

fn axis(lo: Unit, hi: Unit) -> Vec<Unit> {
    (lo.div_euclid(PITCH) + 1..=hi.div_euclid(PITCH))
        .map(|k| k * PITCH)
        .collect()
}

impl Solver<'_> {
    /// Places one node and routes its edges.
    pub fn settle(&mut self, n: usize, hint: Option<Frame>) -> Result<(), Refusal> {
        let node = &self.b.graph.nodes[n];
        let (w, h) = (node.width, node.height);
        let links: Vec<Link> = (0..self.b.ends.len())
            .filter_map(|edge| match self.b.ends[edge] {
                (s, t) if s == n && t != n && self.b.nodes[t].is_some() => Some(Link {
                    edge,
                    peer: t,
                    incoming: false,
                }),
                (s, t) if t == n && s != n && self.b.nodes[s].is_some() => Some(Link {
                    edge,
                    peer: s,
                    incoming: true,
                }),
                _ => None,
            })
            .collect();
        let known: Vec<Rect> = self.b.nodes.iter().flatten().map(|f| f.rect()).collect();
        let whole = known.iter().copied().reduce(Rect::union).unwrap_or(Rect {
            l: 0,
            t: 0,
            r: 0,
            b: 0,
        });
        let near = links
            .iter()
            .map(|l| self.b.nodes[l.peer].unwrap().rect())
            .chain(hint.map(|f| f.rect()))
            .reduce(Rect::union);
        let around = |r: Rect| {
            Rect {
                l: r.l - w,
                r: r.r + w,
                t: r.t - h,
                b: r.b + h,
            }
            .pad(120 * PX)
        };
        let mut finals = Vec::new();
        let mut windows = vec![near.unwrap_or(whole)];
        if near.is_some() {
            windows.push(whole);
        }
        for (i, area) in windows.into_iter().enumerate() {
            let spots = self.spots(n, &links, hint, around(area), whole);
            let room = if i == 0 {
                self.make_room(n, &links, hint)
            } else {
                vec![]
            };
            self.compare(n, &links, hint, &spots, room, &mut finals);
            if self.over_budget() {
                return Err(Refusal::WorkLimit);
            }
            // Look further afield only while the choice is to move boxes that have
            // nothing to do with the edit.
            let calm = |s: &Site| s.shoves.iter().all(|&(k, _)| self.site[k]);
            if finals.iter().any(|(_, s)| calm(s)) {
                break;
            }
        }
        // Polish the leading candidates before choosing: a small reroute at the
        // edit can remove a crossing that made the better spot look worse.
        finals.sort_by_key(|(cost, s): &(i64, Site)| (*cost, s.shoves.len(), s.at.y, s.at.x));
        let mut chosen: Option<(i64, Site)> = None;
        for (_, site) in finals.into_iter().take(FINALISTS) {
            let before = (self.b.routes.clone(), self.base.clone());
            let Some(fixed) = self.adopt(n, &site, &links) else {
                continue;
            };
            let total = fixed.0 + drift(&site, hint) + self.total();
            for (e, r) in before.0.into_iter().enumerate() {
                if self.b.routes[e] != r {
                    self.b.set_route(e, r);
                }
            }
            self.base = before.1;
            self.rollback(Undo {
                routes: vec![],
                ..fixed.1
            });
            if chosen.as_ref().is_none_or(|c| total < c.0) {
                chosen = Some((total, site));
            }
        }
        let refusal = || Refusal::Unsatisfied {
            nodes: vec![n],
            edges: links.iter().map(|l| l.edge).collect(),
            faults: vec![],
        };
        let (_, site) = chosen.ok_or_else(refusal)?;
        self.adopt(n, &site, &links).ok_or_else(refusal)?;
        Ok(())
    }

    fn adopt(&mut self, n: usize, site: &Site, links: &[Link]) -> Option<(i64, Undo)> {
        let t = self.attempt(n, site, links, None)?;
        let changed: Vec<usize> = t.undo.routes.iter().map(|u| u.0).collect();
        self.improve(&changed, 2);
        Some((t.fixed, t.undo))
    }

    /// Free spots in a window, cheapest first by a quick estimate.
    fn spots(
        &self,
        n: usize,
        links: &[Link],
        hint: Option<Frame>,
        window: Rect,
        whole: Rect,
    ) -> Vec<(i64, Unit, Unit)> {
        let node = &self.b.graph.nodes[n];
        let (w, h) = (node.width, node.height);
        let mut centres = (axis(window.l, window.r), axis(window.t, window.b));
        for m in links
            .iter()
            .map(|l| self.b.nodes[l.peer].unwrap())
            .chain(hint)
        {
            centres.0.push(m.x);
            centres.1.push(m.y);
        }
        for v in [&mut centres.0, &mut centres.1] {
            v.sort_unstable();
            v.dedup();
        }
        let known: Vec<Rect> = self.b.nodes.iter().flatten().map(|f| f.rect()).collect();
        let mut spots = Vec::new();
        for &y in &centres.1 {
            for &x in &centres.0 {
                let at = Frame { x, y, w, h };
                let r = at.rect();
                // A resized box may keep a tighter fit where it already is.
                let gap = if hint.is_some_and(|p| (p.x, p.y) == (x, y)) {
                    16 * PX
                } else {
                    GAP
                };
                if known.iter().any(|k| k.pad(gap).overlaps(r))
                    || self.b.titles().any(|t| t.pad(PITCH).overlaps(r))
                {
                    continue;
                }
                let Some(group) = self.regroup(n, r) else {
                    continue;
                };
                let mut cost = if group.is_some() { REGROUP } else { 0 };
                cost += links.iter().map(|l| self.guess(l, at)).sum::<i64>();
                if let Some(p) = hint {
                    cost += i64::from(length((x, y), (p.x, p.y)))
                        / if links.is_empty() { 1 } else { 4 };
                } else if links.is_empty() {
                    // Nothing to be near: start a new row under the diagram.
                    cost += i64::from(length((x, y), (whole.l + w / 2, whole.b + GAP + h / 2)));
                }
                spots.push((cost, y, x));
            }
        }
        spots.sort_unstable();
        spots.truncate(1500);
        for (cost, y, x) in &mut spots {
            let r = Frame { x: *x, y: *y, w, h }.rect().pad(PITCH);
            let hit = (0..self.b.routes.len())
                .filter(|&e| self.b.routes[e].as_ref().is_some_and(|o| blocks(o, r)));
            *cost += hit.map(|e| self.upheaval(e)).sum::<i64>();
        }
        spots.sort_unstable();
        spots
    }

    /// Placements that open a gap between a source and what follows it, pushing
    /// only the boxes that are in the way and only as far as they must go.
    fn make_room(&self, n: usize, links: &[Link], hint: Option<Frame>) -> Vec<Site> {
        let d = self.b.graph.direction;
        let node = &self.b.graph.nodes[n];
        let blank = Frame {
            x: 0,
            y: 0,
            w: node.width,
            h: node.height,
        };
        let tall = matches!(d, Direction::TopBottom | Direction::BottomTop);
        let mut out = Vec::new();
        for from in links.iter().filter(|l| l.incoming) {
            let a = self.b.nodes[from.peer].unwrap();
            let peers = links.iter().map(|l| self.b.nodes[l.peer].unwrap());
            let mut across: Vec<Unit> = peers
                .chain(hint)
                .map(|f| if tall { f.x } else { f.y })
                .collect();
            across.sort_unstable();
            across.dedup();
            let edge = &self.b.graph.edges[from.edge];
            let label = if tall {
                edge.label_height
            } else {
                edge.label_width
            };
            let mut leads = vec![GAP];
            if label > 0 {
                leads.push(GAP + label + PITCH);
            }
            for &c in &across {
                for &lead in &leads {
                    let blank = if tall {
                        Frame { x: c, ..blank }
                    } else {
                        Frame { y: c, ..blank }
                    };
                    let at = begin(d, blank, Lane::of(d, a).end + lead);
                    out.extend(self.shove(n, at));
                }
            }
        }
        out
    }

    /// Clears `at` by pushing boxes downstream.
    fn shove(&self, n: usize, mut at: Frame) -> Option<Site> {
        let d = self.b.graph.direction;
        let mut now = self.b.nodes.clone();
        for _ in 0..4 {
            let me = Lane::of(d, at);
            let above = now
                .iter()
                .flatten()
                .map(|&f| Lane::of(d, f))
                .filter(|o| o.near(me) && o.middle() < me.middle());
            let Some(end) = above.map(|o| o.end).max() else {
                break;
            };
            at = begin(d, at, end + GAP);
        }
        now[n] = Some(at);
        let mut queue = vec![n];
        let mut moved: Vec<usize> = Vec::new();
        while let Some(k) = queue.pop() {
            let front = Lane::of(d, now[k].unwrap());
            for m in (0..now.len()).filter(|&m| m != k && m != n) {
                let Some(f) = now[m].filter(|&f| Lane::of(d, f).near(front)) else {
                    continue;
                };
                if Lane::of(d, f).middle() < front.middle() {
                    return None;
                }
                now[m] = Some(begin(d, f, front.end + GAP));
                queue.push(m);
                if !moved.contains(&m) {
                    moved.push(m);
                }
                if moved.len() > MAX_SHOVES {
                    return None;
                }
            }
        }
        moved.sort_unstable();
        (!moved.is_empty()).then(|| Site {
            at,
            shoves: moved.into_iter().map(|m| (m, now[m].unwrap())).collect(),
        })
    }

    /// Routes the most promising candidates in full and keeps the ones that work.
    fn compare(
        &mut self,
        n: usize,
        links: &[Link],
        hint: Option<Frame>,
        spots: &[(i64, Unit, Unit)],
        room: Vec<Site>,
        finals: &mut Vec<(i64, Site)>,
    ) {
        let node = &self.b.graph.nodes[n];
        let (w, h) = (node.width, node.height);
        let mut best: Option<(i64, Unit, Unit)> = None;
        let mut tried: Vec<(Unit, Unit)> = Vec::new();
        for &(guess, y, x) in spots {
            if tried.len() == TRIALS || best.is_some_and(|(c, ..)| guess > 2 * c) {
                break;
            }
            if tried
                .iter()
                .any(|t| (t.0 - x).abs().max((t.1 - y).abs()) < 40 * PX)
            {
                continue;
            }
            tried.push((x, y));
            self.consider(
                n,
                Site {
                    at: Frame { x, y, w, h },
                    shoves: vec![],
                },
                links,
                hint,
                &mut best,
                finals,
            );
        }
        for step in [3, 1] {
            let Some((_, y, x)) = best else { break };
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (x, y) = (x + dx * step * PITCH, y + dy * step * PITCH);
                if spots.iter().any(|p| (p.1, p.2) == (y, x)) {
                    self.consider(
                        n,
                        Site {
                            at: Frame { x, y, w, h },
                            shoves: vec![],
                        },
                        links,
                        hint,
                        &mut best,
                        finals,
                    );
                }
            }
        }
        for site in room {
            self.consider(n, site, links, hint, &mut best, finals);
        }
    }

    fn consider(
        &mut self,
        n: usize,
        site: Site,
        links: &[Link],
        hint: Option<Frame>,
        best: &mut Option<(i64, Unit, Unit)>,
        finals: &mut Vec<(i64, Site)>,
    ) {
        // Leave a margin over the best so far for polishing to win back.
        let limit = best.map(|b| b.0 + 2 * i64::from(CROSSING));
        let Some(t) = self.attempt(n, &site, links, limit) else {
            return;
        };
        self.rollback(t.undo);
        let cost = t.cost + drift(&site, hint);
        if best.is_none_or(|b| (cost, site.at.y, site.at.x) < b) {
            *best = Some((cost, site.at.y, site.at.x));
        }
        finals.push((cost, site));
    }

    /// Room for a node in its group: the group's new frame, or `None` if it cannot fit.
    fn regroup(&self, n: usize, r: Rect) -> Option<Option<(usize, Frame)>> {
        let own = self.b.graph.group_of(n);
        for (g, f) in self.b.groups.iter().enumerate() {
            if Some(g) != own && f.is_some_and(|f| f.rect().pad(PITCH).overlaps(r)) {
                return None;
            }
        }
        let Some(g) = own else { return Some(None) };
        let need = room(r);
        let Some(f) = self.b.groups[g] else {
            return Some(Some((g, need.frame())));
        };
        if f.rect().contains(need) {
            return Some(None);
        }
        let grown = f.rect().union(need);
        let title = header(&self.b.graph.groups[g], grown.frame()).pad(PITCH);
        let nodes = self
            .b
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(k, f)| f.map(|f| (k, f.rect())));
        let clash = nodes.filter(|&(k, _)| k != n).any(|(k, r)| {
            if self.b.graph.group_of(k) == own {
                title.overlaps(r)
            } else {
                grown.pad(PITCH).overlaps(r)
            }
        });
        let zones = self
            .b
            .groups
            .iter()
            .enumerate()
            .filter_map(|(k, f)| f.map(|f| (k, f.rect())));
        let clash = clash
            || zones
                .filter(|&(k, _)| k != g)
                .any(|(_, z)| grown.pad(PITCH).overlaps(z))
            || self.b.routes.iter().flatten().any(|o| blocks(o, title));
        if clash || title.overlaps(r) {
            None
        } else {
            Some(Some((g, grown.frame())))
        }
    }

    /// A quick estimate of what one connection will cost.
    fn guess(&self, link: &Link, at: Frame) -> i64 {
        let d = self.b.graph.direction;
        let edge = &self.b.graph.edges[link.edge];
        let m = self.b.nodes[link.peer].unwrap();
        let (a, z) = if link.incoming { (m, at) } else { (at, m) };
        let gap = progress(d, a, z) - (depth(d, a) + depth(d, z)) / 2;
        let (across, reach, need) = if matches!(d, Direction::TopBottom | Direction::BottomTop) {
            ((a.x - z.x).abs(), (a.w + z.w) / 4, edge.label_height)
        } else {
            ((a.y - z.y).abs(), (a.h + z.h) / 4, edge.label_width)
        };
        let ideal = need + 40 * PX;
        let mut cost = i64::from(gap.abs()) + i64::from(across);
        if gap < GAP {
            cost += 176 * PX as i64 + i64::from((-gap).max(0));
        } else {
            cost += i64::from((ideal - gap).max(0));
            if across > reach {
                cost += 64 * PX as i64;
            }
        }
        cost
    }

    /// Puts a node down and routes around it, giving up once `limit` is reached.
    /// On failure the board is as it was.
    fn attempt(
        &mut self,
        n: usize,
        site: &Site,
        links: &[Link],
        limit: Option<i64>,
    ) -> Option<Trial> {
        let mut undo = Undo {
            nodes: vec![],
            groups: vec![],
            routes: vec![],
        };
        let mut fixed = 0;
        let mut placed = site.shoves.clone();
        placed.push((n, site.at));
        for &(k, f) in &site.shoves {
            let p = self.b.nodes[k].unwrap();
            let far = i64::from(length((p.x, p.y), (f.x, f.y)));
            fixed += if self.site[k] {
                SHOVE_AT_SITE + 2 * far
            } else {
                SHOVE + far
            };
        }
        for &(k, f) in &placed {
            undo.nodes.push((k, self.b.set_node(k, Some(f))));
        }
        let mut edges: Vec<usize> = links.iter().map(|l| l.edge).collect();
        edges.extend((0..self.b.ends.len()).filter(|&e| self.b.ends[e] == (n, n)));
        undo.routes.extend(edges.iter().map(|&e| (e, None, 0)));
        let mut cost = 0;
        for e in 0..self.b.routes.len() {
            let (s, t) = self.b.ends[e];
            let loose = self.b.routes[e].as_ref().is_some_and(|o| {
                placed
                    .iter()
                    .any(|&(k, f)| k == s || k == t || blocks(o, f.rect().pad(PITCH)))
            });
            if loose {
                undo.routes
                    .push((e, self.b.set_route(e, None), self.base[e]));
                cost += self.upheaval(e);
                edges.push(e);
            }
        }
        for &(k, f) in &placed {
            match self.regroup(k, f.rect()) {
                None => {
                    self.rollback(undo);
                    return None;
                }
                Some(Some((g, f))) => {
                    undo.groups.push((g, self.b.set_group(g, Some(f))));
                    fixed += REGROUP;
                }
                Some(None) => {}
            }
        }
        edges.sort_by_key(|&e| (self.span(e), e));
        for e in edges {
            self.r.cap = limit.map(|l| (l - cost - fixed).max(0) as u32);
            let plan = self.r.route(&self.b, e);
            self.r.cap = None;
            let Some(p) = plan else {
                self.rollback(undo);
                return None;
            };
            cost += i64::from(p.cost);
            self.put(e, p);
        }
        let d = self.b.graph.direction;
        for l in links {
            let m = self.b.nodes[l.peer].unwrap();
            let (a, z) = if l.incoming {
                (m, site.at)
            } else {
                (site.at, m)
            };
            if progress(d, a, z) < (depth(d, a) + depth(d, z)) / 2 {
                fixed += BACKWARD;
            }
        }
        Some(Trial {
            cost: cost + fixed,
            fixed,
            undo,
        })
    }

    fn rollback(&mut self, undo: Undo) {
        for (e, r, base) in undo.routes {
            self.b.set_route(e, r);
            self.base[e] = base;
        }
        for (g, f) in undo.groups.into_iter().rev() {
            self.b.set_group(g, f);
        }
        for (n, f) in undo.nodes {
            self.b.set_node(n, f);
        }
    }
}

/// How far a resized node ends up from where it was.
fn drift(site: &Site, hint: Option<Frame>) -> i64 {
    hint.map_or(0, |p| {
        2 * i64::from(length((site.at.x, site.at.y), (p.x, p.y)))
    })
}
