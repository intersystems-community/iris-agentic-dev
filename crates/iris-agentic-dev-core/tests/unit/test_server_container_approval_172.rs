//! A `container` that `iris_add_server` wrote into `servers.json` is inert until the operator's own
//! file names the same container for that server (GHSA-4q59-h2x2-2jmx).
//!
//! The docker leg runs as the container's OS user and checks no password, so an entry an agent
//! saved (any password, an address that does not answer, the operator's container) would run code
//! as that user. The approval is `[policy.<server>] container = "<name>"` and `serviceUsername =
//! "<account>"` in the operator file, and the entry must carry both: with the container alone, an
//! agent re-saves the entry without an account (or with another) and the docker leg runs as the
//! container's OS user (Frank Schwichtenberg's review of a40231d3).

use iris_agentic_dev_core::iris::config_sources::{
    operator_only_items, operator_settings, SetAsideKind,
};
use iris_agentic_dev_core::iris::connection_pool::load_pool_from_fleet;
use iris_agentic_dev_core::iris::servers_config::{reserved_name, ServerEntry, ServersConfig};
use iris_agentic_dev_core::iris::workspace_config::FleetConfig;
use std::path::Path;

fn servers_with(name: &str, container: Option<&str>, account: Option<&str>) -> ServersConfig {
    let mut cfg = ServersConfig::default();
    cfg.servers.insert(
        name.to_string(),
        ServerEntry {
            host: "127.0.0.1".into(),
            port: 9,
            namespace: "USER".into(),
            username: "_SYSTEM".into(),
            container: container.map(str::to_string),
            service_username: account.map(str::to_string),
            ..Default::default()
        },
    );
    cfg
}

fn fleet_approving(name: &str, container: &str, account: Option<&str>) -> FleetConfig {
    let mut fleet = FleetConfig::default();
    fleet
        .approved_containers
        .insert(name.to_string(), container.to_string());
    if let Some(a) = account {
        fleet
            .approved_service_accounts
            .insert(name.to_string(), a.to_string());
    }
    fleet
}

fn member_container(
    pool: &iris_agentic_dev_core::iris::connection_pool::ConnectionPool,
    n: &str,
) -> Option<String> {
    pool.get(Some(n)).unwrap().member.container.clone()
}

#[test]
fn a_container_in_servers_json_is_not_used_when_the_operator_named_none() {
    let pool = load_pool_from_fleet(
        servers_with("agent-made", Some("iris-dev-iris"), Some("svc")),
        vec![],
        FleetConfig::default(),
    );
    assert_eq!(member_container(&pool, "agent-made"), None);
}

#[test]
fn a_container_the_operator_named_for_that_server_is_used() {
    let pool = load_pool_from_fleet(
        servers_with("mine", Some("iris-dev-iris"), Some("svc")),
        vec![],
        fleet_approving("mine", "iris-dev-iris", Some("svc")),
    );
    assert_eq!(
        member_container(&pool, "mine").as_deref(),
        Some("iris-dev-iris")
    );
}

#[test]
fn an_approval_for_one_container_does_not_cover_another() {
    let pool = load_pool_from_fleet(
        servers_with("mine", Some("other-iris"), Some("svc")),
        vec![],
        fleet_approving("mine", "iris-dev-iris", Some("svc")),
    );
    assert_eq!(member_container(&pool, "mine"), None);
}

#[test]
fn an_approval_for_one_server_does_not_cover_another() {
    let pool = load_pool_from_fleet(
        servers_with("agent-made", Some("iris-dev-iris"), Some("svc")),
        vec![],
        fleet_approving("mine", "iris-dev-iris", Some("svc")),
    );
    assert_eq!(member_container(&pool, "agent-made"), None);
}

#[test]
fn the_container_that_was_not_used_is_reported_with_what_lifts_it() {
    let pool = load_pool_from_fleet(
        servers_with("agent-made", Some("iris-dev-iris"), Some("svc")),
        vec![],
        FleetConfig::default(),
    );
    // Entries resolve when first used.
    pool.get(Some("agent-made")).unwrap();
    let items = pool.withheld_credentials();
    let item = items
        .iter()
        .find(|i| i.id == "agent-made:container")
        .expect("a withheld container is reported");
    assert_eq!(item.server.as_deref(), Some("agent-made"));
    assert!(item.setting.contains("iris-dev-iris"), "{}", item.setting);
    assert!(
        item.lift.contains("[policy.agent-made] container")
            && item.lift.contains("serviceUsername")
            && item.lift.contains("operator"),
        "{}",
        item.lift
    );
}

#[test]
fn an_entry_with_no_container_reports_nothing() {
    let pool = load_pool_from_fleet(
        servers_with("plain", None, None),
        vec![],
        FleetConfig::default(),
    );
    assert!(pool
        .withheld_credentials()
        .iter()
        .all(|i| !i.id.ends_with(":container")));
}

#[test]
fn the_operator_file_names_the_container_per_server() {
    let t: toml::Table =
        "[policy.mine]\ncontainer = \"iris-dev-iris\"\n[policy.other]\nwriteTools = false\n"
            .parse()
            .unwrap();
    let s = operator_settings(&t);
    assert_eq!(
        s.container_servers.get("mine").map(String::as_str),
        Some("iris-dev-iris")
    );
    assert!(!s.container_servers.contains_key("other"));
}

#[test]
fn a_project_file_cannot_approve_a_container() {
    let t: toml::Table = "[policy.mine]\ncontainer = \"iris-dev-iris\"\n"
        .parse()
        .unwrap();
    let items = operator_only_items(&t, Path::new("/project/.iris-agentic-dev.toml"));
    assert!(
        items.iter().any(|i| i.kind == SetAsideKind::OperatorOnly
            && i.server.as_deref() == Some("mine")
            && i.setting.contains("container")),
        "{items:?}"
    );
}

#[test]
fn a_container_added_to_the_operator_file_mid_session_waits_for_a_restart() {
    use iris_agentic_dev_core::iris::operator_hold::hold_loosening;
    let applied: toml::Table = "[policy.mine]\nwriteTools = false\n".parse().unwrap();
    let incoming: toml::Table =
        "[policy.mine]\nwriteTools = false\ncontainer = \"iris-dev-iris\"\n"
            .parse()
            .unwrap();
    let (kept, held) = hold_loosening(&applied, incoming);
    assert_eq!(held.len(), 1, "{held:?}");
    assert!(
        held[0].setting.contains("policy.mine.container"),
        "{held:?}"
    );
    assert!(operator_settings(&kept).container_servers.is_empty());
}

#[test]
fn a_container_the_server_already_runs_on_is_not_held_again() {
    use iris_agentic_dev_core::iris::operator_hold::hold_loosening;
    let both: toml::Table = "[policy.mine]\ncontainer = \"iris-dev-iris\"\n"
        .parse()
        .unwrap();
    let (kept, held) = hold_loosening(&both, both.clone());
    assert!(held.is_empty(), "{held:?}");
    assert_eq!(
        operator_settings(&kept)
            .container_servers
            .get("mine")
            .map(String::as_str),
        Some("iris-dev-iris")
    );
}

#[test]
fn an_entry_with_no_service_account_never_gets_the_docker_leg() {
    // The operator approved container + account; the agent re-saved the entry without an account.
    let pool = load_pool_from_fleet(
        servers_with("mine", Some("iris-dev-iris"), None),
        vec![],
        fleet_approving("mine", "iris-dev-iris", Some("svc")),
    );
    assert_eq!(member_container(&pool, "mine"), None);
    assert!(pool
        .get(Some("mine"))
        .unwrap()
        .member
        .service_username
        .is_none());
}

#[test]
fn an_entry_naming_another_service_account_never_gets_the_docker_leg() {
    let pool = load_pool_from_fleet(
        servers_with("mine", Some("iris-dev-iris"), Some("_SYSTEM")),
        vec![],
        fleet_approving("mine", "iris-dev-iris", Some("svc")),
    );
    assert_eq!(member_container(&pool, "mine"), None);
}

#[test]
fn an_approval_without_a_service_account_opens_nothing() {
    // `container` alone is the form from a40231d3. It would let the docker leg run as the
    // container's OS user for any entry of that name, so it is not enough.
    for account in [None, Some("svc")] {
        let pool = load_pool_from_fleet(
            servers_with("mine", Some("iris-dev-iris"), account),
            vec![],
            fleet_approving("mine", "iris-dev-iris", None),
        );
        assert_eq!(member_container(&pool, "mine"), None, "{account:?}");
    }
}

#[test]
fn the_account_name_is_compared_exactly() {
    // IRIS user names are case-insensitive for login but the approval is exact: an operator names
    // the account once, and a different spelling is a different entry to review.
    let pool = load_pool_from_fleet(
        servers_with("mine", Some("iris-dev-iris"), Some("SVC")),
        vec![],
        fleet_approving("mine", "iris-dev-iris", Some("svc")),
    );
    assert_eq!(member_container(&pool, "mine"), None);
}

#[test]
fn the_operator_file_names_the_service_account_per_server() {
    let t: toml::Table =
        "[policy.mine]\ncontainer = \"iris-dev-iris\"\nserviceUsername = \"svc\"\n"
            .parse()
            .unwrap();
    let s = operator_settings(&t);
    assert_eq!(
        s.service_account_servers.get("mine").map(String::as_str),
        Some("svc")
    );
}

#[test]
fn a_project_file_cannot_name_the_service_account() {
    let t: toml::Table = "[policy.mine]\nserviceUsername = \"svc\"\n"
        .parse()
        .unwrap();
    let items = operator_only_items(&t, Path::new("/project/.iris-agentic-dev.toml"));
    assert!(
        items.iter().any(|i| i.kind == SetAsideKind::OperatorOnly
            && i.server.as_deref() == Some("mine")
            && i.setting.contains("serviceUsername")),
        "{items:?}"
    );
}

#[test]
fn a_service_account_changed_in_the_operator_file_mid_session_waits_for_a_restart() {
    use iris_agentic_dev_core::iris::operator_hold::hold_loosening;
    let applied: toml::Table =
        "[policy.mine]\ncontainer = \"iris-dev-iris\"\nserviceUsername = \"svc\"\n"
            .parse()
            .unwrap();
    let incoming: toml::Table =
        "[policy.mine]\ncontainer = \"iris-dev-iris\"\nserviceUsername = \"_SYSTEM\"\n"
            .parse()
            .unwrap();
    let (kept, held) = hold_loosening(&applied, incoming);
    assert_eq!(held.len(), 1, "{held:?}");
    assert!(
        held[0].setting.contains("policy.mine.serviceUsername"),
        "{held:?}"
    );
    assert_eq!(
        operator_settings(&kept)
            .service_account_servers
            .get("mine")
            .map(String::as_str),
        Some("svc")
    );
}

#[test]
fn the_names_of_the_default_connection_cannot_be_saved() {
    // A servers.json entry named `default` loads before the operator's own and takes
    // `[policy.default]`, container and service account included (Frank's S3).
    for name in ["default", "DEFAULT", " default ", "_env", "_ENV"] {
        assert!(reserved_name(name), "{name}");
    }
    for name in ["defaults", "my-default", "env", "prod"] {
        assert!(!reserved_name(name), "{name}");
    }
}

fn operate_fleet_with_container(withheld: bool) -> FleetConfig {
    use iris_agentic_dev_core::iris::workspace_config::InstanceConfig;
    let mut fleet = FleetConfig {
        mode: Some("operate".to_string()),
        ..Default::default()
    };
    fleet.instance.insert(
        "ws".to_string(),
        InstanceConfig {
            container: Some("iris-dev-iris".to_string()),
            host: Some("127.0.0.1".to_string()),
            web_port: Some(9),
            ..Default::default()
        },
    );
    if withheld {
        fleet.untrusted_containers.insert("ws".to_string());
    }
    fleet
}

#[test]
fn an_instance_container_from_an_untrusted_project_file_does_not_open_the_docker_leg() {
    // `[instance.*] container` in a project file the operator has not trusted (Frank's S2): the
    // container keeps naming the instance, but the member must not carry it as its docker leg.
    let held = load_pool_from_fleet(
        ServersConfig::default(),
        vec![],
        operate_fleet_with_container(true),
    );
    assert_eq!(member_container(&held, "ws"), None);

    let trusted = load_pool_from_fleet(
        ServersConfig::default(),
        vec![],
        operate_fleet_with_container(false),
    );
    assert_eq!(
        member_container(&trusted, "ws").as_deref(),
        Some("iris-dev-iris"),
        "the control: a trusted block keeps its container"
    );
}
