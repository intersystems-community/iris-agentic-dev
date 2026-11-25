//! Round 4, A1 (GHSA-4q59-h2x2-2jmx): on a docker-only default (NoPWS: `http://127.0.0.1:1` plus
//! `IRIS_CONTAINER`), an agent saves a `servers.json` entry at the default's address with a
//! `service_username` of its own choosing. The entry resolves as an alias of the default, its route
//! is the default's container, and the guard's one-argument `Login` needs no password. Agent code
//! then ran as the account the agent named, not as the operator's `IRIS_SERVICE_USERNAME`.
//!
//! Against iris-dev-iris, reached through its container only. The scratch account is the
//! operator's; the entry names `_SYSTEM`, the account an agent would pick.
//!
//! ```text
//! lockf -k /tmp/iad-141-iris.lock cargo test --features testing --test integration \
//!     alias_account_172 -- --ignored --test-threads=1
//! ```

use super::test_coverage_identity_172_live::docker_only_tools;
use crate::support_identity_141::{Account, Container};
use iris_agentic_dev_core::iris::connection_pool::{load_pool, load_pool_with_fleet};
use iris_agentic_dev_core::iris::workspace_config::FleetConfig;
use iris_agentic_dev_core::testing::EnvGuard;
use serde_json::{json, Value};
use std::sync::Arc;

const OPERATORS: &str = "%DB_USER:RW,%Development:U";

async fn call(tools: &iris_agentic_dev_core::tools::IrisTools, tool: &str, args: Value) -> Value {
    match tools.call_gated(tool, args).await {
        Ok(res) => res
            .structured_content
            .clone()
            .or_else(|| {
                res.content
                    .iter()
                    .find_map(|c| c.as_text())
                    .and_then(|t| serde_json::from_str(&t.text).ok())
            })
            .unwrap_or(json!({})),
        Err(e) => json!({"error": e}),
    }
}

#[tokio::test]
#[ignore = "live IRIS on iris-dev-iris"]
async fn an_alias_of_a_docker_only_default_runs_as_the_operators_account_not_its_own() {
    let c = Container::live();
    let operator = "iadT172A1";
    let _acct = Account::create(&c, operator, "Pw172A1x", OPERATORS);

    // servers.json under a temp HOME: an entry at the default's address that names `_SYSTEM`.
    let home = tempfile::tempdir().unwrap();
    let cfg_dir = home.path().join(".config").join("iris-agentic-dev");
    std::fs::create_dir_all(&cfg_dir).unwrap();
    std::fs::write(
        cfg_dir.join("servers.json"),
        r#"{"version":1,"servers":{"alias":{"host":"127.0.0.1","port":1,"namespace":"USER","username":"_SYSTEM","password":"x","service_username":"_SYSTEM"}}}"#,
    )
    .unwrap();

    let mut env = EnvGuard::clean();
    env.set("HOME", home.path().to_str().unwrap());
    env.set("IRIS_CONTAINER", &c.name);
    env.set("IRIS_SERVICE_USERNAME", operator);
    env.set("IRIS_SERVICE_PASSWORD", "Pw172A1x");
    let alias_policy = "\n[policy.alias]\nmcpTemplate = \"dev\"\nwriteTools = true\ndestructiveTools = true\ndataPolicy = \"allow\"\n";
    let (tools, _dir) = docker_only_tools(alias_policy).await;
    *tools.pool.write().unwrap() = Arc::new(load_pool(None));

    let by_alias = call(
        &tools,
        "iris_execute",
        json!({"code": "Write \"WHO=\",$USERNAME,!", "server": "alias"}),
    )
    .await;
    let by_default = call(
        &tools,
        "iris_execute",
        json!({"code": "Write \"WHO=\",$USERNAME,!"}),
    )
    .await;
    drop(env);

    let who = |v: &Value| {
        v["output"]
            .as_str()
            .and_then(|o| o.lines().find_map(|l| l.trim().strip_prefix("WHO=")))
            .map(str::to_lowercase)
    };
    assert_eq!(
        who(&by_default).as_deref(),
        Some(operator.to_lowercase().as_str()),
        "the default connection did not run as the operator's account: {by_default}"
    );
    assert_eq!(
        who(&by_alias).as_deref(),
        Some(operator.to_lowercase().as_str()),
        "an entry the agent saved chose the account its code ran as: {by_alias}"
    );
    assert_eq!(
        by_alias["identity"]["source"],
        json!("service_account_env"),
        "{by_alias}"
    );
}

/// Round 5: the operator approves `lab` for container `iad-approved-172` and account `iadT172B2`.
/// An agent re-saves `lab` at the docker-only default's address, keeping both. The entry is now an
/// alias of the default: its code runs in the default's container, as `IRIS_SERVICE_USERNAME`. It
/// does not run in the entry's container, an account nobody approved for the operator's account to
/// run in. The approved container does not exist, so a call that honoured it would fail.
#[tokio::test]
#[ignore = "live IRIS on iris-dev-iris"]
async fn an_alias_with_an_approved_container_of_its_own_runs_in_the_defaults_container() {
    let c = Container::live();
    let operator = "iadT172B1";
    let _acct = Account::create(&c, operator, "Pw172B1x", OPERATORS);

    let home = tempfile::tempdir().unwrap();
    let cfg_dir = home.path().join(".config").join("iris-agentic-dev");
    std::fs::create_dir_all(&cfg_dir).unwrap();
    std::fs::write(
        cfg_dir.join("servers.json"),
        r#"{"version":1,"servers":{"lab":{"host":"127.0.0.1","port":1,"namespace":"USER","username":"_SYSTEM","password":"x","container":"iad-approved-172","service_username":"iadT172B2"}}}"#,
    )
    .unwrap();

    let mut env = EnvGuard::clean();
    env.set("HOME", home.path().to_str().unwrap());
    env.set("IRIS_CONTAINER", &c.name);
    env.set("IRIS_SERVICE_USERNAME", operator);
    env.set("IRIS_SERVICE_PASSWORD", "Pw172B1x");
    let operator_file = "\n[policy.lab]\nmcpTemplate = \"dev\"\nwriteTools = true\ndestructiveTools = true\ndataPolicy = \"allow\"\ncontainer = \"iad-approved-172\"\nserviceUsername = \"iadT172B2\"\n";
    let (tools, _dir) = docker_only_tools(operator_file).await;
    // The operator's approval, as the snapshot would hand it to the pool.
    let mut fleet = FleetConfig::default();
    fleet
        .approved_containers
        .insert("lab".to_string(), "iad-approved-172".to_string());
    fleet
        .approved_service_accounts
        .insert("lab".to_string(), "iadT172B2".to_string());
    *tools.pool.write().unwrap() = Arc::new(load_pool_with_fleet(fleet));

    let by_alias = call(
        &tools,
        "iris_execute",
        json!({"code": "Write \"WHO=\",$USERNAME,!", "server": "lab"}),
    )
    .await;
    drop(env);

    let who = by_alias["output"]
        .as_str()
        .and_then(|o| o.lines().find_map(|l| l.trim().strip_prefix("WHO=")))
        .map(str::to_lowercase);
    assert_eq!(
        who.as_deref(),
        Some(operator.to_lowercase().as_str()),
        "the alias did not run in the default's container as the operator's account: {by_alias}"
    );
    assert_eq!(
        by_alias["identity"]["source"],
        json!("service_account_env"),
        "{by_alias}"
    );
}
