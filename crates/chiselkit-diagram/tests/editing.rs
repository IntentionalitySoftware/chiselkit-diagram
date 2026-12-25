//! The documented editing workflow, through the same JSON surface hosts use.

use chiselkit_diagram::run;
use serde_json::{Value, json};

fn call(request: Value) -> Value {
    serde_json::from_str(&run(&request.to_string())).unwrap()
}

fn ok(request: Value) -> Value {
    let r = call(request);
    assert_eq!(r["ok"], true, "{r}");
    r["value"].clone()
}

fn checkout() -> Value {
    ok(json!({ "op": "create", "graph": {
        "direction": "LR",
        "nodes": [
            { "id": "submit", "label": "Submit order" },
            { "id": "pay", "label": "Payment OK?", "shape": "diamond" },
            { "id": "ship", "label": "Ship order" },
            { "id": "notify", "label": "Notify customer" },
        ],
        "edges": [
            { "id": "start", "from": "submit", "to": "pay" },
            { "id": "approved", "from": "pay", "to": "ship", "label": "approved" },
            { "id": "rejected", "from": "pay", "to": "notify", "label": "rejected" },
        ],
    }}))["document"]
        .clone()
}

fn insert_review() -> Value {
    json!([{ "op": "splitEdge", "edge": "rejected", "node": { "id": "review", "label": "Manual review", "shape": "round" }, "newEdge": { "id": "reviewed" } }])
}

fn item<'a>(list: &'a Value, id: &str) -> &'a Value {
    list.as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == id)
        .unwrap_or(&Value::Null)
}

fn apply(doc: &Value, edits: Value) -> (Value, Value) {
    let r = ok(json!({ "op": "apply", "document": doc, "edits": edits, "baseTx": doc["tx"] }));
    (r["document"].clone(), r["changes"].clone())
}

#[test]
fn a_review_step_on_the_rejected_branch_moves_nothing_else() {
    let before = checkout();
    let (after, changes) = apply(&before, insert_review());

    let first = item(&after["graph"]["edges"], "rejected");
    assert_eq!(
        (&first["to"], &first["label"]),
        (&json!("review"), &json!("rejected"))
    );
    let second = item(&after["graph"]["edges"], "reviewed");
    assert_eq!(
        (&second["from"], &second["to"]),
        (&json!("review"), &json!("notify"))
    );

    for id in ["submit", "pay", "ship", "notify"] {
        assert_eq!(
            item(&before["scene"]["nodes"], id),
            item(&after["scene"]["nodes"], id),
            "{id} moved"
        );
    }
    for id in ["start", "approved"] {
        assert_eq!(
            item(&before["scene"]["edges"], id),
            item(&after["scene"]["edges"], id),
            "{id} was rerouted"
        );
    }
    let summary = &changes["summary"];
    assert_eq!(summary["movedNodes"], json!([]));
    assert_eq!(summary["reroutedEdges"], json!(["rejected"]));
    assert_eq!(summary["reroutedUnrelatedEdges"], json!([]));
    assert_eq!(
        (&summary["crossingsBefore"], &summary["crossingsAfter"]),
        (&json!(0), &json!(0))
    );
    assert_eq!((&changes["baseTx"], &changes["tx"]), (&json!(0), &json!(1)));
}

#[test]
fn a_preview_is_exactly_what_apply_commits_and_replay_rebuilds() {
    let before = checkout();
    let preview = ok(json!({ "op": "preview", "document": before, "edits": insert_review() }));
    let (after, changes) = apply(&before, insert_review());
    assert_eq!(preview["changes"], changes);
    let replayed = ok(json!({ "op": "replay", "document": before, "changes": changes }));
    assert_eq!(replayed["document"], after);
    let stale = call(json!({ "op": "replay", "document": after, "changes": changes }));
    assert_eq!(stale["code"], "Conflict");
}

#[test]
fn undo_restores_every_coordinate_as_a_new_version() {
    let before = checkout();
    let (after, changes) = apply(&before, insert_review());
    let undone = ok(json!({ "op": "undo", "document": after, "changes": changes, "baseTx": 1 }));
    assert_eq!(undone["document"]["scene"], before["scene"]);
    assert_eq!(undone["document"]["graph"], before["graph"]);
    assert_eq!(undone["document"]["digest"], before["digest"]);
    assert_eq!(undone["document"]["tx"], 2);
    let redone =
        ok(json!({ "op": "undo", "document": undone["document"], "changes": undone["changes"] }));
    assert_eq!(redone["document"]["digest"], after["digest"]);
}

#[test]
fn undo_keeps_later_work_and_refuses_to_remove_what_it_depends_on() {
    let (after, changes) = apply(&checkout(), insert_review());

    let (unrelated, _) = apply(
        &after,
        json!([{ "op": "updateNode", "id": "ship", "label": "Ship the order to the customer today" }]),
    );
    let undone =
        ok(json!({ "op": "undo", "document": unrelated, "changes": changes }))["document"].clone();
    assert_eq!(item(&undone["graph"]["nodes"], "review"), &Value::Null);
    assert_eq!(
        item(&undone["graph"]["nodes"], "ship")["label"],
        "Ship the order to the customer today"
    );

    let (attached, _) = apply(
        &after,
        json!([{ "op": "addEdge", "edge": { "id": "escalate", "from": "review", "to": "submit" } }]),
    );
    let refused = call(json!({ "op": "undo", "document": attached, "changes": changes }));
    assert_eq!(
        (&refused["code"], &refused["details"]["edges"]),
        (&json!("Conflict"), &json!(["escalate"]))
    );

    let (renamed, _) = apply(
        &after,
        json!([{ "op": "updateNode", "id": "review", "label": "Fraud review" }]),
    );
    let refused = call(json!({ "op": "undo", "document": renamed, "changes": changes }));
    assert_eq!(
        (&refused["code"], &refused["details"]["nodes"]),
        (&json!("Conflict"), &json!(["review"]))
    );
}

#[test]
fn undo_fits_around_something_new_in_the_freed_space() {
    let before = checkout();
    let gone =
        json!([{ "op": "removeEdge", "id": "approved" }, { "op": "removeNode", "id": "ship" }]);
    let (without, changes) = apply(&before, gone);
    // Someone else's step takes the spot where "ship" used to be.
    let place = item(&before["scene"]["nodes"], "ship").clone();
    let mut graph = without["graph"].clone();
    let mut scene = without["scene"].clone();
    let mut node = item(&before["graph"]["nodes"], "ship").clone();
    node["id"] = json!("squatter");
    let mut frame = place.clone();
    frame["id"] = json!("squatter");
    graph["nodes"].as_array_mut().unwrap().push(node);
    scene["nodes"].as_array_mut().unwrap().push(frame);
    let taken = ok(json!({ "op": "create", "graph": graph, "scene": scene }))["document"].clone();

    let undone = ok(json!({ "op": "undo", "document": taken, "changes": changes }));
    let nodes = &undone["document"]["scene"]["nodes"];
    let same_spot = |id: &str| ["x", "y"].iter().all(|k| item(nodes, id)[k] == place[k]);
    assert!(same_spot("squatter"));
    assert!(!same_spot("ship"));
    assert_eq!(
        item(&undone["document"]["graph"]["edges"], "approved")["to"],
        "ship"
    );
}

#[test]
fn a_longer_label_keeps_its_line_and_the_boxes() {
    let before = checkout();
    let label = "rejected by the card issuer or our own fraud rules";
    let (after, changes) = apply(
        &before,
        json!([{ "op": "updateEdge", "id": "rejected", "label": label }]),
    );
    assert_eq!(changes["summary"]["movedNodes"], json!([]));
    let box_ = &item(&after["scene"]["edges"], "rejected")["label"];
    assert_eq!(box_["width"], json!(7 * label.len() + 14));
    // The same edit again changes nothing at all.
    let (again, none) = apply(
        &after,
        json!([{ "op": "updateEdge", "id": "rejected", "label": label }]),
    );
    assert_eq!(again, after);
    assert_eq!(
        (&none["scene"]["nodes"], &none["scene"]["edges"]),
        (&json!([]), &json!([]))
    );
}

#[test]
fn refusals_are_typed_and_name_the_item() {
    let doc = checkout();
    let edit = |edits: Value| call(json!({ "op": "apply", "document": doc, "edits": edits }));
    let code = |r: Value| r["code"].as_str().unwrap().to_string();

    assert_eq!(
        code(edit(json!([{ "op": "removeEdge", "id": "nope" }]))),
        "NotFound"
    );
    let attached = edit(json!([{ "op": "removeNode", "id": "pay" }]));
    assert_eq!(
        attached["details"]["edges"],
        json!(["start", "approved", "rejected"])
    );
    assert_eq!(
        code(edit(json!([{ "op": "addNode", "node": { "id": "pay" } }]))),
        "InvalidEdit"
    );
    let typo = edit(json!([{ "op": "updateEdge", "id": "start", "lable": "go" }]));
    assert_eq!(
        (&typo["code"], &typo["details"]["path"]),
        (&json!("BadRequest"), &json!("edits[0].lable"))
    );
    let stale = call(json!({ "op": "apply", "document": doc, "edits": [], "baseTx": 7 }));
    assert_eq!(
        (&stale["code"], &stale["details"]["head"]["tx"]),
        (&json!("Conflict"), &json!(0))
    );
    assert_eq!(code(call(json!({ "op": "explode" }))), "BadRequest");
    assert_eq!(run("{")[..12], r#"{"code":"Bad"#[..12]);

    let mut tampered = doc.clone();
    tampered["scene"]["nodes"][0]["x"] = json!(9000);
    assert_eq!(
        code(call(json!({ "op": "verify", "document": tampered }))),
        "InvalidDocument"
    );
}

#[test]
fn a_batch_applies_whole_or_not_at_all() {
    let doc = checkout();
    let mut edits = insert_review();
    edits
        .as_array_mut()
        .unwrap()
        .push(json!({ "op": "removeEdge", "id": "nope" }));
    let r = call(json!({ "op": "apply", "document": doc, "edits": edits }));
    assert_eq!((&r["ok"], &r["code"]), (&json!(false), &json!("NotFound")));
    assert!(r["message"].as_str().unwrap().starts_with("edit 1:"));
    assert_eq!(r.get("value"), None);
}

#[test]
fn a_hemmed_in_group_refuses_instead_of_overlapping() {
    let mut nodes = vec![];
    let mut groups = vec![];
    let mut scene = vec![];
    let mut zones = vec![];
    for i in 0..3 {
        nodes.push(json!({ "id": format!("n{i}"), "label": "Step", "group": format!("g{i}") }));
        groups.push(json!({ "id": format!("g{i}"), "label": "Zone" }));
        scene.push(
            json!({ "id": format!("n{i}"), "x": i * 144, "y": 0, "width": 96, "height": 44 }),
        );
        zones.push(
            json!({ "id": format!("g{i}"), "x": i * 144, "y": -8, "width": 128, "height": 92 }),
        );
    }
    let request = json!({ "op": "create", "graph": { "nodes": nodes, "groups": groups }, "scene": { "nodes": scene, "groups": zones } });
    let doc = ok(request)["document"].clone();
    let edits =
        json!([{ "op": "updateNode", "id": "n1", "label": "A step with a much longer name" }]);
    let r = call(json!({ "op": "apply", "document": doc, "edits": edits }));
    assert_eq!(r["code"], "LayoutUnsatisfied");
    assert_eq!(
        (&r["details"]["nodes"], &r["details"]["remedy"]),
        (&json!(["n1"]), &json!("relayout"))
    );
}

#[test]
fn relayout_is_explicit_and_can_be_undone() {
    let (after, _) = apply(&checkout(), insert_review());
    let r = ok(json!({ "op": "relayout", "document": after }));
    assert_eq!(r["changes"]["kind"], "relayout");
    assert!(
        !r["changes"]["summary"]["movedNodes"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let back = ok(json!({ "op": "undo", "document": r["document"], "changes": r["changes"] }));
    assert_eq!(back["document"]["digest"], after["digest"]);
}
