//! Issue 234, live: a write or delete that IRIS refuses is an error whatever the instance's locale.
//!
//! Atelier answers such a request with HTTP 200, an empty `status.errors`, and the reason in
//! `result.status`. Under `jpuw` that reason starts with `エラー` instead of `ERROR`, and before the
//! fix `iris_doc` and `iris_compile` read it as success. The assertions hold under any locale; on
//! a `jpuw` instance they fail without the fix.
//!
//! The fixture is a throwaway account, `IadUser234` with `%All` and a password made for the run, and a
//! throwaway source-control class, `Iad234.ScmHook`, installed in a scratch
//! namespace `IAD234SC` that shares the USER database. It refuses saves and deletes of
//! `Iad234.Target` while `^Iad234Block` is 1. Everything is put back when the fixture is dropped,
//! a failed assertion included.
//!
//! Run:
//!
//! ```text
//! cargo test --features testing --test integration jpuw_error_prefix_234 -- --ignored --test-threads=1
//! ```

use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
use iris_agentic_dev_core::testing::{iris_client, EnvGuard, LiveTarget};
use iris_agentic_dev_core::tools::{IrisTools, Toolset};
use serde_json::{json, Value};

const NS: &str = "IAD234SC";
const USER: &str = "IadUser234";
const HOOK: &str = "Iad234.ScmHook";
const TARGET: &str = "Iad234.Target";
const TARGET_DOC: &str = "Iad234.Target.cls";
const TARGET_BODY: &str = "Class Iad234.Target Extends %RegisteredObject\n{\n}\n";

const HOOK_SOURCE: &[&str] = &[
    "Class Iad234.ScmHook Extends %Studio.SourceControl.Base",
    "{",
    "Method OnBeforeSave(InternalName As %String, Location As %String = \"\", Object As %RegisteredObject = {$$$NULLOREF}) As %Status",
    "{",
    "  If $Get(^Iad234Block), InternalName [ \"Iad234.Target\" Quit $$$ERROR($$$GeneralError, \"blocked by Iad234.ScmHook\")",
    "  Quit $$$OK",
    "}",
    "Method OnBeforeDelete(InternalName As %String) As %Status",
    "{",
    "  If $Get(^Iad234Block), InternalName [ \"Iad234.Target\" Quit $$$ERROR($$$GeneralError, \"blocked by Iad234.ScmHook\")",
    "  Quit $$$OK",
    "}",
    "Method UserAction(Type As %Integer, Name As %String, InternalName As %String, SelectedText As %String, ByRef Action As %String, ByRef Target As %String, ByRef Msg As %String, ByRef Reload As %Boolean) As %Status",
    "{",
    "  Set Action = 0, Target = \"\", Msg = \"\", Reload = 0",
    "  Quit $$$OK",
    "}",
    "}",
];

fn session(ns: &str, code: &str) -> String {
    LiveTarget::from_env().session(ns, code)
}

fn scratch_password() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or_default();
    format!("Iad{}x{nanos}", std::process::id())
}

fn conn(password: &str) -> IrisConnection {
    IrisConnection::new(
        LiveTarget::from_env().base_url(),
        NS,
        USER,
        password,
        DiscoverySource::EnvVar,
    )
}

/// The scratch namespace with the hook installed; puts everything back on drop.
struct Fixture {
    tools: IrisTools,
}

impl Fixture {
    async fn new() -> Self {
        LiveTarget::from_env().assert_running();
        // A run killed before its cleanup leaves the namespace, the classes and the account behind.
        cleanup();
        let out = session(
            "%SYS",
            &format!(
                "Set p(\"Globals\")=\"USER\",p(\"Routines\")=\"USER\" Write \"NS:\",##class(Config.Namespaces).Create(\"{NS}\",.p),!"
            ),
        );
        assert!(out.contains("NS:1"), "scratch namespace not created: {out}");
        let password = scratch_password();
        let out = session(
            "%SYS",
            &format!(
                "Write \"USER:\",##class(Security.Users).Create(\"{USER}\",\"%All\",\"{password}\"),!"
            ),
        );
        assert!(out.contains("USER:1"), "scratch account not created: {out}");

        let base_url = LiveTarget::from_env().base_url();
        let client = iris_client(USER, &password);
        let put = client
            .put(format!("{base_url}/api/atelier/v1/{NS}/doc/{HOOK}.cls"))
            .basic_auth(USER, Some(&password))
            .json(&json!({"enc": false, "content": HOOK_SOURCE}))
            .send()
            .await
            .expect("PUT hook");
        assert!(put.status().is_success(), "PUT hook: {}", put.status());
        let compile: Value = client
            .post(format!(
                "{base_url}/api/atelier/v1/{NS}/action/compile?flags=cuk"
            ))
            .basic_auth(USER, Some(&password))
            .json(&json!([format!("{HOOK}.cls")]))
            .send()
            .await
            .expect("compile hook")
            .json()
            .await
            .unwrap();
        assert!(
            compile["status"]["errors"]
                .as_array()
                .is_some_and(|e| e.is_empty()),
            "hook did not compile: {compile}"
        );
        let set = session(
            NS,
            &format!(
                "Write \"SET:\",##class(%Studio.SourceControl.Interface).SourceControlClassSet(\"{HOOK}\",\"{NS}\"),!"
            ),
        );
        assert!(set.contains("SET:1"), "hook not installed: {set}");

        Fixture {
            tools: IrisTools::for_test_gates_open(Some(conn(&password)), Toolset::Merged).unwrap(),
        }
    }

    fn block(&self, on: bool) {
        let v = if on { 1 } else { 0 };
        let out = session(
            NS,
            &format!("Set ^Iad234Block={v} Write \"BLOCK:\",^Iad234Block,!"),
        );
        assert!(out.contains(&format!("BLOCK:{v}")), "block not set: {out}");
    }

    fn target_exists(&self) -> bool {
        let out = session(
            NS,
            &format!("Write \"EXISTS:\",##class(%Library.RoutineMgr).Exists(\"{TARGET_DOC}\"),!"),
        );
        assert!(out.contains("EXISTS:"), "cannot read existence: {out}");
        out.contains("EXISTS:1")
    }

    async fn call(&self, tool: &str, args: Value) -> Value {
        body(self.tools.call_gated(tool, args).await)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        cleanup();
    }
}

/// Unset the namespace's source-control class, delete the classes, the global, the scratch
/// namespace and the scratch account. Safe to run when nothing is there.
fn cleanup() {
    session(
        "%SYS",
        &format!(
            "If ##class(Config.Namespaces).Exists(\"{NS}\") {{ Do ##class(%Studio.SourceControl.Interface).SourceControlClassSet(\"\",\"{NS}\") }}"
        ),
    );
    session(
        "USER",
        &format!(
            "Do $SYSTEM.OBJ.Delete(\"{TARGET}\",\"/displaylog=0\") Do $SYSTEM.OBJ.Delete(\"{HOOK}\",\"/displaylog=0\") Kill ^Iad234Block"
        ),
    );
    session(
        "%SYS",
        &format!("If ##class(Config.Namespaces).Exists(\"{NS}\") {{ Do ##class(Config.Namespaces).Delete(\"{NS}\") }}"),
    );
    session(
        "%SYS",
        &format!("If ##class(Security.Users).Exists(\"{USER}\") {{ Do ##class(Security.Users).Delete(\"{USER}\") }}"),
    );
}

fn body<E: std::fmt::Debug>(r: Result<rmcp::model::CallToolResult, E>) -> Value {
    let r = r.unwrap();
    if let Some(v) = r.structured_content {
        return v;
    }
    let text = r.content[0].as_text().unwrap().text.clone();
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("not JSON ({e}): {text}"))
}

#[tokio::test]
#[ignore = "needs the live IRIS container (iris-dev-iris, or IRIS_CONTAINER)"]
async fn a_refused_put_is_an_error() {
    let f = Fixture::new().await;
    f.block(true);
    let b = f
        .call(
            "iris_doc",
            json!({"mode": "put", "name": TARGET_DOC, "namespace": NS, "content": TARGET_BODY}),
        )
        .await;
    assert_eq!(b["error_code"], "UPLOAD_FAILED", "{b}");
    assert!(
        b["error"]
            .as_str()
            .unwrap_or("")
            .contains("blocked by Iad234.ScmHook"),
        "{b}"
    );
    assert!(!f.target_exists(), "the refused class is stored: {b}");
}

#[tokio::test]
#[ignore = "needs the live IRIS container (iris-dev-iris, or IRIS_CONTAINER)"]
async fn a_refused_delete_is_an_error() {
    let f = Fixture::new().await;
    f.block(false);
    let put = f
        .call(
            "iris_doc",
            json!({"mode": "put", "name": TARGET_DOC, "namespace": NS, "content": TARGET_BODY}),
        )
        .await;
    assert_eq!(put["success"], true, "setup put: {put}");
    f.block(true);
    let b = f
        .call(
            "iris_doc",
            json!({"mode": "delete", "name": TARGET_DOC, "namespace": NS}),
        )
        .await;
    assert_eq!(b["error_code"], "DELETE_FAILED", "{b}");
    assert!(
        b["error"]
            .as_str()
            .unwrap_or("")
            .contains("blocked by Iad234.ScmHook"),
        "{b}"
    );
    assert!(
        f.target_exists(),
        "the refused delete removed the class: {b}"
    );
}

#[tokio::test]
#[ignore = "needs the live IRIS container (iris-dev-iris, or IRIS_CONTAINER)"]
async fn a_refused_upload_stops_iris_compile() {
    let f = Fixture::new().await;
    f.block(true);
    // `iris_compile` reads only files inside the project directory, so the file's directory is
    // made the project for this call.
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let mut env = EnvGuard::new();
    env.set("OBJECTSCRIPT_WORKSPACE", &root);
    let path = root.join(TARGET_DOC);
    std::fs::write(&path, TARGET_BODY).unwrap();
    let b = f
        .call(
            "iris_compile",
            json!({"target": path.to_str().unwrap(), "namespace": NS}),
        )
        .await;
    assert_eq!(b["error_code"], "UPLOAD_FAILED", "{b}");
    assert!(!f.target_exists(), "the refused class is stored: {b}");
}

/// The same fixture with nothing blocked: a put and a delete still succeed.
#[tokio::test]
#[ignore = "needs the live IRIS container (iris-dev-iris, or IRIS_CONTAINER)"]
async fn an_allowed_put_and_delete_still_succeed() {
    let f = Fixture::new().await;
    f.block(false);
    let put = f
        .call(
            "iris_doc",
            json!({"mode": "put", "name": TARGET_DOC, "namespace": NS, "content": TARGET_BODY}),
        )
        .await;
    assert_eq!(put["success"], true, "{put}");
    assert!(f.target_exists(), "not stored: {put}");
    let del = f
        .call(
            "iris_doc",
            json!({"mode": "delete", "name": TARGET_DOC, "namespace": NS}),
        )
        .await;
    assert_eq!(del["success"], true, "{del}");
    assert!(!f.target_exists(), "not deleted: {del}");
}
