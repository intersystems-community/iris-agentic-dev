//! #253, live: `iris_test` runs compiled test classes on an instance with no `^UnitTestRoot`.
//!
//! iad gives such a run an empty root of its own. Before #253 it passed the pattern as the spec,
//! `RunTest` found no suite in the empty directory, and the answer was `NO_TESTS_FOUND`. Now the run
//! names the compiled, non-abstract `%UnitTest.TestCase` subclasses the pattern matches.
//!
//! ```text
//! IRIS_HOST=localhost IRIS_WEB_PORT=52780 IRIS_CONTAINER=iris-dev-iris \
//! cargo test --features testing --test integration iris_test_compiled_253 -- --ignored --test-threads=1
//! ```

use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
use iris_agentic_dev_core::testing::LiveTarget;
use iris_agentic_dev_core::tools::{IrisTools, Toolset};
use serde_json::{json, Value};

/// Two test classes in the package and a subpackage, an abstract test class and a class that is not a
/// test. Each test method counts its runs in `^Iad253Ran(<class>)`.
const CLASSES: [(&str, &str); 4] = [
    ("Iad253.T1", "Class Iad253.T1 Extends %UnitTest.TestCase\n{\n\nMethod TestOne()\n{\n    Set ^Iad253Ran($ClassName()) = $Get(^Iad253Ran($ClassName())) + 1\n    Do $$$AssertEquals(1, 1)\n}\n\n}\n"),
    ("Iad253.Sub.T2", "Class Iad253.Sub.T2 Extends %UnitTest.TestCase\n{\n\nMethod TestTwo()\n{\n    Set ^Iad253Ran($ClassName()) = $Get(^Iad253Ran($ClassName())) + 1\n    Do $$$AssertEquals(2, 2)\n}\n\n}\n"),
    ("Iad253.Base", "Class Iad253.Base Extends %UnitTest.TestCase [ Abstract ]\n{\n\nMethod TestBase()\n{\n    Set ^Iad253Ran($ClassName()) = $Get(^Iad253Ran($ClassName())) + 1\n}\n\n}\n"),
    ("Iad253.Util", "Class Iad253.Util\n{\n\nClassMethod One() As %Integer\n{\n    Quit 1\n}\n\n}\n"),
];

fn target() -> LiveTarget {
    LiveTarget::from_env()
}

fn session(code: &str) -> String {
    target().session("USER", code)
}

fn tools(t: &LiveTarget) -> IrisTools {
    let conn = IrisConnection::new(
        t.base_url(),
        "USER",
        &t.username,
        &t.password,
        DiscoverySource::EnvVar,
    );
    IrisTools::for_test_gates_open(Some(conn), Toolset::Merged).unwrap()
}

fn body(r: Result<rmcp::model::CallToolResult, String>) -> Value {
    let r = r.expect("the tool answers");
    if let Some(v) = r.structured_content {
        return v;
    }
    let text = r.content[0].as_text().unwrap().text.clone();
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("not JSON ({e}): {text}"))
}

async fn put_and_compile(t: &LiveTarget) {
    let client = iris_agentic_dev_core::testing::live_client();
    let base = t.base_url();
    for (name, source) in CLASSES {
        let put = client
            .put(format!("{base}/api/atelier/v1/USER/doc/{name}.cls"))
            .basic_auth(&t.username, Some(&t.password))
            .json(&json!({"enc": false, "content": source.lines().collect::<Vec<_>>()}))
            .send()
            .await
            .expect("PUT");
        assert!(put.status().is_success(), "PUT {name}: {}", put.status());
    }
    let docs: Vec<String> = CLASSES.iter().map(|(n, _)| format!("{n}.cls")).collect();
    let compiled: Value = client
        .post(format!(
            "{base}/api/atelier/v1/USER/action/compile?flags=cuk"
        ))
        .basic_auth(&t.username, Some(&t.password))
        .json(&docs)
        .send()
        .await
        .expect("compile")
        .json()
        .await
        .unwrap();
    assert!(
        compiled["status"]["errors"]
            .as_array()
            .is_some_and(|e| e.is_empty()),
        "{compiled}"
    );
}

/// `^UnitTestRoot` as `D|V`, the run counts as `T1,T2,Base`, and the `iad-*` run roots under
/// `<mgr>/Temp`.
fn state() -> (String, String, String) {
    let out = session(
        "Write \"ROOT[\",$Data(^UnitTestRoot)#2,\"|\",$Get(^UnitTestRoot),\"]\",! Write \"RAN[\",+$Get(^Iad253Ran(\"Iad253.T1\")),\",\",+$Get(^Iad253Ran(\"Iad253.Sub.T2\")),\",\",+$Get(^Iad253Ran(\"Iad253.Base\")),\"]\",! Set n=0,d=##class(%File).NormalizeDirectory($System.Util.ManagerDirectory()_\"Temp\"),rs=##class(%ResultSet).%New(\"%File:FileSet\") Do rs.Execute(d,\"iad-*\",,1) While rs.Next() { Set n=n+1 } Write \"RUNS[\",n,\"]\",!",
    );
    let pick = |tag: &str| {
        out.split(&format!("{tag}["))
            .nth(1)
            .and_then(|s| s.split(']').next())
            .unwrap_or_else(|| panic!("no {tag} in: {out}"))
            .to_string()
    };
    (pick("ROOT"), pick("RAN"), pick("RUNS"))
}

fn cleanup(saved_root: &str) {
    session("Kill ^UnitTestRoot,^Iad253Ran Do $SYSTEM.OBJ.DeletePackage(\"Iad253\",\"-d\")");
    if let Some(value) = saved_root.strip_prefix("1|") {
        session(&format!(
            "Set ^UnitTestRoot=\"{}\"",
            value.replace('"', "\"\"")
        ));
    }
}

#[tokio::test]
#[ignore = "needs a live IRIS (IRIS_HOST, IRIS_WEB_PORT, IRIS_CONTAINER)"]
async fn compiled_test_classes_run_on_an_instance_with_no_root() {
    let t = target();
    t.assert_running();
    let (saved, _, _) = state();
    session("Kill ^UnitTestRoot,^Iad253Ran");
    put_and_compile(&t).await;
    let (_, _, runs_before) = state();

    let iad = tools(&t);
    let mut answers = Vec::new();
    let mut counts = Vec::new();
    for pattern in ["Iad253.T1", "Iad253", "Iad253.*"] {
        session("Kill ^Iad253Ran");
        answers.push(body(
            iad.call_gated(
                "iris_test",
                json!({"pattern": pattern, "namespace": "USER"}),
            )
            .await,
        ));
        counts.push(state());
    }
    cleanup(&saved);

    // One class: only T1 runs.
    assert_eq!(answers[0]["success"], true, "{}", answers[0]);
    assert_eq!(answers[0]["total"], 1, "{}", answers[0]);
    assert_eq!(counts[0].1, "1,0,0", "Iad253.T1: {}", answers[0]);
    // The package, and a * prefix: both test classes, never the abstract one.
    for (i, pattern) in [(1, "Iad253"), (2, "Iad253.*")] {
        assert_eq!(answers[i]["success"], true, "{pattern}: {}", answers[i]);
        assert_eq!(answers[i]["total"], 2, "{pattern}: {}", answers[i]);
        assert_eq!(counts[i].1, "1,1,0", "{pattern}: {}", answers[i]);
    }
    // Each run puts back no root and leaves no run root behind.
    for (root, _, runs) in &counts {
        assert!(root.starts_with("0|"), "a root was left: {root}");
        assert_eq!(runs, &runs_before, "a run root was left under <mgr>/Temp");
    }
}
