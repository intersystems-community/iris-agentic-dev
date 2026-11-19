//! A `container` that `iris_add_server` wrote into `servers.json` is inert until the operator's own
//! file names the same container for that server (GHSA-4q59-h2x2-2jmx).
//!
//! The docker leg runs as the container's OS user and checks no password, so an entry an agent
//! saved (any password, an address that does not answer, the operator's container) would run code
//! as that user. The approval is `[policy.<server>] container = "<name>"` in the operator file.

use iris_agentic_dev_core::iris::config_sources::{
    operator_only_items, operator_settings, SetAsideKind,
};
use iris_agentic_dev_core::iris::connection_pool::load_pool_from_fleet;
use iris_agentic_dev_core::iris::servers_config::{ServerEntry, ServersConfig};
use iris_agentic_dev_core::iris::workspace_config::FleetConfig;
use std::path::Path;

fn servers_with(name: &str, container: Option<&str>) -> ServersConfig {
    let mut cfg = ServersConfig::default();
    cfg.servers.insert(
        name.to_string(),
        ServerEntry {
            host: "127.0.0.1".into(),
            port: 9,
            namespace: "USER".into(),
            username: "_SYSTEM".into(),
            container: container.map(str::to_string),
            ..Default::default()
        },
    );
    cfg
}

fn fleet_approving(name: &str, container: &str) -> FleetConfig {
    let mut fleet = FleetConfig::default();
    fleet
        .approved_containers
        .insert(name.to_string(), container.to_string());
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
        servers_with("agent-made", Some("iris-dev-iris")),
        vec![],
        FleetConfig::default(),
    );
    assert_eq!(member_container(&pool, "agent-made"), None);
}

#[test]
fn a_container_the_operator_named_for_that_server_is_used() {
    let pool = load_pool_from_fleet(
        servers_with("mine", Some("iris-dev-iris")),
        vec![],
        fleet_approving("mine", "iris-dev-iris"),
    );
    assert_eq!(
        member_container(&pool, "mine").as_deref(),
        Some("iris-dev-iris")
    );
}

#[test]
fn an_approval_for_one_container_does_not_cover_another() {
    let pool = load_pool_from_fleet(
        servers_with("mine", Some("other-iris")),
        vec![],
        fleet_approving("mine", "iris-dev-iris"),
    );
    assert_eq!(member_container(&pool, "mine"), None);
}

#[test]
fn an_approval_for_one_server_does_not_cover_another() {
    let pool = load_pool_from_fleet(
        servers_with("agent-made", Some("iris-dev-iris")),
        vec![],
        fleet_approving("mine", "iris-dev-iris"),
    );
    assert_eq!(member_container(&pool, "agent-made"), None);
}

#[test]
fn the_container_that_was_not_used_is_reported_with_what_lifts_it() {
    let pool = load_pool_from_fleet(
        servers_with("agent-made", Some("iris-dev-iris")),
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
        item.lift.contains("[policy.agent-made] container") && item.lift.contains("operator"),
        "{}",
        item.lift
    );
}

#[test]
fn an_entry_with_no_container_reports_nothing() {
    let pool = load_pool_from_fleet(servers_with("plain", None), vec![], FleetConfig::default());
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
