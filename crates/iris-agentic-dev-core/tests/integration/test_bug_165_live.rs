//! #165 against a live IRIS: a connection whose version says `2026.2.0AI` and whose Atelier API
//! answers uses Atelier. The server is `iris-dev-iris`; only the version string is set by the test.
//!
//! `IRIS_HOST=localhost IRIS_WEB_PORT=52780 cargo test --features testing --test integration bug_165 -- --ignored --test-threads=1`

use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
use iris_agentic_dev_core::testing::LiveTarget;
use iris_agentic_dev_core::tools::IrisTools;
use serde_json::{json, Value};

const AI: &str = "IRIS for UNIX (Ubuntu Server LTS for ARM64 Containers) 2026.2.0AI (Build 162U)";

async fn call(tools: &IrisTools, tool: &str, args: Value) -> Value {
    let res = tools
        .call_gated(tool, args)
        .await
        .expect("the tool answers");
    res.structured_content
        .clone()
        .or_else(|| {
            res.content
                .iter()
                .find_map(|c| c.as_text())
                .and_then(|t| serde_json::from_str(&t.text).ok())
        })
        .expect("the tool answers with JSON")
}

#[tokio::test]
#[ignore]
async fn atelier_tools_work_on_an_ai_build_with_a_web_server() {
    let live = LiveTarget::from_env();
    live.assert_running();
    let mut conn = IrisConnection::new(
        format!("http://{}:{}", live.host, live.web_port),
        &live.namespace,
        &live.username,
        &live.password,
        DiscoverySource::ExplicitFlag,
    );
    conn.probe().await;
    conn.version = Some(AI.to_string());
    let tools = IrisTools::new(Some(conn)).unwrap();

    let name = "IadBug165.Probe.cls";
    let content = "Class IadBug165.Probe\n{\n\nParameter Marker = \"bug165\";\n\n}\n";
    let put = call(
        &tools,
        "iris_doc",
        json!({"mode": "put", "name": name, "content": content}),
    )
    .await;
    assert_eq!(put["success"], true, "{put}");
    let got = call(&tools, "iris_doc", json!({"mode": "get", "name": name})).await;
    assert!(got.to_string().contains("bug165"), "{got}");

    let scm = call(
        &tools,
        "iris_source_control",
        json!({"action": "status", "document": name}),
    )
    .await;
    assert!(!scm.to_string().contains("NOPWS"), "{scm}");

    let compiled = call(&tools, "iris_compile", json!({"target": name})).await;
    assert_eq!(compiled["success"], true, "{compiled}");
    assert!(!compiled.to_string().contains("docker_exec"), "{compiled}");

    let gone = call(&tools, "iris_doc", json!({"mode": "delete", "name": name})).await;
    assert_eq!(gone["success"], true, "{gone}");
}
