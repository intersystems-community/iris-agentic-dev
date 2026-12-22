//! #254: `iris_global` `get` returns the elements of a `$List` value as well as its raw bytes.
//!
//! A `$List` stores a Unicode string as UTF-16 code units, so the raw value of
//! `$ListBuild("山田商店",12000)` reads as unrelated characters. The generated code writes each
//! element after a `!` (Base64 of its UTF-8 bytes, `~` for an element with no value), and the
//! parsers return them as `list`. `value` is unchanged.

use iris_agentic_dev_core::tools::global::{
    build_get_code, build_subtree_get_code, parse_get_output, parse_subtree_output,
};

#[test]
fn get_returns_the_list_elements_next_to_the_value() {
    let v = parse_get_output("1|aGk=!5bGx55Sw5ZWG5bqX,MTIwMDA=,~,YWJj;");
    assert_eq!(v["success"], true, "{v}");
    assert_eq!(v["value"], "hi");
    assert_eq!(
        v["list"],
        serde_json::json!(["山田商店", "12000", null, "abc"])
    );
}

#[test]
fn get_has_no_list_for_a_plain_value() {
    let v = parse_get_output("1|aGk=;");
    assert_eq!(v["value"], "hi");
    assert!(v.get("list").is_none(), "{v}");
}

#[test]
fn a_list_of_one_empty_string_is_one_empty_element() {
    let v = parse_get_output("1|AQ==!;");
    assert_eq!(v["list"], serde_json::json!([""]));
}

#[test]
fn get_list_split_across_reader_lines_is_whole() {
    let v = parse_get_output("1|aGk=!5bGx55Sw\n5ZWG5bqX,MTIw\nMDA=;");
    assert_eq!(v["list"], serde_json::json!(["山田商店", "12000"]));
}

#[test]
fn get_with_a_bad_element_is_an_error() {
    let v = parse_get_output("1|aGk=!@@@;");
    assert_eq!(v["error_code"], "IRIS_EXECUTE_ERROR", "{v}");
}

#[test]
fn subtree_nodes_carry_their_list() {
    let raw = "^G(1)|aGk=!5bGx55Sw5ZWG5bqX,MTIw\nMDA=;\n^G(2)|cGxhaW4=;\nDONE|2|0\n";
    let v = parse_subtree_output(raw);
    assert_eq!(v["success"], true, "{v}");
    let nodes = v["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0]["list"], serde_json::json!(["山田商店", "12000"]));
    assert_eq!(nodes[1]["value"], "plain");
    assert!(nodes[1].get("list").is_none(), "{v}");
}

#[test]
fn the_generated_code_writes_list_elements_only_for_a_valid_non_empty_list() {
    for code in [build_get_code("^G(1)"), build_subtree_get_code("^G", 10)] {
        assert!(code.contains("$ListValid(val)"), "{code}");
        assert!(code.contains("val'=\"\""), "{code}");
    }
}
