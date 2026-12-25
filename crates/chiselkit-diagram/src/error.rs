use serde_json::{Value, json};

/// Why a request was refused. Nothing changes when one is returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    /// The request is not shaped as documented.
    BadRequest,
    /// The document fails its own digest, references or scene checks.
    InvalidDocument,
    /// An edit names something that does not exist.
    NotFound,
    /// An edit cannot apply to this graph.
    InvalidEdit,
    /// The document has moved on: a stale `baseTx`, or an undo that would
    /// overwrite later work.
    Conflict,
    /// No collision-free arrangement was found without moving other items.
    LayoutUnsatisfied,
    /// The search budget ran out.
    WorkLimit,
    /// The diagram is larger than the engine accepts.
    TooLarge,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub code: Code,
    pub message: String,
    pub details: Value,
}

impl Failure {
    pub fn new(code: Code, message: impl Into<String>) -> Failure {
        Failure {
            code,
            message: message.into(),
            details: Value::Null,
        }
    }
    pub fn with(self, details: Value) -> Failure {
        Failure { details, ..self }
    }
    pub fn to_json(&self) -> Value {
        let mut out =
            json!({ "ok": false, "code": format!("{:?}", self.code), "message": self.message });
        if !self.details.is_null() {
            out["details"] = self.details.clone();
        }
        out
    }
}
