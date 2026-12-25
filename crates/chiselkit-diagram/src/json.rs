//! The JSON form of every public type. Lengths are CSS pixels, always exact
//! multiples of 1/64; `x` and `y` are centres. Unknown fields are refused, so a
//! misspelt one cannot be silently dropped.

use serde_json::{Map, Number, Value, json};

use crate::change::{Change, ChangeSet, Kind};
use crate::edit::{Edit, NewEdge, NewNode};
use crate::error::{Code, Failure};
use crate::geom::{Frame, PX, Point, Unit};
use crate::model::{Direction, Document, Edge, Graph, Group, Node, Route, Scene, Shape, metrics};

pub const FORMAT: &str = "chiselkit.diagram/1";
const MAX_PX: f64 = 1_000_000.0;
const MAX_TEXT: usize = 2_000;

type Read<T> = Result<T, Failure>;

fn bad(path: &str, want: &str) -> Failure {
    Failure::new(Code::BadRequest, format!("{path}: expected {want}")).with(json!({ "path": path }))
}

/// An object being read, with the path to it for messages.
pub struct Obj<'a> {
    map: &'a Map<String, Value>,
    path: String,
}

impl<'a> Obj<'a> {
    pub fn new(v: &'a Value, path: impl Into<String>, fields: &[&str]) -> Read<Obj<'a>> {
        let path = path.into();
        let map = v.as_object().ok_or_else(|| bad(&path, "an object"))?;
        if let Some(k) = map.keys().find(|k| !fields.contains(&k.as_str())) {
            return Err(bad(
                &format!("{path}.{k}"),
                &format!("one of the fields {}", fields.join(", ")),
            ));
        }
        Ok(Obj { map, path })
    }
    fn at(&self, key: &str) -> String {
        format!("{}.{key}", self.path)
    }
    fn get(&self, key: &str) -> Option<&'a Value> {
        self.map.get(key).filter(|v| !v.is_null())
    }
    pub fn need(&self, key: &str) -> Read<&'a Value> {
        self.get(key).ok_or_else(|| bad(&self.at(key), "a value"))
    }
    pub fn text(&self, key: &str) -> Read<Option<String>> {
        let Some(v) = self.get(key) else {
            return Ok(None);
        };
        let s = v
            .as_str()
            .filter(|s| s.len() <= MAX_TEXT)
            .ok_or_else(|| bad(&self.at(key), "text of at most 2000 bytes"))?;
        Ok(Some(s.to_string()))
    }
    fn id(&self, key: &str) -> Read<String> {
        self.text(key)?
            .filter(|s| !s.is_empty())
            .ok_or_else(|| bad(&self.at(key), "a non-empty ID"))
    }
    pub fn count(&self, key: &str) -> Read<Option<u64>> {
        self.get(key)
            .map(|v| {
                v.as_u64()
                    .ok_or_else(|| bad(&self.at(key), "a whole number"))
            })
            .transpose()
    }
    fn px(&self, key: &str) -> Read<Option<Unit>> {
        self.get(key).map(|v| px(v, &self.at(key))).transpose()
    }
    /// A width and height given together, rounded up to 1/32 px so centres are exact.
    fn size(&self, w: &str, h: &str) -> Read<Option<(Unit, Unit)>> {
        let side = |key: &str| -> Read<Option<Unit>> {
            let Some(v) = self.get(key) else {
                return Ok(None);
            };
            let n = v
                .as_f64()
                .filter(|n| (0.0..=10_000.0).contains(n))
                .ok_or_else(|| bad(&self.at(key), "a length from 0 to 10000"))?;
            Ok(Some((n * f64::from(PX) / 2.0).ceil() as Unit * 2))
        };
        match (side(w)?, side(h)?) {
            (Some(w), Some(h)) => Ok(Some((w, h))),
            (None, None) => Ok(None),
            _ => Err(bad(&self.path, &format!("{w} and {h} together"))),
        }
    }
    fn list<T>(&self, key: &str, read: impl Fn(&'a Value, String) -> Read<T>) -> Read<Vec<T>> {
        let Some(v) = self.get(key) else {
            return Ok(vec![]);
        };
        let items = v.as_array().ok_or_else(|| bad(&self.at(key), "a list"))?;
        items
            .iter()
            .enumerate()
            .map(|(i, v)| read(v, format!("{}[{i}]", self.at(key))))
            .collect()
    }
}

fn px(v: &Value, path: &str) -> Read<Unit> {
    let n = v
        .as_f64()
        .filter(|n| n.abs() <= MAX_PX)
        .ok_or_else(|| bad(path, "a length in px"))?;
    let units = n * f64::from(PX);
    if units.fract() != 0.0 {
        return Err(bad(path, "a multiple of 1/64 px"));
    }
    Ok(units as Unit)
}

fn num(v: Unit) -> Value {
    if v % PX == 0 {
        json!(v / PX)
    } else {
        Value::Number(Number::from_f64(f64::from(v) / f64::from(PX)).unwrap())
    }
}

fn direction(v: &str, path: &str) -> Read<Direction> {
    Ok(match v {
        "TB" => Direction::TopBottom,
        "BT" => Direction::BottomTop,
        "LR" => Direction::LeftRight,
        "RL" => Direction::RightLeft,
        _ => return Err(bad(path, "TB, BT, LR or RL")),
    })
}

fn shape(o: &Obj) -> Read<Option<Shape>> {
    o.text("shape")?
        .map(|s| match s.as_str() {
            "rect" => Ok(Shape::Rect),
            "round" => Ok(Shape::Round),
            "diamond" => Ok(Shape::Diamond),
            _ => Err(bad(&o.at("shape"), "rect, round or diamond")),
        })
        .transpose()
}

fn new_node(v: &Value, path: String) -> Read<NewNode> {
    let o = Obj::new(
        v,
        path,
        &["id", "label", "shape", "group", "width", "height"],
    )?;
    Ok(NewNode {
        id: o.id("id")?,
        label: o.text("label")?.unwrap_or_default(),
        shape: shape(&o)?.unwrap_or(Shape::Rect),
        size: o.size("width", "height")?,
        group: o.text("group")?,
    })
}

fn node(v: &Value, path: String) -> Read<Node> {
    let n = new_node(v, path)?;
    let (width, height) = n.size.unwrap_or_else(|| metrics::node(&n.label, n.shape));
    Ok(Node {
        id: n.id,
        label: n.label,
        shape: n.shape,
        group: n.group,
        width,
        height,
    })
}

fn new_edge(v: &Value, path: String) -> Read<NewEdge> {
    let o = Obj::new(
        v,
        path,
        &["id", "from", "to", "label", "labelWidth", "labelHeight"],
    )?;
    Ok(NewEdge {
        id: o.id("id")?,
        from: o.id("from")?,
        to: o.id("to")?,
        label: o.text("label")?.unwrap_or_default(),
        size: o.size("labelWidth", "labelHeight")?,
    })
}

fn edge(v: &Value, path: String) -> Read<Edge> {
    let e = new_edge(v, path)?;
    let (label_width, label_height) = if e.label.is_empty() {
        (0, 0)
    } else {
        e.size.unwrap_or_else(|| metrics::edge(&e.label))
    };
    Ok(Edge {
        id: e.id,
        from: e.from,
        to: e.to,
        label: e.label,
        label_width,
        label_height,
    })
}

fn frame_of(o: &Obj) -> Read<Frame> {
    let get = |k: &str| o.px(k)?.ok_or_else(|| bad(&o.at(k), "a length in px"));
    let f = Frame {
        x: get("x")?,
        y: get("y")?,
        w: get("width")?,
        h: get("height")?,
    };
    if f.w < 0 || f.h < 0 || f.w % 2 != 0 || f.h % 2 != 0 {
        return Err(bad(&o.path, "a box whose sides are multiples of 1/32 px"));
    }
    Ok(f)
}

fn frame(v: &Value, path: String) -> Read<Frame> {
    frame_of(&Obj::new(v, path, &["x", "y", "width", "height"])?)
}

fn keyed_frame(v: &Value, path: String) -> Read<(String, Frame)> {
    let o = Obj::new(v, path, &["id", "x", "y", "width", "height"])?;
    Ok((o.id("id")?, frame_of(&o)?))
}

fn route_of(o: &Obj) -> Read<Route> {
    let points = o.list("points", |v, path| {
        let p = v
            .as_array()
            .filter(|p| p.len() == 2)
            .ok_or_else(|| bad(&path, "[x, y]"))?;
        Ok((px(&p[0], &path)?, px(&p[1], &path)?))
    })?;
    let label = o
        .get("label")
        .map(|v| frame(v, o.at("label")))
        .transpose()?;
    Ok(Route { points, label })
}

fn frame_json(f: &Frame) -> Value {
    json!({ "x": num(f.x), "y": num(f.y), "width": num(f.w), "height": num(f.h) })
}

fn route_json(r: &Route) -> Value {
    let points: Vec<Value> = r
        .points
        .iter()
        .map(|&(x, y): &Point| json!([num(x), num(y)]))
        .collect();
    json!({ "points": points, "label": r.label.as_ref().map(frame_json) })
}

fn with_id(id: &str, mut v: Value) -> Value {
    v["id"] = json!(id);
    v
}

impl Graph {
    pub fn from_json(v: &Value, path: &str) -> Read<Graph> {
        let o = Obj::new(v, path, &["direction", "nodes", "edges", "groups"])?;
        Ok(Graph {
            direction: o.text("direction")?.map_or(Ok(Direction::TopBottom), |d| {
                direction(&d, &o.at("direction"))
            })?,
            nodes: o.list("nodes", node)?,
            edges: o.list("edges", edge)?,
            groups: o.list("groups", |v, path| {
                let o = Obj::new(v, path, &["id", "label"])?;
                Ok(Group {
                    id: o.id("id")?,
                    label: o.text("label")?.unwrap_or_default(),
                })
            })?,
        })
    }
    pub fn to_json(&self) -> Value {
        let direction = match self.direction {
            Direction::TopBottom => "TB",
            Direction::BottomTop => "BT",
            Direction::LeftRight => "LR",
            Direction::RightLeft => "RL",
        };
        json!({
            "direction": direction,
            "nodes": self.nodes.iter().map(node_json).collect::<Vec<_>>(),
            "edges": self.edges.iter().map(edge_json).collect::<Vec<_>>(),
            "groups": self.groups.iter().map(|g| json!({ "id": g.id, "label": g.label })).collect::<Vec<_>>(),
        })
    }
}

fn node_json(n: &Node) -> Value {
    let shape = match n.shape {
        Shape::Rect => "rect",
        Shape::Round => "round",
        Shape::Diamond => "diamond",
    };
    json!({ "id": n.id, "label": n.label, "shape": shape, "group": n.group, "width": num(n.width), "height": num(n.height) })
}

fn edge_json(e: &Edge) -> Value {
    json!({ "id": e.id, "from": e.from, "to": e.to, "label": e.label, "labelWidth": num(e.label_width), "labelHeight": num(e.label_height) })
}

impl Scene {
    pub fn to_json(&self, g: &Graph) -> Value {
        let boxes = |ids: Vec<&String>, frames: &[Frame]| -> Vec<Value> {
            ids.into_iter()
                .zip(frames)
                .map(|(id, f)| with_id(id, frame_json(f)))
                .collect()
        };
        json!({
            "nodes": boxes(g.nodes.iter().map(|n| &n.id).collect(), &self.nodes),
            "groups": boxes(g.groups.iter().map(|n| &n.id).collect(), &self.groups),
            "edges": g.edges.iter().zip(&self.edges).map(|(e, r)| with_id(&e.id, route_json(r))).collect::<Vec<_>>(),
        })
    }
    pub fn from_json(v: &Value, path: &str, g: &Graph) -> Read<Scene> {
        let o = Obj::new(v, path, &["nodes", "edges", "groups"])?;
        let nodes = o.list("nodes", keyed_frame)?;
        let groups = o.list("groups", keyed_frame)?;
        let edges = o.list("edges", |v, path| {
            let o = Obj::new(v, path, &["id", "points", "label"])?;
            Ok((o.id("id")?, route_of(&o)?))
        })?;
        fn aligned<T>(items: Vec<(String, T)>, ids: Vec<&String>, path: String) -> Read<Vec<T>> {
            if items.iter().map(|x| &x.0).ne(ids) {
                return Err(bad(&path, "the graph's IDs in the graph's order"));
            }
            Ok(items.into_iter().map(|x| x.1).collect())
        }
        Ok(Scene {
            nodes: aligned(
                nodes,
                g.nodes.iter().map(|n| &n.id).collect(),
                o.at("nodes"),
            )?,
            groups: aligned(
                groups,
                g.groups.iter().map(|n| &n.id).collect(),
                o.at("groups"),
            )?,
            edges: aligned(
                edges,
                g.edges.iter().map(|n| &n.id).collect(),
                o.at("edges"),
            )?,
        })
    }
}

impl Document {
    pub fn to_json(&self) -> Value {
        json!({
            "format": FORMAT,
            "tx": self.tx,
            "digest": self.digest(),
            "graph": self.graph.to_json(),
            "scene": self.scene.to_json(&self.graph),
        })
    }
    /// Reads and fully checks a document.
    pub fn from_json(v: &Value, path: &str) -> Read<Document> {
        let o = Obj::new(v, path, &["format", "tx", "digest", "graph", "scene"])?;
        if o.text("format")?.as_deref() != Some(FORMAT) {
            return Err(bad(&o.at("format"), FORMAT));
        }
        let graph = Graph::from_json(o.need("graph")?, &o.at("graph"))?;
        let scene = Scene::from_json(o.need("scene")?, &o.at("scene"), &graph)?;
        let doc = Document {
            tx: o
                .count("tx")?
                .ok_or_else(|| bad(&o.at("tx"), "a whole number"))?,
            graph,
            scene,
        };
        if o.text("digest")? != Some(doc.digest()) {
            return Err(Failure::new(
                Code::InvalidDocument,
                "the digest does not match the document's content",
            ));
        }
        doc.verify()?;
        Ok(doc)
    }
}

pub fn edits(v: &Value, path: &str) -> Read<Vec<Edit>> {
    let items = v.as_array().ok_or_else(|| bad(path, "a list of edits"))?;
    items
        .iter()
        .enumerate()
        .map(|(i, v)| edit(v, format!("{path}[{i}]")))
        .collect()
}

fn edit(v: &Value, path: String) -> Read<Edit> {
    let op = v.get("op").and_then(Value::as_str).unwrap_or_default();
    let fields: &[&str] = match op {
        "addNode" => &["op", "node"],
        "updateNode" => &["op", "id", "label", "shape", "width", "height"],
        "removeNode" | "removeEdge" => &["op", "id"],
        "addEdge" => &["op", "edge"],
        "updateEdge" => &[
            "op",
            "id",
            "label",
            "labelWidth",
            "labelHeight",
            "from",
            "to",
        ],
        "splitEdge" => &["op", "edge", "node", "newEdge"],
        _ => {
            return Err(bad(
                &format!("{path}.op"),
                "addNode, updateNode, removeNode, addEdge, updateEdge, removeEdge or splitEdge",
            ));
        }
    };
    let o = Obj::new(v, path, fields)?;
    Ok(match op {
        "addNode" => Edit::AddNode(new_node(o.need("node")?, o.at("node"))?),
        "updateNode" => Edit::UpdateNode {
            id: o.id("id")?,
            label: o.text("label")?,
            shape: shape(&o)?,
            size: o.size("width", "height")?,
        },
        "removeNode" => Edit::RemoveNode { id: o.id("id")? },
        "addEdge" => Edit::AddEdge(new_edge(o.need("edge")?, o.at("edge"))?),
        "updateEdge" => Edit::UpdateEdge {
            id: o.id("id")?,
            label: o.text("label")?,
            size: o.size("labelWidth", "labelHeight")?,
            from: o.text("from")?,
            to: o.text("to")?,
        },
        "removeEdge" => Edit::RemoveEdge { id: o.id("id")? },
        _ => {
            let rest = Obj::new(o.need("newEdge")?, o.at("newEdge"), &["id", "label"])?;
            Edit::SplitEdge {
                edge: o.id("edge")?,
                node: new_node(o.need("node")?, o.at("node"))?,
                rest: rest.id("id")?,
                rest_label: rest.text("label")?.unwrap_or_default(),
            }
        }
    })
}

fn changes_json<T>(list: &[Change<T>], item: impl Fn(&T) -> Value) -> Vec<Value> {
    let one = |c: &Change<T>| {
        let mut v = json!({ "id": c.id, "before": c.before.as_ref().map(&item), "after": c.after.as_ref().map(&item) });
        if let Some(i) = c.index {
            v["index"] = json!(i);
        }
        v
    };
    list.iter().map(one).collect()
}

fn changes<T>(
    o: &Obj,
    key: &str,
    item: impl Fn(&Value, String) -> Read<T>,
) -> Read<Vec<Change<T>>> {
    o.list(key, |v, path| {
        let c = Obj::new(v, path, &["id", "index", "before", "after"])?;
        let side = |k: &str| c.get(k).map(|v| item(v, c.at(k))).transpose();
        let change = Change {
            id: c.id("id")?,
            index: c.count("index")?.map(|i| i as usize),
            before: side("before")?,
            after: side("after")?,
        };
        if change.before.is_none() && change.after.is_none() {
            return Err(bad(&c.path, "before or after"));
        }
        Ok(change)
    })
}

impl ChangeSet {
    pub fn to_json(&self) -> Value {
        let kind = match self.kind {
            Kind::Edit => "edit",
            Kind::Undo => "undo",
            Kind::Relayout => "relayout",
        };
        json!({
            "kind": kind,
            "baseTx": self.base_tx,
            "tx": self.tx,
            "baseDigest": self.base_digest,
            "digest": self.digest,
            "graph": {
                "nodes": changes_json(&self.nodes, node_json),
                "edges": changes_json(&self.edges, edge_json),
            },
            "scene": {
                "nodes": changes_json(&self.boxes, frame_json),
                "edges": changes_json(&self.routes, route_json),
                "groups": changes_json(&self.groups, frame_json),
            },
            "summary": {
                "movedNodes": self.moved(),
                "movedUnrelatedNodes": self.moved_unrelated(),
                "reroutedEdges": self.rerouted(),
                "reroutedUnrelatedEdges": self.rerouted_unrelated(),
                "movedLabels": self.labels_moved(),
                "resizedGroups": self.groups.iter().map(|c| &c.id).collect::<Vec<_>>(),
                "crossingsBefore": self.crossings.0,
                "crossingsAfter": self.crossings.1,
            },
        })
    }
    /// Reads a change set. The summary is derived, so it is not read back.
    pub fn from_json(v: &Value, path: &str) -> Read<ChangeSet> {
        let o = Obj::new(
            v,
            path,
            &[
                "kind",
                "baseTx",
                "tx",
                "baseDigest",
                "digest",
                "graph",
                "scene",
                "summary",
            ],
        )?;
        let graph = Obj::new(o.need("graph")?, o.at("graph"), &["nodes", "edges"])?;
        let scene = Obj::new(
            o.need("scene")?,
            o.at("scene"),
            &["nodes", "edges", "groups"],
        )?;
        let count = |k: &str| o.count(k)?.ok_or_else(|| bad(&o.at(k), "a whole number"));
        Ok(ChangeSet {
            kind: match o.id("kind")?.as_str() {
                "edit" => Kind::Edit,
                "undo" => Kind::Undo,
                "relayout" => Kind::Relayout,
                _ => return Err(bad(&o.at("kind"), "edit, undo or relayout")),
            },
            base_tx: count("baseTx")?,
            tx: count("tx")?,
            base_digest: o.id("baseDigest")?,
            digest: o.id("digest")?,
            nodes: changes(&graph, "nodes", node)?,
            edges: changes(&graph, "edges", edge)?,
            boxes: changes(&scene, "nodes", frame)?,
            routes: changes(&scene, "edges", |v, path| {
                route_of(&Obj::new(v, path, &["points", "label"])?)
            })?,
            groups: changes(&scene, "groups", frame)?,
            crossings: (0, 0),
            obliged: vec![],
        })
    }
}
