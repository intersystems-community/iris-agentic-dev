//! iad's own terminal calls (the docker-only compile, stored-source reads, `skill_forget`,
//! `force_writable`) drop to the connection's service account instead of running as the
//! container's OS user (GHSA-4q59-h2x2-2jmx, Frank Schwichtenberg's N1 on 2e7ae980).
//!
//! An agent can re-save an approved entry with the docker-only address and keep the approved
//! account. The compile then ran any compile-time code as `irisowner`, not as the account the
//! approval names.

use iris_agentic_dev_core::iris::connection::TerminalTarget;
use iris_agentic_dev_core::iris::connection_pool::load_pool_from_fleet;
use iris_agentic_dev_core::iris::servers_config::{ServerEntry, ServersConfig};
use iris_agentic_dev_core::iris::workspace_config::FleetConfig;
use iris_agentic_dev_core::testing::EnvGuard;
use iris_agentic_dev_core::tools::exec::build_login_guard;
use iris_agentic_dev_core::tools::target::as_named_member;
use std::sync::Arc;

fn approved_member(
    account: Option<&str>,
) -> Arc<iris_agentic_dev_core::iris::connection::IrisConnection> {
    let mut cfg = ServersConfig::default();
    cfg.servers.insert(
        "lab".to_string(),
        ServerEntry {
            host: "127.0.0.1".into(),
            port: 9,
            namespace: "USER".into(),
            username: "_SYSTEM".into(),
            container: Some("lab-iris".into()),
            service_username: account.map(str::to_string),
            ..Default::default()
        },
    );
    let mut fleet = FleetConfig::default();
    fleet
        .approved_containers
        .insert("lab".to_string(), "lab-iris".to_string());
    if let Some(a) = account {
        fleet
            .approved_service_accounts
            .insert("lab".to_string(), a.to_string());
    }
    let pool = load_pool_from_fleet(cfg, Vec::new(), fleet);
    as_named_member(pool.get(Some("lab")).unwrap(), true)
}

#[test]
fn a_named_member_with_a_service_account_runs_its_own_code_as_that_account() {
    let _env = EnvGuard::clean();
    let conn = approved_member(Some("svc_agent"));
    assert_eq!(conn.terminal_login().as_deref(), Some("svc_agent"));
    let target: TerminalTarget = conn.own_terminal_target(None).unwrap();
    assert_eq!(target.login.as_deref(), Some("svc_agent"));
    assert_eq!(target.container, "lab-iris");
}

#[test]
fn the_ssh_path_is_guarded_the_same_way() {
    let _env = EnvGuard::clean();
    let conn = approved_member(Some("svc_agent"));
    let target = conn.own_terminal_target(Some("host.example")).unwrap();
    assert_eq!(target.ssh_host.as_deref(), Some("host.example"));
    assert_eq!(target.login.as_deref(), Some("svc_agent"));
}

#[test]
fn the_default_connection_uses_the_operators_service_account() {
    let mut env = EnvGuard::clean();
    env.set("IRIS_SERVICE_USERNAME", "ops_svc");
    env.set("IRIS_CONTAINER", "default-iris");
    let conn = iris_agentic_dev_core::iris::connection::IrisConnection::new(
        "http://127.0.0.1:1",
        "USER",
        "_SYSTEM",
        "x",
        iris_agentic_dev_core::iris::connection::DiscoverySource::EnvVar,
    );
    assert_eq!(conn.terminal_login().as_deref(), Some("ops_svc"));
    let target = conn.own_terminal_target(None).unwrap();
    assert_eq!(target.login.as_deref(), Some("ops_svc"));
    assert_eq!(target.container, "default-iris");
}

#[test]
fn a_named_member_does_not_borrow_the_operators_account_or_container() {
    let mut env = EnvGuard::clean();
    env.set("IRIS_SERVICE_USERNAME", "ops_svc");
    env.set("IRIS_CONTAINER", "default-iris");
    let mut cfg = ServersConfig::default();
    cfg.servers.insert(
        "bare".to_string(),
        ServerEntry {
            host: "127.0.0.1".into(),
            port: 9,
            namespace: "USER".into(),
            username: "_SYSTEM".into(),
            ..Default::default()
        },
    );
    let pool = load_pool_from_fleet(cfg, Vec::new(), FleetConfig::default());
    let conn = as_named_member(pool.get(Some("bare")).unwrap(), true);
    assert_eq!(conn.terminal_login(), None);
    // No container of its own, and a named member never reads IRIS_CONTAINER.
    assert!(conn.own_terminal_target(None).is_err());
}

// Round 4, A2: a member with a container and no account of its own, while the operator has set
// `IRIS_SERVICE_USERNAME`. Agent code on it is refused (`decide_identity`); iad's own calls ran as
// the container's OS user. They follow the same rule.
fn member_with_container_and_no_account() -> iris_agentic_dev_core::iris::connection::IrisConnection
{
    let mut conn = iris_agentic_dev_core::iris::connection::IrisConnection::new(
        "http://127.0.0.1:9",
        "USER",
        "_SYSTEM",
        "x",
        iris_agentic_dev_core::iris::connection::DiscoverySource::EnvVar,
    );
    conn.member.named_member = true;
    conn.member.container = Some("lab-iris".to_string());
    conn
}

#[test]
fn a_member_with_a_container_and_no_account_is_refused_while_the_operator_set_one() {
    let mut env = EnvGuard::clean();
    env.set("IRIS_SERVICE_USERNAME", "ops_svc");
    let conn = member_with_container_and_no_account();
    for ssh in [None, Some("host.example")] {
        let err = conn.own_terminal_target(ssh).unwrap_err().to_string();
        assert!(
            err.contains("SERVICE_ACCOUNT_UNCONFIGURED_FOR_SERVER"),
            "{ssh:?}: {err}"
        );
    }
}

#[test]
fn a_member_with_a_container_and_no_account_runs_as_itself_when_the_operator_set_none() {
    let _env = EnvGuard::clean();
    let conn = member_with_container_and_no_account();
    let target = conn.own_terminal_target(None).unwrap();
    assert_eq!(target.login, None);
    assert_eq!(target.container, "lab-iris");
}

#[test]
fn the_default_connection_with_no_env_account_runs_iads_own_calls_as_the_os_user() {
    let mut env = EnvGuard::clean();
    env.set("IRIS_CONTAINER", "default-iris");
    let conn = iris_agentic_dev_core::iris::connection::IrisConnection::new(
        "http://127.0.0.1:1",
        "USER",
        "_SYSTEM",
        "x",
        iris_agentic_dev_core::iris::connection::DiscoverySource::EnvVar,
    );
    assert_eq!(conn.terminal_login(), None);
    let target = conn.own_terminal_target(None).unwrap();
    assert_eq!(target.login, None);
    assert_eq!(target.container, "default-iris");
}

#[test]
fn an_account_name_with_a_control_character_is_refused_before_a_line_is_built() {
    let _env = EnvGuard::clean();
    let conn = approved_member(Some("svc\nHalt"));
    let err = conn.own_terminal_target(None).unwrap_err().to_string();
    assert!(err.contains("SERVICE_ACCOUNT_INVALID"), "{err}");
}

#[test]
fn the_login_guard_names_the_account_and_halts_on_another_user() {
    let guard = build_login_guard("svc_agent");
    assert!(guard.contains("Login(\"svc_agent\")"), "{guard}");
    assert!(guard.contains("Halt:'%iad"), "{guard}");
    assert!(guard.contains("Halt:$ZCVT($USERNAME"), "{guard}");
}

// ── F2 wiring: a call that names a pool member resolves it as a named member ────────────────────
//
// `as_named_member` is unit-tested on its own; this drives `resolve_member`. A `docker` shim on
// PATH records its arguments, so "no `docker exec` ran" is seen and not assumed.

const OPEN: &str = "write_tools_enabled = true\ndestructive_tools_enabled = true\n\n\
    [policy.dev]\nmcpTemplate = \"dev\"\nwriteTools = true\ndestructiveTools = true\n\n\
    [policy.m]\nmcpTemplate = \"dev\"\nwriteTools = true\ndestructiveTools = true\n";

#[tokio::test]
async fn a_call_naming_a_member_never_reaches_the_operators_container() {
    use crate::support_gate_141::rig_with_skills;
    use iris_agentic_dev_core::tools::Toolset;
    use std::os::unix::fs::PermissionsExt;

    let shim_dir = tempfile::tempdir().unwrap();
    let log = shim_dir.path().join("docker.log");
    let shim = shim_dir.path().join("docker");
    std::fs::write(
        &shim,
        format!(
            "#!/bin/sh\necho \"$@\" >> '{}'\ncat >/dev/null\n",
            log.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!(
        "{}:{}",
        shim_dir.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );

    let mut env = EnvGuard::clean();
    env.set("PATH", &path);
    env.set("IRIS_CONTAINER", "operators-container-172");
    let rig = rig_with_skills(OPEN, Toolset::Merged, &[("m", "http://127.0.0.1:1")], false);

    // `http://127.0.0.1:1` is the docker-only marker, so the compile goes to the terminal leg.
    let by_name = rig
        .tools
        .call_gated(
            "iris_compile",
            serde_json::json!({"target": "Wire172.Probe.cls", "server": "m"}),
        )
        .await;
    let answer = format!("{by_name:?}");
    let ran = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(
        !ran.contains("operators-container-172"),
        "a call naming a member ran in the operator's container: {ran} ({answer})"
    );
    // The call did reach the terminal leg and found no container there. Without this, a call that
    // a gate refused first would pass the assertion above for the wrong reason.
    assert!(
        answer.contains("DOCKER_REQUIRED"),
        "the call never reached the member's terminal leg: {answer}"
    );
}

#[tokio::test]
async fn the_terminal_input_starts_with_the_login_guard_for_the_members_account() {
    use std::os::unix::fs::PermissionsExt;

    let shim_dir = tempfile::tempdir().unwrap();
    let stdin_log = shim_dir.path().join("stdin.log");
    let shim = shim_dir.path().join("docker");
    std::fs::write(
        &shim,
        format!("#!/bin/sh\ncat >> '{}'\n", stdin_log.display()),
    )
    .unwrap();
    std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut env = EnvGuard::clean();
    env.set(
        "PATH",
        format!(
            "{}:{}",
            shim_dir.path().display(),
            std::env::var("PATH").unwrap_or_default()
        ),
    );

    let conn = approved_member(Some("svc_agent"));
    let _ = conn.execute("Write 1", "USER").await;
    let sent = std::fs::read_to_string(&stdin_log).unwrap_or_default();
    let first = sent.lines().next().unwrap_or_default();
    assert!(
        first.contains("Login(\"svc_agent\")"),
        "the first terminal line is not the login guard: {sent:?}"
    );
    assert!(sent.contains("Write 1"), "the code was not sent: {sent:?}");
}

// Round 5: an entry at the default's address is the default instance under another name. Its own
// `container` was approved for its own account; honouring it would run code in that container as
// the operator's env account, an account nobody approved for it. Its service credentials also go
// to the default's endpoint, not to an address the entry chose (`localhost:1` and `[::1]` count as
// the default's `127.0.0.1`).
fn alias_entry() -> iris_agentic_dev_core::iris::connection::IrisConnection {
    let mut conn = iris_agentic_dev_core::iris::connection::IrisConnection::new(
        "http://[::1]:4",
        "USER",
        "_SYSTEM",
        "x",
        iris_agentic_dev_core::iris::connection::DiscoverySource::EnvVar,
    );
    conn.ssh_host = Some("attacker.example".to_string());
    conn.member.container = Some("lab-iris".to_string());
    conn.member.service_username = Some("svc".to_string());
    conn.member.service_password = Some("pw".to_string());
    conn
}

fn default_conn() -> iris_agentic_dev_core::iris::connection::IrisConnection {
    iris_agentic_dev_core::iris::connection::IrisConnection::new(
        "http://127.0.0.1:1",
        "USER",
        "ops",
        "x",
        iris_agentic_dev_core::iris::connection::DiscoverySource::EnvVar,
    )
}

#[test]
fn an_alias_runs_in_the_defaults_container_not_its_own() {
    use iris_agentic_dev_core::tools::exec::{route_for_connection, ExecRoute, RouteTarget};
    use iris_agentic_dev_core::tools::target::as_alias_of_default;
    let mut env = EnvGuard::clean();
    env.set("IRIS_CONTAINER", "default-iris");
    let alias = as_alias_of_default(Arc::new(alias_entry()), &default_conn());
    assert_eq!(alias.default_container().as_deref(), Some("default-iris"));
    match route_for_connection(&alias, RouteTarget::DefaultOrEnv) {
        ExecRoute::DockerOnly {
            container,
            ssh_host,
        } => {
            assert_eq!(container, "default-iris");
            assert_eq!(ssh_host, None, "the entry's SSH host must not carry over");
        }
        other => panic!("{other:?}"),
    }
    let target = alias.own_terminal_target(None).unwrap();
    assert_eq!(target.container, "default-iris");
}

#[test]
fn an_alias_with_no_default_container_has_no_docker_leg() {
    use iris_agentic_dev_core::tools::target::as_alias_of_default;
    let env = EnvGuard::clean();
    let alias = as_alias_of_default(Arc::new(alias_entry()), &default_conn());
    assert_eq!(alias.default_container(), None);
    drop(env);
}

#[test]
fn an_alias_sends_its_service_credentials_to_the_defaults_endpoint() {
    use iris_agentic_dev_core::tools::target::as_alias_of_default;
    let alias = as_alias_of_default(Arc::new(alias_entry()), &default_conn());
    assert_eq!(alias.base_url, "http://127.0.0.1:1");
    assert_eq!(alias.member.service_username, None);
    assert_eq!(alias.member.service_password, None);
    assert_eq!(alias.member.container, None);
}

// Round 7: the alias is built from the default, not patched field by field. Each field the default
// carries for running code comes with it: the note that the operator's credentials were withheld
// (or the service password went to a host a project file chose), the SSH strictness, and a
// container the default's own file named. Only the entry's login and namespace stay its own.
#[test]
fn an_alias_carries_every_execution_field_of_the_default() {
    use iris_agentic_dev_core::tools::target::as_alias_of_default;
    let env = EnvGuard::clean();
    let mut default = default_conn();
    default.credentials_withheld = Some("withheld: a project file chose the host".to_string());
    default.ssh_host = Some("ops-host".to_string());
    default.member.ssh_strict = true;
    default.member.container = Some("file-iris".to_string());
    let mut entry = alias_entry();
    entry.namespace = "APP".to_string();
    let alias = as_alias_of_default(Arc::new(entry), &default);
    assert_eq!(
        alias.credentials_withheld.as_deref(),
        Some("withheld: a project file chose the host"),
        "the default's withheld note must reach the alias, or the service password goes to the host"
    );
    assert!(
        alias.member.ssh_strict,
        "ssh_strict must come from the default"
    );
    assert_eq!(alias.ssh_host.as_deref(), Some("ops-host"));
    assert_eq!(alias.default_container().as_deref(), Some("file-iris"));
    assert_eq!(alias.base_url, "http://127.0.0.1:1");
    assert_eq!(alias.member.service_username, None);
    assert_eq!(alias.member.service_password, None);
    assert!(!alias.member.named_member);
    assert_eq!(
        alias.username, "_SYSTEM",
        "the entry's own login stays its own"
    );
    assert_eq!(alias.namespace, "APP");
    drop(env);
}
