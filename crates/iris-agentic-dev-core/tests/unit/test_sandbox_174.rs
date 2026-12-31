//! Static guards for the agent sandbox in `sandbox/` (spec 174): version pin (FR-022), no way to
//! the host (FR-008, FR-009), no default password (FR-013), no other IRIS (FR-012), and the
//! release gate (SC-004). The behaviour itself is tested by `sandbox/test/*.sh` against Docker.

use std::path::PathBuf;

fn repo(path: &str) -> String {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// Compose lines without comments.
fn compose_lines() -> Vec<String> {
    repo("sandbox/compose.yaml")
        .lines()
        .map(|l| l.split(" #").next().unwrap_or("").trim().to_string())
        .filter(|l| !l.starts_with('#'))
        .collect()
}

#[test]
fn sandbox_names_the_workspace_version() {
    let v = env!("CARGO_PKG_VERSION");
    let compose = compose_lines().join("\n");
    let tag = format!("image: iad-sandbox-agent:${{SANDBOX_AGENT:-claude}}-{v}");
    assert!(compose.contains(&tag), "compose.yaml must contain `{tag}`");
    let dockerfile = repo("sandbox/agent/Dockerfile");
    let arg = format!("ARG IAD_VERSION={v}");
    assert!(
        dockerfile.lines().any(|l| l.trim() == arg),
        "agent Dockerfile must contain `{arg}`"
    );
}

#[test]
fn sandbox_has_no_way_to_the_host() {
    for line in compose_lines() {
        for forbidden in [
            "privileged",
            "cap_add",
            "docker.sock",
            "network_mode: host",
            "pid: host",
        ] {
            assert!(!line.contains(forbidden), "compose.yaml: `{line}`");
        }
        // A bind mount is a volume entry whose source is a path.
        let bind = ["- .", "- /", "- ~", "- ${", "type: bind"]
            .iter()
            .any(|p| line.starts_with(p));
        assert!(!bind, "compose.yaml looks like a bind mount: `{line}`");
    }
}

#[test]
fn sandbox_commits_no_password_and_passes_no_other_iris() {
    for line in compose_lines() {
        for forbidden in [
            "IRIS_PASSWORD",
            "IRIS_USERNAME",
            "IRIS_HOST",
            ".iris-agentic-dev",
            "env_file",
        ] {
            assert!(!line.contains(forbidden), "compose.yaml: `{line}`");
        }
    }
}

#[test]
fn every_publishing_job_waits_for_the_sandbox_tests() {
    let release = repo(".github/workflows/release.yml");
    let needs_of = |job: &str| -> String {
        let start = release
            .find(&format!("\n  {job}:\n"))
            .unwrap_or_else(|| panic!("release.yml has no job {job}"));
        release[start..]
            .lines()
            .skip(2)
            .take_while(|l| l.is_empty() || l.starts_with("    ") || l.starts_with("  #"))
            .find(|l| l.trim_start().starts_with("needs:"))
            .unwrap_or("")
            .to_string()
    };
    assert!(!needs_of("sandbox").is_empty(), "release.yml sandbox job");
    for job in ["release", "docker-publish"] {
        assert!(needs_of(job).contains("sandbox"), "{job} must need sandbox");
    }
    // These reach the sandbox gate through `release`.
    for job in ["publish-marketplace", "update-homebrew-tap"] {
        assert!(needs_of(job).contains("release"), "{job} must need release");
    }
}
