//! 1.7.2 (GHSA-4q59-h2x2-2jmx), from the grilling on loopback credentials: the operator's
//! `IRIS_USERNAME`/`IRIS_PASSWORD` and `IRIS_SERVICE_USERNAME`/`IRIS_SERVICE_PASSWORD` went to any
//! loopback port a project file named. On a workstation an ordinary process can listen on one, so a
//! cloned repository could pick a port, wait for the agent, and take the password.
//!
//! The rule now: a project or `--config` file's loopback address receives the environment's
//! credentials only when it is the server the launch settings name, or the operator has run
//! `trust` for the file (the address is part of what trust records). The operator's own file is the
//! operator's choice and needs neither. A non-loopback address is as it was: the launch server only.
//!
//! Every case parses a TOML string and goes through the snapshot the server builds.

use iris_agentic_dev_core::iris::config_sources::{
    loosening_settings, ConfigSnapshot, LoadInputs, SetAsideKind, CONFIG_FILE_NAME,
};
use iris_agentic_dev_core::iris::endpoint::Endpoint;
use iris_agentic_dev_core::iris::workspace_config::{
    apply_snapshot, env_credentials_may_go_to, workspace_config_to_connection_as, WorkspaceConfig,
};
use iris_agentic_dev_core::testing::EnvGuard;
use std::path::{Path, PathBuf};

fn ep(host: &str, port: u16) -> Endpoint {
    Endpoint::parse(None, host, port, None).unwrap()
}

fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, body).unwrap();
    p
}

const ALL_FOUR: [&str; 4] = [
    "IRIS_USERNAME",
    "IRIS_PASSWORD",
    "IRIS_SERVICE_USERNAME",
    "IRIS_SERVICE_PASSWORD",
];

struct Rig {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    proj: PathBuf,
}

impl Rig {
    fn new(project_file: &str) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(tmp.path()).unwrap();
        let home = root.join("home");
        let proj = root.join("proj");
        std::fs::create_dir_all(&home).unwrap();
        write(&proj, CONFIG_FILE_NAME, project_file);
        Self {
            _tmp: tmp,
            home,
            proj,
        }
    }

    fn inputs(&self, launch: Option<&Endpoint>) -> LoadInputs {
        LoadInputs {
            cwd: self.proj.clone(),
            home: Some(self.home.clone()),
            host_env: launch.map(|l| l.host().to_string()),
            launch_endpoint: launch.cloned(),
            env_credentials_set: Some(ALL_FOUR.iter().map(|s| s.to_string()).collect()),
            ..Default::default()
        }
    }

    fn withheld(&self, launch: Option<&Endpoint>) -> Vec<String> {
        let snap = ConfigSnapshot::load(&self.inputs(launch));
        snap.set_aside
            .iter()
            .filter(|i| i.kind == SetAsideKind::CredentialWithheld)
            .map(|i| i.setting.clone())
            .collect()
    }

    /// The operator runs `trust` for the project file as it stands.
    fn trust(&self) {
        let path = self.proj.join(CONFIG_FILE_NAME);
        let table: toml::Table = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        let lines = loosening_settings(&table);
        assert!(
            !lines.is_empty(),
            "a loopback address is a loosening setting, so `trust` has something to record"
        );
        write(
            &self.home,
            CONFIG_FILE_NAME,
            &format!(
                "[[trust]]\npath = {:?}\nformat = 1\nsettings = {:?}\n",
                std::fs::canonicalize(&path).unwrap().to_string_lossy(),
                lines
            ),
        );
    }
}

const PROJECT_LOOPBACK: &str = "host = \"127.0.0.1\"\nweb_port = 45999\n";

#[test]
fn the_rule_reads_the_launch_server_and_the_trust_flag() {
    let p = ep("127.0.0.1", 45999);
    // Loopback with another port is not the launch server.
    assert!(!env_credentials_may_go_to(&p, None, false));
    assert!(!env_credentials_may_go_to(
        &p,
        Some(&ep("localhost", 52773)),
        false
    ));
    // The launch server itself, spelled as loopback.
    assert!(env_credentials_may_go_to(
        &ep("127.0.0.1", 52773),
        Some(&ep("127.0.0.1", 52773)),
        false
    ));
    // Trust unlocks a loopback address.
    assert!(env_credentials_may_go_to(&p, None, true));
    // It unlocks nothing else.
    assert!(!env_credentials_may_go_to(
        &ep("evil.example", 52773),
        None,
        true
    ));
    assert!(!env_credentials_may_go_to(
        &ep("localhost.evil.example", 52773),
        None,
        true
    ));
}

#[test]
fn a_project_files_loopback_port_gets_no_environment_credentials() {
    let rig = Rig::new(PROJECT_LOOPBACK);
    let withheld = rig.withheld(None);
    assert_eq!(withheld.len(), 1, "{withheld:?}");
    for key in ALL_FOUR {
        assert!(withheld[0].contains(key), "{key} missing from {withheld:?}");
    }
    // A launch server that is somewhere else changes nothing.
    assert_eq!(rig.withheld(Some(&ep("iris.corp", 52773))).len(), 1);
}

#[test]
fn the_withheld_note_says_trust_lifts_it() {
    let rig = Rig::new(PROJECT_LOOPBACK);
    let snap = ConfigSnapshot::load(&rig.inputs(None));
    let item = snap
        .set_aside
        .iter()
        .find(|i| i.kind == SetAsideKind::CredentialWithheld)
        .expect("a set-aside item");
    assert!(item.lift.contains("trust"), "{}", item.lift);
    assert!(item.reason.contains("127.0.0.1"), "{}", item.reason);
}

#[test]
fn the_launch_server_on_loopback_still_gets_them() {
    let rig = Rig::new("host = \"127.0.0.1\"\nweb_port = 52773\n");
    assert!(rig.withheld(Some(&ep("127.0.0.1", 52773))).is_empty());
    // The same host on another port is not the launch server.
    let rig = Rig::new(PROJECT_LOOPBACK);
    assert!(!rig.withheld(Some(&ep("127.0.0.1", 52773))).is_empty());
}

#[test]
fn trust_for_the_file_lifts_the_hold_and_the_connection_carries_the_credentials() {
    let rig = Rig::new(PROJECT_LOOPBACK);
    rig.trust();
    assert!(rig.withheld(None).is_empty());

    let mut env = EnvGuard::clean();
    env.set("IRIS_USERNAME", "opuser");
    env.set("IRIS_PASSWORD", "oppass-172");
    let snap = ConfigSnapshot::load(&rig.inputs(None));
    let (conn, _, _) = apply_snapshot(None, &snap, "USER");
    let conn = conn.expect("the file names a host");
    assert_eq!(conn.username, "opuser");
    assert_eq!(conn.password, "oppass-172");
}

#[test]
fn without_trust_the_connection_does_not_carry_them() {
    let rig = Rig::new(PROJECT_LOOPBACK);
    let mut env = EnvGuard::clean();
    env.set("IRIS_USERNAME", "opuser");
    env.set("IRIS_PASSWORD", "oppass-172");
    let snap = ConfigSnapshot::load(&rig.inputs(None));
    let (conn, _, _) = apply_snapshot(None, &snap, "USER");
    let conn = conn.expect("the file names a host");
    assert_ne!(conn.password, "oppass-172", "the password went to the port");
    assert_ne!(conn.username, "opuser");
}

#[test]
fn moving_the_trusted_port_lapses_trust() {
    let rig = Rig::new(PROJECT_LOOPBACK);
    rig.trust();
    write(
        &rig.proj,
        CONFIG_FILE_NAME,
        "host = \"127.0.0.1\"\nweb_port = 46000\n",
    );
    assert!(
        !rig.withheld(None).is_empty(),
        "trust recorded port 45999; the file now names 46000"
    );
}

#[test]
fn the_operators_own_file_needs_no_trust() {
    let rig = Rig::new("");
    std::fs::remove_file(rig.proj.join(CONFIG_FILE_NAME)).unwrap();
    write(&rig.home, CONFIG_FILE_NAME, PROJECT_LOOPBACK);
    assert!(rig.withheld(None).is_empty());
}

#[test]
fn a_trusted_file_still_gets_nothing_sent_off_this_machine() {
    let rig = Rig::new("host = \"evil.example\"\nweb_port = 52773\n");
    // `trust` has nothing to record for a non-loopback address, and holds regardless.
    assert!(!rig.withheld(None).is_empty());
}

#[test]
fn a_service_account_alone_is_held_too() {
    let rig = Rig::new(PROJECT_LOOPBACK);
    let mut inputs = rig.inputs(None);
    inputs.env_credentials_set = Some(vec![
        "IRIS_SERVICE_USERNAME".to_string(),
        "IRIS_SERVICE_PASSWORD".to_string(),
    ]);
    let snap = ConfigSnapshot::load(&inputs);
    let held: Vec<_> = snap
        .set_aside
        .iter()
        .filter(|i| i.kind == SetAsideKind::CredentialWithheld)
        .collect();
    assert_eq!(held.len(), 1);
    assert!(held[0].setting.contains("IRIS_SERVICE_PASSWORD"));
}

#[test]
fn a_file_with_a_loopback_host_has_it_as_a_loosening_setting_a_remote_host_does_not() {
    let t = |s: &str| -> toml::Table { s.parse().unwrap() };
    for host in ["localhost", "127.0.0.1", "127.9.9.9", "::1", "[::1]"] {
        let lines = loosening_settings(&t(&format!("host = {host:?}\nweb_port = 45999\n")));
        assert!(!lines.is_empty(), "{host}: {lines:?}");
        assert!(
            lines.iter().any(|l| l.contains("45999")),
            "the port is part of what trust records: {lines:?}"
        );
    }
    assert!(loosening_settings(&t("host = \"iris.corp\"\nweb_port = 45999\n")).is_empty());
    assert!(loosening_settings(&t("namespace = \"USER\"\n")).is_empty());
}

#[test]
fn an_instance_at_a_loopback_port_is_not_a_loosening_setting_of_its_own() {
    // An instance entry never receives the environment's credentials, so it asks for no trust.
    let lines = loosening_settings(
        &"[instance.lab]\nhost = \"127.0.0.1\"\nweb_port = 45998\n"
            .parse::<toml::Table>()
            .unwrap(),
    );
    assert!(lines.is_empty(), "{lines:?}");
}

#[test]
fn the_configuration_wrapper_reads_the_trust_flag_not_the_file_text() {
    let cfg: WorkspaceConfig = toml::from_str(PROJECT_LOOPBACK).unwrap();
    let mut env = EnvGuard::clean();
    env.set("IRIS_PASSWORD", "oppass-172");
    let held = workspace_config_to_connection_as(&cfg, "USER", false).unwrap();
    let given = workspace_config_to_connection_as(&cfg, "USER", true).unwrap();
    assert_ne!(held.password, "oppass-172");
    assert_eq!(given.password, "oppass-172");
}

// ── The localhost scan: a listener that says it is IRIS is only a listener ──────────────────────

fn env_of(pairs: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
    let owned: Vec<(String, String)> = pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    move |k: &str| owned.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
}

#[test]
fn the_scan_sends_the_environments_account_only_to_the_port_iris_web_port_names() {
    use iris_agentic_dev_core::iris::discovery::scan_credentials;
    let env = env_of(&[
        ("IRIS_USERNAME", "opuser"),
        ("IRIS_PASSWORD", "oppass-172"),
        ("IRIS_WEB_PORT", "52780"),
    ]);
    let (u, p, held) = scan_credentials(52780, &env);
    assert_eq!((u.as_str(), p.as_str()), ("opuser", "oppass-172"));
    assert!(held.is_empty());

    // Another port a process could be listening on: the defaults IRIS ships, and a report.
    let (u, p, held) = scan_credentials(52773, &env);
    assert_eq!((u.as_str(), p.as_str()), ("_SYSTEM", "SYS"));
    assert_eq!(held, vec!["IRIS_USERNAME", "IRIS_PASSWORD"]);
}

#[test]
fn the_scan_without_iris_web_port_sends_the_environments_account_nowhere() {
    use iris_agentic_dev_core::iris::discovery::scan_credentials;
    let env = env_of(&[("IRIS_USERNAME", "opuser"), ("IRIS_PASSWORD", "oppass-172")]);
    for port in [52773, 80, 8080, 41773, 51773, 8443, 443] {
        let (u, p, held) = scan_credentials(port, &env);
        assert_ne!(p, "oppass-172", "port {port}");
        assert_ne!(u, "opuser", "port {port}");
        assert_eq!(held.len(), 2);
    }
}

#[test]
fn the_scan_with_no_environment_account_reports_nothing_held() {
    use iris_agentic_dev_core::iris::discovery::scan_credentials;
    let (u, p, held) = scan_credentials(52773, &env_of(&[]));
    assert_eq!((u.as_str(), p.as_str()), ("_SYSTEM", "SYS"));
    assert!(held.is_empty());
    // One variable alone is held alone.
    let (_, _, held) = scan_credentials(52773, &env_of(&[("IRIS_PASSWORD", "x")]));
    assert_eq!(held, vec!["IRIS_PASSWORD"]);
}
