//! #221: on a `docker_only` connection with no service account, a call whose terminal session ended
//! before iad's first line ran is an error, whatever the instance's locale. A namespace that does
//! not exist ends the session that way in every locale.
//!
//! Runs against `IRIS_CONTAINER` (default `iris-dev-iris`). To cover `jpuw`, point it at a
//! container switched with `Do ##class(Config.NLS.Locales).Install("jpuw")` in `%SYS`. Run serial.

use iris_agentic_dev_core::testing::{live_container, require_iad_binary, McpSession};

fn docker_only_session() -> (McpSession, tempfile::TempDir) {
    let container = live_container();
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        dir.path().join(".iris-agentic-dev.toml"),
        "docker_only = true\nnamespace = \"USER\"\n",
    )
    .unwrap();
    let env: Vec<(String, String)> = [("IRIS_CONTAINER", container.as_str())]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let mcp = McpSession::start_in(Some(dir.path()), &env);
    (mcp, dir)
}

/// The tool's own JSON: `structuredContent` when present, else the first text block parsed.
fn body(answer: &serde_json::Value) -> serde_json::Value {
    let result = answer
        .get("result")
        .unwrap_or_else(|| panic!("no result in {answer}"));
    if let Some(sc) = result.get("structuredContent") {
        return sc.clone();
    }
    let text = result
        .pointer("/content/0/text")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_else(|| panic!("no content in {answer}"));
    serde_json::from_str(text).unwrap_or_else(|e| panic!("content was not JSON ({e}): {text}"))
}

#[test]
#[ignore]
fn a_namespace_that_does_not_exist_is_an_error() {
    let Some(_bin) = require_iad_binary() else {
        return;
    };
    let (mut mcp, _dir) = docker_only_session();
    let answer = mcp.call(
        "iris_execute",
        &serde_json::json!({"code": "Write \"Iad221:ran\",!", "namespace": "IAD221NOSUCHNS"}),
    );
    let b = body(&answer);
    assert_eq!(b["success"], false, "the code did not run: {b}");
    assert_eq!(b["error_code"], "EXECUTION_FAILED", "{b}");
    assert!(
        b["error"].as_str().unwrap_or("").contains("did not run"),
        "{b}"
    );
    assert!(!b.to_string().contains("Iad221:ran"), "{b}");
}
