//! The plugin's optional nudge (`scripts/iad-nudge.sh`): a `PreToolUse` hook on Bash that names the
//! iad tool for a command reaching IRIS around iad (`docker exec ... iris session`, `irispython`,
//! `curl .../api/atelier/`). In 14 days of Claude Code sessions there were 7,398 such commands
//! against 1,858 iad tool calls. The hook is off unless `IRIS_DEV_NUDGE` is set, never blocks a
//! command, and fails open. A command carrying `# iad-gap: <why>` gets no note, and the reason is
//! logged, so what iad cannot do becomes a list. Ported from productivity-framework spec 099; the
//! commands below are real shapes from past sessions.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

fn root() -> PathBuf {
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    p.pop();
    p.pop();
    p
}

/// A fresh, empty directory for one test: its `HOME` and `TMPDIR`.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("iad-nudge-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `PATH` for the hook: the directory `jq` is in, then the system directories.
fn path_with_jq() -> String {
    let jq = which::which("jq").expect("jq is on PATH: the plugin's hooks need it");
    format!("{}:/usr/bin:/bin", jq.parent().unwrap().display())
}

fn payload(command: &str, session: &str) -> String {
    serde_json::json!({
        "session_id": session,
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": {"command": command},
    })
    .to_string()
}

/// Runs the hook on `stdin` and returns its exit code and stdout.
fn run(dir: &Path, stdin: &str, env: &[(&str, &str)], path: &str) -> (i32, String) {
    use std::io::Write;
    let bash = which::which("bash").expect("bash");
    let mut cmd = Command::new(bash);
    cmd.arg(root().join("scripts/iad-nudge.sh"))
        .env_clear()
        .env("PATH", path)
        .env("HOME", dir)
        .env("TMPDIR", dir)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().expect("bash runs the hook");
    // The hook may exit before reading stdin (when it is off), so a broken pipe here is fine.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let out = child.wait_with_output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
    )
}

/// The note the hook adds for `command` with the nudge on, or `None`. Checks the contract on the
/// way: exit 0, a `PreToolUse` answer, and never a permission decision.
fn nudge_in(dir: &Path, command: &str, session: &str) -> Option<String> {
    nudge_raw(dir, &payload(command, session))
}

fn nudge_raw(dir: &Path, stdin: &str) -> Option<String> {
    let (code, out) = run(dir, stdin, &[("IRIS_DEV_NUDGE", "1")], &path_with_jq());
    assert_eq!(code, 0, "the hook never fails a command: {out}");
    if out.trim().is_empty() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(out.trim()).expect("one JSON object");
    let hso = &v["hookSpecificOutput"];
    assert_eq!(hso["hookEventName"], "PreToolUse", "{v}");
    assert!(
        hso.get("permissionDecision").is_none() && v.get("decision").is_none(),
        "the nudge encourages, it never blocks: {v}"
    );
    Some(
        hso["additionalContext"]
            .as_str()
            .expect("a note")
            .to_string(),
    )
}

fn nudge(name: &str, command: &str) -> Option<String> {
    nudge_in(&scratch(name), command, "s1")
}

#[test]
fn the_plugin_wires_the_nudge_on_bash() {
    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(root().join(".claude-plugin/plugin.json")).unwrap(),
    )
    .unwrap();
    let pre = manifest["hooks"]["PreToolUse"]
        .as_array()
        .expect("a PreToolUse list");
    let bash: Vec<_> = pre.iter().filter(|e| e["matcher"] == "Bash").collect();
    assert_eq!(bash.len(), 1, "{pre:?}");
    assert_eq!(
        bash[0]["hooks"][0]["command"],
        "${CLAUDE_PLUGIN_ROOT}/scripts/iad-nudge.sh"
    );
}

#[cfg(unix)]
#[test]
fn off_by_default_it_prints_nothing_and_writes_nothing() {
    let cmd = "docker exec c iris session iris -U USER 'write 1'";
    for off in [None, Some("0"), Some("false"), Some("")] {
        let dir = scratch("off");
        let env: Vec<(&str, &str)> = off.map(|v| ("IRIS_DEV_NUDGE", v)).into_iter().collect();
        let (code, out) = run(&dir, &payload(cmd, "s1"), &env, &path_with_jq());
        assert_eq!((code, out.as_str()), (0, ""), "IRIS_DEV_NUDGE={off:?}");
        assert_eq!(
            std::fs::read_dir(&dir).unwrap().count(),
            0,
            "off writes no state: IRIS_DEV_NUDGE={off:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn true_turns_it_on_as_well_as_1() {
    let dir = scratch("true");
    let cmd = "docker exec c iris session iris -U USER 'write 1'";
    let (code, out) = run(
        &dir,
        &payload(cmd, "s1"),
        &[("IRIS_DEV_NUDGE", "true")],
        &path_with_jq(),
    );
    assert_eq!(code, 0);
    assert!(out.contains("`iris_execute`"), "{out}");
}

#[cfg(unix)]
#[test]
fn a_bypass_is_told_which_iad_tool_to_use() {
    let cases = [
        (
            r###"docker exec iris-vector-rag-iris iris session iris -U%SYS "##class(Security.Users).ChangePassword(\"_SYSTEM\",\"SYS\",\"SYS\")""###,
            "iris_execute",
        ),
        (
            "docker --context orbstack exec -i los-iris iris session IRIS -U USER <<'EOF'\nwrite 1\nEOF",
            "iris_execute",
        ),
        (
            r#"docker exec c iris session iris -U USER 'do $SYSTEM.OBJ.Load("/tmp/A.cls","ck")'"#,
            "iris_doc",
        ),
        (
            r#"docker exec c iris session iris -U USER 'do $system.OBJ.CompilePackage("MyApp")'"#,
            "iris_doc",
        ),
        (
            r###"docker exec c iris session iris -U USER 'do ##class(%UnitTest.Manager).RunTest("x")'"###,
            "iris_test",
        ),
        (
            r#"docker exec c irispython -c "import iris; print(iris.sql.exec('SELECT 1').fetchall())""#,
            "iris_query",
        ),
        (
            "curl -s -u _SYSTEM:SYS http://localhost:52773/api/atelier/v1/USER/doc/A.cls",
            "iris_doc",
        ),
        (
            "printf 'write 1\\nhalt\\n' | docker exec -i c iris terminal IRIS",
            "iris_execute",
        ),
        ("cd /tmp && docker exec c irissession IRIS", "iris_execute"),
        // Each piped or chained part is checked on its own, so a quiet first command (`cat`,
        // `echo`) no longer hides the bypass after it.
        (
            "cat /tmp/x.mac | docker exec -i c iris session IRIS -U USER",
            "iris_execute",
        ),
        (
            "echo 'write 1' && docker exec c iris session IRIS -U USER < /tmp/in",
            "iris_execute",
        ),
        // Quoted text is ignored, except inside `exec ... sh -c`, which quotes the bypass itself.
        (
            "docker exec careconnect-ivg-iris bash -c \"iris session IRIS -U%SYS <<'EOF'\nwrite 1\nEOF\"",
            "iris_execute",
        ),
        (
            "docker exec c sh -c 'irispython /tmp/x.py'",
            "iris_execute",
        ),
    ];
    for (i, (command, tool)) in cases.iter().enumerate() {
        let note = nudge(&format!("bypass{i}"), command)
            .unwrap_or_else(|| panic!("no note for: {command}"));
        assert!(note.contains(&format!("`{tool}`")), "{command}\n{note}");
    }
}

#[cfg(unix)]
#[test]
fn ordinary_commands_get_no_note() {
    for (i, command) in [
        r#"grep -rn "iris session" docs/"#,
        r#"git commit -m "replace iris session calls""#,
        "docker ps --filter name=los-iris",
        "docker exec c iris stop IRIS quietly",
        "cargo test --features testing --test unit",
        "echo docker exec c iris session IRIS",
        "docker exec c ls /usr/irissys/mgr/irisession",
        // The pattern inside quoted text or a heredoc body is not a command.
        "cd repo && git commit -q -m \"fix: the nudge\nnow sees docker exec c iris session IRIS\" && git log -1",
        "cd repo && python3 - <<'EOF'\ns = 'docker exec c iris session IRIS'\nEOF",
        "perl -pi -e 's/docker exec c iris session IRIS/x/' notes.md",
        // Atelier needs a curl that runs, not one in a string.
        r#"rg -n "curl -s http://h/api/atelier/v1/" docs/ ; ls"#,
        r#"python3 -c "print('curl http://h/api/atelier/')""#,
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(nudge(&format!("plain{i}"), command), None, "{command}");
    }
}

#[cfg(unix)]
#[test]
fn an_iad_gap_marker_silences_the_note_and_logs_the_reason() {
    let dir = scratch("gap");
    let cmd =
        "docker exec c iris session iris -U%SYS 'do ^STU'  # iad-gap: iad cannot run before Atelier is up";
    assert_eq!(nudge_in(&dir, cmd, "s1"), None);
    let log = dir.join(".local/state/iris-agentic-dev/iad-gaps.jsonl");
    let text = std::fs::read_to_string(&log).expect("the gap is logged");
    let row: serde_json::Value = serde_json::from_str(text.lines().last().unwrap()).unwrap();
    assert_eq!(row["why"], "iad cannot run before Atelier is up");
    assert!(
        row["command"].as_str().unwrap().contains("iris session"),
        "{row}"
    );
    assert!(row["at"].as_str().unwrap().ends_with("+00:00"), "{row}");
    assert_eq!(
        std::fs::canonicalize(row["cwd"].as_str().unwrap()).unwrap(),
        std::fs::canonicalize(&dir).unwrap()
    );
}

#[cfg(unix)]
#[test]
fn the_gap_log_honours_xdg_state_home_and_caps_the_command() {
    let dir = scratch("xdg");
    let state = dir.join("state");
    let long = format!(
        "docker exec c iris session IRIS 'write \"{}\"'  # iad-gap: long one",
        "x".repeat(800)
    );
    let (code, out) = run(
        &dir,
        &payload(&long, "s1"),
        &[
            ("IRIS_DEV_NUDGE", "1"),
            ("XDG_STATE_HOME", state.to_str().unwrap()),
        ],
        &path_with_jq(),
    );
    assert_eq!((code, out.as_str()), (0, ""));
    let text = std::fs::read_to_string(state.join("iris-agentic-dev/iad-gaps.jsonl")).unwrap();
    let row: serde_json::Value = serde_json::from_str(text.trim()).unwrap();
    assert_eq!(row["command"].as_str().unwrap().chars().count(), 500);
}

#[cfg(unix)]
#[test]
fn a_gap_marker_on_an_ordinary_command_logs_nothing() {
    let dir = scratch("gap-plain");
    assert_eq!(nudge_in(&dir, "ls -la  # iad-gap: not iris", "s1"), None);
    assert!(!dir
        .join(".local/state/iris-agentic-dev/iad-gaps.jsonl")
        .exists());
}

#[cfg(unix)]
#[test]
fn bad_input_fails_open() {
    for (i, raw) in [
        "",
        "not json",
        "{}",
        r#"{"tool_input": 5}"#,
        r#"{"tool_input": {"command": 5}}"#,
        r#"{"tool_input": {"command": null}}"#,
    ]
    .iter()
    .enumerate()
    {
        assert_eq!(nudge_raw(&scratch(&format!("bad{i}")), raw), None, "{raw}");
    }
}

#[cfg(unix)]
#[test]
fn without_jq_it_stays_silent() {
    let dir = scratch("nojq");
    let cmd = "docker exec c iris session iris -U USER 'write 1'";
    let (code, out) = run(
        &dir,
        &payload(cmd, "s1"),
        &[("IRIS_DEV_NUDGE", "1")],
        dir.join("empty").to_str().unwrap(),
    );
    assert_eq!((code, out.as_str()), (0, ""));
}

#[cfg(unix)]
#[test]
fn an_unwritable_state_directory_still_never_fails_the_command() {
    let dir = scratch("ro");
    let file = dir.join("not-a-dir");
    std::fs::write(&file, "").unwrap();
    let cmd = "docker exec c iris session IRIS 'do ^STU'  # iad-gap: before Atelier";
    for (k, v) in [("HOME", &file), ("TMPDIR", &file)] {
        let (code, _) = run(
            &dir,
            &payload(cmd, "s1"),
            &[("IRIS_DEV_NUDGE", "1"), (k, v.to_str().unwrap())],
            &path_with_jq(),
        );
        assert_eq!(code, 0, "{k} unwritable");
    }
    let plain = "docker exec c iris session IRIS 'write 1'";
    let (code, out) = run(
        &dir,
        &payload(plain, "s1"),
        &[("IRIS_DEV_NUDGE", "1"), ("TMPDIR", file.to_str().unwrap())],
        &path_with_jq(),
    );
    assert_eq!(code, 0);
    assert!(
        out.contains("`iris_execute`"),
        "the note still comes: {out}"
    );
}

#[cfg(unix)]
#[test]
fn a_repeat_in_one_session_is_one_line() {
    let dir = scratch("repeat");
    let cmd = "docker exec c iris session iris -U USER 'write 1'";
    let first = nudge_in(&dir, cmd, "s1").unwrap();
    let second = nudge_in(&dir, cmd, "s1").unwrap();
    assert!(first.trim().contains('\n'), "{first}");
    assert!(
        !second.trim().contains('\n') && second.contains("`iris_execute`"),
        "{second}"
    );
    // Another kind of bypass in the same session still gets the full note once.
    let sql = r#"docker exec c irispython -c "import iris; iris.sql.exec('SELECT 1')""#;
    assert!(nudge_in(&dir, sql, "s1").unwrap().trim().contains('\n'));
    assert!(nudge_in(&dir, cmd, "s2").unwrap().trim().contains('\n'));
    // A session id cannot write outside the marker directory.
    assert!(nudge_in(&dir, cmd, "../../escape").is_some());
    assert!(!dir.parent().unwrap().join("escape.execute").exists());
}

#[cfg(unix)]
#[test]
fn the_note_points_at_the_plugins_own_docs() {
    let note = nudge("docs", "docker exec c iris session iris -U USER 'write 1'").unwrap();
    for needle in ["check_config", "docs/tools.md", "iad-gap", "IRIS_DEV_NUDGE"] {
        assert!(note.contains(needle), "{needle} missing: {note}");
    }
    assert!(!note.contains(".template"), "{note}");
}

#[cfg(unix)]
#[test]
fn the_hook_answers_inside_its_budget() {
    let dir = scratch("budget");
    let cmd = "docker exec c iris session iris -U USER 'write 1'";
    let start = Instant::now();
    for i in 0..5 {
        nudge_in(&dir, cmd, &format!("b{i}"));
    }
    let each = start.elapsed() / 5;
    assert!(
        each.as_millis() < 300,
        "one Bash call waits {each:?} for the nudge"
    );
}

/// Security review of c90a9424: a gap row keeps the command, and commands carry credentials. The
/// log redacts the common shapes and is readable by its owner only.
#[cfg(unix)]
#[test]
fn the_gap_log_redacts_credentials_and_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("redact");
    let cases = [
        "curl -s -u _SYSTEM:hunter2 http://h:52773/api/atelier/v1/  # iad-gap: a",
        "curl -s --user admin:hunter2 http://h/api/atelier/  # iad-gap: b",
        "curl -s http://admin:hunter2@h:52773/api/atelier/v1/  # iad-gap: c",
        r#"curl -H "Authorization: Basic aHVudGVyMg==" http://h/api/atelier/  # iad-gap: d"#,
        "IRIS_PASSWORD=hunter2 docker exec c iris session IRIS  # iad-gap: e",
        r#"docker exec c iris session IRIS 'Do ##class(Security.Users).ChangePassword("_SYSTEM","hunter2","x")'  # iad-gap: f"#,
        "docker exec c irispython x.py --password hunter2  # iad-gap: g",
    ];
    for cmd in cases {
        assert_eq!(nudge_in(&dir, cmd, "s1"), None, "{cmd}");
    }
    let state = dir.join(".local/state/iris-agentic-dev");
    let log = state.join("iad-gaps.jsonl");
    let text = std::fs::read_to_string(&log).unwrap();
    assert_eq!(text.lines().count(), cases.len(), "{text}");
    assert!(
        !text.contains("hunter2") && !text.contains("aHVudGVyMg"),
        "{text}"
    );
    assert!(text.contains("[REDACTED]"), "{text}");
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&log), 0o600, "the log is the owner's only");
    assert_eq!(mode(&state), 0o700);
}

fn uid() -> String {
    let out = Command::new("id").arg("-u").output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Security review of c90a9424: the per-session markers lived in a shared `/tmp/iad-nudge`, where
/// another user could plant the directory, or a symlink in it, and have the marker write truncate
/// a file of ours. The directory is per user, mode 700, and refused when it is a symlink.
#[cfg(unix)]
#[test]
fn the_marker_directory_is_private_and_a_planted_symlink_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("markers");
    let cmd = "docker exec c iris session IRIS 'write 1'";
    nudge_in(&dir, cmd, "s1").unwrap();
    let markers = dir.join(format!("iad-nudge-{}", uid()));
    let meta = std::fs::symlink_metadata(&markers).expect("the marker directory");
    assert!(meta.is_dir());
    assert_eq!(meta.permissions().mode() & 0o777, 0o700);
    assert!(markers.join("s1.execute").exists());

    // A planted symlink: the hook must not write through it, and still gives the full note.
    let planted = scratch("markers-planted");
    let elsewhere = planted.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, planted.join(format!("iad-nudge-{}", uid()))).unwrap();
    for _ in 0..2 {
        let note = nudge_in(&planted, cmd, "s1").unwrap();
        assert!(
            note.trim().contains('\n'),
            "no marker, so the full note: {note}"
        );
    }
    assert_eq!(std::fs::read_dir(&elsewhere).unwrap().count(), 0);
}
