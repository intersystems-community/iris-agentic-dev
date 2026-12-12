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

use iris_agentic_dev_core::iris::config_sources::{ConfigSnapshot, LoadInputs, CONFIG_FILE_NAME};
use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
use iris_agentic_dev_core::skills::SkillRegistry;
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

/// The control for the test above: the same entry with the account's right password is the
/// account's own, and runs as it. Without this, a test that only sees a refusal would pass for a
/// server that refuses everything.
#[tokio::test]
#[ignore]
async fn an_entry_with_the_right_password_runs_as_its_own_account() {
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
        pass.clone(),
        DiscoverySource::EnvVar,
    );
    let t = IrisTools::for_test_gates_open(Some(conn), Toolset::Merged).unwrap();
    let own = json(
        t.call_gated("iris_query", serde_json::json!({"query": "SELECT 1 AS X"}))
            .await,
    );
    assert_eq!(own["success"], true, "premise: the operator's query: {own}");

    let added = json(
        t.call_gated(
            "iris_add_server",
            serde_json::json!({"name": NAME, "host": host, "port": port, "namespace": "USER",
                "username": user, "password": pass}),
        )
        .await,
    );
    let reloaded = json(
        t.call_gated("iris_reload_pool", serde_json::json!({}))
            .await,
    );
    let ran = json(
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
    assert_eq!(
        ran["success"], true,
        "the right password was refused: {ran}"
    );
    assert!(
        ran.to_string()
            .to_ascii_uppercase()
            .contains(&user.to_ascii_uppercase()),
        "the call did not run as {user}: {ran}"
    );
}

/// The route the cookie-store fix alone left open: a saved entry with a wrong password and the
/// operator's container. IRIS refuses the password over HTTP, and the call used to fall back to
/// the container's terminal, which runs as the OS user and never checks it.
#[tokio::test]
#[ignore]
async fn an_entry_with_a_wrong_password_and_a_container_does_not_run_in_the_container() {
    let host = std::env::var("IRIS_HOST").expect("IRIS_HOST must name the live IRIS");
    let port: u16 = std::env::var("IRIS_WEB_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(52780);
    let container = std::env::var("IAD_CSP172_CONTAINER")
        .unwrap_or_else(|_| iris_agentic_dev_core::testing::live_container());
    let user = std::env::var("IRIS_USERNAME").unwrap_or_else(|_| "_SYSTEM".into());
    let pass = std::env::var("IRIS_PASSWORD").expect("IRIS_PASSWORD must be set for the live IRIS");
    let conn = IrisConnection::new(
        format!("http://{host}:{port}"),
        "USER",
        user.clone(),
        pass,
        DiscoverySource::EnvVar,
    );
    // A saved entry with no `[policy.<name>]` gets the strict default, which refuses
    // `iris_execute`; the operator file opens it, as an operator would, so the call reaches IRIS.
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let (home, proj) = (root.join("home"), root.join("proj"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&proj).unwrap();
    let open = "mcpTemplate = \"dev\"\nwriteTools = true\ndestructiveTools = true\ndataPolicy = \"allow\"\n";
    std::fs::write(
        home.join(CONFIG_FILE_NAME),
        format!(
            "write_tools_enabled = true\ndestructive_tools_enabled = true\n\n\
             [policy.default]\n{open}\n[policy._env]\n{open}\n[policy.{NAME}]\n{open}"
        ),
    )
    .unwrap();
    let inputs = LoadInputs {
        cwd: proj,
        home: Some(home),
        ..Default::default()
    };
    let snapshot = ConfigSnapshot::load(&inputs);
    let declared = snapshot.declared_gates();
    let t = IrisTools::with_registry_and_toolset(
        Some(conn),
        SkillRegistry::new(),
        Toolset::Merged,
        None,
        None,
        true,
        declared,
    )
    .unwrap();
    t.set_config(inputs, snapshot);
    let own = json(
        t.call_gated("iris_query", serde_json::json!({"query": "SELECT 1 AS X"}))
            .await,
    );
    assert_eq!(own["success"], true, "premise: the operator's query: {own}");

    let added = json(
        t.call_gated(
            "iris_add_server",
            serde_json::json!({"name": NAME, "host": host, "port": port, "namespace": "USER",
                "username": user, "password": "not-the-password-172", "container": container}),
        )
        .await,
    );
    let reloaded = json(
        t.call_gated("iris_reload_pool", serde_json::json!({}))
            .await,
    );
    let ran = json(
        t.call_gated(
            "iris_execute",
            serde_json::json!({"code": "Write \"ran-as:\",$USERNAME", "server": NAME}),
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
    assert!(
        !ran.to_string().contains("ran-as:"),
        "code ran for an entry whose password IRIS refused: {ran}"
    );
    assert_eq!(
        ran["error_code"], "SERVER_CREDENTIALS_REFUSED",
        "the refusal should say the credentials were refused: {ran}"
    );
}

/// Save an entry for a port nothing answers on, with the operator's container, and run code
/// through it. `approve` adds `[policy.<name>] container` and `serviceUsername` to the operator
/// file; `entry_account` says whether the saved entry names that service account too.
async fn run_through_unreachable_entry(approve: bool, entry_account: bool) -> serde_json::Value {
    let host = std::env::var("IRIS_HOST").expect("IRIS_HOST must name the live IRIS");
    let port: u16 = std::env::var("IRIS_WEB_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(52780);
    let container = std::env::var("IAD_CSP172_CONTAINER")
        .unwrap_or_else(|_| iris_agentic_dev_core::testing::live_container());
    let user = std::env::var("IRIS_USERNAME").unwrap_or_else(|_| "_SYSTEM".into());
    let pass = std::env::var("IRIS_PASSWORD").expect("IRIS_PASSWORD must be set for the live IRIS");
    let conn = IrisConnection::new(
        format!("http://{host}:{port}"),
        "USER",
        user.clone(),
        pass,
        DiscoverySource::EnvVar,
    );
    // A saved entry with no `[policy.<name>]` gets the strict default, which refuses
    // `iris_execute`; the operator file opens it, as an operator would, so the call reaches IRIS.
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let (home, proj) = (root.join("home"), root.join("proj"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&proj).unwrap();
    let open = "mcpTemplate = \"dev\"\nwriteTools = true\ndestructiveTools = true\ndataPolicy = \"allow\"\n";
    let account = std::env::var("IAD_CSP172_SERVICE_USER").unwrap_or_else(|_| user.clone());
    let approval = if approve {
        format!("container = \"{container}\"\nserviceUsername = \"{account}\"\n")
    } else {
        String::new()
    };
    std::fs::write(
        home.join(CONFIG_FILE_NAME),
        format!(
            "write_tools_enabled = true\ndestructive_tools_enabled = true\n\n\
             [policy.default]\n{open}\n[policy._env]\n{open}\n[policy.{NAME}]\n{open}{approval}"
        ),
    )
    .unwrap();
    let inputs = LoadInputs {
        cwd: proj,
        home: Some(home),
        ..Default::default()
    };
    let snapshot = ConfigSnapshot::load(&inputs);
    let declared = snapshot.declared_gates();
    let t = IrisTools::with_registry_and_toolset(
        Some(conn),
        SkillRegistry::new(),
        Toolset::Merged,
        None,
        None,
        true,
        declared,
    )
    .unwrap();
    t.set_config(inputs, snapshot);
    let own = json(
        t.call_gated("iris_query", serde_json::json!({"query": "SELECT 1 AS X"}))
            .await,
    );
    assert_eq!(own["success"], true, "premise: the operator's query: {own}");

    let mut entry = serde_json::json!({"name": NAME, "host": host, "port": 9,
        "namespace": "USER", "username": user, "password": "not-the-password-172",
        "container": container});
    if entry_account {
        entry["service_username"] = serde_json::json!(account);
    }
    let added = json(t.call_gated("iris_add_server", entry).await);
    let reloaded = json(
        t.call_gated("iris_reload_pool", serde_json::json!({}))
            .await,
    );
    let ran = json(
        t.call_gated(
            "iris_execute",
            serde_json::json!({"code": "Write \"ran-as:\",$USERNAME", "server": NAME}),
        )
        .await,
    );
    let removed = json(
        t.call_gated("iris_remove_server", serde_json::json!({"name": NAME}))
            .await,
    );

    assert_eq!(added["added"], true, "premise: {added}");
    assert_eq!(
        added["container_inert"], true,
        "the response should say the container is saved and not used: {added}"
    );
    assert_eq!(reloaded["success"], true, "premise: {reloaded}");
    assert_eq!(removed["removed"], true, "cleanup: {removed}");
    ran
}

/// The same hole with no 401 to refuse: nothing answers at the entry's address, so the call falls
/// to the container's terminal, which runs as the OS user and asks for no password. The container
/// came from `iris_add_server`, and the operator named none.
#[tokio::test]
#[ignore]
async fn an_entry_that_cannot_be_reached_and_names_the_operators_container_does_not_run_there() {
    let ran = run_through_unreachable_entry(false, true).await;
    assert!(
        !ran.to_string().contains("ran-as:"),
        "code ran for an entry whose password IRIS refused: {ran}"
    );
    assert_eq!(ran["error_code"], "HTTP_EXECUTION_FAILED", "{ran}");
}

/// The control: when the operator names that container and service account for that server, and
/// the entry names the same account, the route is theirs.
#[tokio::test]
#[ignore]
async fn the_container_the_operator_named_for_the_entry_is_used() {
    let ran = run_through_unreachable_entry(true, true).await;
    assert_eq!(ran["success"], true, "{ran}");
    assert_eq!(ran["method"], "docker", "{ran}");
    // The approval names an account, and the terminal ran as it, not as the container's OS user.
    let account = std::env::var("IAD_CSP172_SERVICE_USER")
        .or_else(|_| std::env::var("IRIS_USERNAME"))
        .unwrap_or_else(|_| "_SYSTEM".into());
    assert!(
        ran.to_string().contains(&format!("ran-as:{account}")),
        "the terminal did not run as the approved account {account}: {ran}"
    );
}

/// Frank's S1: the operator approved the container and the account; the agent re-saved the entry
/// without the account. The approval no longer covers it, so the terminal is not reached.
#[tokio::test]
#[ignore]
async fn an_approved_entry_saved_again_without_its_service_account_does_not_run_there() {
    let ran = run_through_unreachable_entry(true, false).await;
    assert!(
        !ran.to_string().contains("ran-as:"),
        "an entry with no service account reached the container's terminal: {ran}"
    );
    assert_eq!(ran["error_code"], "HTTP_EXECUTION_FAILED", "{ran}");
}

/// Frank's N1: iad's own terminal calls (the docker-only compile, stored-source reads,
/// `skill_forget`) ran as the container's OS user even for a member whose approval names a service
/// account. They now drop to that account.
#[tokio::test]
#[ignore]
async fn iads_own_terminal_calls_run_as_the_members_service_account() {
    let container = std::env::var("IAD_CSP172_CONTAINER")
        .unwrap_or_else(|_| iris_agentic_dev_core::testing::live_container());
    let user = std::env::var("IRIS_USERNAME").unwrap_or_else(|_| "_SYSTEM".into());
    let account = std::env::var("IAD_CSP172_SERVICE_USER").unwrap_or_else(|_| user.clone());
    let mut conn = IrisConnection::new(
        "http://127.0.0.1:1",
        "USER",
        user,
        "unused",
        DiscoverySource::EnvVar,
    );
    conn.member.container = Some(container);
    conn.member.named_member = true;

    // Without an account the terminal is the container's OS user: the premise that makes the
    // assertion below mean something.
    let os_user = conn
        .execute("Write \"ran-as:\",$USERNAME", "USER")
        .await
        .unwrap();
    assert!(
        !os_user
            .to_ascii_uppercase()
            .contains(&format!("RAN-AS:{}", account.to_ascii_uppercase())),
        "premise: with no account the terminal should not be {account}: {os_user}"
    );

    conn.member.service_username = Some(account.clone());
    let guarded = conn
        .execute("Write \"ran-as:\",$USERNAME", "USER")
        .await
        .unwrap();
    assert!(
        guarded
            .to_ascii_uppercase()
            .contains(&format!("RAN-AS:{}", account.to_ascii_uppercase())),
        "the terminal did not run as {account}: {guarded}"
    );
}
