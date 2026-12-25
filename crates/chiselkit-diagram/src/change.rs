//! Exact differences between two versions of a document, and their inverses.

use crate::check;
use crate::error::{Code, Failure};
use crate::geom::Frame;
use crate::model::{Document, Edge, Node, Route};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Edit,
    Undo,
    /// The only kind that may rearrange the whole diagram.
    Relayout,
}

/// `before` or `after` is absent when the item was added or removed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change<T> {
    pub id: String,
    /// Position in the document, for items added or removed.
    pub index: Option<usize>,
    pub before: Option<T>,
    pub after: Option<T>,
}

impl<T: Clone> Change<T> {
    fn inverse(&self) -> Change<T> {
        Change {
            id: self.id.clone(),
            index: self.index,
            before: self.after.clone(),
            after: self.before.clone(),
        }
    }
}

/// Everything that differs between two versions, and nothing else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeSet {
    pub kind: Kind,
    pub base_tx: u64,
    pub tx: u64,
    pub base_digest: String,
    pub digest: String,
    pub nodes: Vec<Change<Node>>,
    pub edges: Vec<Change<Edge>>,
    pub boxes: Vec<Change<Frame>>,
    pub routes: Vec<Change<Route>>,
    pub groups: Vec<Change<Frame>>,
    pub crossings: (u32, u32),
    /// Edges the edit changed, or whose boxes moved.
    pub obliged: Vec<String>,
}

fn diff<T: Clone + PartialEq>(before: &[(&str, T)], after: &[(&str, T)]) -> Vec<Change<T>> {
    let find = |list: &[(&str, T)], id: &str| list.iter().find(|x| x.0 == id).map(|x| x.1.clone());
    let mut out = Vec::new();
    for (i, (id, old)) in before.iter().enumerate() {
        let new = find(after, id);
        if new.as_ref() != Some(old) {
            let index = new.is_none().then_some(i);
            out.push(Change {
                id: id.to_string(),
                index,
                before: Some(old.clone()),
                after: new,
            });
        }
    }
    for (i, (id, new)) in after.iter().enumerate() {
        if find(before, id).is_none() {
            out.push(Change {
                id: id.to_string(),
                index: Some(i),
                before: None,
                after: Some(new.clone()),
            });
        }
    }
    out
}

fn keyed<'a, T: Clone>(ids: impl Iterator<Item = &'a String>, items: &[T]) -> Vec<(&'a str, T)> {
    ids.map(String::as_str).zip(items.iter().cloned()).collect()
}

impl ChangeSet {
    pub fn between(kind: Kind, base: &Document, next: &Document) -> ChangeSet {
        let nodes = |d: &'_ Document| {
            d.graph
                .nodes
                .iter()
                .map(|n| n.id.clone())
                .collect::<Vec<_>>()
        };
        let edges = |d: &'_ Document| {
            d.graph
                .edges
                .iter()
                .map(|n| n.id.clone())
                .collect::<Vec<_>>()
        };
        let groups: Vec<String> = base.graph.groups.iter().map(|g| g.id.clone()).collect();
        let (n0, n1, e0, e1) = (nodes(base), nodes(next), edges(base), edges(next));
        let boxes = diff(
            &keyed(n0.iter(), &base.scene.nodes),
            &keyed(n1.iter(), &next.scene.nodes),
        );
        let moved = |id: &String| boxes.iter().any(|c| c.id == *id);
        let obliged = next.graph.edges.iter().filter(|e| {
            moved(&e.from)
                || moved(&e.to)
                || base
                    .graph
                    .edge(&e.id)
                    .is_none_or(|i| base.graph.edges[i] != **e)
        });
        ChangeSet {
            obliged: obliged.map(|e| e.id.clone()).collect(),
            kind,
            base_tx: base.tx,
            tx: next.tx,
            base_digest: base.digest(),
            digest: next.digest(),
            nodes: diff(
                &keyed(n0.iter(), &base.graph.nodes),
                &keyed(n1.iter(), &next.graph.nodes),
            ),
            edges: diff(
                &keyed(e0.iter(), &base.graph.edges),
                &keyed(e1.iter(), &next.graph.edges),
            ),
            boxes,
            routes: diff(
                &keyed(e0.iter(), &base.scene.edges),
                &keyed(e1.iter(), &next.scene.edges),
            ),
            groups: diff(
                &keyed(groups.iter(), &base.scene.groups),
                &keyed(groups.iter(), &next.scene.groups),
            ),
            crossings: (
                check::total_crossings(&base.scene),
                check::total_crossings(&next.scene),
            ),
        }
    }

    pub fn inverse(&self) -> ChangeSet {
        ChangeSet {
            kind: Kind::Undo,
            base_tx: self.tx,
            tx: self.base_tx,
            base_digest: self.digest.clone(),
            digest: self.base_digest.clone(),
            nodes: self.nodes.iter().map(Change::inverse).collect(),
            edges: self.edges.iter().map(Change::inverse).collect(),
            boxes: self.boxes.iter().map(Change::inverse).collect(),
            routes: self.routes.iter().map(Change::inverse).collect(),
            groups: self.groups.iter().map(Change::inverse).collect(),
            crossings: (self.crossings.1, self.crossings.0),
            obliged: vec![],
        }
    }

    /// Nodes the edit named or connected: changed themselves, or at the end of a changed edge.
    fn concerned(&self) -> Vec<&str> {
        let ends = self
            .edges
            .iter()
            .flat_map(|c| c.before.iter().chain(&c.after))
            .flat_map(|e| [e.from.as_str(), e.to.as_str()]);
        self.nodes
            .iter()
            .map(|c| c.id.as_str())
            .chain(ends)
            .collect()
    }

    /// Existing nodes whose box moved or was resized.
    pub fn moved(&self) -> Vec<&str> {
        self.boxes
            .iter()
            .filter(|c| c.before.is_some() && c.after.is_some())
            .map(|c| c.id.as_str())
            .collect()
    }

    /// Moved nodes that the edit neither named nor connected.
    pub fn moved_unrelated(&self) -> Vec<&str> {
        let near = self.concerned();
        self.moved()
            .into_iter()
            .filter(|id| !near.contains(id))
            .collect()
    }

    /// Existing edges whose path changed.
    pub fn rerouted(&self) -> Vec<&str> {
        let bent = |c: &&Change<Route>| match (&c.before, &c.after) {
            (Some(a), Some(b)) => a.points != b.points,
            _ => false,
        };
        self.routes
            .iter()
            .filter(bent)
            .map(|c| c.id.as_str())
            .collect()
    }

    /// Rerouted edges that did not have to change: the edit left the edge alone,
    /// and neither of its boxes moved.
    pub fn rerouted_unrelated(&self) -> Vec<&str> {
        self.rerouted()
            .into_iter()
            .filter(|id| !self.obliged.iter().any(|o| o == id))
            .collect()
    }

    /// Existing labels that moved or were resized.
    pub fn labels_moved(&self) -> Vec<&str> {
        let slid = |c: &&Change<Route>| match (&c.before, &c.after) {
            (Some(a), Some(b)) => a.label.is_some() && b.label.is_some() && a.label != b.label,
            _ => false,
        };
        self.routes
            .iter()
            .filter(slid)
            .map(|c| c.id.as_str())
            .collect()
    }
}

/// Replaces, inserts and removes items by ID, keeping two parallel lists aligned.
fn patch<A: Clone, B: Clone>(
    a: &mut Vec<A>,
    b: &mut Vec<B>,
    id: impl Fn(&A) -> &str,
    items: &[Change<A>],
    geometry: &[Change<B>],
) -> Option<()> {
    let at = |a: &[A], key: &str| a.iter().position(|x| id(x) == key);
    for c in geometry
        .iter()
        .filter(|c| c.before.is_some() && c.after.is_some())
    {
        b[at(a, &c.id)?] = c.after.clone()?;
    }
    for c in items.iter().filter(|c| c.before.is_some()) {
        let i = at(a, &c.id)?;
        match &c.after {
            Some(v) => a[i] = v.clone(),
            None => {
                a.remove(i);
                b.remove(i);
            }
        }
    }
    let mut added: Vec<_> = items.iter().filter(|c| c.before.is_none()).collect();
    added.sort_by_key(|c| c.index);
    for c in added {
        if at(a, &c.id).is_some() {
            return None;
        }
        let i = c.index?.min(a.len());
        a.insert(i, c.after.clone()?);
        b.insert(i, geometry.iter().find(|g| g.id == c.id)?.after.clone()?);
    }
    Some(())
}

/// Rebuilds the next version from the base it was made against.
pub fn replay(base: &Document, set: &ChangeSet) -> Result<Document, Failure> {
    if base.digest() != set.base_digest {
        return Err(Failure::new(
            Code::Conflict,
            "these changes were made against a different version",
        ));
    }
    let mut next = base.clone();
    let done = overlay(&mut next, set);
    next.tx = set.tx;
    if done.is_none() || next.digest() != set.digest {
        return Err(Failure::new(
            Code::BadRequest,
            "the change set does not produce the version it names",
        ));
    }
    Ok(next)
}

/// Applies a change set's contents without checking versions.
pub fn overlay(doc: &mut Document, set: &ChangeSet) -> Option<()> {
    let (g, s) = (&mut doc.graph, &mut doc.scene);
    patch(
        &mut g.nodes,
        &mut s.nodes,
        |n| &n.id,
        &set.nodes,
        &set.boxes,
    )?;
    patch(
        &mut g.edges,
        &mut s.edges,
        |e| &e.id,
        &set.edges,
        &set.routes,
    )?;
    for c in &set.groups {
        s.groups[g.group(&c.id)?] = c.after?;
    }
    Some(())
}
