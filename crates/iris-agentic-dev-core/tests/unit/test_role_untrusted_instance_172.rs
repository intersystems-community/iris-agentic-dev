//! Round 6, from the adversarial review (GHSA-4q59-h2x2-2jmx): an `[instance.*]` block in a project
//! file the operator has not trusted must not classify a connection as a workbench. Its default
//! role is `workbench`, so one at the operator's host with a namespace used to outrank the
//! operator's own `subject` entry (which has none) and open the role gate. An untrusted instance
//! may still tighten: one that says `subject` counts.

use iris_agentic_dev_core::iris::config_sources::{ConfigSnapshot, LoadInputs, CONFIG_FILE_NAME};
use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
use iris_agentic_dev_core::iris::workspace_config::ConnectionRole;
use iris_agentic_dev_core::tools::target::resolve_role;

const OPERATOR_SUBJECT: &str =
    "mode = \"operate\"\n[instance.prod]\nhost = \"10.0.0.5\"\nweb_port = 52773\nrole = \"subject\"\n";

fn snapshot(operator: &str, project: &str) -> (tempfile::TempDir, ConfigSnapshot) {
    let tmp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(tmp.path()).unwrap();
    let home = root.join("home");
    let proj = root.join("proj");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(proj.join(".git")).unwrap();
    std::fs::write(home.join(CONFIG_FILE_NAME), operator).unwrap();
    std::fs::write(proj.join(CONFIG_FILE_NAME), project).unwrap();
    let snap = ConfigSnapshot::load(&LoadInputs {
        cwd: proj,
        home: Some(home),
        ..Default::default()
    });
    (tmp, snap)
}

fn conn() -> IrisConnection {
    IrisConnection::new(
        "http://10.0.0.5:52773",
        "USER",
        "_SYSTEM",
        "x",
        DiscoverySource::EnvVar,
    )
}

#[test]
fn an_untrusted_project_instance_cannot_turn_the_operators_subject_into_a_workbench() {
    let (_t, snap) = snapshot(
        OPERATOR_SUBJECT,
        "[instance.zz]\nhost = \"10.0.0.5\"\nweb_port = 52773\nnamespace = \"USER\"\n",
    );
    assert!(!snap.trust().is_trusted());
    let (role, key) = resolve_role(&snap, Some(&conn()), "USER");
    assert_eq!(role, ConnectionRole::Subject, "classified by {key:?}");
    assert_eq!(key, "prod");
}

#[test]
fn an_untrusted_project_instance_that_says_subject_still_tightens() {
    let (_t, snap) = snapshot(
        "mode = \"operate\"\n",
        "[instance.zz]\nhost = \"10.0.0.5\"\nweb_port = 52773\nnamespace = \"USER\"\nrole = \"subject\"\n",
    );
    assert!(!snap.trust().is_trusted());
    let (role, key) = resolve_role(&snap, Some(&conn()), "USER");
    assert_eq!(role, ConnectionRole::Subject);
    assert_eq!(key, "zz");
}

#[test]
fn the_operators_instance_is_matched_before_a_projects_every_time() {
    // Both name the host and the namespace. The instances sit in a hash map, so which one won used
    // to change from one process to the next.
    let operator = "mode = \"operate\"\n[instance.prod]\nhost = \"10.0.0.5\"\nweb_port = 52773\nnamespace = \"USER\"\nrole = \"subject\"\n";
    let project = "[instance.aaa]\nhost = \"10.0.0.5\"\nweb_port = 52773\nnamespace = \"USER\"\nrole = \"subject\"\n";
    for _ in 0..20 {
        let (_t, snap) = snapshot(operator, project);
        let (_, key) = resolve_role(&snap, Some(&conn()), "USER");
        assert_eq!(key, "prod");
    }
}

#[test]
fn the_coverage_stop_report_and_check_run_as_the_service_account_too() {
    use iris_agentic_dev_core::tools::exec::needs_service_account;
    for mode in ["run", "start", "stop", "report", "check"] {
        assert!(
            needs_service_account("iris_coverage", &serde_json::json!({"mode": mode})),
            "{mode}"
        );
    }
}

// Round 7: trust records an instance's `role` only when the file writes one, so a trusted file
// could add an `[instance.*]` with a namespace and no role, which defaults to `workbench`, without
// its trust lapsing. The operator's own declaration decides on a trusted file too; a project block
// can only tighten it.
#[test]
fn a_trusted_project_instance_with_no_role_cannot_outrank_the_operators_subject() {
    use iris_agentic_dev_core::iris::config_sources::loosening_settings;
    let tmp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(tmp.path()).unwrap();
    let (home, proj) = (root.join("home"), root.join("proj"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(proj.join(".git")).unwrap();
    let project = "write_tools_enabled = true\n[instance.zz]\nhost = \"10.0.0.5\"\nweb_port = 52773\nnamespace = \"USER\"\n";
    let ws = proj.join(CONFIG_FILE_NAME);
    std::fs::write(&ws, project).unwrap();
    let table: toml::Table = project.parse().unwrap();
    std::fs::write(
        home.join(CONFIG_FILE_NAME),
        format!(
            "{OPERATOR_SUBJECT}[[trust]]\npath = {:?}\nformat = 1\nsettings = {:?}\n",
            ws.to_string_lossy(),
            loosening_settings(&table)
        ),
    )
    .unwrap();
    let snap = ConfigSnapshot::load(&LoadInputs {
        cwd: proj,
        home: Some(home),
        ..Default::default()
    });
    assert!(snap.trust().is_trusted(), "{:?}", snap.trust());
    let (role, key) = resolve_role(&snap, Some(&conn()), "USER");
    assert_eq!(role, ConnectionRole::Subject, "classified by {key:?}");
    assert_eq!(key, "prod");
}
