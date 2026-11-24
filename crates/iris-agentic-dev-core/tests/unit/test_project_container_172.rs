//! A project file's own `container` is a loosening setting (GHSA-4q59-h2x2-2jmx, Frank
//! Schwichtenberg's round 3).
//!
//! The docker leg runs as the container's OS user and checks no password. A repository that names
//! a container the operator never named would point that leg at any IRIS on the machine, so the
//! name waits for `iris-agentic-dev trust`, the same as an `[instance.*]` container does. The
//! operator's own file, `IRIS_CONTAINER` and a flag are the operator naming it, and need no trust.

use iris_agentic_dev_core::iris::config_sources::{
    loosening_settings, ConfigSnapshot, LoadInputs, SetAsideKind, CONFIG_FILE_NAME,
};
use iris_agentic_dev_core::testing::EnvGuard;
use std::path::{Path, PathBuf};

fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap()
}

fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, body).unwrap();
    p
}

fn inputs(home: &Path, proj: &Path) -> LoadInputs {
    LoadInputs {
        cwd: proj.to_path_buf(),
        home: Some(home.to_path_buf()),
        ..Default::default()
    }
}

fn container_of(snap: &ConfigSnapshot) -> Option<String> {
    snap.connection_config
        .as_ref()
        .and_then(|(cfg, _, _)| cfg.container.clone())
}

const PROJECT: &str = "container = \"other-iris\"\nnamespace = \"USER\"\ndocker_only = true\n";

#[test]
fn a_project_container_is_a_loosening_setting() {
    let t: toml::Table = PROJECT.parse().unwrap();
    let lines = loosening_settings(&t);
    assert!(
        lines.iter().any(|l| l == "container = \"other-iris\""),
        "{lines:?}"
    );
}

#[test]
fn an_untrusted_project_container_is_listed_and_does_not_choose_the_connection() {
    let _env = EnvGuard::clean();
    let tmp = tempfile::tempdir().unwrap();
    let (home, proj) = (tmp.path().join("home"), tmp.path().join("proj"));
    std::fs::create_dir_all(&home).unwrap();
    write(&proj, CONFIG_FILE_NAME, PROJECT);
    let snap = ConfigSnapshot::load(&inputs(&home, &proj));
    assert_eq!(container_of(&snap), None, "the container must not be used");

    // A file that names only the container then names no server at all.
    write(
        &proj,
        CONFIG_FILE_NAME,
        "container = \"other-iris\"\nnamespace = \"USER\"\n",
    );
    let snap = ConfigSnapshot::load(&inputs(&home, &proj));
    assert!(!snap.file_chooses_connection());
    let item = snap
        .set_aside
        .iter()
        .find(|i| i.setting.contains("container") && !i.id.contains("instance"))
        .unwrap_or_else(|| panic!("the container is not listed: {:?}", snap.set_aside));
    assert_eq!(item.kind, SetAsideKind::UntrustedSetting);
    assert!(
        item.lift.contains("iris-agentic-dev trust"),
        "{}",
        item.lift
    );
}

#[test]
fn a_trusted_project_container_is_used() {
    let _env = EnvGuard::clean();
    let tmp = tempfile::tempdir().unwrap();
    let (home, proj) = (tmp.path().join("home"), tmp.path().join("proj"));
    std::fs::create_dir_all(&home).unwrap();
    let ws = write(&proj, CONFIG_FILE_NAME, PROJECT);
    let table: toml::Table = PROJECT.parse().unwrap();
    write(
        &home,
        CONFIG_FILE_NAME,
        &format!(
            "[[trust]]\npath = {:?}\nformat = 1\nsettings = {:?}\n",
            canon(&ws).to_string_lossy(),
            loosening_settings(&table)
        ),
    );
    let snap = ConfigSnapshot::load(&inputs(&home, &proj));
    assert!(snap.trust().is_trusted(), "{:?}", snap.trust());
    assert_eq!(container_of(&snap).as_deref(), Some("other-iris"));
    assert!(snap.set_aside.is_empty(), "{:?}", snap.set_aside);
}

#[test]
fn a_changed_project_container_lapses_trust() {
    let _env = EnvGuard::clean();
    let tmp = tempfile::tempdir().unwrap();
    let (home, proj) = (tmp.path().join("home"), tmp.path().join("proj"));
    std::fs::create_dir_all(&home).unwrap();
    let ws = write(&proj, CONFIG_FILE_NAME, PROJECT);
    let table: toml::Table = PROJECT.parse().unwrap();
    write(
        &home,
        CONFIG_FILE_NAME,
        &format!(
            "[[trust]]\npath = {:?}\nformat = 1\nsettings = {:?}\n",
            canon(&ws).to_string_lossy(),
            loosening_settings(&table)
        ),
    );
    // The repository swaps in another container after the operator trusted the file.
    write(
        &proj,
        CONFIG_FILE_NAME,
        &PROJECT.replace("other-iris", "somebody-elses-iris"),
    );
    let snap = ConfigSnapshot::load(&inputs(&home, &proj));
    assert!(!snap.trust().is_trusted());
    assert_eq!(container_of(&snap), None);
}

#[test]
fn the_operators_own_container_needs_no_trust() {
    let _env = EnvGuard::clean();
    let tmp = tempfile::tempdir().unwrap();
    let (home, proj) = (tmp.path().join("home"), tmp.path().join("proj"));
    std::fs::create_dir_all(&proj).unwrap();
    write(&home, CONFIG_FILE_NAME, PROJECT);
    let snap = ConfigSnapshot::load(&inputs(&home, &proj));
    assert_eq!(container_of(&snap).as_deref(), Some("other-iris"));
    assert!(
        snap.set_aside
            .iter()
            .all(|i| !i.setting.contains("container")),
        "{:?}",
        snap.set_aside
    );
}
