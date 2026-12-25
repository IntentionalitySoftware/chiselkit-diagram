//! Initial placement. The layout engine only sees [`Placer`], so the upstream
//! library can be replaced without touching routing, editing or the document.

use dugong::graphlib::{Graph as Layered, GraphOptions};
use dugong::{EdgeLabel, GraphLabel, LabelPos, NodeLabel, RankDir};

use crate::geom::{Frame, PX, Unit};
use crate::model::{Direction, Graph};

/// Space between neighbours in a rank and between ranks, in scene units.
#[derive(Clone, Copy, Debug)]
pub struct Spacing {
    pub nodes: Unit,
    pub ranks: Unit,
}

pub struct Placement {
    pub nodes: Vec<Frame>,
    pub groups: Vec<Frame>,
}

pub trait Placer {
    /// Positions every box. Sizes are fixed; `None` means no placement was found.
    fn place(&self, graph: &Graph, spacing: Spacing) -> Option<Placement>;
}

/// Layered placement by Dugong. Its edge paths are discarded.
pub struct Dugong;

fn px(v: Unit) -> f64 {
    f64::from(v) / f64::from(PX)
}

fn unit(v: f64) -> Unit {
    (v * f64::from(PX)).round() as Unit
}

impl Placer for Dugong {
    fn place(&self, graph: &Graph, spacing: Spacing) -> Option<Placement> {
        let mut g: Layered<NodeLabel, EdgeLabel, GraphLabel> = Layered::new(GraphOptions {
            multigraph: true,
            compound: true,
            directed: true,
        });
        g.set_graph(GraphLabel {
            rankdir: match graph.direction {
                Direction::TopBottom => RankDir::TB,
                Direction::BottomTop => RankDir::BT,
                Direction::LeftRight => RankDir::LR,
                Direction::RightLeft => RankDir::RL,
            },
            nodesep: px(spacing.nodes),
            ranksep: px(spacing.ranks),
            edgesep: 20.0,
            ..Default::default()
        });
        // Indexes keep node, group and edge names from colliding upstream.
        let (node, group) = (|i: usize| format!("n{i}"), |i: usize| format!("g{i}"));
        for (i, n) in graph.nodes.iter().enumerate() {
            g.set_node(
                node(i),
                NodeLabel {
                    width: px(n.width),
                    height: px(n.height),
                    ..Default::default()
                },
            );
        }
        for i in 0..graph.groups.len() {
            g.set_node(group(i), NodeLabel::default());
        }
        for i in 0..graph.nodes.len() {
            if let Some(k) = graph.group_of(i) {
                g.set_parent(node(i), group(k));
            }
        }
        for (i, e) in graph.edges.iter().enumerate() {
            let (a, b) = graph.ends(i);
            let label = EdgeLabel {
                weight: 1.0,
                width: px(e.label_width),
                height: px(e.label_height),
                labeloffset: 10.0,
                labelpos: LabelPos::R,
                ..Default::default()
            };
            g.set_edge_named(node(a), node(b), Some(format!("e{i}")), Some(label));
        }
        dugong::layout(&mut g).ok()?;
        let frame = |id: String| {
            let z = g.node(&id)?;
            let all = [z.x?, z.y?, z.width, z.height];
            all.iter().all(|v| v.is_finite()).then(|| Frame {
                x: unit(all[0]),
                y: unit(all[1]),
                w: unit(all[2]),
                h: unit(all[3]),
            })
        };
        Some(Placement {
            nodes: (0..graph.nodes.len())
                .map(|i| frame(node(i)))
                .collect::<Option<_>>()?,
            groups: (0..graph.groups.len())
                .map(|i| frame(group(i)))
                .collect::<Option<_>>()?,
        })
    }
}
