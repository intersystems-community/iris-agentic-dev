//! `iris-agentic-dev init` writes a `container` into the project file, and a project file's
//! container waits for `iris-agentic-dev trust` (GHSA-4q59-h2x2-2jmx, round 3). init has to say so,
//! or the next run looks as if the file were ignored for no reason.

#![cfg(unix)]

use std::path::PathBuf;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_iris-agentic-dev"))
}

#[test]
fn init_tells_the_operator_the_new_container_waits_for_trust() {
    let tmp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(tmp.path()).unwrap();
    let (home, proj) = (root.join("home"), root.join("proj"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&proj).unwrap();
    let out = iris_agentic_dev_core::testing::clean_command(&bin())
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .current_dir(&proj)
        .args(["init", "--workspace", "."])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        out.status.success(),
        "{text}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let file = std::fs::read_to_string(proj.join(".iris-agentic-dev.toml")).unwrap();
    assert!(file.contains("container ="), "{file}");
    assert!(
        text.contains("iris-agentic-dev trust"),
        "init must name the trust command: {text}"
    );
}
