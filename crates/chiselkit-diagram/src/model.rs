//! The document: a semantic graph and the scene that draws it.

use crate::geom::{Frame, PX, Point, Rect, Unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    TopBottom,
    BottomTop,
    LeftRight,
    RightLeft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Rect,
    Round,
    Diamond,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub shape: Shape,
    pub group: Option<String>,
    pub width: Unit,
    pub height: Unit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub label: String,
    pub label_width: Unit,
    pub label_height: Unit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Graph {
    pub direction: Direction,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub groups: Vec<Group>,
}

/// An orthogonal path and, for a labelled edge, the centre of its label box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub points: Vec<Point>,
    pub label: Option<Frame>,
}

/// Geometry in graph order: `nodes[i]` draws `graph.nodes[i]`, and so on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub nodes: Vec<Frame>,
    pub edges: Vec<Route>,
    pub groups: Vec<Frame>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Document {
    pub tx: u64,
    pub graph: Graph,
    pub scene: Scene,
}

impl Graph {
    pub fn node(&self, id: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.id == id)
    }
    pub fn edge(&self, id: &str) -> Option<usize> {
        self.edges.iter().position(|e| e.id == id)
    }
    pub fn group(&self, id: &str) -> Option<usize> {
        self.groups.iter().position(|g| g.id == id)
    }
    /// Node indexes of an edge's ends. The graph must already be valid.
    pub fn ends(&self, e: usize) -> (usize, usize) {
        let e = &self.edges[e];
        (self.node(&e.from).unwrap(), self.node(&e.to).unwrap())
    }
    pub fn group_of(&self, n: usize) -> Option<usize> {
        self.nodes[n].group.as_ref().and_then(|g| self.group(g))
    }
}

/// Built-in text measurement: fixed-width cells, no font. Hosts that render with
/// a real font should pass measured sizes instead.
pub mod metrics {
    use super::*;

    fn cells(text: &str) -> Unit {
        text.chars()
            .map(|c| if c >= '\u{1100}' { 2 } else { 1 })
            .sum()
    }
    pub fn node(label: &str, shape: Shape) -> (Unit, Unit) {
        let n = cells(label);
        match shape {
            Shape::Diamond => ((16 * n + 32).max(132) * PX, 80 * PX),
            _ => ((8 * n + 32).max(96) * PX, 44 * PX),
        }
    }
    pub fn edge(label: &str) -> (Unit, Unit) {
        if label.is_empty() {
            (0, 0)
        } else {
            ((7 * cells(label) + 14) * PX, 20 * PX)
        }
    }
    pub fn header(label: &str) -> (Unit, Unit) {
        ((7 * cells(label) + 10) * PX, 16 * PX)
    }
}

/// The title strip a group reserves along its top edge.
pub fn header(group: &Group, frame: Frame) -> Rect {
    let (w, h) = metrics::header(&group.label);
    let top = frame.rect().t + 4 * PX;
    Rect {
        l: frame.x - w / 2,
        t: top,
        r: frame.x + w / 2,
        b: top + h,
    }
}
