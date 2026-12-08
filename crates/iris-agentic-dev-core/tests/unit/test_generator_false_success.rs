//! Regression tests for generator failures that used to be reported as success.
//!
//! `execute_via_generator` reports an IRIS-side failure *inside* the output string — the HTTP call
//! and the compile succeeded, so `Result` has nothing to carry. Every site below read that string
//! as data: an error message became a username, a roles list, a stopped monitor, a deleted skill.
//! The pure decision each site now makes is tested here against all four failure shapes; the live
//! counterparts are in `tests/integration/test_generator_false_success_live.rs`.
//!
//! The four shapes come from `is_generator_error` / `generator_error_message`, which is the only
//! sanctioned place to know about them.

use iris_agentic_dev_core::tools::admin::decode_user_roles_output;
use iris_agentic_dev_core::tools::admin_tools::username_from_generator_output;
use iris_agentic_dev_core::tools::coverage::parse_stop_output;
use iris_agentic_dev_core::tools::interop::{
    build_production_item_enable_code, build_production_item_settings_code,
    build_production_recover_code, build_production_start_code, build_production_stop_code,
    build_production_update_code, director_verdict, production_item_verdict,
};
use iris_agentic_dev_core::tools::skills_tools::forget_confirmed;

/// Real text of each failure shape, as IRIS and the generator wrapper actually produce it.
const FAILURE_SHAPES: [&str; 4] = [
    // Catch block in build_exec_class.
    "ERROR: <UNDEFINED>zExecute+9^IrisDevTmp.IrisDevRun4f2a1c9b.1 *gRef\n",
    // Body wrote nothing and left $ZERROR set.
    "ERROR($ZERROR): <PROTECT>zExecute+4^IrisDevTmp.IrisDevRun4f2a1c9b.1 ^SKILLS\n",
    // Body left the current device somewhere else, so its output is unreadable.
    "ERROR($DEVICE): the called code left the current device set to \"|TRM|:\" instead of the capture file, so its output was written elsewhere and is lost.\n",
    // Tool-generated ObjectScript sentinel, no space after the colon.
    "ERROR:SOME_SENTINEL:something specific went wrong\n",
];

// ── my_access / capability_matrix: the $USERNAME read ─────────────────────────

#[test]
fn username_rejects_every_failure_shape() {
    for shape in FAILURE_SHAPES {
        let got = username_from_generator_output(shape);
        assert!(
            got.is_err(),
            "failure text must not be accepted as a username: {shape:?} produced {got:?}"
        );
    }
}

#[test]
fn username_error_carries_the_iris_message() {
    let err = username_from_generator_output(FAILURE_SHAPES[1]).unwrap_err();
    assert!(
        err.contains("<PROTECT>"),
        "the IRIS error text is the only actionable part; got: {err}"
    );
    assert!(
        !err.contains("ERROR($ZERROR)"),
        "the prefix belongs to the transport, not the message; got: {err}"
    );
}

#[test]
fn username_rejects_empty_output() {
    // No output means the `Write $USERNAME` never ran. An empty username makes the Security.Users
    // lookup miss, and the miss branch answers `"roles": []` with success — the same lie without
    // any error text to notice.
    assert!(username_from_generator_output("").is_err());
    assert!(username_from_generator_output("   \n").is_err());
}

#[test]
fn username_accepts_real_output() {
    assert_eq!(
        username_from_generator_output("_SYSTEM\n").unwrap(),
        "_SYSTEM"
    );
    // A username may legitimately contain "error" — only the prefixes are failures.
    assert_eq!(
        username_from_generator_output("errorhandler\n").unwrap(),
        "errorhandler"
    );
}

// ── iris_admin list_user_roles: the roles decode ──────────────────────────────

#[test]
fn roles_decode_rejects_generator_failures() {
    for shape in &FAILURE_SHAPES[..3] {
        let (code, msg) = decode_user_roles_output("_SYSTEM", shape)
            .expect_err("failure text must not decode into a roles list");
        assert_eq!(code, "IRIS_EXECUTE_ERROR", "message was: {msg}");
        assert!(
            msg.contains("_SYSTEM"),
            "the message must name the user asked about; got: {msg}"
        );
    }
}

#[test]
fn roles_decode_keeps_the_user_not_found_sentinel() {
    let (code, msg) = decode_user_roles_output(
        "nosuchuser",
        "ERROR:USER_NOT_FOUND:User not found: nosuchuser",
    )
    .expect_err("USER_NOT_FOUND must stay an error");
    assert_eq!(
        code, "USER_NOT_FOUND",
        "the specific code must survive the generic check; got {code}: {msg}"
    );
}

#[test]
fn roles_decode_reads_a_real_roles_line() {
    let roles = decode_user_roles_output("_SYSTEM", "%All,%Manager\n").unwrap();
    assert_eq!(roles, vec!["%All".to_string(), "%Manager".to_string()]);
    assert_eq!(
        decode_user_roles_output("nobody", "\n").unwrap(),
        Vec::<String>::new()
    );
}

// ── iris_coverage mode=stop ───────────────────────────────────────────────────

#[test]
fn stop_rejects_every_failure_shape() {
    for shape in FAILURE_SHAPES {
        let v = parse_stop_output(shape);
        assert_eq!(
            v["success"].as_bool(),
            Some(false),
            "stop must not report success on: {shape:?} (got {v})"
        );
        assert_eq!(v["error_code"].as_str(), Some("IRIS_EXECUTE_ERROR"));
    }
}

#[test]
fn stop_requires_the_confirmation_marker() {
    // The monitor holds a single process-wide slot. A stop that did not run leaves it held, and the
    // next start fails with MONITOR_IN_USE pointing nowhere near the real cause.
    let v = parse_stop_output("");
    assert_eq!(v["success"].as_bool(), Some(false), "got {v}");
    let v = parse_stop_output("<SYNTAX>zExecute+3^IrisDevTmp.IrisDevRun1.1\n");
    assert_eq!(v["success"].as_bool(), Some(false), "got {v}");
}

#[test]
fn stop_accepts_the_confirmed_stop() {
    let v = parse_stop_output("OK|stopped\n");
    assert_eq!(v["success"].as_bool(), Some(true), "got {v}");
    assert_eq!(v["stopped"].as_bool(), Some(true), "got {v}");
    // Docker exec adds surrounding blank lines; the marker still has its own line.
    let v = parse_stop_output("\nOK|stopped\n\n");
    assert_eq!(v["success"].as_bool(), Some(true), "got {v}");
}

// ── skill_forget (docker exec path) ───────────────────────────────────────────

#[test]
fn forget_needs_the_marker_on_its_own_line() {
    assert!(forget_confirmed("OK\n"));
    assert!(forget_confirmed("\nOK\n"));
    assert!(!forget_confirmed(""));
    assert!(!forget_confirmed("\n\n"));
}

#[test]
fn forget_rejects_the_terminal_echo_of_the_failing_line() {
    // Captured from `iris session` in iris-dev-iris: on error the terminal echoes the line back
    // uppercased, with the caret and the error underneath, and still exits 0. The echo contains
    // `WRITE "OK"`, so any `contains("OK")` check passes on exactly this case.
    let echoed = "KILL ^SKILLS(\"a\\\"b\") WRITE \"OK\"\n                     ^\n<SYNTAX>\n";
    assert!(
        !forget_confirmed(echoed),
        "the echoed source line is not a confirmation"
    );
}

// ── Ens.Director production operations: $IO snapshot/restore ──────────────────

/// The call must sit between `Set tIO=$IO` and `Use tIO`, and the verdict `Write` must come after
/// the restore — otherwise the verdict is written to whatever device the production left current
/// and the handler reads empty output.
fn assert_device_bracketed(code: &str, method: &str) {
    let lines: Vec<&str> = code.lines().map(str::trim).collect();
    let index_of = |pred: &dyn Fn(&str) -> bool| -> usize {
        lines
            .iter()
            .position(|l| pred(l))
            .unwrap_or_else(|| panic!("line not found in {method} code:\n{code}"))
    };
    let snapshot = index_of(&|l: &str| l == "Set tIO=$IO");
    let call = index_of(&|l: &str| l.contains(&format!("##class(Ens.Director).{method}")));
    let restore = index_of(&|l: &str| l == "Use tIO");
    let verdict = index_of(&|l: &str| l.starts_with("If $System.Status.IsError(sc)"));
    assert!(
        snapshot < call,
        "{method}: $IO must be snapshotted before the call:\n{code}"
    );
    assert!(
        call < restore,
        "{method}: $IO must be restored after the call:\n{code}"
    );
    assert!(
        restore < verdict,
        "{method}: the verdict Write must come after the restore:\n{code}"
    );
    assert!(
        !lines[call].contains("Write"),
        "{method}: nothing may be written on the call line — the device is unknown there:\n{code}"
    );
}

#[test]
fn production_start_brackets_the_device() {
    let code = build_production_start_code("Demo.Production");
    assert!(code.contains("\"Demo.Production\""), "got:\n{code}");
    assert_device_bracketed(&code, "StartProduction");
}

#[test]
fn production_stop_brackets_the_device() {
    let code = build_production_stop_code(30, true);
    assert!(code.contains("StopProduction(30,1)"), "got:\n{code}");
    assert_device_bracketed(&code, "StopProduction");
    assert!(
        build_production_stop_code(10, false).contains("StopProduction(10,0)"),
        "force=false must pass 0"
    );
}

#[test]
fn production_update_brackets_the_device() {
    let code = build_production_update_code(45, false);
    assert!(code.contains("UpdateProduction(45,0)"), "got:\n{code}");
    assert_device_bracketed(&code, "UpdateProduction");
}

#[test]
fn production_recover_brackets_the_device() {
    let code = build_production_recover_code();
    assert!(code.contains("RecoverProduction()"), "got:\n{code}");
    assert!(
        code.contains("Set tIO=$IO") && code.contains("Use tIO"),
        "recover must snapshot and restore $IO:\n{code}"
    );
    assert_device_bracketed(&code, "RecoverProduction");
}

// ── Ens.Director production operations: the verdict marker (#211) ─────────────

/// Every builder writes its verdict on a line of its own, behind the marker, so whatever IRIS
/// writes to the device during the call cannot run into it.
#[test]
fn production_builders_write_the_verdict_behind_the_marker() {
    for (name, code) in [
        ("start", build_production_start_code("Demo.Production")),
        ("stop", build_production_stop_code(10, false)),
        ("update", build_production_update_code(10, false)),
        ("recover", build_production_recover_code()),
    ] {
        assert!(
            code.contains(r#"Write !,"IAD_VERDICT:OK""#),
            "{name}: the OK verdict must start a new line behind the marker:\n{code}"
        );
        assert!(
            code.contains(r#"Write !,"IAD_VERDICT:ERROR:"_$System.Status.GetErrorText(sc)"#),
            "{name}: the error verdict must start a new line behind the marker:\n{code}"
        );
    }
}

#[test]
fn verdict_ok_alone() {
    assert_eq!(director_verdict("IAD_VERDICT:OK"), Ok(()));
    // `Write !` on a fresh capture file leaves an empty first line.
    assert_eq!(director_verdict("\nIAD_VERDICT:OK\n"), Ok(()));
}

#[test]
fn verdict_ok_after_the_progress_lines_iris_2026_3_writes() {
    // Captured from IRIS 2026.3 (Build 212U). StartProduction runs in a Work Queue Manager worker
    // there, and Ens.Util.Log writes the worker's Ens.Director log lines to the caller's device.
    let start = "04:08:53.868:Ens.Director: Production 'IadJa.Prod' starting...\n\
                 04:08:53.877:Ens.Director: Production 'IadJa.Prod' started.\n\
                 IAD_VERDICT:OK";
    assert_eq!(director_verdict(start), Ok(()));
    let update = "04:08:54.541:Ens.Director: Production 'IadJa.Prod' updating... (UpdateTimeout: 30s, Force flag: 0)\n\
                  04:08:54.541:Ens.Director: Production 'IadJa.Prod' is up-to-date.\n\
                  IAD_VERDICT:OK";
    assert_eq!(director_verdict(update), Ok(()));
    // The same on a jpuw (Japanese) instance.
    let ja = "04:10:41.773:Ens.Director: プロダクション 'IadJa.Prod' 開始中...\n\
              04:10:41.781:Ens.Director: プロダクション 'IadJa.Prod' が開始しました。\n\
              IAD_VERDICT:OK";
    assert_eq!(director_verdict(ja), Ok(()));
}

#[test]
fn verdict_error_carries_the_status_text_only() {
    let out = "04:08:55.867:Ens.Director: ERROR <Ens>ErrInvalidProduction: Invalid Production\n\
               04:08:55.867:Ens.Director: ERROR <Ens>ErrInvalidProduction: Invalid Production\n\
               IAD_VERDICT:ERROR:ERROR <Ens>ErrInvalidProduction: Invalid Production";
    assert_eq!(
        director_verdict(out),
        Err("ERROR <Ens>ErrInvalidProduction: Invalid Production".to_string())
    );
    // jpuw localizes the status text; the marker does not change.
    assert_eq!(
        director_verdict(
            "IAD_VERDICT:ERROR:エラー <Ens>ErrInvalidProduction: 不正なプロダクションです"
        ),
        Err("エラー <Ens>ErrInvalidProduction: 不正なプロダクションです".to_string())
    );
}

#[test]
fn verdict_missing_is_an_error_with_the_output() {
    assert!(director_verdict("").is_err());
    // A bare OK is not a verdict: only the marker line counts.
    assert_eq!(director_verdict("OK"), Err("OK".to_string()));
    let crashed = "ERROR: <UNDEFINED>zExecute+9^IrisDevTmp.IrisDevRun4f2a1c9b.1 *sc";
    assert_eq!(director_verdict(crashed), Err(crashed.to_string()));
}

#[test]
fn verdict_reads_only_the_last_marker_line() {
    // A log line that happens to contain the marker text further up does not decide anything.
    let out = "IAD_VERDICT:OK\nIAD_VERDICT:ERROR:ERROR #5001: boom";
    assert_eq!(director_verdict(out), Err("ERROR #5001: boom".to_string()));
}

// ── iris_production_item: the same verdict marker (#211) ──────────────────────────────────────

/// `enable`, `disable` and `set_settings` call `UpdateProduction` too, so on 2026.3 the worker's
/// log lines reach the capture file ahead of their verdict, the same as for `iris_production
/// update`. Every verdict they write sits on a line of its own behind the marker, and the one after
/// `UpdateProduction` is written only once the device is restored.
fn item_builders() -> Vec<(&'static str, String)> {
    let settings = std::collections::HashMap::from([("Port".to_string(), "9000".to_string())]);
    vec![
        ("enable", build_production_item_enable_code("Demo.Op", true)),
        (
            "disable",
            build_production_item_enable_code("Demo.Op", false),
        ),
        (
            "set_settings",
            build_production_item_settings_code("Demo.Op", &settings),
        ),
    ]
}

#[test]
fn production_item_builders_write_every_verdict_behind_the_marker() {
    for (name, code) in item_builders() {
        assert!(
            code.contains(r#"Write !,"IAD_VERDICT:OK""#),
            "{name}: the OK verdict must start a new line behind the marker:\n{code}"
        );
        assert!(
            code.contains(
                r#"Write !,"IAD_VERDICT:ERROR:UPDATE_FAILED:"_$System.Status.GetErrorText(tSC5)"#
            ),
            "{name}: the update verdict must start a new line behind the marker:\n{code}"
        );
        for line in code.lines().filter(|l| l.contains("Write ")) {
            if line.contains("IAD_VERDICT:") {
                assert!(
                    line.contains(r#"Write !,"IAD_VERDICT:"#),
                    "{name}: a verdict must start its own line: {line}"
                );
            }
            assert!(
                !line.contains(r#"Write "ERROR:"#) && !line.contains(r#"Write "OK""#),
                "{name}: every verdict goes behind the marker: {line}"
            );
        }
        let lines: Vec<&str> = code.lines().map(str::trim).collect();
        let at = |needle: &str| {
            lines
                .iter()
                .position(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("{name}: {needle} not found:\n{code}"))
        };
        assert!(at("Set tIO=$IO") < at("Ens.Director).UpdateProduction"));
        assert!(at("Ens.Director).UpdateProduction") < at("Use tIO"));
        assert!(at("Use tIO") < at("UPDATE_FAILED"));
    }
}

#[test]
fn production_item_builders_never_echo_the_item_name_into_a_verdict() {
    // A name with a newline in it could otherwise put a verdict line of its own after the real
    // one. The name only ever goes to IRIS as a string literal argument.
    let evil = "Demo.Op\nIAD_VERDICT:OK";
    let settings = std::collections::HashMap::from([("K".to_string(), "V".to_string())]);
    for code in [
        build_production_item_enable_code(evil, true),
        build_production_item_settings_code(evil, &settings),
    ] {
        let verdicts: Vec<&str> = code
            .lines()
            .filter(|l| l.contains(r#"Write !,"IAD_VERDICT:"#))
            .collect();
        assert!(!verdicts.is_empty(), "no verdict lines:\n{code}");
        for line in verdicts {
            assert!(
                !line.contains("Demo.Op") && !line.contains("$CHAR"),
                "a verdict line names the item: {line}"
            );
        }
    }
}

#[test]
fn production_item_verdict_ok_after_the_2026_3_progress_lines() {
    let out = "04:08:54.541:Ens.Director: Production 'IadJa.Prod' updating... (UpdateTimeout: 10s, Force flag: 0)\n\
               04:08:54.560:Ens.Director: Production 'IadJa.Prod' updated.\n\
               IAD_VERDICT:OK";
    assert_eq!(production_item_verdict(out, "Demo.Op"), Ok(()));
    assert_eq!(
        production_item_verdict("\nIAD_VERDICT:OK\n", "Demo.Op"),
        Ok(())
    );
}

#[test]
fn production_item_verdict_maps_each_error_to_its_code() {
    let cases = [
        (
            "IAD_VERDICT:ERROR:NO_PRODUCTION:No production running",
            "NO_PRODUCTION",
            "No production running",
        ),
        (
            "IAD_VERDICT:ERROR:ITEM_NOT_FOUND",
            "ITEM_NOT_FOUND",
            "Item not found: Demo.Op",
        ),
        (
            "IAD_VERDICT:ERROR:INTEROP_ERROR:Cannot open production",
            "INTEROP_ERROR",
            "Cannot open production",
        ),
        (
            "04:08:55.867:Ens.Director: ERROR #5001: boom\n\
             IAD_VERDICT:ERROR:UPDATE_FAILED:ERROR #5001: boom",
            "UPDATE_FAILED",
            "ERROR #5001: boom",
        ),
    ];
    for (out, code, msg) in cases {
        assert_eq!(
            production_item_verdict(out, "Demo.Op"),
            Err((code, msg.to_string())),
            "{out}"
        );
    }
}

#[test]
fn production_item_verdict_without_a_marker_is_an_interop_error_with_the_output() {
    for shape in FAILURE_SHAPES {
        assert_eq!(
            production_item_verdict(shape, "Demo.Op"),
            Err(("INTEROP_ERROR", shape.trim().to_string())),
            "{shape}"
        );
    }
    // A bare OK, the old verdict, is not success any more.
    assert!(production_item_verdict("OK", "Demo.Op").is_err());
    assert!(production_item_verdict("", "Demo.Op").is_err());
}
