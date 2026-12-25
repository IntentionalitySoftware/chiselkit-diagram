//! Headless flowchart editing that leaves the rest of the picture alone.
//!
//! A [`model::Document`] is a semantic graph plus the scene that draws it. An
//! edit changes the graph; layout then fills in only the geometry the edit left
//! open, and the result is checked before anything is returned. Every operation is
//! a pure function of its inputs: no clock, randomness, locale, storage or host.
//!
//! ```
//! use chiselkit_diagram::run;
//!
//! let made = run(r#"{"op":"create","graph":{"nodes":[
//!     {"id":"pay","label":"Paid?","shape":"diamond"},{"id":"tell","label":"Notify"}],
//!     "edges":[{"id":"no","from":"pay","to":"tell","label":"rejected"}]}}"#);
//! assert!(made.starts_with(r#"{"ok":true"#));
//! ```
//!
//! The JSON surface is documented in `docs/m1-incremental-editing.md`.

mod board;
pub mod change;
pub mod check;
mod digest;
pub mod document;
pub mod edit;
pub mod error;
pub mod geom;
mod json;
pub mod layout;
pub mod model;
pub mod place;
mod route;
mod settle;
#[cfg(target_arch = "wasm32")]
mod wasm;

use serde_json::{Value, json};

use change::ChangeSet;
use error::{Code, Failure};
use json::Obj;
use model::{Document, Graph, Scene};

/// Runs one JSON request and returns one JSON response. Never panics on bad input.
pub fn run(request: &str) -> String {
    let out = serde_json::from_str(request)
        .map_err(|e| Failure::new(Code::BadRequest, format!("not JSON: {e}")))
        .and_then(|v| dispatch(&v));
    match out {
        Ok(value) => json!({ "ok": true, "value": value }).to_string(),
        Err(f) => f.to_json().to_string(),
    }
}

fn dispatch(v: &Value) -> Result<Value, Failure> {
    let op = v.get("op").and_then(Value::as_str).unwrap_or_default();
    let fields: &[&str] = match op {
        "create" => &["op", "graph", "scene"],
        "verify" => &["op", "document"],
        "preview" | "apply" => &["op", "document", "edits", "baseTx"],
        "undo" => &["op", "document", "changes", "baseTx"],
        "replay" => &["op", "document", "changes"],
        "relayout" => &["op", "document", "baseTx"],
        _ => {
            let message =
                "request.op: expected create, verify, preview, apply, undo, replay or relayout";
            return Err(Failure::new(Code::BadRequest, message));
        }
    };
    let o = Obj::new(v, "request", fields)?;
    if op == "create" {
        let graph = Graph::from_json(o.need("graph")?, "graph")?;
        let doc = match v.get("scene").filter(|s| !s.is_null()) {
            Some(s) => {
                let scene = Scene::from_json(s, "scene", &graph)?;
                Document::adopt(graph, scene)?
            }
            None => Document::create(graph)?,
        };
        return Ok(json!({ "document": doc.to_json() }));
    }
    let doc = Document::from_json(o.need("document")?, "document")?;
    let base = if fields.contains(&"baseTx") {
        o.count("baseTx")?
    } else {
        None
    };
    let changes = || ChangeSet::from_json(o.need("changes")?, "changes");
    let (next, set) = match op {
        "verify" => return Ok(json!({ "tx": doc.tx, "digest": doc.digest() })),
        "replay" => return Ok(json!({ "document": doc.replay(&changes()?)?.to_json() })),
        "undo" => doc.undo(&changes()?, base)?,
        "relayout" => doc.relayout(base)?,
        _ => doc.edit(&json::edits(o.need("edits")?, "edits")?, base)?,
    };
    if op == "preview" {
        return Ok(json!({ "changes": set.to_json() }));
    }
    Ok(json!({ "document": next.to_json(), "changes": set.to_json() }))
}
