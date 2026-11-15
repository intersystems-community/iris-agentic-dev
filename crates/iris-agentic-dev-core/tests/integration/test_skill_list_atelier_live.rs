//! `skill_list` reads the synthesized skills in `^SKILLS` over Atelier, so it finds them with no
//! docker container. It used to read them through a docker terminal only, and CI (IRIS 2025.3)
//! reported `synthesized.searched=false` although the test had just written the entry.
//!
//! Run: IRIS_HOST=localhost IRIS_WEB_PORT=52780 \
//!   cargo test --features testing --test integration test_skill_list_atelier_live -- --test-threads=1 --include-ignored

use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
use iris_agentic_dev_core::testing::EnvGuard;
use iris_agentic_dev_core::tools::{IrisTools, Toolset};

fn tools() -> IrisTools {
    let host = std::env::var("IRIS_HOST").expect("IRIS_HOST must name the live IRIS for this test");
    let port = std::env::var("IRIS_WEB_PORT").unwrap_or_else(|_| "52780".to_string());
    let user = std::env::var("IRIS_USERNAME").unwrap_or_else(|_| "_SYSTEM".to_string());
    let pass = std::env::var("IRIS_PASSWORD").unwrap_or_else(|_| "SYS".to_string());
    let conn = IrisConnection::new(
        format!("http://{host}:{port}"),
        "USER",
        user,
        pass,
        DiscoverySource::EnvVar,
    );
    IrisTools::for_test_gates_open(Some(conn), Toolset::Merged).unwrap()
}

fn json(r: Result<rmcp::model::CallToolResult, String>) -> serde_json::Value {
    let text = r.unwrap().content[0].as_text().unwrap().text.clone();
    serde_json::from_str(&text).unwrap()
}

#[tokio::test]
#[ignore]
async fn skill_list_finds_a_synthesized_skill_without_docker() {
    let _env = EnvGuard::without("IRIS_CONTAINER");
    let t = tools();
    let name = "iad-atelier-synth-test";
    let set = json(
        t.call_gated(
            "iris_global",
            serde_json::json!({"action": "set", "global_name": "^SKILLS", "subscripts": [name],
                "value": "atelier synthesized skill|body text|0|2026-01-01T00:00:00Z",
                "namespace": "USER"}),
        )
        .await,
    );
    let list = json(t.call_gated("skill_list", serde_json::json!({})).await);
    let described = json(
        t.call_gated("skill_describe", serde_json::json!({"name": name}))
            .await,
    );
    let kill = json(
        t.call_gated(
            "iris_global",
            serde_json::json!({"action": "kill", "global_name": "^SKILLS", "subscripts": [name],
                "namespace": "USER"}),
        )
        .await,
    );
    // Clean up before asserting, so a failing run leaves nothing in ^SKILLS.
    assert_eq!(set["success"], true, "seeding ^SKILLS: {set}");
    assert_eq!(kill["success"], true, "cleanup ^SKILLS: {kill}");
    assert_eq!(list["sources"]["synthesized"]["searched"], true, "{list}");
    let found = list["skills"]
        .as_array()
        .expect("skills array")
        .iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("{name} not in skill_list: {list}"));
    assert_eq!(found["source"], "synthesized");
    assert_eq!(found["description"], "atelier synthesized skill");
    assert_eq!(described["success"], true, "{described}");
    assert_eq!(described["skill"]["body"], "body text", "{described}");
}

fn host() -> String {
    std::env::var("IRIS_HOST").expect("IRIS_HOST must name the live IRIS for this test")
}

fn web_port() -> String {
    std::env::var("IRIS_WEB_PORT").unwrap_or_else(|_| "52780".to_string())
}

/// `skill_list` through a connection at `url` that reaches the live container by docker.
fn tools_at(url: String, user: &str, pass: &str) -> IrisTools {
    let mut conn = IrisConnection::new(url, "USER", user, pass, DiscoverySource::EnvVar);
    conn.member.container = Some(iris_agentic_dev_core::testing::live_container());
    IrisTools::for_test_gates_open(Some(conn), Toolset::Merged).unwrap()
}

async fn seed(t: &IrisTools, name: &str, value: &str) -> serde_json::Value {
    json(
        t.call_gated(
            "iris_global",
            serde_json::json!({"action": "set", "global_name": "^SKILLS", "subscripts": [name],
                "value": value, "namespace": "USER"}),
        )
        .await,
    )
}

async fn unseed(t: &IrisTools, name: &str) -> serde_json::Value {
    json(
        t.call_gated(
            "iris_global",
            serde_json::json!({"action": "kill", "global_name": "^SKILLS", "subscripts": [name],
                "namespace": "USER"}),
        )
        .await,
    )
}

/// A server with no web server: nothing answers on the web port, so `skill_list` reads `^SKILLS`
/// through the docker terminal and finds the entry there.
#[tokio::test]
#[ignore]
async fn skill_list_falls_back_to_the_terminal_when_nothing_answers_on_the_web_port() {
    let t = tools();
    let name = "iad-terminal-fallback-test";
    let set = seed(&t, name, "fallback synthesized|fbody|0|t").await;
    let dead = tools_at(format!("http://{}:9", host()), "_SYSTEM", "SYS");
    let list = json(dead.call_gated("skill_list", serde_json::json!({})).await);
    let kill = unseed(&t, name).await;

    assert_eq!(set["success"], true, "{set}");
    assert_eq!(kill["success"], true, "{kill}");
    assert_eq!(list["sources"]["synthesized"]["searched"], true, "{list}");
    let found = list["skills"]
        .as_array()
        .expect("skills array")
        .iter()
        .find(|s| s["name"] == name)
        .unwrap_or_else(|| panic!("{name} not found through the terminal: {list}"));
    assert_eq!(found["description"], "fallback synthesized");
}

/// Atelier answered and refused the read (here: an account IRIS does not have; a wrong password
/// for `_SYSTEM` is not one, because the process's CSP session for `_SYSTEM` still answers). That
/// is not a server without a web server, so `skill_list` does not read `^SKILLS` another way: it
/// says the source was not searched, and why.
#[tokio::test]
#[ignore]
async fn skill_list_does_not_go_around_a_refused_atelier_read() {
    let t = tools();
    let name = "iad-refused-read-test";
    let set = seed(&t, name, "refused synthesized|rbody|0|t").await;
    let refused = tools_at(
        format!("http://{}:{}", host(), web_port()),
        "iadNoSuchUser171",
        "not-a-password",
    );
    let list = json(
        refused
            .call_gated("skill_list", serde_json::json!({}))
            .await,
    );
    let kill = unseed(&t, name).await;

    assert_eq!(set["success"], true, "{set}");
    assert_eq!(kill["success"], true, "{kill}");
    assert_eq!(list["sources"]["synthesized"]["searched"], false, "{list}");
    let note = list["sources"]["synthesized"]["note"]
        .as_str()
        .unwrap_or("");
    assert!(note.contains("authentication failed"), "{list}");
    assert!(
        !list["skills"]
            .as_array()
            .is_some_and(|a| a.iter().any(|s| s["name"] == name)),
        "read ^SKILLS around the refusal: {list}"
    );
}

/// The terminal fallback, for a server with no web server, finds the same entry through docker.
#[tokio::test]
#[ignore]
async fn the_terminal_fallback_reads_skills_through_docker() {
    let container = iris_agentic_dev_core::testing::live_container();
    let t = tools();
    let name = "iad-terminal-synth-test";
    let set = json(
        t.call_gated(
            "iris_global",
            serde_json::json!({"action": "set", "global_name": "^SKILLS", "subscripts": [name],
                "value": "terminal synthesized|tbody|0|t", "namespace": "USER"}),
        )
        .await,
    );
    let mut conn = IrisConnection::new(
        format!(
            "http://{}:{}",
            std::env::var("IRIS_HOST").unwrap(),
            std::env::var("IRIS_WEB_PORT").unwrap_or_else(|_| "52780".to_string())
        ),
        "USER",
        "_SYSTEM",
        "SYS",
        DiscoverySource::EnvVar,
    );
    conn.member.container = Some(container);
    let out = conn
        .execute(
            iris_agentic_dev_core::tools::skills_tools::synthesized_skills_terminal_code(),
            "USER",
        )
        .await;
    let kill = json(
        t.call_gated(
            "iris_global",
            serde_json::json!({"action": "kill", "global_name": "^SKILLS", "subscripts": [name],
                "namespace": "USER"}),
        )
        .await,
    );
    assert_eq!(set["success"], true, "{set}");
    assert_eq!(kill["success"], true, "{kill}");
    let out = out.expect("docker terminal run");
    let entries =
        iris_agentic_dev_core::tools::skills_tools::skill_entries_from_terminal_output(&out)
            .unwrap_or_else(|| panic!("no JSON array in the terminal output: {out}"));
    let found = entries
        .iter()
        .find(|e| e["name"] == name)
        .unwrap_or_else(|| panic!("{name} missing: {out}"));
    assert_eq!(found["description"], "terminal synthesized");
    assert_eq!(found["body"], "tbody");
}
