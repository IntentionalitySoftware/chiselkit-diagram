//! Scene admission. Nothing is committed unless this finds no violation. It works
//! from the finished geometry alone and shares no state with the router.

use crate::geom::{Meet, PX, Point, Rect, arrow, enters, length, meet, span};
use crate::model::{Graph, Route, Scene, Shape, header};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    /// Geometry that does not describe the graph: a missing box, path or label.
    Mismatch,
    NodeOverlap,
    /// A node outside its group, or inside another.
    Containment,
    HeaderBlocked,
    LabelOverlap,
    /// A label far from the line it names.
    LabelDetached,
    RouteThroughNode,
    RouteThroughLabel,
    /// Two lines that share a run or touch without crossing.
    SharedRun,
    /// A path end that does not meet its node head-on.
    Endpoint,
    ArrowBlocked,
    /// A path that is not orthogonal, folds back, or meets itself.
    Malformed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    pub fault: Fault,
    pub nodes: Vec<usize>,
    pub edges: Vec<usize>,
    pub groups: Vec<usize>,
}

fn normal(shape: Shape, r: Rect, p: Point, q: Point) -> bool {
    let (w, h) = (r.r - r.l, r.b - r.t);
    let (dx, dy) = (p.0 - (r.l + r.r) / 2, p.1 - (r.t + r.b) / 2);
    let (vx, vy) = (q.0 - p.0, q.1 - p.1);
    if (vx as i64 * dx as i64) + (vy as i64 * dy as i64) <= 0 {
        return false;
    }
    if shape == Shape::Diamond {
        let (w, h) = (w as i64, h as i64);
        let off = 2 * dx.abs() as i64 * h + 2 * dy.abs() as i64 * w - w * h;
        return off.abs() <= 4 * w.max(h);
    }
    if vx != 0 {
        dx.abs() == w / 2 && dy.abs() <= h / 2
    } else {
        dy.abs() == h / 2 && dx.abs() <= w / 2
    }
}

fn well_formed(points: &[Point]) -> bool {
    if points.len() < 2 {
        return false;
    }
    let segs: Vec<_> = points.windows(2).map(|w| (w[0], w[1])).collect();
    for (i, &(p, q)) in segs.iter().enumerate() {
        if (p.0 == q.0) == (p.1 == q.1) {
            return false;
        }
        if i > 0 && (segs[i - 1].0.0 == p.0) == (p.0 == q.0) {
            return false;
        }
        if segs[..i.saturating_sub(1)]
            .iter()
            .any(|&s| meet(s, (p, q)) != Meet::Apart)
        {
            return false;
        }
    }
    true
}

/// Proper crossings between two paths, and whether they touch any other way.
pub fn crossings(a: &Route, b: &Route) -> (u32, bool) {
    let (mut n, mut touch) = (0, false);
    for s in a.points.windows(2) {
        for t in b.points.windows(2) {
            match meet((s[0], s[1]), (t[0], t[1])) {
                Meet::Cross => n += 1,
                Meet::Touch => touch = true,
                Meet::Apart => {}
            }
        }
    }
    (n, touch)
}

pub fn total_crossings(scene: &Scene) -> u32 {
    let e = &scene.edges;
    (0..e.len())
        .map(|i| (0..i).map(|j| crossings(&e[i], &e[j]).0).sum::<u32>())
        .sum()
}

/// Every violation in the scene, in a fixed order.
pub fn violations(graph: &Graph, scene: &Scene) -> Vec<Violation> {
    let mut out = Vec::new();
    let mut add = |fault, nodes: &[usize], edges: &[usize], groups: &[usize]| {
        out.push(Violation {
            fault,
            nodes: nodes.into(),
            edges: edges.into(),
            groups: groups.into(),
        })
    };
    if scene.nodes.len() != graph.nodes.len()
        || scene.edges.len() != graph.edges.len()
        || scene.groups.len() != graph.groups.len()
    {
        add(Fault::Mismatch, &[], &[], &[]);
        return out;
    }
    let boxes: Vec<Rect> = scene.nodes.iter().map(|f| f.rect()).collect();
    let zones: Vec<Rect> = scene.groups.iter().map(|f| f.rect()).collect();
    let titles: Vec<Rect> = graph
        .groups
        .iter()
        .zip(&scene.groups)
        .map(|(g, &f)| header(g, f))
        .collect();
    for (i, (n, f)) in graph.nodes.iter().zip(&scene.nodes).enumerate() {
        if (n.width, n.height) != (f.w, f.h) {
            add(Fault::Mismatch, &[i], &[], &[]);
        }
        for j in 0..i {
            if boxes[i].overlaps(boxes[j]) {
                add(Fault::NodeOverlap, &[j, i], &[], &[]);
            }
        }
        for (k, z) in zones.iter().enumerate() {
            let inside = graph.group_of(i) == Some(k);
            if if inside {
                !z.contains(boxes[i])
            } else {
                z.overlaps(boxes[i])
            } {
                add(Fault::Containment, &[i], &[], &[k]);
            }
        }
        for (k, t) in titles.iter().enumerate() {
            if t.overlaps(boxes[i]) {
                add(Fault::HeaderBlocked, &[i], &[], &[k]);
            }
        }
    }
    for i in 0..zones.len() {
        if !zones[i].contains(titles[i]) {
            add(Fault::HeaderBlocked, &[], &[], &[i]);
        }
        for j in 0..i {
            if zones[i].overlaps(zones[j]) {
                add(Fault::NodeOverlap, &[], &[], &[j, i]);
            }
        }
    }
    let labels: Vec<Option<Rect>> = scene
        .edges
        .iter()
        .map(|r| r.label.map(|f| f.rect()))
        .collect();
    for (i, (e, r)) in graph.edges.iter().zip(&scene.edges).enumerate() {
        let size = r.label.map(|f| (f.w, f.h));
        if size != (!e.label.is_empty()).then_some((e.label_width, e.label_height)) {
            add(Fault::Mismatch, &[], &[i], &[]);
        }
        let Some(l) = labels[i] else { continue };
        for (j, b) in boxes.iter().enumerate() {
            if l.overlaps(*b) {
                add(Fault::LabelOverlap, &[j], &[i], &[]);
            }
        }
        for (j, t) in titles.iter().enumerate() {
            if l.overlaps(*t) {
                add(Fault::LabelOverlap, &[], &[i], &[j]);
            }
        }
        for (j, m) in labels[..i].iter().enumerate() {
            if m.is_some_and(|m| l.overlaps(m)) {
                add(Fault::LabelOverlap, &[], &[j, i], &[]);
            }
        }
        if !r
            .points
            .windows(2)
            .any(|s| l.pad(16 * PX).overlaps(span(s[0], s[1]).pad(1)))
        {
            add(Fault::LabelDetached, &[], &[i], &[]);
        }
    }
    let good: Vec<bool> = scene.edges.iter().map(|r| well_formed(&r.points)).collect();
    for (i, r) in scene.edges.iter().enumerate() {
        if !good[i] {
            add(Fault::Malformed, &[], &[i], &[]);
            continue;
        }
        let (a, b) = graph.ends(i);
        let p = &r.points;
        let k = p.len();
        for (n, tip, next) in [(a, p[0], p[1]), (b, p[k - 1], p[k - 2])] {
            if !normal(graph.nodes[n].shape, boxes[n], tip, next) {
                add(Fault::Endpoint, &[n], &[i], &[]);
            }
        }
        for (n, bx) in boxes.iter().enumerate() {
            let hit = p.windows(2).enumerate().any(|(s, w)| {
                !(n == a && s == 0 || n == b && s == k - 2) && enters(w[0], w[1], *bx)
            });
            if hit {
                add(Fault::RouteThroughNode, &[n], &[i], &[]);
            }
        }
        for (g, t) in titles.iter().enumerate() {
            if p.windows(2).any(|w| enters(w[0], w[1], *t)) {
                add(Fault::HeaderBlocked, &[], &[i], &[g]);
            }
        }
        for (j, l) in labels.iter().enumerate() {
            if l.is_some_and(|l| p.windows(2).any(|w| enters(w[0], w[1], l))) {
                add(Fault::RouteThroughLabel, &[], &[i, j], &[]);
            }
        }
        for (j, o) in scene.edges[..i].iter().enumerate() {
            if good[j] && crossings(r, o).1 {
                add(Fault::SharedRun, &[], &[j, i], &[]);
            }
        }
        let head = arrow(p);
        if length(p[k - 2], p[k - 1]) < 10 * PX
            || boxes
                .iter()
                .enumerate()
                .any(|(n, bx)| n != b && head.overlaps(*bx))
            || titles.iter().any(|t| head.overlaps(*t))
            || labels.iter().flatten().any(|l| head.overlaps(*l))
        {
            add(Fault::ArrowBlocked, &[], &[i], &[]);
        }
        for (j, o) in scene.edges.iter().enumerate() {
            if j != i && good[j] {
                let hit = o.points.windows(2).any(|w| enters(w[0], w[1], head));
                if hit || j < i && head.overlaps(arrow(&o.points)) {
                    add(Fault::ArrowBlocked, &[], &[i, j], &[]);
                }
            }
        }
    }
    out
}
