//! Semantic edits. A batch is ordered and atomic; it changes the graph only, and
//! layout then fills in whatever geometry the change left open.

use serde_json::json;

use crate::error::{Code, Failure};
use crate::geom::Unit;
use crate::model::{Edge, Graph, Node, Shape, metrics};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    AddNode(NewNode),
    /// Absent fields keep their value.
    UpdateNode {
        id: String,
        label: Option<String>,
        shape: Option<Shape>,
        size: Option<(Unit, Unit)>,
    },
    /// Refused while any edge is attached.
    RemoveNode {
        id: String,
    },
    AddEdge(NewEdge),
    UpdateEdge {
        id: String,
        label: Option<String>,
        size: Option<(Unit, Unit)>,
        from: Option<String>,
        to: Option<String>,
    },
    RemoveEdge {
        id: String,
    },
    /// Puts `node` on an edge. The edge keeps its ID and label and now ends at the
    /// node; `rest` continues to the old target.
    SplitEdge {
        edge: String,
        node: NewNode,
        rest: String,
        rest_label: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewNode {
    pub id: String,
    pub label: String,
    pub shape: Shape,
    /// `None` measures the label with the built-in metrics.
    pub size: Option<(Unit, Unit)>,
    /// `None` leaves it out, except in a split, where it joins a group both ends share.
    pub group: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewEdge {
    pub id: String,
    pub from: String,
    pub to: String,
    pub label: String,
    pub size: Option<(Unit, Unit)>,
}

fn missing(kind: &str, id: &str) -> Failure {
    Failure::new(Code::NotFound, format!("no {kind} {id:?}")).with(json!({ kind: id }))
}

fn taken(kind: &str, id: &str) -> Failure {
    Failure::new(Code::InvalidEdit, format!("{kind} {id:?} already exists"))
        .with(json!({ kind: id }))
}

fn label_size(label: &str, size: Option<(Unit, Unit)>) -> (Unit, Unit) {
    if label.is_empty() {
        (0, 0)
    } else {
        size.unwrap_or_else(|| metrics::edge(label))
    }
}

fn add_node(g: &mut Graph, n: &NewNode) -> Result<(), Failure> {
    if g.node(&n.id).is_some() {
        return Err(taken("node", &n.id));
    }
    if let Some(k) = &n.group {
        g.group(k).ok_or_else(|| missing("group", k))?;
    }
    let (width, height) = n.size.unwrap_or_else(|| metrics::node(&n.label, n.shape));
    g.nodes.push(Node {
        id: n.id.clone(),
        label: n.label.clone(),
        shape: n.shape,
        group: n.group.clone(),
        width,
        height,
    });
    Ok(())
}

fn add_edge(g: &mut Graph, e: &NewEdge) -> Result<(), Failure> {
    if g.edge(&e.id).is_some() {
        return Err(taken("edge", &e.id));
    }
    for end in [&e.from, &e.to] {
        g.node(end).ok_or_else(|| missing("node", end))?;
    }
    let (label_width, label_height) = label_size(&e.label, e.size);
    g.edges.push(Edge {
        id: e.id.clone(),
        from: e.from.clone(),
        to: e.to.clone(),
        label: e.label.clone(),
        label_width,
        label_height,
    });
    Ok(())
}

fn one(g: &mut Graph, edit: &Edit) -> Result<(), Failure> {
    match edit {
        Edit::AddNode(n) => add_node(g, n),
        Edit::AddEdge(e) => add_edge(g, e),
        Edit::UpdateNode {
            id,
            label,
            shape,
            size,
        } => {
            let i = g.node(id).ok_or_else(|| missing("node", id))?;
            let n = &mut g.nodes[i];
            let before = n.clone();
            if let Some(l) = label {
                n.label = l.clone();
            }
            if let Some(s) = shape {
                n.shape = *s;
            }
            if let Some((w, h)) = *size {
                (n.width, n.height) = (w, h);
            } else if *n != before {
                // Grow to fit, never shrink: a shorter label should not disturb the picture.
                let (w, h) = metrics::node(&n.label, n.shape);
                (n.width, n.height) = (n.width.max(w), n.height.max(h));
            }
            Ok(())
        }
        Edit::RemoveNode { id } => {
            let i = g.node(id).ok_or_else(|| missing("node", id))?;
            let edges: Vec<&str> = g
                .edges
                .iter()
                .filter(|e| e.from == *id || e.to == *id)
                .map(|e| e.id.as_str())
                .collect();
            if !edges.is_empty() {
                let details = json!({ "node": id, "edges": edges });
                return Err(Failure::new(
                    Code::InvalidEdit,
                    format!("node {id:?} still has edges attached"),
                )
                .with(details));
            }
            g.nodes.remove(i);
            Ok(())
        }
        Edit::UpdateEdge {
            id,
            label,
            size,
            from,
            to,
        } => {
            let i = g.edge(id).ok_or_else(|| missing("edge", id))?;
            for end in [from, to].into_iter().flatten() {
                g.node(end).ok_or_else(|| missing("node", end))?;
            }
            let e = &mut g.edges[i];
            if let Some(v) = from {
                e.from = v.clone();
            }
            if let Some(v) = to {
                e.to = v.clone();
            }
            if label.as_ref().is_some_and(|l| *l != e.label) || size.is_some() {
                if let Some(l) = label {
                    e.label = l.clone();
                }
                (e.label_width, e.label_height) = label_size(&e.label, *size);
            }
            Ok(())
        }
        Edit::RemoveEdge { id } => {
            let i = g.edge(id).ok_or_else(|| missing("edge", id))?;
            g.edges.remove(i);
            Ok(())
        }
        Edit::SplitEdge {
            edge,
            node,
            rest,
            rest_label,
        } => {
            let i = g.edge(edge).ok_or_else(|| missing("edge", edge))?;
            if g.edge(rest).is_some() {
                return Err(taken("edge", rest));
            }
            let (a, b) = g.ends(i);
            let mut node = node.clone();
            if node.group.is_none() && g.nodes[a].group == g.nodes[b].group {
                node.group = g.nodes[a].group.clone();
            }
            add_node(g, &node)?;
            let to = std::mem::replace(&mut g.edges[i].to, node.id.clone());
            add_edge(
                g,
                &NewEdge {
                    id: rest.clone(),
                    from: node.id,
                    to,
                    label: rest_label.clone(),
                    size: None,
                },
            )
        }
    }
}

/// Applies a batch in order. A failure names the edit that caused it.
pub fn apply(graph: &Graph, edits: &[Edit]) -> Result<Graph, Failure> {
    let mut g = graph.clone();
    for (i, e) in edits.iter().enumerate() {
        one(&mut g, e).map_err(|mut f| {
            f.message = format!("edit {i}: {}", f.message);
            f
        })?;
    }
    Ok(g)
}
