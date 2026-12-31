//! 1.8.1 against a live IRIS: #190, #257, #258.
//!
//! `IRIS_HOST=localhost IRIS_WEB_PORT=52780 cargo test --features testing --test integration bugs_181 -- --ignored --test-threads=1`

use std::sync::Arc;

use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
use iris_agentic_dev_core::iris::csp_session::CspSessionStore;
use iris_agentic_dev_core::iris::http::{client_with_store, ClientKind};

fn conn() -> Option<IrisConnection> {
    let host = std::env::var("IRIS_HOST").ok().filter(|h| !h.is_empty())?;
    let port = std::env::var("IRIS_WEB_PORT").unwrap_or_else(|_| "52780".to_string());
    let user = std::env::var("IRIS_USERNAME").unwrap_or_else(|_| "_SYSTEM".to_string());
    let password = std::env::var("IRIS_PASSWORD").unwrap_or_else(|_| "SYS".to_string());
    Some(IrisConnection::new(
        format!("http://{host}:{port}"),
        "USER",
        user,
        password,
        DiscoverySource::EnvVar,
    ))
}

/// #190: a batch or search request keeps the CSP session IRIS gives it, so the next one reuses it.
#[tokio::test]
#[ignore]
async fn batch_and_search_clients_keep_their_csp_session() {
    let Some(conn) = conn() else { return };
    for kind in [ClientKind::Batch, ClientKind::Search] {
        let store = Arc::new(CspSessionStore::new());
        let client = client_with_store(&conn.tls, kind, store.clone()).unwrap();
        let url = conn.atelier_url("/");
        let mut sessions = std::collections::BTreeSet::new();
        for _ in 0..3 {
            let resp = client
                .get(&url)
                .basic_auth(&conn.username, Some(&conn.password))
                .send()
                .await
                .unwrap();
            assert!(resp.status().is_success(), "{}", resp.status());
            sessions.extend(
                resp.headers()
                    .get_all(reqwest::header::SET_COOKIE)
                    .iter()
                    .filter_map(|v| v.to_str().ok())
                    .filter(|s| s.starts_with("CSPSESSIONID"))
                    .filter_map(|s| s.split(';').next().map(str::to_string)),
            );
        }
        assert_eq!(sessions.len(), 1, "{kind:?} opened a session per request");
        let logout = client_with_store(&conn.tls, ClientKind::Logout, store.clone()).unwrap();
        for u in store.logout_urls() {
            let _ = logout.get(u).send().await;
        }
    }
}

/// Run one tool through the built binary, which reads the same `IRIS_*` variables.
fn tool(name: &str, args: &str) -> Option<serde_json::Value> {
    let c = conn()?;
    let port = c.base_url.rsplit(':').next()?.to_string();
    let bin = iris_agentic_dev_core::testing::require_iad_binary()?;
    let out = iris_agentic_dev_core::testing::clean_command(&bin)
        .env("IRIS_HOST", std::env::var("IRIS_HOST").ok()?)
        .env("IRIS_WEB_PORT", port)
        .env("IRIS_USERNAME", &c.username)
        .env("IRIS_PASSWORD", &c.password)
        .args(["tool", name, "-a", args])
        .output()
        .expect("the binary runs");
    Some(serde_json::from_slice(&out.stdout).expect("the tool prints JSON"))
}

#[test]
#[ignore]
fn a_syntax_error_in_executed_code_is_a_compile_failure() {
    let Some(v) = tool("iris_execute", r#"{"code":"set x=1 set y=("}"#) else {
        return;
    };
    assert_eq!(v["error_code"], "COMPILE_FAILED", "{v}");
    // The number only: a Japanese instance writes "エラー #5475".
    assert!(v["error"].as_str().unwrap().contains("#5475"), "{v}");
}

/// Puts its own class first: an instance with none in `USER` lists no database at all.
#[tokio::test]
#[ignore]
async fn what_modified_lists_user_documents() {
    let Some(conn) = conn() else { return };
    let doc = "IadLive181.Modified.cls";
    let url = conn.atelier_url(&format!("/v1/USER/doc/{doc}"));
    let http = client_with_store(
        &conn.tls,
        ClientKind::Batch,
        Arc::new(CspSessionStore::new()),
    )
    .unwrap();
    let put = http
        .put(&url)
        .basic_auth(&conn.username, Some(&conn.password))
        .json(
            &serde_json::json!({"enc": false, "content": ["Class IadLive181.Modified", "{", "}"]}),
        )
        .send()
        .await
        .unwrap();
    assert!(put.status().is_success(), "{}", put.status());
    let out = tool("iris_info", r#"{"what":"modified","doc_type":"CLS"}"#);
    // Deleted before any assert, so a failure leaves nothing behind.
    let _ = http
        .delete(&url)
        .basic_auth(&conn.username, Some(&conn.password))
        .send()
        .await;
    let Some(v) = out else { return };
    assert_eq!(v["success"], true, "{v}");
    let dbs = v["result"]["content"].as_array().expect("databases");
    assert!(
        dbs.iter().all(|d| d["dbsys"] != true),
        "a system database is listed"
    );
    assert!(
        dbs.iter()
            .filter_map(|d| d["docs"].as_array())
            .flatten()
            .any(|d| d["name"] == doc),
        "{doc} is not listed"
    );
    assert!(v["system_databases_omitted"].as_u64().unwrap() > 0);
}
