//! The scene checks must catch each kind of damage, or passing them means nothing.

use chiselkit_diagram::check::{Fault, violations};
use chiselkit_diagram::geom::{Frame, PX};
use chiselkit_diagram::model::{
    Direction, Document, Edge, Graph, Group, Node, Scene, Shape, metrics,
};

fn sample() -> Document {
    let node = |id: &str, shape: Shape, group: Option<&str>| {
        let (width, height) = metrics::node(id, shape);
        Node {
            id: id.into(),
            label: id.into(),
            shape,
            group: group.map(Into::into),
            width,
            height,
        }
    };
    let edge = |id: &str, from: &str, to: &str, label: &str| {
        let (label_width, label_height) = metrics::edge(label);
        Edge {
            id: id.into(),
            from: from.into(),
            to: to.into(),
            label: label.into(),
            label_width,
            label_height,
        }
    };
    Document::create(Graph {
        direction: Direction::TopBottom,
        nodes: vec![
            node("ask", Shape::Round, None),
            node("choose", Shape::Diamond, None),
            node("yes", Shape::Rect, Some("zone")),
            node("no", Shape::Rect, None),
        ],
        edges: vec![
            edge("e0", "ask", "choose", ""),
            edge("e1", "choose", "yes", "fine"),
            edge("e2", "choose", "no", "stop"),
        ],
        groups: vec![Group {
            id: "zone".into(),
            label: "Zone".into(),
        }],
    })
    .unwrap()
}

fn damage(fault: Fault, change: impl Fn(&mut Scene)) {
    let doc = sample();
    assert_eq!(violations(&doc.graph, &doc.scene), vec![]);
    let mut scene = doc.scene.clone();
    change(&mut scene);
    let found: Vec<Fault> = violations(&doc.graph, &scene)
        .iter()
        .map(|v| v.fault)
        .collect();
    assert!(
        found.contains(&fault),
        "expected {fault:?}, found {found:?}"
    );
}

#[test]
fn every_kind_of_damage_is_caught() {
    damage(Fault::Mismatch, |s| s.edges[1].label = None);
    damage(Fault::Mismatch, |s| s.nodes[0].w += 2 * PX);
    damage(Fault::Mismatch, |s| s.edges.truncate(2));
    damage(Fault::NodeOverlap, |s| s.nodes[3] = s.nodes[0]);
    damage(Fault::Containment, |s| s.nodes[2].x += 400 * PX);
    damage(Fault::Containment, |s| s.nodes[3] = s.nodes[2]);
    damage(Fault::HeaderBlocked, |s| {
        s.nodes[2].y = s.groups[0].rect().t + 22 * PX
    });
    damage(Fault::LabelOverlap, |s| s.edges[1].label = s.edges[2].label);
    damage(Fault::LabelOverlap, |s| {
        s.edges[1].label.as_mut().unwrap().y = s.nodes[0].y
    });
    damage(Fault::LabelDetached, |s| {
        s.edges[1].label.as_mut().unwrap().y -= 900 * PX
    });
    damage(Fault::RouteThroughNode, |s| {
        let (a, b) = (s.nodes[0].rect().l + 20 * PX, s.nodes[3].rect().b + 40 * PX);
        s.edges[2].points = vec![(a, -400 * PX), (a, b)];
    });
    damage(Fault::RouteThroughLabel, |s| {
        let p = s.edges[0].points[0];
        s.edges[1].label = Some(Frame {
            x: p.0,
            y: p.1 + 20 * PX,
            ..s.edges[1].label.unwrap()
        });
    });
    damage(Fault::SharedRun, |s| {
        s.edges[2].points = s.edges[1].points.clone()
    });
    damage(Fault::Endpoint, |s| s.edges[0].points[0].1 += 3 * PX);
    damage(Fault::ArrowBlocked, |s| {
        let tip = *s.edges[0].points.last().unwrap();
        s.edges[1].label = Some(Frame {
            x: tip.0 + 20 * PX,
            y: tip.1 - 5 * PX,
            ..s.edges[1].label.unwrap()
        });
    });
    damage(Fault::Malformed, |s| s.edges[0].points[0].0 += 8 * PX);
    damage(Fault::Malformed, |s| s.edges[0].points.truncate(1));
}
