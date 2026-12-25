//! NoPWS (No Private Web Server) helpers for 101-nopws-connectivity.
//!
//! Shared constants and pure functions for routing decisions and error responses.

/// Error code returned by Atelier-required tools when NoPWS is active (FR-010).
pub const NOPWS_ATELIER_REQUIRED: &str = "NOPWS_ATELIER_REQUIRED";

/// Error code returned when docker exec is needed but no container is configured (FR-007).
pub const NOPWS_NO_CONTAINER: &str = "NOPWS_NO_CONTAINER";

/// Atelier REST is out of reach for `iris`: the connection is `docker_only`. The guard of every
/// tool that needs Atelier (FR-010). The version string does not decide: a connection's version
/// comes from an Atelier answer, and community `2026.2.0AI` images have a web server (#165).
pub fn atelier_unavailable(iris: &crate::iris::connection::IrisConnection) -> bool {
    iris.base_url == "http://127.0.0.1:1" || iris.base_url.starts_with("http://127.0.0.1:1/")
}

/// Build the NOPWS_ATELIER_REQUIRED structured error response (FR-010).
pub fn nopws_atelier_required_error() -> serde_json::Value {
    serde_json::json!({
        "success": false,
        "error_code": NOPWS_ATELIER_REQUIRED,
        // The setup guide is a repo file, not a loadable skill: skill discovery globs
        // <skills dir>/*/SKILL.md, so a file one level deeper is never found, and the
        // NoPWS guide is not in EMBEDDED_SKILLS either. Naming it "skills/nopws-setup"
        // sent agents to `skill(action="describe")`, which answered count: 0.
        "error": "NoPWS: this tool requires Atelier REST API. \
                  Set up a webgateway sidecar for Atelier REST access, \
                  or select a container with iris_select_container. On a docker_only \
                  connection, iris_execute and iris_compile still work over docker exec. iris_execute cannot run `{}` blocks there; \
                  put them in a .mac routine that is already on the server, iris_compile it, \
                  and call it with iris_execute `Do entry^Routine`. \
                  Setup instructions: skills/skills/iris-agentic-dev/nopws-setup/SKILL.md \
                  in the iris-agentic-dev repo."
    })
}

/// Determine the `execution_path` value for a docker exec response.
///
/// Returns `"docker_exec_ssh"` when `ssh_host` is set, `"docker_exec_local"` otherwise.
pub fn execution_path_docker(ssh_host: Option<&str>) -> &'static str {
    if ssh_host.is_some() {
        "docker_exec_ssh"
    } else {
        "docker_exec_local"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn execution_path_local_when_no_ssh() {
        assert_eq!(execution_path_docker(None), "docker_exec_local");
    }

    #[test]
    fn execution_path_ssh_when_set() {
        assert_eq!(execution_path_docker(Some("baystate")), "docker_exec_ssh");
    }

    #[test]
    fn nopws_atelier_required_shape() {
        let v = nopws_atelier_required_error();
        assert_eq!(v["success"], false);
        assert_eq!(v["error_code"], NOPWS_ATELIER_REQUIRED);
        assert!(v["error"].as_str().unwrap().contains("NoPWS"));
    }
}
