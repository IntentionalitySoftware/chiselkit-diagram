//! The five things a host does with a diagram: create it, edit it, undo a
//! change, replay a change elsewhere, and lay it out again on request.

use serde_json::{Value, json};

use crate::change::{Change, ChangeSet, Kind, overlay, replay};
use crate::check::{self, Fault, Violation};
use crate::digest::sha256;
use crate::edit::{self, Edit};
use crate::error::{Code, Failure};
use crate::geom::PX;
use crate::layout::{self, Partial, Refusal};
use crate::model::{Document, Graph, Scene};
use crate::place::Dugong;

/// Largest graph accepted, from the measurements in docs/m1-incremental-editing.md.
pub const MAX_NODES: usize = 120;
pub const MAX_EDGES: usize = 250;

/// Checks references and sizes that every later step relies on.
pub fn validate(g: &Graph) -> Result<(), Failure> {
    let bad = |m: String| Err(Failure::new(Code::InvalidDocument, m));
    if g.nodes.len() > MAX_NODES || g.edges.len() > MAX_EDGES {
        let details = json!({ "maxNodes": MAX_NODES, "maxEdges": MAX_EDGES });
        return Err(
            Failure::new(Code::TooLarge, "the diagram has too many nodes or edges").with(details),
        );
    }
    for (i, n) in g.nodes.iter().enumerate() {
        if n.id.is_empty() || g.node(&n.id) != Some(i) {
            return bad(format!("node ID {:?} is empty or repeated", n.id));
        }
        if n.group.as_ref().is_some_and(|k| g.group(k).is_none()) {
            return bad(format!("node {:?} names a group that does not exist", n.id));
        }
        // The least box that leaves room for a port clear of its corners.
        if n.width < 32 * PX || n.height < 32 * PX {
            return bad(format!("node {:?} is smaller than 32 x 32 px", n.id));
        }
    }
    for (i, e) in g.edges.iter().enumerate() {
        if e.id.is_empty() || g.edge(&e.id) != Some(i) {
            return bad(format!("edge ID {:?} is empty or repeated", e.id));
        }
        if g.node(&e.from).is_none() || g.node(&e.to).is_none() {
            return bad(format!("edge {:?} names a node that does not exist", e.id));
        }
        if e.label.is_empty() != (e.label_width == 0 && e.label_height == 0)
            || (e.label_width == 0) != (e.label_height == 0)
        {
            return bad(format!(
                "edge {:?} has a label size that does not match its label",
                e.id
            ));
        }
    }
    for (i, k) in g.groups.iter().enumerate() {
        if k.id.is_empty() || g.group(&k.id) != Some(i) {
            return bad(format!("group ID {:?} is empty or repeated", k.id));
        }
    }
    Ok(())
}

pub fn describe(g: &Graph, v: &Violation) -> Value {
    let mut out = json!({ "fault": format!("{:?}", v.fault) });
    for (key, ids) in [
        (
            "nodes",
            v.nodes.iter().map(|&i| &g.nodes[i].id).collect::<Vec<_>>(),
        ),
        ("edges", v.edges.iter().map(|&i| &g.edges[i].id).collect()),
        (
            "groups",
            v.groups.iter().map(|&i| &g.groups[i].id).collect(),
        ),
    ] {
        if !ids.is_empty() {
            out[key] = json!(ids);
        }
    }
    out
}

fn refused(g: &Graph, r: Refusal) -> Failure {
    match r {
        Refusal::WorkLimit => Failure::new(Code::WorkLimit, "layout ran out of search budget"),
        Refusal::TooLarge => Failure::new(Code::TooLarge, "the diagram covers too large an area"),
        Refusal::Unsatisfied {
            nodes,
            edges,
            faults,
        } => {
            let details = json!({
                "nodes": nodes.iter().map(|&i| &g.nodes[i].id).collect::<Vec<_>>(),
                "edges": edges.iter().map(|&i| &g.edges[i].id).collect::<Vec<_>>(),
                "faults": faults.iter().map(|v| describe(g, v)).collect::<Vec<_>>(),
                "remedy": "relayout",
            });
            Failure::new(
                Code::LayoutUnsatisfied,
                "no collision-free arrangement was found around the existing diagram",
            )
            .with(details)
        }
    }
}

impl Document {
    /// A new diagram with a full initial layout, at tx 0.
    pub fn create(graph: Graph) -> Result<Document, Failure> {
        validate(&graph)?;
        let scene = layout::fresh(&graph, &Dugong).map_err(|r| refused(&graph, r))?;
        Ok(Document {
            tx: 0,
            graph,
            scene,
        })
    }

    /// A diagram drawn elsewhere, taken over as it stands. The scene must pass
    /// every check; nothing is adjusted.
    pub fn adopt(graph: Graph, scene: Scene) -> Result<Document, Failure> {
        let doc = Document {
            tx: 0,
            graph,
            scene,
        };
        doc.verify()?;
        Ok(doc)
    }

    /// SHA-256 over the canonical JSON of the graph and scene. `tx` is not part of it.
    pub fn digest(&self) -> String {
        let content =
            json!({ "graph": self.graph.to_json(), "scene": self.scene.to_json(&self.graph) });
        sha256(content.to_string().as_bytes())
    }

    pub fn verify(&self) -> Result<(), Failure> {
        validate(&self.graph)?;
        let faults = check::violations(&self.graph, &self.scene);
        if faults.is_empty() {
            return Ok(());
        }
        let list: Vec<Value> = faults.iter().map(|v| describe(&self.graph, v)).collect();
        Err(Failure::new(
            Code::InvalidDocument,
            "the scene has collisions or does not match the graph",
        )
        .with(json!({ "faults": list })))
    }

    fn at(&self, base_tx: Option<u64>) -> Result<(), Failure> {
        if base_tx.is_some_and(|t| t != self.tx) {
            let head = json!({ "tx": self.tx, "digest": self.digest() });
            return Err(
                Failure::new(Code::Conflict, "the diagram has changed since baseTx")
                    .with(json!({ "head": head })),
            );
        }
        Ok(())
    }

    fn commit(&self, kind: Kind, graph: Graph, scene: Scene) -> (Document, ChangeSet) {
        let changed = graph != self.graph || scene != self.scene;
        let next = Document {
            tx: self.tx + u64::from(changed),
            graph,
            scene,
        };
        let set = ChangeSet::between(kind, self, &next);
        (next, set)
    }

    /// Applies a batch, moving as little as possible. Pure: a preview is this
    /// call with the returned document ignored.
    pub fn edit(
        &self,
        edits: &[Edit],
        base_tx: Option<u64>,
    ) -> Result<(Document, ChangeSet), Failure> {
        self.at(base_tx)?;
        let graph = edit::apply(&self.graph, edits)?;
        validate(&graph)?;
        if graph == self.graph {
            return Ok(self.commit(Kind::Edit, graph, self.scene.clone()));
        }
        let given = self.keep(&graph);
        let scene = layout::complete(&graph, &given, 3).map_err(|r| refused(&graph, r))?;
        Ok(self.commit(Kind::Edit, graph, scene))
    }

    /// The geometry an edited graph can take over unchanged.
    fn keep(&self, graph: &Graph) -> Partial {
        let old = |id: &str| self.graph.node(id);
        let same = |id: &str| {
            let (i, j) = (old(id)?, graph.node(id)?);
            let (a, b) = (&self.graph.nodes[i], &graph.nodes[j]);
            ((a.width, a.height, a.shape) == (b.width, b.height, b.shape))
                .then_some(self.scene.nodes[i])
        };
        let routes = graph.edges.iter().map(|e| {
            let i = self.graph.edge(&e.id)?;
            let kept =
                self.graph.edges[i] == *e && same(&e.from).is_some() && same(&e.to).is_some();
            kept.then(|| self.scene.edges[i].clone())
        });
        Partial {
            nodes: graph.nodes.iter().map(|n| same(&n.id)).collect(),
            hints: graph
                .nodes
                .iter()
                .map(|n| old(&n.id).map(|i| self.scene.nodes[i]))
                .collect(),
            groups: self.scene.groups.iter().copied().map(Some).collect(),
            routes: routes.collect(),
        }
    }

    /// Lays everything out from nothing. Any box may move.
    pub fn relayout(&self, base_tx: Option<u64>) -> Result<(Document, ChangeSet), Failure> {
        self.at(base_tx)?;
        let scene = layout::fresh(&self.graph, &Dugong).map_err(|r| refused(&self.graph, r))?;
        Ok(self.commit(Kind::Relayout, self.graph.clone(), scene))
    }

    /// Follows a change made elsewhere, given exactly the version it was made against.
    pub fn replay(&self, set: &ChangeSet) -> Result<Document, Failure> {
        let next = replay(self, set)?;
        next.verify()?;
        Ok(next)
    }

    /// Reverses one change as a new version. Later work on other items is kept;
    /// if later work touched the same items, or depends on them, this refuses.
    pub fn undo(
        &self,
        set: &ChangeSet,
        base_tx: Option<u64>,
    ) -> Result<(Document, ChangeSet), Failure> {
        self.at(base_tx)?;
        let back = set.inverse();
        self.guard(&back)?;
        let mut target = self.clone();
        // Geometry someone else has since changed stays as they left it.
        let current = ChangeSet {
            boxes: standing(&back.boxes, |id| {
                self.graph.node(id).map(|i| self.scene.nodes[i])
            }),
            routes: standing(&back.routes, |id| {
                self.graph.edge(id).map(|i| self.scene.edges[i].clone())
            }),
            groups: standing(&back.groups, |id| {
                self.graph.group(id).map(|i| self.scene.groups[i])
            }),
            ..back
        };
        overlay(&mut target, &current)
            .ok_or_else(|| Failure::new(Code::BadRequest, "the change set is incomplete"))?;
        validate(&target.graph)?;
        let faults = check::violations(&target.graph, &target.scene);
        if !faults.is_empty() {
            target.scene = self.mend(&target, &current, &faults)?;
        }
        Ok(self.commit(Kind::Undo, target.graph, target.scene))
    }

    fn guard(&self, back: &ChangeSet) -> Result<(), Failure> {
        let g = &self.graph;
        let mut nodes: Vec<&str> = Vec::new();
        let mut edges: Vec<&str> = Vec::new();
        for c in &back.nodes {
            if g.node(&c.id).map(|i| &g.nodes[i]) != c.before.as_ref() {
                nodes.push(&c.id);
            }
        }
        for c in &back.edges {
            if g.edge(&c.id).map(|i| &g.edges[i]) != c.before.as_ref() {
                edges.push(&c.id);
            }
        }
        // Edges added since that hang off a node this would remove, and nodes
        // removed since that a restored edge needs.
        let gone = |id: &str| back.nodes.iter().any(|c| c.id == id && c.after.is_none());
        let restored = |id: &str| back.nodes.iter().any(|c| c.id == id && c.after.is_some());
        for e in &g.edges {
            if !back.edges.iter().any(|c| c.id == e.id) && (gone(&e.from) || gone(&e.to)) {
                edges.push(&e.id);
            }
        }
        for e in back.edges.iter().filter_map(|c| c.after.as_ref()) {
            nodes.extend(
                [&e.from, &e.to]
                    .into_iter()
                    .filter(|n| g.node(n).is_none() && !restored(n))
                    .map(String::as_str),
            );
        }
        if nodes.is_empty() && edges.is_empty() {
            return Ok(());
        }
        let details = json!({ "nodes": nodes, "edges": edges });
        Err(Failure::new(
            Code::Conflict,
            "later changes touch or depend on what this would undo",
        )
        .with(details))
    }

    /// Repairs a restored scene that no longer fits around later work.
    fn mend(
        &self,
        target: &Document,
        back: &ChangeSet,
        faults: &[Violation],
    ) -> Result<Scene, Failure> {
        let g = &target.graph;
        let ours = |e: usize| back.routes.iter().any(|c| c.id == g.edges[e].id);
        let mut given = Partial::known(&target.scene);
        for v in faults {
            let mine = v.edges.iter().any(|&e| ours(e));
            for &e in &v.edges {
                if !mine || ours(e) {
                    given.routes[e] = None;
                }
            }
            if matches!(v.fault, Fault::NodeOverlap | Fault::Containment) {
                for &n in v
                    .nodes
                    .iter()
                    .filter(|&&n| back.boxes.iter().any(|c| c.id == g.nodes[n].id))
                {
                    given.hints[n] = given.nodes[n].take();
                }
            }
        }
        for (e, r) in given.routes.iter_mut().enumerate() {
            let (a, b) = g.ends(e);
            if given.nodes[a].is_none() || given.nodes[b].is_none() {
                *r = None;
            }
        }
        layout::complete(g, &given, 3).map_err(|r| refused(g, r))
    }
}

/// Inverse geometry that still applies, because the item is as the change left it.
fn standing<T: Clone + PartialEq>(
    list: &[Change<T>],
    now: impl Fn(&str) -> Option<T>,
) -> Vec<Change<T>> {
    list.iter()
        .filter(|c| c.before.is_none() || c.after.is_none() || now(&c.id) == c.before)
        .cloned()
        .collect()
}
