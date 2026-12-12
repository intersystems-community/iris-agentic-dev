// Unit tests for skills_tools.rs — param deserialization and skills_namespace logic.
// No IRIS connection needed.

use iris_agentic_dev_core::testing::EnvGuard;
use iris_agentic_dev_core::tools::skills_tools::{
    AgentInfoParams, KbParams, SkillCommunityParams, SkillParams,
};

/// `OBJECTSCRIPT_SKILLMCP_NAMESPACE` is process-global, but `cargo test` runs the tests in a
/// binary on parallel threads. Two tests mutating it concurrently means one reads the other's
/// value and fails — which is why this file only ever passed under `--test-threads=1`.
/// Serialize every test that touches the var. Poison is recovered because a panicking test
/// holding the guard must not cascade into unrelated failures.
static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

// ── SkillParams ───────────────────────────────────────────────────────────────

#[test]
fn test_skill_params_action_only() {
    let p: SkillParams = serde_json::from_str(r#"{"action": "list"}"#).unwrap();
    assert_eq!(p.action, "list");
    assert!(p.name.is_none());
    assert!(p.query.is_none());
}

#[test]
fn test_skill_params_with_name() {
    let p: SkillParams =
        serde_json::from_str(r#"{"action": "describe", "name": "compile-workflow"}"#).unwrap();
    assert_eq!(p.action, "describe");
    assert_eq!(p.name.as_deref(), Some("compile-workflow"));
}

#[test]
fn test_skill_params_with_query() {
    let p: SkillParams =
        serde_json::from_str(r#"{"action": "search", "query": "compile"}"#).unwrap();
    assert_eq!(p.action, "search");
    assert_eq!(p.query.as_deref(), Some("compile"));
}

#[test]
fn test_skill_params_missing_action_fails() {
    let result: Result<SkillParams, _> = serde_json::from_str(r#"{"name": "some-skill"}"#);
    assert!(result.is_err(), "action is required");
}

// ── SkillCommunityParams ──────────────────────────────────────────────────────

#[test]
fn test_skill_community_params_list() {
    let p: SkillCommunityParams = serde_json::from_str(r#"{"action": "list"}"#).unwrap();
    assert_eq!(p.action, "list");
    assert!(p.package.is_none());
}

#[test]
fn test_skill_community_params_install() {
    let p: SkillCommunityParams =
        serde_json::from_str(r#"{"action": "install", "package": "objectscript-basics"}"#).unwrap();
    assert_eq!(p.action, "install");
    assert_eq!(p.package.as_deref(), Some("objectscript-basics"));
}

// ── KbParams ──────────────────────────────────────────────────────────────────

#[test]
fn test_kb_params_defaults() {
    let p: KbParams = serde_json::from_str(r#"{"action": "recall", "query": "compile"}"#).unwrap();
    assert_eq!(p.action, "recall");
    assert_eq!(p.query.as_deref(), Some("compile"));
    assert_eq!(p.top_k, 5); // default_top_k
    assert!(p.path.is_none());
}

#[test]
fn test_kb_params_index_with_path() {
    let p: KbParams =
        serde_json::from_str(r#"{"action": "index", "path": "/workspace/docs"}"#).unwrap();
    assert_eq!(p.action, "index");
    assert_eq!(p.path.as_deref(), Some("/workspace/docs"));
    assert_eq!(p.top_k, 5);
}

#[test]
fn test_kb_params_custom_top_k() {
    let p: KbParams =
        serde_json::from_str(r#"{"action": "recall", "query": "test", "top_k": 10}"#).unwrap();
    assert_eq!(p.top_k, 10);
}

#[test]
fn test_kb_params_missing_action_fails() {
    let result: Result<KbParams, _> = serde_json::from_str(r#"{"query": "test"}"#);
    assert!(result.is_err(), "action is required");
}

// ── AgentInfoParams ───────────────────────────────────────────────────────────

#[test]
fn test_agent_info_params_defaults() {
    let p: AgentInfoParams = serde_json::from_str(r#"{"what": "stats"}"#).unwrap();
    assert_eq!(p.what, "stats");
    assert_eq!(p.limit, 20); // default_limit
}

#[test]
fn test_agent_info_params_history_with_custom_limit() {
    let p: AgentInfoParams = serde_json::from_str(r#"{"what": "history", "limit": 50}"#).unwrap();
    assert_eq!(p.what, "history");
    assert_eq!(p.limit, 50);
}

#[test]
fn test_agent_info_params_missing_what_fails() {
    let result: Result<AgentInfoParams, _> = serde_json::from_str(r#"{"limit": 5}"#);
    assert!(result.is_err(), "what is required");
}

// ── skills_namespace env var ──────────────────────────────────────────────────

#[test]
fn test_skills_namespace_default() {
    let mut env_guard = EnvGuard::new();
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    // Remove env var if set, verify fallback
    env_guard.unset("OBJECTSCRIPT_SKILLMCP_NAMESPACE");
    let ns = iris_agentic_dev_core::tools::skills_tools::skills_namespace();
    assert_eq!(ns, "USER");
}

#[test]
fn test_skills_namespace_env_override() {
    let mut env_guard = EnvGuard::new();
    let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    env_guard.set("OBJECTSCRIPT_SKILLMCP_NAMESPACE", "SKILLS");
    let ns = iris_agentic_dev_core::tools::skills_tools::skills_namespace();
    // Read before restoring so a failure here cannot leak the var to other tests.
    env_guard.unset("OBJECTSCRIPT_SKILLMCP_NAMESPACE");
    assert_eq!(ns, "SKILLS");
}

// skill_list read ^SKILLS through a docker terminal only, so the synthesized source was missing
// whenever that path failed (CI on 2025.3: "synthesized.searched=false"). It now reads the rows
// `%Library.Global_Get` returns over Atelier SQL; this is the parser for those rows.
mod synthesized_rows {
    use iris_agentic_dev_core::tools::skills_tools::skill_entries_from_global_rows;
    use serde_json::json;

    #[test]
    fn a_quoted_subscript_and_piece_split_value_become_an_entry() {
        let rows =
            vec![json!({"Name": "^SKILLS(\"auto-a\")", "Value": "first desc|first body|0|t"})];
        let got = skill_entries_from_global_rows(&rows);
        assert_eq!(
            got,
            vec![json!({"name": "auto-a", "description": "first desc", "body": "first body"})]
        );
    }

    #[test]
    fn doubled_quotes_in_the_subscript_are_undone() {
        let rows = vec![json!({"Name": "^SKILLS(\"say \"\"hi\"\"\")", "Value": "d \"q\"|b"})];
        let got = skill_entries_from_global_rows(&rows);
        assert_eq!(got[0]["name"], "say \"hi\"");
        assert_eq!(got[0]["description"], "d \"q\"");
    }

    #[test]
    fn a_numeric_subscript_is_kept_as_text() {
        let rows = vec![json!({"Name": "^SKILLS(42)", "Value": "d|b"})];
        assert_eq!(skill_entries_from_global_rows(&rows)[0]["name"], "42");
    }

    #[test]
    fn the_top_node_deeper_subscripts_and_malformed_rows_are_skipped() {
        let rows = vec![
            json!({"Name": "^SKILLS", "Value": "top"}),
            json!({"Name": "^SKILLS(\"a\",\"b\")", "Value": "d|b"}),
            json!({"Name": "^OTHER(\"a\")", "Value": "d|b"}),
            json!({"Value": "no name"}),
            json!({"Name": "^SKILLS(\"ok\")", "Value": "d|b"}),
        ];
        let got = skill_entries_from_global_rows(&rows);
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!(got[0]["name"], "ok");
    }

    #[test]
    fn a_comma_inside_a_quoted_subscript_is_one_subscript() {
        let rows = vec![json!({"Name": "^SKILLS(\"a,b\")", "Value": "d|b"})];
        assert_eq!(skill_entries_from_global_rows(&rows)[0]["name"], "a,b");
    }
}

// The docker terminal can print a banner before the JSON. On IRIS 2025.3 in CI it printed a license
// expiry warning, so the whole output did not parse and the synthesized source went missing.
mod terminal_output {
    use iris_agentic_dev_core::tools::skills_tools::skill_entries_from_terminal_output;

    #[test]
    fn a_banner_before_the_json_is_skipped() {
        let out = "*** Warning: This InterSystems IRIS license will expire in 3 days ***\n\n\n\n[{\"name\":\"a\",\"description\":\"d\",\"body\":\"b\"}]\n";
        let got = skill_entries_from_terminal_output(out).expect("entries");
        assert_eq!(got.len(), 1);
        assert_eq!(got[0]["name"], "a");
    }

    #[test]
    fn plain_json_still_parses_and_an_empty_array_is_an_answer() {
        assert!(skill_entries_from_terminal_output("[]")
            .expect("empty")
            .is_empty());
        assert_eq!(
            skill_entries_from_terminal_output("[{\"name\":\"x\"}]").unwrap()[0]["name"],
            "x"
        );
    }

    #[test]
    fn output_with_no_json_array_is_none() {
        assert!(skill_entries_from_terminal_output("<SYNTAX>\n").is_none());
        assert!(skill_entries_from_terminal_output("").is_none());
    }
}

/// Only a server that is not there to ask sends `skill_list` to the docker terminal: a request
/// that got no answer, or no Atelier query endpoint (404). An answer that refused the read does
/// not, so the terminal (often another account) never reads around a refusal.
mod atelier_absent {
    use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
    use iris_agentic_dev_core::tools::skills_tools::atelier_absent;

    #[tokio::test]
    async fn no_answer_and_no_query_endpoint_are_absent() {
        let iris = IrisConnection::new(
            "http://127.0.0.1:9",
            "USER",
            "u",
            "p",
            DiscoverySource::ExplicitFlag,
        );
        let e = iris
            .query("SELECT 1", vec![], "USER", &reqwest::Client::new())
            .await
            .expect_err("nothing listens on port 9");
        assert!(atelier_absent(&e), "{e:?}");
        assert!(atelier_absent(&anyhow::anyhow!("query HTTP 404 Not Found")));
    }

    #[test]
    fn a_refused_read_is_not_absent() {
        for text in [
            "authentication failed (HTTP 401) for user 'u' at http://h/api",
            "ERROR #5540: SQLCODE: -99 Message: User u is not privileged for the operation",
            "query HTTP 500 Internal Server Error",
        ] {
            assert!(!atelier_absent(&anyhow::anyhow!("{text}")), "{text}");
        }
    }
}
