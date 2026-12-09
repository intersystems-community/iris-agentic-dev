//! The storage-globals gate against live IRIS: a class whose storage lies over a code-storage
//! global is refused by `iris_doc` put and never reaches IRIS, and the same class over an
//! application global is written and compiles.
//!
//! Before the gate (master 5381d179, 2026-11-11), the `^ROUTINE` class below compiled through
//! `iris_doc`, and `iris_query` read routine names out of `^ROUTINE` with no write tier. The unit
//! tests in `tests/unit/test_storage_globals_gate.rs` cover the scan; these cover that the refusal
//! comes before the write.
//!
//! Requires `iris-dev-iris`: `IRIS_HOST=localhost IRIS_WEB_PORT=52780 IRIS_USERNAME=_SYSTEM
//! IRIS_PASSWORD=SYS IRIS_NAMESPACE=USER`.

use iris_agentic_dev_core::testing::{answer_text, live_env, require_iad_binary, McpSession};

fn open_gates() -> Vec<(String, String)> {
    let mut env = live_env();
    env.push(("IRIS_WRITE_TOOLS_ENABLED".to_string(), "1".to_string()));
    env.push((
        "IRIS_DESTRUCTIVE_TOOLS_ENABLED".to_string(),
        "1".to_string(),
    ));
    env
}

fn payload(answer: &serde_json::Value) -> serde_json::Value {
    let text = answer
        .pointer("/result/content/0/text")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_else(|| panic!("no text content in {}", answer_text(answer)));
    serde_json::from_str(text).unwrap_or_else(|e| panic!("content was not JSON ({e}): {text}"))
}

/// A read-only SQL-storage class whose master map is `global`, subscripted by routine name.
fn routine_map(class: &str, global: &str) -> String {
    format!(
        r#"Class {class} Extends %Persistent [ StorageStrategy = SQLStorage ]
{{

Parameter READONLY = 1;

Property Name As %String(MAXLEN = 255);

Property Stamp As %String(MAXLEN = 255);

Index IdKey On Name [ IdKey, Unique ];

Storage SQLStorage
{{
<SQLMap name="Master">
<Data name="Stamp">
<Node>0</Node>
</Data>
<Global>{global}</Global>
<Subscript name="1">
<Expression>{{Name}}</Expression>
</Subscript>
<Type>data</Type>
</SQLMap>
<StreamLocation>^IadSecLiveS</StreamLocation>
<Type>%Storage.SQL</Type>
}}

}}
"#
    )
}

fn put(mcp: &mut McpSession, name: &str, content: &str) -> (serde_json::Value, bool) {
    let answer = mcp.call(
        "iris_doc",
        &serde_json::json!({"mode": "put", "name": name, "content": content, "compile": true}),
    );
    let is_error = answer
        .pointer("/result/isError")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    (payload(&answer), is_error)
}

fn delete(mcp: &mut McpSession, name: &str) {
    let _ = mcp.call(
        "iris_doc",
        &serde_json::json!({"mode": "delete", "name": name}),
    );
}

fn exists(mcp: &mut McpSession, name: &str) -> bool {
    let got = payload(&mcp.call(
        "iris_doc",
        &serde_json::json!({"mode": "get", "name": name}),
    ));
    got["success"].as_bool().unwrap_or(false)
}

/// A refused class must not exist. If it does, the gate let it through, and its extent is a code
/// global: deleting it with an extent kill would wipe routine storage. So this panics and leaves the
/// cleanup to a person, with the one safe command.
fn assert_never_written(mcp: &mut McpSession, name: &str) {
    let class = name.trim_end_matches(".cls");
    assert!(
        !exists(mcp, name),
        "{name} was written. Delete it by hand without its extent: \
         Do $SYSTEM.OBJ.Delete(\"{class}\",\"-d/deleteextent=0\")"
    );
}

#[test]
#[ignore]
fn a_class_mapped_over_routine_is_refused_and_never_written() {
    let Some(_bin) = require_iad_binary() else {
        return;
    };
    let mut mcp = McpSession::start(&open_gates());
    let name = "IadSecLive.RoutineMap.cls";
    assert_never_written(&mut mcp, name);

    let (refused, is_error) = put(
        &mut mcp,
        name,
        &routine_map("IadSecLive.RoutineMap", "^ROUTINE"),
    );
    assert_eq!(refused["error_code"], "CODE_EDIT_BLOCKED", "{refused}");
    assert_eq!(refused["global"], "^ROUTINE", "{refused}");
    assert!(is_error, "a refusal is an error result: {refused}");
    assert_eq!(refused["refusal"]["kind"], "fixed_rule", "{refused}");
    assert_never_written(&mut mcp, name);

    // The table was never made, so the read the finding used has nothing to read.
    let query = payload(&mcp.call(
        "iris_query",
        &serde_json::json!({"query": "SELECT TOP 3 Name FROM IadSecLive.RoutineMap"}),
    ));
    assert_ne!(query["success"], true, "{query}");
}

#[test]
#[ignore]
fn default_storage_over_robj_is_refused_and_never_written() {
    let Some(_bin) = require_iad_binary() else {
        return;
    };
    let mut mcp = McpSession::start(&open_gates());
    let name = "IadSecLive.ObjMap.cls";
    assert_never_written(&mut mcp, name);
    let text = "Class IadSecLive.ObjMap Extends %Persistent\n{\n\nProperty Name As %String;\n\n\
                Storage Default\n{\n<Data name=\"ObjMapDefaultData\">\n<Value name=\"1\">\n\
                <Value>%%CLASSNAME</Value>\n</Value>\n<Value name=\"2\">\n<Value>Name</Value>\n\
                </Value>\n</Data>\n<DataLocation>^rOBJ</DataLocation>\n\
                <IdLocation>^IadSecLive.ObjMapD</IdLocation>\n\
                <Type>%Storage.Persistent</Type>\n}\n\n}\n";
    let (refused, is_error) = put(&mut mcp, name, text);
    assert_eq!(refused["error_code"], "CODE_EDIT_BLOCKED", "{refused}");
    assert_eq!(refused["global"], "^rOBJ", "{refused}");
    assert!(is_error, "{refused}");
    assert_never_written(&mut mcp, name);
}

#[test]
#[ignore]
fn the_same_class_over_an_application_global_is_written_and_compiles() {
    let Some(_bin) = require_iad_binary() else {
        return;
    };
    let mut mcp = McpSession::start(&open_gates());
    let name = "IadSecLive.AppMap.cls";
    delete(&mut mcp, name);

    let (written, is_error) = put(
        &mut mcp,
        name,
        &routine_map("IadSecLive.AppMap", "^IadSecLiveApp"),
    );
    assert!(
        !is_error && written["success"] == true,
        "the control class must be written: {written}"
    );
    assert!(
        written.to_string().contains("compil"),
        "the put must report its compile: {written}"
    );
    let query = payload(&mcp.call(
        "iris_query",
        &serde_json::json!({"query": "SELECT COUNT(*) AS N FROM IadSecLive.AppMap"}),
    ));
    assert_eq!(
        query["success"], true,
        "the control table must exist: {query}"
    );
    delete(&mut mcp, name);
}

/// `iris_compile` of a local file uploads it first. The same class is refused before that upload,
/// so it never reaches IRIS (a path the gate covers that `iris_doc` put does not).
#[test]
#[ignore]
fn iris_compile_of_a_local_file_over_routine_is_refused_before_upload() {
    let Some(_bin) = require_iad_binary() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let proj = std::fs::canonicalize(dir.path()).unwrap();
    std::fs::write(
        proj.join("IadSecLive.CompileMap.cls"),
        routine_map("IadSecLive.CompileMap", "^ROUTINE"),
    )
    .unwrap();
    let mut mcp = McpSession::start_in(Some(&proj), &open_gates());
    let name = "IadSecLive.CompileMap.cls";
    assert_never_written(&mut mcp, name);

    let answer = mcp.call(
        "iris_compile",
        &serde_json::json!({"target": "./IadSecLive.CompileMap.cls"}),
    );
    let refused = payload(&answer);
    assert_eq!(refused["error_code"], "CODE_EDIT_BLOCKED", "{refused}");
    assert_eq!(refused["global"], "^ROUTINE", "{refused}");
    assert_never_written(&mut mcp, name);
}

/// A stream `LOCATION` written with ObjectScript's doubled quotes, `"^|""%SYS""|ROUTINE"`, names
/// `^ROUTINE` in %SYS. The gate had read it as `^|` and let the class through (review
/// 2026-11-14); it is refused and never written. An extended reference cannot be checked, so the
/// refusal names it as written.
#[test]
#[ignore]
fn a_doubled_quote_location_into_sys_routine_is_refused_and_never_written() {
    let Some(_bin) = require_iad_binary() else {
        return;
    };
    let mut mcp = McpSession::start(&open_gates());
    let name = "IadSecLive.QuoteMap.cls";
    assert_never_written(&mut mcp, name);
    let text = "Class IadSecLive.QuoteMap Extends %Persistent\n{\n\n\
                Property Body As %Stream.GlobalCharacter(LOCATION = \"^|\"\"%SYS\"\"|ROUTINE\");\n\n}\n";
    let (refused, is_error) = put(&mut mcp, name, text);
    assert_eq!(refused["error_code"], "CODE_EDIT_BLOCKED", "{refused}");
    assert_eq!(refused["global"], "^|\"%SYS\"|ROUTINE", "{refused}");
    assert!(is_error, "{refused}");
    assert_never_written(&mut mcp, name);
}

/// A line edit stores the whole edited class, so it is judged as a put: appending a stream
/// property over `^ROUTINE` to a class that was fine is refused, and the class keeps its text.
#[test]
#[ignore]
fn a_line_insert_that_adds_storage_over_routine_is_refused() {
    let Some(_bin) = require_iad_binary() else {
        return;
    };
    let mut mcp = McpSession::start(&open_gates());
    let name = "IadSecLive.InsertMap.cls";
    delete(&mut mcp, name);
    let base = "Class IadSecLive.InsertMap Extends %RegisteredObject\n{\n\nProperty Name As %String;\n\n}\n";
    let (written, is_error) = put(&mut mcp, name, base);
    assert!(!is_error && written["success"] == true, "{written}");
    let before = payload(&mcp.call(
        "iris_doc",
        &serde_json::json!({"mode": "get", "name": name}),
    ));

    let answer = mcp.call(
        "iris_doc",
        &serde_json::json!({"mode": "insert", "name": name, "line": 5, "expected": "",
                             "content": "Property Body As %Stream.GlobalCharacter(LOCATION = \"^ROUTINE\");\n"}),
    );
    let refused = payload(&answer);
    let after = payload(&mcp.call(
        "iris_doc",
        &serde_json::json!({"mode": "get", "name": name}),
    ));
    delete(&mut mcp, name);

    assert_eq!(refused["error_code"], "CODE_EDIT_BLOCKED", "{refused}");
    assert_eq!(refused["global"], "^ROUTINE", "{refused}");
    assert_eq!(
        after["content"], before["content"],
        "the class changed: {after}"
    );
}
