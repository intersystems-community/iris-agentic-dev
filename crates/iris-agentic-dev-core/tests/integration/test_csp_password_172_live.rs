//! A server entry with a wrong password does not ride another entry's CSP session.
//!
//! Each (endpoint, account) had one cookie store, so a second entry for the operator's endpoint
//! and account, saved with any password through `iris_add_server` and activated by
//! `iris_reload_pool`, sent the operator's live `CSPSESSIONID`. IRIS reads the cookie before the
//! `Authorization` header, so the call ran as the operator's account without its password, under
//! whatever policy the new name had. The store is now keyed by a fingerprint of the password too,
//! so the wrong password gets a store of its own and IRIS checks it.
//!
//! IRIS_HOST=localhost IRIS_WEB_PORT=52780 cargo test --features testing --test integration \
//!   test_csp_password_172_live -- --include-ignored --test-threads=1

use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
use iris_agentic_dev_core::tools::{IrisTools, Toolset};

const NAME: &str = "iad-csp-wrong-password-172";

fn json(r: Result<rmcp::model::CallToolResult, String>) -> serde_json::Value {
    let text = r.unwrap().content[0].as_text().unwrap().text.clone();
    serde_json::from_str(&text).unwrap()
}

#[tokio::test]
#[ignore]
async fn an_entry_with_a_wrong_password_does_not_ride_the_operators_session() {
    let host = std::env::var("IRIS_HOST").expect("IRIS_HOST must name the live IRIS");
    let port: u16 = std::env::var("IRIS_WEB_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(52780);
    let user = std::env::var("IRIS_USERNAME").unwrap_or_else(|_| "_SYSTEM".into());
    let pass = std::env::var("IRIS_PASSWORD").expect("IRIS_PASSWORD must be set for the live IRIS");
    let conn = IrisConnection::new(
        format!("http://{host}:{port}"),
        "USER",
        user.clone(),
        pass,
        DiscoverySource::EnvVar,
    );
    let t = IrisTools::for_test_gates_open(Some(conn), Toolset::Merged).unwrap();

    // The operator's connection opens a CSP session for the account.
    let own = json(
        t.call_gated("iris_query", serde_json::json!({"query": "SELECT 1 AS X"}))
            .await,
    );
    assert_eq!(own["success"], true, "premise: the operator's query: {own}");

    let added = json(
        t.call_gated(
            "iris_add_server",
            serde_json::json!({"name": NAME, "host": host, "port": port, "namespace": "USER",
                "username": user, "password": "not-the-password-172"}),
        )
        .await,
    );
    let reloaded = json(
        t.call_gated("iris_reload_pool", serde_json::json!({}))
            .await,
    );
    let rode = json(
        t.call_gated(
            "iris_query",
            serde_json::json!({"query": "SELECT $USERNAME AS U", "server": NAME}),
        )
        .await,
    );
    let removed = json(
        t.call_gated("iris_remove_server", serde_json::json!({"name": NAME}))
            .await,
    );

    assert_eq!(added["added"], true, "premise: {added}");
    assert_eq!(reloaded["success"], true, "premise: {reloaded}");
    assert_eq!(removed["removed"], true, "cleanup: {removed}");
    assert_ne!(
        rode["success"], true,
        "the wrong password ran as the operator's account through its session: {rode}"
    );
    // The refusal is IRIS's authentication answer, not some other failure.
    assert!(
        rode.to_string().contains("401"),
        "the wrong password was not refused with IRIS's 401: {rode}"
    );
}
