//! Map values IRIS runs as code (spec 172 T001, measured 2026-12-12 on IRIS 2026.2).
//!
//! A data field's `Delimiter`, `Piece` and `Node` and a subscript's `Delimiter` are pasted into
//! the generated routine as ObjectScript: an expression in each ran on every row a SELECT read.
//! They were listed as literals, so the code-edit gate never saw them and an edit of one was
//! judged Compile only. The tags still listed as literals were measured too: none appeared in any
//! generated routine, and each now has to hold a literal (a number or a word), so no expression
//! can sit there whatever IRIS does with it.
//!
//! Run: `RUST_TEST_THREADS=12 cargo test --features testing --test unit test_storage_map_code_values_172`

use iris_agentic_dev_core::iris::workspace_config::ToolCategory;
use iris_agentic_dev_core::policy::effective::EffectivePolicy;
use iris_agentic_dev_core::tools::storage_map::call_shape;
use iris_agentic_dev_core::tools::storage_map::code::{
    code_changed, code_elements, gate_tree, LITERAL_TAGS,
};
use iris_agentic_dev_core::tools::storage_map::tree::{parse_body, Node};
use iris_agentic_dev_core::tools::storage_map::validate::validate;
use iris_agentic_dev_core::tools::write_gate::{effective_category, WriteClass};
use serde_json::{json, Value};

fn leaf(tag: &str, value: &str) -> Node {
    Node {
        tag: tag.to_string(),
        name: None,
        value: Some(value.to_string()),
        children: None,
    }
}

fn elem(tag: &str, name: &str, children: Vec<Node>) -> Node {
    Node {
        tag: tag.to_string(),
        name: Some(name.to_string()),
        value: None,
        children: Some(children),
    }
}

/// One map over a harmless global: data field `A` holds `data`, subscript 1 holds `sub`, and the
/// map itself holds `extra`.
fn map(data: Vec<Node>, sub: Vec<Node>, extra: Vec<Node>) -> Vec<Node> {
    let mut subscript = vec![leaf("Expression", "{K}")];
    subscript.extend(sub);
    let mut children = vec![
        elem("Data", "A", data),
        leaf("Global", "^IadSm172Member"),
        elem("Subscript", "1", subscript),
        leaf("Type", "data"),
    ];
    children.extend(extra);
    vec![elem("SQLMap", "Master", children)]
}

fn gate(nodes: &[Node], policy: &EffectivePolicy) -> Option<Value> {
    gate_tree(nodes, &call_shape(&json!({"action": "edit"})), policy, "s1")
}

fn code_of(r: &Option<Value>) -> &str {
    r.as_ref()
        .and_then(|v| v["error_code"].as_str())
        .unwrap_or("<passed>")
}

/// The four places IRIS ran an expression, each holding `value`.
fn each_code_value(value: &str) -> Vec<(&'static str, Vec<Node>)> {
    vec![
        (
            "data Delimiter",
            map(
                vec![leaf("Delimiter", value), leaf("Piece", "1")],
                vec![],
                vec![],
            ),
        ),
        (
            "data Piece",
            map(
                vec![leaf("Delimiter", "\"^\""), leaf("Piece", value)],
                vec![],
                vec![],
            ),
        ),
        ("data Node", map(vec![leaf("Node", value)], vec![], vec![])),
        (
            "subscript Delimiter",
            map(
                vec![leaf("Piece", "1")],
                vec![leaf("AccessType", "Piece"), leaf("Delimiter", value)],
                vec![],
            ),
        ),
    ]
}

#[test]
fn delimiter_piece_and_node_are_not_literals() {
    for tag in ["Delimiter", "Piece", "Node"] {
        assert!(
            !LITERAL_TAGS.contains(&tag),
            "{tag} is listed as a literal, but IRIS runs it as code"
        );
    }
}

#[test]
fn delimiter_piece_and_node_values_are_judged_as_code() {
    for (place, nodes) in each_code_value("1+($I(^IadT001P)*0)") {
        let found = code_elements(&nodes);
        assert!(
            found.iter().any(|(_, v)| v == "1+($I(^IadT001P)*0)"),
            "{place}: not among the code elements: {found:?}"
        );
    }
}

#[test]
fn a_code_storage_global_in_delimiter_piece_or_node_is_refused() {
    let p = EffectivePolicy::default();
    for value in [
        "2+($D(^ROUTINE(\"%ASKDIR\"))*0)",
        "$C(94+($D(^rOBJ(\"x\"))*0))",
        "1+($I(^oddDEF(\"x\"))*0)",
    ] {
        for (place, nodes) in each_code_value(value) {
            let r = gate(&nodes, &p);
            assert_eq!(code_of(&r), "CODE_EDIT_BLOCKED", "{place} {value}: {r:?}");
        }
    }
}

#[test]
fn the_usual_literal_forms_still_pass() {
    let p = EffectivePolicy::default();
    for value in ["\"^\"", "$C(1)", "1", "\"N\""] {
        for (place, nodes) in each_code_value(value) {
            assert_eq!(code_of(&gate(&nodes, &p)), "<passed>", "{place} {value}");
        }
    }
}

#[test]
fn changing_delimiter_piece_or_node_is_a_code_change() {
    let before = map(
        vec![
            leaf("Delimiter", "\"^\""),
            leaf("Piece", "1"),
            leaf("Node", "1"),
        ],
        vec![leaf("AccessType", "Piece"), leaf("Delimiter", "\"|\"")],
        vec![],
    );
    let changes = [
        map(
            vec![
                leaf("Delimiter", "$C(1)"),
                leaf("Piece", "1"),
                leaf("Node", "1"),
            ],
            vec![leaf("AccessType", "Piece"), leaf("Delimiter", "\"|\"")],
            vec![],
        ),
        map(
            vec![
                leaf("Delimiter", "\"^\""),
                leaf("Piece", "2"),
                leaf("Node", "1"),
            ],
            vec![leaf("AccessType", "Piece"), leaf("Delimiter", "\"|\"")],
            vec![],
        ),
        map(
            vec![
                leaf("Delimiter", "\"^\""),
                leaf("Piece", "1"),
                leaf("Node", "2"),
            ],
            vec![leaf("AccessType", "Piece"), leaf("Delimiter", "\"|\"")],
            vec![],
        ),
        map(
            vec![
                leaf("Delimiter", "\"^\""),
                leaf("Piece", "1"),
                leaf("Node", "1"),
            ],
            vec![leaf("AccessType", "Piece"), leaf("Delimiter", "\"*\"")],
            vec![],
        ),
    ];
    for after in &changes {
        assert!(code_changed(&before, after), "{after:?}");
    }
}

fn categories(args: Value) -> Vec<ToolCategory> {
    let a = args.as_object().cloned().expect("an object");
    effective_category("iris_storage_map", Some(&a), WriteClass::Write)
}

#[test]
fn an_edit_of_delimiter_piece_node_or_variable_needs_execute() {
    for path in [
        "/maps/Master/data/A/delimiter",
        "/maps/Master/data/A/piece",
        "/maps/Master/data/A/node",
        "/maps/Master/subscripts/1/delimiter",
        "/maps/Master/subscripts/1/access_vars/1/variable",
    ] {
        let got = categories(json!({"action": "edit", "class": "IadSm172.Member",
            "ops": [{"op": "set", "path": path, "value": "1"}]}));
        assert_eq!(
            got,
            vec![ToolCategory::Compile, ToolCategory::Execute],
            "{path}"
        );
    }
    // A value IRIS never runs stays Compile only.
    let got = categories(json!({"action": "edit", "class": "IadSm172.Member",
        "ops": [{"op": "set", "path": "/maps/Master/block_count", "value": "-4"}]}));
    assert_eq!(got, vec![ToolCategory::Compile]);
}

#[test]
fn a_replace_whose_model_sets_a_piece_needs_execute() {
    let got = categories(json!({"action": "replace", "class": "IadSm172.Member",
        "model": {"name": "Master", "data": {"A": {"name": "A", "piece": "1"}}}}));
    assert_eq!(got, vec![ToolCategory::Compile, ToolCategory::Execute]);
}

#[test]
fn a_global_in_any_map_value_goes_through_the_blocklist_and_phi_gates() {
    let mut p = EffectivePolicy::default();
    p.global_blocklist.value = vec!["^IadSecret*".to_string()];
    let blocked = [
        map(
            vec![leaf("Piece", "1")],
            vec![leaf("DataAccess", "^IadSecretY({L1})")],
            vec![],
        ),
        map(
            vec![leaf("Piece", "1")],
            vec![],
            vec![leaf("RowReference", "^IadSecretY({L1})")],
        ),
        map(
            vec![leaf("RetrievalCode", "S {A}=$G(^IadSecretY({L1}))")],
            vec![],
            vec![],
        ),
        map(
            vec![
                leaf("Delimiter", "\"^\""),
                leaf("Piece", "1+$D(^IadSecretY)"),
            ],
            vec![],
            vec![],
        ),
    ];
    for nodes in &blocked {
        let r = gate(nodes, &p);
        assert_eq!(code_of(&r), "SYSTEM_BLOCKLIST", "{nodes:?}: {r:?}");
    }
    let phi = map(
        vec![leaf("Piece", "1")],
        vec![leaf("DataAccess", "^PAPMI({L1})")],
        vec![],
    );
    let r = gate(&phi, &EffectivePolicy::default());
    assert_ne!(code_of(&r), "<passed>", "a PHI-named global passed: {r:?}");
    let r = gate_tree(
        &phi,
        &call_shape(&json!({"action": "edit", "acknowledgePhi": true})),
        &EffectivePolicy::default(),
        "s1",
    );
    assert_eq!(
        code_of(&r),
        "<passed>",
        "acknowledgePhi lifts the PHI gate: {r:?}"
    );
}

/// A storage body with `inner` inside its one map.
fn body(inner: &str) -> Vec<Node> {
    parse_body(&format!(
        "<SQLMap name=\"Master\">\n<Data name=\"A\">\n<Delimiter>\"^\"</Delimiter>\n\
         <Piece>1</Piece>\n</Data>\n<Global>^IadSm172Member</Global>\n\
         <Subscript name=\"1\">\n<Expression>{{K}}</Expression>\n</Subscript>\n\
         <Type>data</Type>\n{inner}\n</SQLMap>\n<Type>%Storage.SQL</Type>"
    ))
    .expect("the body parses")
}

#[test]
fn a_literal_tag_takes_only_a_literal() {
    for inner in [
        "<BlockCount>-4</BlockCount>",
        "<PopulationPct>50</PopulationPct>",
        "<PopulationType>full</PopulationType>",
        "<Structure>delimited</Structure>",
        "<Deferred>1</Deferred>",
        "<ConditionalWithHostVars>0</ConditionalWithHostVars>",
    ] {
        assert!(
            validate(&body(inner)).is_ok(),
            "{inner}: {:?}",
            validate(&body(inner)).err()
        );
    }
    for inner in [
        "<BlockCount>-4+($I(^IadT001P)*0)</BlockCount>",
        "<PopulationPct>1+0</PopulationPct>",
        "<PopulationType>$S(1:\"full\")</PopulationType>",
        "<Structure>\"delimited\"</Structure>",
        "<Deferred>$I(^IadT001P)</Deferred>",
        "<ConditionalWithHostVars>@x</ConditionalWithHostVars>",
    ] {
        let found = validate(&body(inner)).err().unwrap_or_default();
        assert!(
            found.iter().any(|i| i.rule == "literal"),
            "{inner}: not refused as a non-literal: {:?}",
            found.iter().map(|i| (&i.path, &i.rule)).collect::<Vec<_>>()
        );
    }
}
