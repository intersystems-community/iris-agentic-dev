//! #140: a route that fails must not throw away what the others returned, and routines report
//! the MAC/INT/INC type a caller filtered by instead of Atelier's `RTN`. The route mapping
//! itself is pinned in `test_docnames_130`.

use iris_agentic_dev_core::tools::doc::{doc_category, merge_docnames};
use serde_json::json;

#[test]
fn routines_report_their_type_not_rtn() {
    assert_eq!(doc_category("Foo.mac", "RTN"), "MAC");
    assert_eq!(doc_category("%occStatus.inc", "RTN"), "INC");
    assert_eq!(doc_category("Foo.1.int", "RTN"), "INT");
    assert_eq!(doc_category("My.Class.cls", "CLS"), "CLS");
}

#[test]
fn a_failed_route_keeps_the_others_and_is_named_in_warnings() {
    let (docs, warnings) = merge_docnames(vec![
        ("CLS", Ok(vec![json!({"name": "A.cls", "cat": "CLS"})])),
        ("RTN/MAC", Err("HTTP 403 Forbidden".to_string())),
    ]);
    assert_eq!(docs.len(), 1, "the CLS results must survive the failure");
    assert_eq!(warnings.len(), 1);
    assert!(
        warnings[0].contains("RTN/MAC") && warnings[0].contains("HTTP 403"),
        "the warning must name the route and the status: {warnings:?}"
    );
}

#[test]
fn no_failures_means_no_warnings() {
    let (docs, warnings) = merge_docnames(vec![
        ("CLS", Ok(vec![json!({"name": "A.cls"})])),
        ("RTN/MAC", Ok(vec![json!({"name": "B.mac"})])),
    ]);
    assert_eq!(docs.len(), 2);
    assert!(warnings.is_empty());
}
