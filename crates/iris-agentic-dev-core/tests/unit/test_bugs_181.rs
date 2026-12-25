//! 1.8.1: #165, #257, #258, #259.

use iris_agentic_dev_core::iris::connection::{compile_failure, DiscoverySource, IrisConnection};
use iris_agentic_dev_core::policy::code_edit_gate::check_objectscript_code_edit;
use iris_agentic_dev_core::tools::derive_capabilities;
use iris_agentic_dev_core::tools::exec::{route_for_connection, RouteTarget};
use iris_agentic_dev_core::tools::info::modified_route;
use iris_agentic_dev_core::tools::nopws::atelier_unavailable;
use serde_json::json;

const AI: &str = "IRIS for UNIX (Ubuntu Server LTS for ARM64 Containers) 2026.2.0AI (Build 162U)";

#[test]
fn an_answering_atelier_api_is_available_whatever_the_version_says() {
    let mut c = IrisConnection::new(
        "http://localhost:8076",
        "USER",
        "_SYSTEM",
        "SYS",
        DiscoverySource::ExplicitFlag,
    );
    c.version = Some(AI.to_string());
    assert!(!atelier_unavailable(&c));
    let caps = derive_capabilities(Some(AI), false, None, None);
    assert_eq!(caps["atelier_rest"], true);
    assert_eq!(caps["private_web_server"], true);
    assert_eq!(caps["compile_path"], "atelier");
    // With no Atelier connection the version is still the only hint about the web server.
    assert_eq!(
        derive_capabilities(Some(AI), true, None, None)["private_web_server"],
        false
    );
}

#[test]
fn modified_route_uses_a_type_iris_accepts() {
    assert_eq!(modified_route(None), Ok("/modified/*".to_string()));
    assert_eq!(modified_route(Some("ALL")), Ok("/modified/*".to_string()));
    assert_eq!(modified_route(Some("cls")), Ok("/modified/CLS".to_string()));
    assert_eq!(modified_route(Some("MAC")), Ok("/modified/MAC".to_string()));
    assert!(modified_route(Some("../jobs")).is_err());
    assert!(modified_route(Some("0")).is_err());
}

#[test]
fn a_compile_error_with_no_result_log_is_a_failure() {
    let body = json!({
        "status": {"errors": [{"error": "ERROR #5475: Error compiling routine: X.1. #1010: Missing right parenthesis"}]},
        "console": [],
        "result": {"content": []}
    });
    let msg = compile_failure(&body).expect("status.errors means the compile failed");
    assert!(msg.contains("#1010"), "{msg}");
    let logged =
        json!({"status": {"errors": []}, "result": {"log": [{"type": "Error", "text": "boom"}]}});
    assert!(compile_failure(&logged).unwrap().contains("boom"));
    assert_eq!(
        compile_failure(&json!({"status": {"errors": []}, "result": {"content": []}})),
        None
    );
}

#[test]
fn a_system_global_refusal_does_not_send_the_agent_to_source_tools() {
    let v = check_objectscript_code_edit(r#"write $get(^%SYS("WebServer","Port")),!"#, "default")
        .expect("still refused");
    assert_eq!(v["error_code"], "CODE_EDIT_BLOCKED");
    let text = v.to_string();
    assert!(
        text.contains("system configuration or security global"),
        "{text}"
    );
    assert!(
        !text.contains("iris_doc") && !text.contains("code-storage"),
        "{text}"
    );

    let code = check_objectscript_code_edit("write ^oddDEF(1)", "default").expect("refused");
    assert!(code.to_string().contains("iris_doc"), "{code}");
}

/// #165: the version does not move execution off the Atelier API either.
#[test]
fn the_version_does_not_change_the_execution_route() {
    let mut c = IrisConnection::new(
        "http://localhost:8076",
        "USER",
        "_SYSTEM",
        "SYS",
        DiscoverySource::ExplicitFlag,
    );
    let unversioned = route_for_connection(&c, RouteTarget::DefaultOrEnv);
    c.version = Some(AI.to_string());
    assert_eq!(
        route_for_connection(&c, RouteTarget::DefaultOrEnv),
        unversioned
    );
}
