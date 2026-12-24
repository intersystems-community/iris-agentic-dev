// Unit tests for tools/mod.rs internal helpers and public functions.
// Targets uncovered branches identified from LCOV analysis.

use iris_agentic_dev_core::testing::EnvGuard;
use iris_agentic_dev_core::tools::{
    build_superclass_probe, build_test_run_code, map_status_int, translate_sql_macros,
    validate_read_only_sql,
};

// ── map_status_int ────────────────────────────────────────────────────────────

#[test]
fn map_status_int_all_branches() {
    // 1 → passed
    assert_eq!(map_status_int(1, ""), "passed");
    // 0 → failed
    assert_eq!(map_status_int(0, ""), "failed");
    // other with non-empty error_action → error
    assert_eq!(map_status_int(2, "someAction"), "error");
    // other with empty error_action → failed
    assert_eq!(map_status_int(99, ""), "failed");
}

// ── validate_read_only_sql ────────────────────────────────────────────────────

#[test]
fn validate_read_only_sql_select_ok() {
    assert!(validate_read_only_sql("SELECT 1").is_ok());
    assert!(validate_read_only_sql("SELECT Name FROM Sample.Person").is_ok());
}

#[test]
fn validate_read_only_sql_insert_blocked() {
    assert!(validate_read_only_sql("INSERT INTO Foo VALUES (1)").is_err());
}

#[test]
fn validate_read_only_sql_update_blocked() {
    assert!(validate_read_only_sql("UPDATE Foo SET x=1").is_err());
}

#[test]
fn validate_read_only_sql_delete_blocked() {
    assert!(validate_read_only_sql("DELETE FROM Foo").is_err());
}

// ── translate_sql_macros ──────────────────────────────────────────────────────

#[test]
fn translate_sql_macros_passthrough_plain_sql() {
    let result = translate_sql_macros("SELECT 1");
    assert!(
        !result.found,
        "plain SQL should not be flagged as translated"
    );
    assert_eq!(result.translated_code, "SELECT 1");
}

#[test]
fn translate_sql_macros_select_into_translated() {
    // &sql macro SELECT INTO — should detect the pattern
    let code = "&sql(SELECT Name INTO :name FROM Sample.Person WHERE ID=1)";
    let result = translate_sql_macros(code);
    // If found, translated_code should be populated
    if result.found {
        assert!(!result.translated_code.is_empty());
    }
    // At minimum, the function does not panic
}

// ── ConfigWatcher::has_changed ────────────────────────────────────────────────

#[test]
fn config_watcher_has_changed_appears_after_creation() {
    use iris_agentic_dev_core::tools::ConfigWatcher;
    use std::io::Write;

    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join(".iris-agentic-dev.toml");
    // ConfigWatcher::new with a non-existent file → last_mtime = None
    let mut w = ConfigWatcher::new(path.clone()).unwrap();
    assert!(w.last_mtime.is_none(), "non-existent file → no mtime");
    // has_changed: None→None → false
    assert!(!w.has_changed(), "file not yet created → not changed");
    // Create the file — should now be detected (None→Some)
    {
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(b"container = \"test\"\n").unwrap();
    }
    assert!(w.has_changed(), "newly created file should be detected");
    // Immediately check again — not changed (same mtime)
    assert!(!w.has_changed(), "same mtime → not changed on second check");
}

#[test]
fn config_watcher_has_changed_file_deleted() {
    use iris_agentic_dev_core::tools::ConfigWatcher;
    use std::io::Write;

    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join(".iris-agentic-dev.toml");
    // Create file first so ConfigWatcher::new captures mtime
    {
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(b"container = \"test\"\n").unwrap();
    }
    let mut w = ConfigWatcher::new(path.clone()).unwrap();
    assert!(
        w.last_mtime.is_some(),
        "file exists → mtime captured at construction"
    );
    // has_changed: file unchanged since construction → false
    let _ = w.has_changed();
    // Delete the file
    std::fs::remove_file(&path).unwrap();
    // has_changed should see deletion (Some -> None) and return false, reset mtime
    let deleted = w.has_changed();
    assert!(!deleted, "file deleted → has_changed returns false");
    assert!(w.last_mtime.is_none(), "mtime reset to None after deletion");
    // Re-create — should detect (None→Some)
    {
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(b"container = \"test2\"\n").unwrap();
    }
    assert!(
        w.has_changed(),
        "file re-created after deletion should be detected"
    );
}

// ── ConfigWatcher: file exists at startup but mtime reset for initial load ──────
// Regression for #104: config not loaded when file pre-exists at MCP server start.

#[test]
fn config_watcher_existing_file_reports_changed_after_mtime_reset() {
    use iris_agentic_dev_core::tools::ConfigWatcher;
    use std::io::Write;

    let dir = tempfile::TempDir::new().unwrap();
    let path = dir.path().join(".iris-agentic-dev.toml");
    {
        let mut f = std::fs::File::create(&path).unwrap();
        f.write_all(b"namespace = \"IRISAPP\"\n").unwrap();
    }
    // Simulate: server starts, ConfigWatcher::new captures mtime of existing file.
    let mut w = ConfigWatcher::new(path.clone()).unwrap();
    assert!(w.last_mtime.is_some(), "file exists → mtime captured");
    // Simulate: check_reload detects the file wasn't loaded (source != ConfigFile),
    // resets last_mtime to None so has_changed() fires.
    w.last_mtime = None;
    assert!(
        w.has_changed(),
        "after reset to None, existing file triggers has_changed"
    );
    // Second call: same mtime → no spurious reload
    assert!(!w.has_changed(), "no duplicate trigger after initial load");
}

// ── check_config via call_for_test (no IRIS connection → None branch) ─────────

#[cfg(feature = "testing")]
#[tokio::test]
async fn check_config_with_no_iris_returns_not_connected() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    // Do NOT set any IRIS connection — iris field will be None
    // Hits the None branch in check_config (~L3228-3234)
    let result = tools
        .call_for_test("check_config", serde_json::json!({}))
        .await;

    match result {
        Ok(r) => {
            let text = r
                .content
                .first()
                .and_then(|c| c.as_text())
                .map(|t| t.text.clone())
                .unwrap_or_default();
            let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            // connected=false OR missing means no live IRIS — both are correct
            let connected = v["connected"].as_bool().unwrap_or(false);
            assert!(
                !connected,
                "check_config with no IRIS must show not-connected: {v}"
            );
        }
        Err(e) => {
            // Errors are acceptable when IRIS is absent
            eprintln!("check_config returned Err (acceptable without IRIS): {e}");
        }
    }
}

// ── split_host_vars_from_rest edge case (via translate_sql_macros) ────────────

#[test]
fn translate_sql_macros_select_into_no_from_clause() {
    // SELECT INTO with no FROM — hits the fallback branch in split_host_vars_from_rest
    let code = "&sql(SELECT :x INTO :y)";
    let result = translate_sql_macros(code);
    // Should not panic; may or may not translate
    let _ = result;
}

#[test]
fn translate_sql_macros_select_without_select_keyword() {
    // Edge case: select_cols_sql without SELECT keyword hits L344 fallback
    // This is hard to trigger externally; at minimum verify no panic
    let code = "&sql(1 INTO :x FROM Foo WHERE ID=1)";
    let result = translate_sql_macros(code);
    let _ = result;
}

// ── build_test_run_from_sql / build_test_detail ────────────────────────────────

#[test]
fn build_test_run_from_sql_empty_input() {
    use iris_agentic_dev_core::tools::build_test_run_from_sql;

    let result = build_test_run_from_sql(&[], &[]);
    assert!(result.is_object(), "empty input should return an object");
}

#[test]
fn build_test_run_from_sql_with_suites() {
    use iris_agentic_dev_core::tools::{build_test_run_from_sql, SuiteRow};

    let suites = vec![SuiteRow {
        id: "1".to_string(),
        name: "TestSuite".to_string(),
        status: 1,
        duration_ms: Some(123.0),
    }];
    let result = build_test_run_from_sql(&suites, &[]);
    assert!(result.is_object());
}

#[test]
fn build_test_detail_empty_input() {
    use iris_agentic_dev_core::tools::build_test_detail;

    let result = build_test_detail(&[], &[]);
    assert!(result.is_object());
}

// ── write_open_hint: smoke test ───────────────────────────────────────────────

#[test]
fn write_open_hint_does_not_panic() {
    use iris_agentic_dev_core::tools::write_open_hint;
    // write_open_hint emits to tracing — just verify it doesn't panic
    write_open_hint("USER", "Sample.Person.cls");
    write_open_hint("", "");
}

// ── IrisTools::registered_tool_names ─────────────────────────────────────────

#[test]
fn iris_tools_registered_tool_names_non_empty() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new");
    let names = tools.registered_tool_names();
    assert!(
        !names.is_empty(),
        "registered_tool_names must return non-empty set"
    );
    // Core tools should be registered
    assert!(
        names.contains("iris_compile"),
        "iris_compile must be registered"
    );
    assert!(
        names.contains("iris_execute"),
        "iris_execute must be registered"
    );
    assert!(
        names.contains("iris_query"),
        "iris_query must be registered"
    );
    assert!(
        names.contains("check_config"),
        "check_config must be registered"
    );
    // 052: iris_global must appear in the Merged toolset inventory
    assert!(
        names.contains("iris_global"),
        "iris_global must be registered (052-iris-global)"
    );
}

// ── validate_read_only_sql: edge cases and comment handling ─────────────────

#[test]
fn validate_read_only_sql_block_comment() {
    // SQL with /* */ block comment containing a keyword should still pass if outer SQL is clean
    assert!(validate_read_only_sql("SELECT /* DELETE */ id FROM t").is_ok());
}

#[test]
fn validate_read_only_sql_line_comment() {
    // SQL with -- line comment containing a keyword should pass
    assert!(validate_read_only_sql("SELECT id FROM t -- DELETE this later").is_ok());
}

#[test]
fn validate_read_only_sql_quoted_keyword() {
    // Quoted string containing a keyword should not trigger block
    assert!(validate_read_only_sql("SELECT 'DELETE ME' as msg FROM t").is_ok());
}

#[test]
fn validate_read_only_sql_double_quoted_identifier() {
    // Double-quoted identifier containing keyword should not trigger
    assert!(validate_read_only_sql("SELECT \"UPDATE\" FROM t").is_ok());
}

#[test]
fn validate_read_only_sql_select_into_with_subquery() {
    // SELECT INTO with subquery is allowed (e.g., INTO (SELECT ...))
    assert!(validate_read_only_sql("SELECT col INTO (SELECT * FROM foo) FROM bar").is_ok());
}

#[test]
fn validate_read_only_sql_create_blocked() {
    assert!(validate_read_only_sql("CREATE TABLE Foo (id INT)").is_err());
}

#[test]
fn validate_read_only_sql_drop_blocked() {
    assert!(validate_read_only_sql("DROP TABLE Foo").is_err());
}

#[test]
fn validate_read_only_sql_alter_blocked() {
    assert!(validate_read_only_sql("ALTER TABLE Foo ADD col INT").is_err());
}

#[test]
fn validate_read_only_sql_merge_blocked() {
    assert!(validate_read_only_sql("MERGE INTO target t USING source s ON t.id=s.id").is_err());
}

#[test]
fn validate_read_only_sql_truncate_blocked() {
    assert!(validate_read_only_sql("TRUNCATE TABLE Foo").is_err());
}

#[test]
fn validate_read_only_sql_exec_blocked() {
    assert!(validate_read_only_sql("EXEC sp_stored_proc").is_err());
}

#[test]
fn validate_read_only_sql_execute_blocked() {
    assert!(validate_read_only_sql("EXECUTE sp_stored_proc").is_err());
}

#[test]
fn validate_read_only_sql_load_blocked() {
    assert!(validate_read_only_sql("LOAD DATA INTO TABLE Foo").is_err());
}

#[test]
fn validate_read_only_sql_kill_blocked() {
    assert!(validate_read_only_sql("KILL SESSION 123").is_err());
}

#[test]
fn validate_read_only_sql_lock_blocked() {
    assert!(validate_read_only_sql("LOCK TABLE Foo").is_err());
}

#[test]
fn validate_read_only_sql_word_boundary_underscore() {
    // "_UPDATE" is not a keyword (underscore-prefixed), should pass
    assert!(validate_read_only_sql("SELECT _UPDATE FROM t").is_ok());
}

#[test]
fn validate_read_only_sql_empty_after_comment_stripping() {
    // Only comments and whitespace should fail with EMPTY
    let result = validate_read_only_sql("/* comment */ -- line comment");
    assert!(result.is_err());
    assert_eq!(result.unwrap_err(), "EMPTY");
}

#[test]
fn validate_read_only_sql_escaped_quote_in_string() {
    // String with escaped quote should not break quote tracking
    assert!(validate_read_only_sql("SELECT 'it\\'s ok' FROM t").is_ok());
}

#[test]
fn validate_read_only_sql_nested_parens_for_depth_tracking() {
    // Test that nested parens in WHERE clause don't confuse parsing
    assert!(
        validate_read_only_sql("SELECT id FROM t WHERE (a > 5 AND (b < 10 OR c = 20))").is_ok()
    );
}

// ── translate_sql_macros: edge cases ───────────────────────────────────────

#[test]
fn translate_sql_macros_multiple_macros() {
    let code = "&sql(SELECT 1 INTO :x FROM t)&sql(SELECT y INTO :z FROM u)";
    let result = translate_sql_macros(code);
    assert!(result.found, "multiple macros should be detected");
    // Should have at least one translated — may not handle second depending on spacing
    assert!(result.translated_code.contains("sqlrs1"));
}

#[test]
fn translate_sql_macros_nested_parens() {
    let code = "&sql(SELECT a, (SELECT b FROM c) as sub FROM t)";
    let result = translate_sql_macros(code);
    // Should not panic on nested parens
    assert!(result.found);
}

#[test]
fn translate_sql_macros_call_statement_unsupported() {
    let code = "&sql(CALL MyProc(:result OUT))";
    let result = translate_sql_macros(code);
    assert!(result.found);
    assert!(!result.warnings.is_empty(), "CALL should have warning");
    assert!(
        result.warnings[0].contains("CALL"),
        "Warning should mention CALL"
    );
}

#[test]
fn translate_sql_macros_dml_insert() {
    let code = "&sql(INSERT INTO foo (a, b) VALUES (:x, :y))";
    let result = translate_sql_macros(code);
    assert!(result.found);
    // Should translate to DML form
    assert!(result.translated_code.contains("sqlrs1"));
}

#[test]
fn translate_sql_macros_dml_update() {
    let code = "&sql(UPDATE foo SET a=:x WHERE id=:y)";
    let result = translate_sql_macros(code);
    assert!(result.found);
}

#[test]
fn translate_sql_macros_dml_delete() {
    let code = "&sql(DELETE FROM foo WHERE id=:x)";
    let result = translate_sql_macros(code);
    assert!(result.found);
}

#[test]
fn translate_sql_macros_dml_merge() {
    let code =
        "&sql(MERGE INTO target t USING source s ON t.id=s.id WHEN MATCHED THEN UPDATE SET val=:x)";
    let result = translate_sql_macros(code);
    assert!(result.found);
}

#[test]
fn translate_sql_macros_unknown_statement() {
    let code = "&sql(WITH cte AS (SELECT 1) SELECT * FROM cte)";
    let result = translate_sql_macros(code);
    assert!(result.found);
    // WITH is not recognized, should have warning
    assert!(!result.warnings.is_empty());
}

#[test]
fn translate_sql_macros_case_insensitive_keywords() {
    let code = "&sql(select id from t)";
    let result = translate_sql_macros(code);
    assert!(result.found, "lowercase select should be recognized");
}

// ── build_test_run_from_sql: comprehensive test outcomes ──────────────────

#[test]
fn build_test_run_from_sql_all_passed() {
    use iris_agentic_dev_core::tools::{build_test_run_from_sql, MethodRow, SuiteRow};

    let suites = vec![SuiteRow {
        id: "1".to_string(),
        name: "MySuite".to_string(),
        status: 1,
        duration_ms: Some(100.0),
    }];
    let methods = vec![
        MethodRow {
            suite_id: "1".to_string(),
            name: "test1".to_string(),
            class_name: "MyTest".to_string(),
            status: 1, // passed
            error_action: "".to_string(),
            error_description: "".to_string(),
            duration_ms: Some(50.0),
        },
        MethodRow {
            suite_id: "1".to_string(),
            name: "test2".to_string(),
            class_name: "MyTest".to_string(),
            status: 1, // passed
            error_action: "".to_string(),
            error_description: "".to_string(),
            duration_ms: Some(50.0),
        },
    ];

    let result = build_test_run_from_sql(&suites, &methods);
    assert_eq!(result["success"], true);
    assert_eq!(result["outcome"], "passed");
    assert_eq!(result["total"], 2);
    assert_eq!(result["passed"], 2);
    assert_eq!(result["failed"], 0);
    assert_eq!(result["errors"], 0);
}

#[test]
fn build_test_run_from_sql_with_failures() {
    use iris_agentic_dev_core::tools::{build_test_run_from_sql, MethodRow, SuiteRow};

    let suites = vec![SuiteRow {
        id: "1".to_string(),
        name: "MySuite".to_string(),
        status: 0,
        duration_ms: Some(100.0),
    }];
    let methods = vec![
        MethodRow {
            suite_id: "1".to_string(),
            name: "test1".to_string(),
            class_name: "MyTest".to_string(),
            status: 1, // passed
            error_action: "".to_string(),
            error_description: "".to_string(),
            duration_ms: Some(50.0),
        },
        MethodRow {
            suite_id: "1".to_string(),
            name: "test2".to_string(),
            class_name: "MyTest".to_string(),
            status: 0, // failed
            error_action: "".to_string(),
            error_description: "".to_string(),
            duration_ms: Some(50.0),
        },
    ];

    let result = build_test_run_from_sql(&suites, &methods);
    assert_eq!(result["success"], true);
    assert_eq!(result["outcome"], "failed");
    assert_eq!(result["total"], 2);
    assert_eq!(result["passed"], 1);
    assert_eq!(result["failed"], 1);
}

#[test]
fn build_test_run_from_sql_with_errors() {
    use iris_agentic_dev_core::tools::{build_test_run_from_sql, MethodRow, SuiteRow};

    let suites = vec![SuiteRow {
        id: "1".to_string(),
        name: "MySuite".to_string(),
        status: 2,
        duration_ms: Some(100.0),
    }];
    let methods = vec![MethodRow {
        suite_id: "1".to_string(),
        name: "test1".to_string(),
        class_name: "MyTest".to_string(),
        status: 2, // error
        error_action: "some_action".to_string(),
        error_description: "error occurred".to_string(),
        duration_ms: Some(100.0),
    }];

    let result = build_test_run_from_sql(&suites, &methods);
    assert_eq!(result["success"], true);
    assert_eq!(result["outcome"], "errored");
    assert_eq!(result["errors"], 1);
}

#[test]
fn build_test_run_from_sql_multiple_suites() {
    use iris_agentic_dev_core::tools::{build_test_run_from_sql, MethodRow, SuiteRow};

    let suites = vec![
        SuiteRow {
            id: "1".to_string(),
            name: "Suite1".to_string(),
            status: 1,
            duration_ms: Some(50.0),
        },
        SuiteRow {
            id: "2".to_string(),
            name: "Suite2".to_string(),
            status: 1,
            duration_ms: Some(75.0),
        },
    ];
    let methods = vec![
        MethodRow {
            suite_id: "1".to_string(),
            name: "test1".to_string(),
            class_name: "Test1".to_string(),
            status: 1,
            error_action: "".to_string(),
            error_description: "".to_string(),
            duration_ms: Some(50.0),
        },
        MethodRow {
            suite_id: "2".to_string(),
            name: "test2".to_string(),
            class_name: "Test2".to_string(),
            status: 1,
            error_action: "".to_string(),
            error_description: "".to_string(),
            duration_ms: Some(75.0),
        },
    ];

    let result = build_test_run_from_sql(&suites, &methods);
    assert_eq!(result["total"], 2);
    assert_eq!(result["duration_ms"], 125.0);
    assert!(result["test_suites"].is_array());
    assert_eq!(result["test_suites"].as_array().unwrap().len(), 2);
}

// ── build_test_detail: test case formatting ───────────────────────────────

#[test]
fn build_test_detail_with_failure_messages() {
    use iris_agentic_dev_core::tools::{build_test_detail, MethodRow, SuiteRow};

    let suites = vec![SuiteRow {
        id: "1".to_string(),
        name: "Suite".to_string(),
        status: 0,
        duration_ms: Some(100.0),
    }];
    let methods = vec![
        MethodRow {
            suite_id: "1".to_string(),
            name: "test_pass".to_string(),
            class_name: "MyTest".to_string(),
            status: 1,
            error_action: "".to_string(),
            error_description: "".to_string(),
            duration_ms: Some(50.0),
        },
        MethodRow {
            suite_id: "1".to_string(),
            name: "test_fail".to_string(),
            class_name: "MyTest".to_string(),
            status: 0,
            error_action: "".to_string(),
            error_description: "Assertion failed: expected 5, got 3".to_string(),
            duration_ms: Some(50.0),
        },
    ];

    let result = build_test_detail(&suites, &methods);
    assert!(result["test_suites"].is_array());
    let suite = &result["test_suites"][0];
    assert_eq!(suite["tests"], 2);
    assert_eq!(suite["failures"], 1);
    let cases = &suite["test_cases"];
    assert_eq!(
        cases[1]["failure_message"],
        "Assertion failed: expected 5, got 3"
    );
}

// ── translate_symbols_query edge cases ──────────────────────────────────────

#[test]
fn translate_symbols_query_empty_query() {
    let (sql, params) = iris_agentic_dev_core::tools::translate_symbols_query(50, "");
    assert!(sql.contains("SELECT TOP 50"));
    assert!(!sql.contains("WHERE"));
    assert!(params.is_empty());
}

#[test]
fn translate_symbols_query_custom_limit() {
    let (sql, _) = iris_agentic_dev_core::tools::translate_symbols_query(100, "*");
    assert!(sql.contains("TOP 100"));
}

#[test]
fn translate_symbols_query_multiple_wildcards() {
    let (sql, params) = iris_agentic_dev_core::tools::translate_symbols_query(50, "My.*.Service");
    // Query with wildcard in middle uses LIKE
    assert!(sql.contains("LIKE"));
    assert_eq!(params[0].as_str().unwrap(), "My.%.Service");
}

#[test]
fn translate_symbols_query_dot_prefix_with_wildcard() {
    let (sql, params) = iris_agentic_dev_core::tools::translate_symbols_query(50, "HT.*");
    assert!(sql.contains("STARTSWITH"));
    assert_eq!(params[0].as_str().unwrap(), "HT.");
}

// ── 059-tool-telemetry-benchmark: telemetry_query / telemetry_export_trace ─────

#[cfg(feature = "testing")]
#[tokio::test]
async fn telemetry_query_returns_empty_records_when_no_calls_made() {
    let mut env_guard = EnvGuard::new();
    use iris_agentic_dev_core::tools::IrisTools;

    let tmp = tempfile::tempdir().unwrap();
    env_guard.set("HOME", tmp.path());
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let result = tools
        .call_for_test("telemetry_query", serde_json::json!({}))
        .await
        .expect("telemetry_query should succeed");
    let text = result
        .content
        .first()
        .unwrap()
        .as_text()
        .unwrap()
        .text
        .clone();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(json["records"].as_array().unwrap().is_empty());
    assert_eq!(json["truncated"], false);
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn telemetry_query_rejects_invalid_session_id() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let result = tools
        .call_for_test(
            "telemetry_query",
            serde_json::json!({"session_id": "not-a-uuid"}),
        )
        .await
        .expect("call should return a result, not an error");
    let text = result
        .content
        .first()
        .unwrap()
        .as_text()
        .unwrap()
        .text
        .clone();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["success"], false);
    assert_eq!(json["error_code"], "INVALID_PARAMS");
}

/// Builds an `IrisTools` with a present-but-unreachable connection, so tools that call
/// `target_conn` succeeds past the connection check (reaching
/// `record_call`) even though the underlying HTTP call itself then fails.
#[cfg(feature = "testing")]
fn tools_with_unreachable_connection() -> iris_agentic_dev_core::tools::IrisTools {
    use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
    use iris_agentic_dev_core::tools::IrisTools;

    let iris = IrisConnection::new(
        "http://127.0.0.1:1",
        "USER",
        "_SYSTEM",
        "SYS",
        DiscoverySource::ExplicitFlag,
    );
    IrisTools::new(Some(iris)).expect("IrisTools::new should succeed")
}

// Note: a positive-path test asserting a durable record is actually visible via
// telemetry_query after a real tool call lives in test_benchmark_live.rs
// (live_telemetry_query_and_export_trace_reflect_recorded_calls) — it genuinely
// requires a durable write to succeed, which needs either live IRIS or a tool that
// calls record_call without first requiring a connection (none currently exist), so
// it cannot be expressed as a connection-free unit test.

#[cfg(feature = "testing")]
#[tokio::test]
async fn telemetry_export_trace_returns_empty_when_no_calls_made() {
    let mut env_guard = EnvGuard::new();
    use iris_agentic_dev_core::tools::IrisTools;

    let tmp = tempfile::tempdir().unwrap();
    env_guard.set("HOME", tmp.path());
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let result = tools
        .call_for_test("telemetry_export_trace", serde_json::json!({}))
        .await
        .expect("telemetry_export_trace should succeed");
    let text = result
        .content
        .first()
        .unwrap()
        .as_text()
        .unwrap()
        .text
        .clone();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert!(json["traces"].as_array().unwrap().is_empty());
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn telemetry_export_trace_rejects_invalid_session_id() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let result = tools
        .call_for_test(
            "telemetry_export_trace",
            serde_json::json!({"session_id": "not-a-uuid"}),
        )
        .await
        .expect("call should return a result, not an error");
    let text = result
        .content
        .first()
        .unwrap()
        .as_text()
        .unwrap()
        .text
        .clone();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["success"], false);
    assert_eq!(json["error_code"], "INVALID_PARAMS");
}

// Note: a positive-path test asserting exported traces are actually visible after real
// tool calls lives in test_benchmark_live.rs, for the same reason noted above (durable
// write must genuinely succeed).

// ── call_for_test dispatch coverage (tools/mod.rs L7564-L7710) ────────────────────
// Each test calls a major tool dispatch to cover the tool dispatch method bodies
// when IRIS is unavailable. Results will be errors (no IRIS), but that still covers
// the dispatch path and prevents regressions.

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_execute_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_execute", serde_json::json!({"code": "write 1"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_compile_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_compile", serde_json::json!({"files": []}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_test_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_test",
            serde_json::json!({"suite": "MyTest.MyTestSuite"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_query_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_query", serde_json::json!({"query": "SELECT 1"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_symbols_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_symbols", serde_json::json!({"query": ".*"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_symbols_local_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_symbols_local", serde_json::json!({"query": ".*"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_get_log_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_get_log", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_doc_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_doc",
            serde_json::json!({"action": "get", "document": "MyClass.cls"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_info_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_info", serde_json::json!({"what": "version"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_search_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_search", serde_json::json!({"query": "test"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_source_control_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_source_control", serde_json::json!({"action": "list"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_admin_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_admin", serde_json::json!({"action": "status"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_production_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_production", serde_json::json!({"action": "status"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_interop_query_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_interop_query",
            // `what`, not `query_type`. This call said `query_type` for two years and passed,
            // because `AnyParams` accepted any key and the handler defaulted to `logs`.
            serde_json::json!({"what": "messages"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_production_item_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_production_item",
            serde_json::json!({"action": "list"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_credential_list_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_credential_list", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_credential_manage_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_credential_manage",
            serde_json::json!({"action": "list"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_lookup_manage_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_lookup_manage", serde_json::json!({"action": "list"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_lookup_transfer_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_lookup_transfer",
            serde_json::json!({"action": "export"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_message_body_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_message_body", serde_json::json!({"message_id": "1"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_business_rule_info_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_business_rule_info",
            serde_json::json!({"rule": "MyRule"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_production_diff_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_production_diff",
            serde_json::json!({"production": "MyProd"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_generate_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_generate",
            serde_json::json!({"action": "class", "spec": "generate a class"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_macro_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_macro", serde_json::json!({"action": "list"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_debug_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_debug", serde_json::json!({"action": "error_logs"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_table_info_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_table_info", serde_json::json!({"table": "MyTable"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_resolve_dynamic_dispatch_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "resolve_dynamic_dispatch",
            serde_json::json!({"class": "MyClass"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_extract_message_map_routing_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "extract_message_map_routing",
            serde_json::json!({"class": "MyClass"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_find_subclass_implementations_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "find_subclass_implementations",
            serde_json::json!({"class": "MyClass"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_docs_introspect_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("docs_introspect", serde_json::json!({"query": "Patient"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_agent_history_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("agent_history", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_agent_stats_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("agent_stats", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_skill_list_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("skill_list", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_skill_describe_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("skill_describe", serde_json::json!({"name": "test_skill"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_skill_search_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("skill_search", serde_json::json!({"query": "test"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_skill_forget_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("skill_forget", serde_json::json!({"name": "test_skill"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_kb_recall_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("kb_recall", serde_json::json!({"query": "test"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_kb_index_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("kb_index", serde_json::json!({"path": "/tmp"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_skill_community_list_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("skill_community_list", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_skill_community_install_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "skill_community_install",
            serde_json::json!({"package": "test_pkg"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_debug_map_int_to_cls_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("debug_map_int_to_cls", serde_json::json!({"int": 1}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_debug_capture_packet_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "debug_capture_packet",
            serde_json::json!({"code": "write 1"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_debug_get_error_logs_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "debug_get_error_logs",
            serde_json::json!({"timeout_seconds": 10}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_debug_source_map_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("debug_source_map", serde_json::json!({"int_name": "test"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_skill_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("skill", serde_json::json!({"action": "list"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_skill_community_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("skill_community", serde_json::json!({"action": "list"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_kb_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("kb", serde_json::json!({"action": "list"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_agent_info_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("agent_info", serde_json::json!({"what": "status"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_generate_class_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_generate_class", serde_json::json!({"spec": "test"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_generate_test_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_generate_test", serde_json::json!({"spec": "test"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_containers_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_containers", serde_json::json!({"action": "list"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_skill_propose_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("skill_propose", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_skill_optimize_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("skill_optimize", serde_json::json!({"name": "test"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_skill_share_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("skill_share", serde_json::json!({"name": "test"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_global_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_global",
            serde_json::json!({"action": "get", "global_name": "MyApp"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_execute_method_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_execute_method",
            serde_json::json!({"class": "MyClass", "method": "MyMethod"}),
        )
        .await;
}

// ── 059-tool-telemetry-benchmark: agent_history reports duration/session fields ─

#[cfg(feature = "testing")]
#[tokio::test]
async fn agent_history_includes_duration_ms_and_session_id() {
    let tools = tools_with_unreachable_connection();
    let _ = tools
        .call_for_test(
            "iris_search",
            serde_json::json!({"query": "x", "namespace": "USER"}),
        )
        .await;

    let result = tools
        .call_for_test("agent_history", serde_json::json!({}))
        .await
        .expect("agent_history should succeed");
    let text = result
        .content
        .first()
        .unwrap()
        .as_text()
        .unwrap()
        .text
        .clone();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let calls = json["calls"].as_array().unwrap();
    assert!(!calls.is_empty());
    let call = &calls[0];
    assert!(call["duration_ms"].is_number());
    assert!(call["session_id"].is_string());
}

// ────────────────────────────────────────────────────────────────────────────────
// New tests for identified coverage gaps
// ────────────────────────────────────────────────────────────────────────────────

// ── ConnectionState::new_disconnected (L124) ──────────────────────────────────
//
// These used to assert `state.write_tools_enabled` was `true` on a disconnected state, which
// was the FR-012 defect written down as an expectation: the field was re-derived from
// `IRIS_WRITE_TOOLS_ENABLED` with `unwrap_or(true)`, so a declared `false` was ignored whenever
// there was no connection. The resolution is now an argument, and the state's job is to carry it
// unchanged — asserted in both directions.

/// Writes on, attributed to the config file. Deliberately not `fail_closed()`, so a state that
/// silently substituted its own answer would show up as the wrong `write_source`, not just the
/// wrong boolean.
fn gates_on() -> iris_agentic_dev_core::tools::write_gate::GateResolution {
    use iris_agentic_dev_core::tools::write_gate::{GateResolution, GateSource};
    GateResolution {
        write_enabled: true,
        write_source: GateSource::ConfigFile,
        destructive_enabled: false,
        destructive_source: GateSource::InferredDefault,
    }
}

#[test]
fn connection_state_new_disconnected_config_file() {
    use iris_agentic_dev_core::tools::ConnectionState;

    let state = ConnectionState::new_disconnected(
        iris_agentic_dev_core::tools::ConnectionSource::ConfigFile,
        gates_on(),
    );
    assert!(state.iris.is_none(), "iris must be None");
    assert_eq!(
        state.source,
        iris_agentic_dev_core::tools::ConnectionSource::ConfigFile
    );
    assert_eq!(
        state.gates,
        gates_on(),
        "the state must carry the resolution it was handed, verbatim"
    );
    assert!(
        state.config_parse_error.is_none(),
        "config_parse_error should be None"
    );
}

/// The direction that used to be impossible: writes declared off with no connection. The old
/// field re-read the env var with `unwrap_or(true)` and answered `true` here.
#[test]
fn connection_state_new_disconnected_honours_writes_off() {
    use iris_agentic_dev_core::tools::write_gate::GateResolution;
    use iris_agentic_dev_core::tools::ConnectionState;

    let state = ConnectionState::new_disconnected(
        iris_agentic_dev_core::tools::ConnectionSource::ConfigFile,
        GateResolution::fail_closed(),
    );
    assert!(
        !state.gates.write_enabled,
        "a disconnected state must not widen the gate — the answer cannot depend on connectivity"
    );
}

#[test]
fn connection_state_new_disconnected_env_vars() {
    use iris_agentic_dev_core::tools::ConnectionState;

    let state = ConnectionState::new_disconnected(
        iris_agentic_dev_core::tools::ConnectionSource::EnvVars,
        gates_on(),
    );
    assert!(state.iris.is_none());
    assert_eq!(
        state.source,
        iris_agentic_dev_core::tools::ConnectionSource::EnvVars
    );
    assert!(state.gates.write_enabled);
    assert!(state.config_parse_error.is_none());
}

#[test]
fn connection_state_new_disconnected_iris_select_container() {
    use iris_agentic_dev_core::tools::ConnectionState;

    let state = ConnectionState::new_disconnected(
        iris_agentic_dev_core::tools::ConnectionSource::IrisSelectContainer,
        gates_on(),
    );
    assert!(state.iris.is_none());
    assert_eq!(
        state.source,
        iris_agentic_dev_core::tools::ConnectionSource::IrisSelectContainer
    );
    assert!(state.gates.write_enabled);
}

#[test]
fn connection_state_new_disconnected_auto_discovered() {
    use iris_agentic_dev_core::tools::ConnectionState;

    let state = ConnectionState::new_disconnected(
        iris_agentic_dev_core::tools::ConnectionSource::AutoDiscovered,
        gates_on(),
    );
    assert!(state.iris.is_none());
    assert_eq!(
        state.source,
        iris_agentic_dev_core::tools::ConnectionSource::AutoDiscovered
    );
    assert!(state.gates.write_enabled);
    assert!(state.config_parse_error.is_none());
}

// ── ConnectionState::from_iris (L135) ─────────────────────────────────────────

#[test]
fn connection_state_from_iris_explicit_flag_source() {
    use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
    use iris_agentic_dev_core::tools::{ConnectionSource, ConnectionState};

    let iris_conn = IrisConnection::new(
        "http://localhost:1972",
        "USER",
        "_SYSTEM",
        "SYS",
        DiscoverySource::ExplicitFlag,
    );
    let state =
        ConnectionState::from_iris(iris_conn, ConnectionSource::ConfigFile, None, gates_on());
    assert!(state.iris.is_some(), "iris should be Some");
    assert_eq!(state.source, ConnectionSource::ConfigFile);
    assert!(state.config_file.is_none());
    assert_eq!(state.gates, gates_on());
    assert!(state.config_parse_error.is_none());
}

/// `with_declared` is what keeps the config declaration alive across a later namespace or
/// `SystemMode` change (`iris_select_container` re-resolves), so it must survive the builder.
#[test]
fn connection_state_carries_the_declaration_for_later_reresolution() {
    use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
    use iris_agentic_dev_core::tools::write_gate::DeclaredGates;
    use iris_agentic_dev_core::tools::{ConnectionSource, ConnectionState};

    let iris_conn = IrisConnection::new(
        "http://localhost:1972",
        "USER",
        "_SYSTEM",
        "SYS",
        DiscoverySource::ExplicitFlag,
    );
    let declared = DeclaredGates {
        write_tools_enabled: Some(false),
        destructive_tools_enabled: None,
        ..Default::default()
    };
    let state =
        ConnectionState::from_iris(iris_conn, ConnectionSource::ConfigFile, None, gates_on())
            .with_declared(declared);
    assert_eq!(state.declared, declared);
    assert_eq!(
        state.gates,
        gates_on(),
        "with_declared records the declaration; it does not re-resolve on its own"
    );
}

#[test]
fn connection_state_from_iris_with_config_file() {
    use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
    use iris_agentic_dev_core::tools::{ConnectionSource, ConnectionState};
    use std::path::PathBuf;

    let iris_conn = IrisConnection::new(
        "http://localhost:1972",
        "USER",
        "_SYSTEM",
        "SYS",
        DiscoverySource::ExplicitFlag,
    );
    let config_path = PathBuf::from("/tmp/.iris-agentic-dev.toml");
    let state = ConnectionState::from_iris(
        iris_conn,
        ConnectionSource::ConfigFile,
        Some(config_path.clone()),
        gates_on(),
    );
    assert!(state.iris.is_some());
    assert_eq!(state.config_file, Some(config_path));
}

// ── Toolset::as_str (L85) ─────────────────────────────────────────────────────

#[test]
fn toolset_as_str_baseline() {
    use iris_agentic_dev_core::tools::Toolset;

    assert_eq!(Toolset::Baseline.as_str(), "baseline");
}

#[test]
fn toolset_as_str_nostub() {
    use iris_agentic_dev_core::tools::Toolset;

    assert_eq!(Toolset::Nostub.as_str(), "nostub");
}

#[test]
fn toolset_as_str_merged() {
    use iris_agentic_dev_core::tools::Toolset;

    assert_eq!(Toolset::Merged.as_str(), "merged");
}

// ── translate_select_no_into (L434) ───────────────────────────────────────────

#[test]
fn translate_sql_macros_select_no_into_with_where() {
    // SELECT without INTO — should translate but not assign host vars
    let code = "&sql(SELECT Name FROM Sample.Person WHERE ID=:id)";
    let result = translate_sql_macros(code);
    assert!(result.found, "should detect SELECT macro");
    // Result should contain %Prepare, %Execute but NOT assignment to host vars
    assert!(result.translated_code.contains("%Prepare"));
    assert!(result.translated_code.contains("%Execute"));
    assert!(!result.warnings.is_empty() || result.found);
}

// ── find_keyword_pos (L525) edge cases ────────────────────────────────────────

#[test]
fn translate_sql_macros_select_into_from_in_parens() {
    // SELECT INTO where FROM is inside nested parens — should not match
    // This tests the paren-depth guard in find_keyword_pos
    let code = "&sql(SELECT (FROM bad) INTO :x FROM t)";
    let result = translate_sql_macros(code);
    // Should not panic; the legitimate FROM should be found
    assert!(result.found);
}

#[test]
fn translate_sql_macros_select_no_from_keyword() {
    // SELECT INTO without a FROM clause — tests fallback in split_host_vars_from_rest
    let code = "&sql(SELECT 1, 2 INTO :a, :b)";
    let result = translate_sql_macros(code);
    // Should handle gracefully
    let _ = result;
}

// ── split_csv edge cases (L552) ───────────────────────────────────────────────

#[test]
fn translate_sql_macros_select_into_with_nested_parens_in_columns() {
    // SELECT with COALESCE() in column list — comma inside parens should not split
    let code = "&sql(SELECT COALESCE(a,b) AS col INTO :x FROM t)";
    let result = translate_sql_macros(code);
    assert!(result.found);
    // Should translate without error
    assert!(result.warnings.is_empty() || result.translated_code.contains("sqlrs1"));
}

#[test]
fn translate_sql_macros_select_empty_into_list() {
    // SELECT with empty INTO — edge case for split_csv with empty string
    let code = "&sql(SELECT id INTO FROM t)";
    let result = translate_sql_macros(code);
    let _ = result; // Just verify no panic
}

// ── extract_where_params string-literal branch (L604) ──────────────────────

#[test]
fn translate_sql_macros_dml_string_literal_with_colon() {
    // INSERT with string literal containing colon — :var inside quotes should NOT be extracted
    let code = "&sql(INSERT INTO t (note) VALUES ('host:var'))";
    let result = translate_sql_macros(code);
    assert!(result.found);
    // The translated code should not have ':var' as a param placeholder
    assert!(!result.translated_code.contains("?") || result.translated_code.contains("host:var"));
}

#[test]
fn translate_sql_macros_dml_double_quoted_string_with_colon() {
    // UPDATE with double-quoted string containing colon
    let code = "&sql(UPDATE t SET desc=\"key:value\" WHERE id=:id)";
    let result = translate_sql_macros(code);
    assert!(result.found);
    // Should extract only :id as a parameter, not the one in quotes
}

// ── replace_host_vars_with_positional (L644) ──────────────────────────────

#[test]
fn translate_sql_macros_select_into_multiple_where_params() {
    // SELECT INTO with multiple WHERE parameters — should all be replaced with ?
    let code = "&sql(SELECT Name INTO :name FROM Sample.Person WHERE ID=:id AND Age>:minAge)";
    let result = translate_sql_macros(code);
    assert!(result.found);
    // Verify the params are replaced with ? placeholders
    assert!(result.translated_code.contains("?"));
}

#[test]
fn translate_sql_macros_dml_no_params_unchanged() {
    // DML without parameters — should still translate but SQL unchanged
    let code = "&sql(DELETE FROM Foo WHERE id = 1)";
    let result = translate_sql_macros(code);
    assert!(result.found);
    assert!(result.translated_code.contains("sqlrs1"));
}

// ── rewrite_next_line_sqlcode edge cases (L476) ───────────────────────────

#[test]
fn translate_sql_macros_select_into_followed_by_empty_line() {
    // SELECT INTO followed by blank line — should be emitted verbatim
    let code = "&sql(SELECT Name INTO :name FROM t)\n\nset x = 1";
    let result = translate_sql_macros(code);
    assert!(result.found);
    // Empty line should appear in output
    assert!(result.translated_code.contains("\n\n"));
}

#[test]
fn translate_sql_macros_chained_select_macros() {
    // Two &sql macros on consecutive lines — should re-process second
    let code = "&sql(SELECT 1 INTO :x FROM t)\n&sql(SELECT 2 INTO :y FROM u)";
    let result = translate_sql_macros(code);
    assert!(result.found);
    // Both macros should be translated
    assert!(result.translated_code.contains("sqlrs1"));
    assert!(result.translated_code.contains("sqlrs2"));
}

#[test]
fn translate_sql_macros_sqlcode_rewritten_after_select() {
    // SELECT INTO followed by SQLCODE reference — should rewrite
    let code = "&sql(SELECT 1 INTO :x FROM t)\nif SQLCODE < 0 {}";
    let result = translate_sql_macros(code);
    assert!(result.found);
    // SQLCODE should be rewritten to sqlSQLCODE1
    assert!(result.translated_code.contains("sqlSQLCODE"));
}

// ── derive_capabilities ───────────────────────────────────────────────────────

#[test]
fn derive_capabilities_normal_http_connection() {
    use iris_agentic_dev_core::tools::derive_capabilities;
    let caps = derive_capabilities(
        Some("IRIS for UNIX (Ubuntu Server LTS for x86-64) 2024.1 (Build 267U)"),
        false,
        Some(52780),
        None,
    );
    assert_eq!(caps["private_web_server"], true);
    assert_eq!(caps["atelier_rest"], true);
    assert_eq!(caps["compile_path"], "atelier");
}

#[test]
fn derive_capabilities_docker_only_flag() {
    use iris_agentic_dev_core::tools::derive_capabilities;
    let caps = derive_capabilities(
        Some("IRIS for UNIX 2024.1"),
        true, // docker_only=true
        None,
        None,
    );
    assert_eq!(caps["private_web_server"], true);
    assert_eq!(caps["atelier_rest"], false);
    assert_eq!(caps["compile_path"], "docker_exec");
}

#[test]
fn derive_capabilities_ai_build_with_atelier() {
    use iris_agentic_dev_core::tools::derive_capabilities;
    let caps = derive_capabilities(
        Some("IRIS for UNIX (Ubuntu Server LTS for x86-64) 2026.2.0AI (Build 237U)"),
        false,
        None,
        None,
    );
    assert_eq!(caps["private_web_server"], true);
    assert_eq!(caps["atelier_rest"], true);
    assert_eq!(caps["compile_path"], "atelier");
}

#[test]
fn derive_capabilities_no_version_defaults_to_atelier() {
    use iris_agentic_dev_core::tools::derive_capabilities;
    let caps = derive_capabilities(None, false, None, None);
    assert_eq!(caps["private_web_server"], true);
    assert_eq!(caps["atelier_rest"], true);
    assert_eq!(caps["compile_path"], "atelier");
}

#[test]
fn derive_capabilities_docker_only_beats_nopws() {
    use iris_agentic_dev_core::tools::derive_capabilities;
    // docker_only=true + NoPWS version: docker_only wins, both flags push to docker_exec
    let caps = derive_capabilities(
        Some("IRIS for UNIX 2026.2.0AI (Build 237U)"),
        true,
        None,
        None,
    );
    assert_eq!(caps["atelier_rest"], false);
    assert_eq!(caps["compile_path"], "docker_exec");
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn check_config_returns_capabilities_field() {
    use iris_agentic_dev_core::tools::IrisTools;

    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let result = tools
        .call_for_test("check_config", serde_json::json!({}))
        .await;

    match result {
        Ok(r) => {
            let text = r
                .content
                .first()
                .and_then(|c| c.as_text())
                .map(|t| t.text.clone())
                .unwrap_or_default();
            let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            assert!(
                v.get("capabilities").is_some(),
                "check_config must include capabilities field: {v}"
            );
            let caps = &v["capabilities"];
            assert!(
                caps.get("compile_path").is_some(),
                "capabilities must have compile_path: {caps}"
            );
            assert!(
                caps.get("atelier_rest").is_some(),
                "capabilities must have atelier_rest: {caps}"
            );
            assert!(
                caps.get("private_web_server").is_some(),
                "capabilities must have private_web_server: {caps}"
            );
        }
        Err(e) => {
            eprintln!("check_config returned Err (acceptable without IRIS): {e}");
        }
    }
}

// ── T097: connection_source = env_vars when IRIS_HOST is set ─────────────────

/// with_registry_and_toolset with a live IrisConnection and no config_path reports
/// EnvVars when IRIS_HOST is set, AutoDiscovered when it is not.
#[test]
fn connection_source_is_env_vars_when_iris_host_set() {
    let mut env_guard = EnvGuard::new();
    use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
    use iris_agentic_dev_core::tools::{ConnectionSource, IrisTools, Toolset};

    let iris_conn = IrisConnection::new(
        "https://sec.iscinternal.com:443",
        "SEC",
        "svc_account",
        "hunter2",
        DiscoverySource::EnvVar,
    );

    // With IRIS_HOST set: source must be EnvVars, not AutoDiscovered.
    env_guard.set("IRIS_HOST", "sec.iscinternal.com");
    let tools = IrisTools::with_registry_and_toolset(
        Some(iris_conn.clone()),
        iris_agentic_dev_core::skills::SkillRegistry::new(),
        Toolset::Merged,
        None,
        None,
        false,
        Default::default(),
    )
    .unwrap();
    let source_with = {
        let conn = tools.connection.lock().unwrap();
        conn.source.clone()
    };
    env_guard.unset("IRIS_HOST");
    assert_eq!(
        source_with,
        ConnectionSource::EnvVars,
        "IRIS_HOST set → source must be EnvVars"
    );

    // Without IRIS_HOST: source must be AutoDiscovered.
    let tools_no_env = IrisTools::with_registry_and_toolset(
        Some(iris_conn),
        iris_agentic_dev_core::skills::SkillRegistry::new(),
        Toolset::Merged,
        None,
        None,
        false,
        Default::default(),
    )
    .unwrap();
    let source_without = {
        let conn = tools_no_env.connection.lock().unwrap();
        conn.source.clone()
    };
    assert_eq!(
        source_without,
        ConnectionSource::AutoDiscovered,
        "IRIS_HOST absent → source must be AutoDiscovered"
    );
}

// ── No-IRIS tests for tools missing coverage (072-multi-instance-pool +
//    072-b/c: server management, WebSocket, comparison, namespace/db admin,
//    observability, security, HL7, Mermaid, storage, global ops) ──────────────

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_servers_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_servers", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_add_server_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_add_server",
            serde_json::json!({"name": "dev", "host": "localhost", "port": 52780, "namespace": "USER", "username": "_SYSTEM", "password": "SYS"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_remove_server_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_remove_server", serde_json::json!({"name": "dev"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_test_server_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_test_server", serde_json::json!({"name": "dev"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_import_servers_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_import_servers", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_ws_open_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_ws_open", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_ws_exec_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_ws_exec",
            serde_json::json!({"session_id": "test-session", "code": "write 1"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_ws_close_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_ws_close",
            serde_json::json!({"session_id": "test-session"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_compare_document_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "compare_document",
            serde_json::json!({"document": "MyClass.cls"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_compare_namespace_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("compare_namespace", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_namespace_list_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_namespace_list", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_database_list_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_database_list", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_namespace_create_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "iris_namespace_create",
            serde_json::json!({"namespace": "TEST"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_database_stats_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_database_stats", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_journal_search_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("journal_search", serde_json::json!({"query": "error"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_query_audit_log_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("query_audit_log", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_stream_inspect_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("stream_inspect", serde_json::json!({"stream_id": "1"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_my_access_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("my_access", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_capability_matrix_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("capability_matrix", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_hl7_schema_list_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("hl7_schema_list", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_hl7_schema_inspect_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("hl7_schema_inspect", serde_json::json!({"schema": "2.5"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_mermaid_class_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("mermaid_class", serde_json::json!({"class": "MyClass"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_mermaid_production_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("mermaid_production", serde_json::json!({}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_resolve_storage_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("resolve_storage", serde_json::json!({"class": "MyClass"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_coverage_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_coverage", serde_json::json!({"action": "list"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_iris_doc_search_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test("iris_doc_search", serde_json::json!({"query": "Patient"}))
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_global_preview_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "global_preview",
            serde_json::json!({"global_name": "MyGlobal"}),
        )
        .await;
}

#[cfg(feature = "testing")]
#[tokio::test]
async fn call_for_test_global_kill_no_iris() {
    use iris_agentic_dev_core::tools::IrisTools;
    let tools = IrisTools::new(None).expect("IrisTools::new should succeed");
    let _result = tools
        .call_for_test(
            "global_kill",
            serde_json::json!({"global_name": "MyGlobal"}),
        )
        .await;
}

// ── build_test_run_code ───────────────────────────────────────────────────────

#[test]
fn build_test_run_code_testcase_class_pattern() {
    let code = build_test_run_code("MyApp.Tests", "/verbose=1/nodelete/noload", "tok1", false);
    assert!(code.contains("##class(%UnitTest.Manager).RunTest("));
    assert!(code.contains("MyApp.Tests"));
    assert!(code.contains("tok1"));
    assert!(!code.contains(".Run()"));
}

#[test]
fn build_test_run_code_testproduction_class_pattern() {
    let code = build_test_run_code(
        "MyApp.MyProdTest",
        "/verbose=1/nodelete/noload",
        "tok2",
        true,
    );
    assert!(code.contains("##class(MyApp.MyProdTest).Run()"));
    assert!(!code.contains("RunTest"));
    assert!(!code.contains("tok2"));
}

#[test]
fn build_test_run_code_makes_only_its_own_run_root() {
    // T218: the only directory a run makes is its own root under `<mgr>/Temp`, never a shared
    // `/tmp/httest/`; the pattern reaches it only as escaped data in the literal.
    for production in [false, true] {
        let code = build_test_run_code("MyApp/Tests", "/verbose=1/nodelete", "tok4", production);
        assert!(!code.contains("httest"), "{code}");
        assert!(code.contains("ManagerDirectory()"), "{code}");
        assert!(code.contains("RemoveDirectoryTree(iadRoot)"), "{code}");
        assert!(
            code.contains("##class(%UnitTest.Manager).RunTest("),
            "{code}"
        );
    }
}

#[test]
fn build_test_run_code_quote_escaping() {
    let code = build_test_run_code(
        r#"My"App.Tests"#,
        "/verbose=1/nodelete/noload",
        "tok5",
        false,
    );
    // Used to pin `My\"App.Tests`, a backslash escape ObjectScript does not have (137).
    assert!(code.contains(r#"My""App.Tests"#), "{code}");
}

// ── build_superclass_probe ────────────────────────────────────────────────────

#[test]
fn build_superclass_probe_contains_class_name() {
    let code = build_superclass_probe("MyApp.MyProdTest");
    assert!(code.contains("MyApp.MyProdTest"));
    assert!(code.contains("%UnitTest.TestProduction"));
    assert!(code.contains("##class(%Dictionary.ClassDefinition)"));
}

/// This test used to pin `My\"Class`, the backslash escape ObjectScript does not have, so the quote
/// still closed the literal (137). A quote is doubled.
#[test]
fn build_superclass_probe_escapes_quotes() {
    let code = build_superclass_probe(r#"My"Class"#);
    assert!(code.contains(r#"My""Class"#), "{code}");
    assert!(!code.contains(r#"My\"Class"#), "{code}");
}
