//! Round 4, A3 (GHSA-4q59-h2x2-2jmx): `iris_test` with `coverage` starts the line monitor, runs the
//! tests, then reports and stops the monitor. The start and the run used the service account; the
//! report and the stop ran as the connection's own user, which on a docker-only default is the
//! container's OS user. The whole call now runs as the service account.
//!
//! Against iris-dev-iris, reached through its container only (`http://127.0.0.1:1` is iad's
//! docker-only marker), with scratch accounts the test creates and drops. The monitor is one per
//! instance, so each test refuses to go on if one is already running.
//!
//! ```text
//! lockf -k /tmp/iad-141-iris.lock cargo test --features testing --test integration \
//!     coverage_identity_172 -- --ignored --test-threads=1
//! ```

use super::test_coverage_diag_141_live::{monitor_state, running, stop_own_monitor};
use super::test_message_body_redact_141_live::conn;
use crate::support_identity_141::{Account, Container};
use iris_agentic_dev_core::iris::config_sources::{ConfigSnapshot, LoadInputs, CONFIG_FILE_NAME};
use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
use iris_agentic_dev_core::skills::SkillRegistry;
use iris_agentic_dev_core::testing::EnvGuard;
use iris_agentic_dev_core::tools::{IrisTools, Toolset};
use serde_json::{json, Value};

const TARGET: &str = "Class IadCov172.Target Extends %RegisteredObject\n{\n\nClassMethod Hit() As %Integer\n{\n    Set x = 1\n    Set y = x + 1\n    Quit y\n}\n\n}\n";
const FIXTURES: [(&str, &str); 1] = [("IadCov172.Target.cls", TARGET)];
const TEST_CLASS: &str = "IadCov172.Tests.HitTest";
const TEST_DIR: &str = "IadCov172/Tests";
const TEST_LINES: [&str; 7] = [
    "Class IadCov172.Tests.HitTest Extends %UnitTest.TestCase",
    "{",
    "Method TestHit()",
    "{",
    "    Do $$$AssertEquals(##class(IadCov172.Target).Hit(), 2, \"Hit returns 2\")",
    "}",
    "}",
];

/// Runs tests and reads and writes the scratch classes' database; no access to IRISSYS.
const RESTRICTED: &str = "%DB_USER:RW,%Development:U";
/// What the line monitor needs on top of that (`coverage_privilege_denied` in `tools/coverage.rs`).
const MONITOR: &str = "%DB_IRISSYS:RW";

fn body(r: &rmcp::model::CallToolResult) -> Value {
    r.structured_content.clone().unwrap_or(Value::Null)
}

/// The instance's `^UnitTestRoot` as it was (`had|value`) and the directory the test file is staged
/// in. `RunTest` finds a suite by the files in its directory, so the test class is a file there as
/// well as a class in the database.
struct Staged {
    container: Container,
    root: String,
    had: bool,
    old: String,
}

impl Staged {
    fn new(c: &Container) -> Self {
        let root = format!("/tmp/iad172cov-{}/", std::process::id());
        let found = c.session(
            "USER",
            "Write \"~[\",$Data(^UnitTestRoot)#2,\"|\",$Get(^UnitTestRoot),\"]~\",!",
        );
        let (had, old) = found
            .split("~[")
            .nth(1)
            .and_then(|s| s.split("]~").next())
            .and_then(|s| s.split_once('|'))
            .map(|(h, o)| (h == "1", o.to_string()))
            .unwrap_or_else(|| panic!("could not read ^UnitTestRoot: {found}"));
        let writes: String = TEST_LINES
            .iter()
            .map(|l| {
                format!(
                    "Write {},!",
                    iris_agentic_dev_core::objectscript::os_str_expr(l)
                )
            })
            .collect::<Vec<_>>()
            .join(" ");
        let staged = c.session(
            "USER",
            &format!(
                "Set ^UnitTestRoot=\"{root}\"\n\
                 Do ##class(%File).CreateDirectoryChain(\"{root}{TEST_DIR}/\")\n\
                 Set f=\"{root}{TEST_DIR}/HitTest.cls\" Open f:\"NWS\" Use f {writes} Close f\n\
                 Set sc=$SYSTEM.OBJ.Load(f,\"ckq\") Write \"LOAD=\",sc,!"
            ),
        );
        let this = Self {
            container: c.clone(),
            root,
            had,
            old,
        };
        assert!(
            staged.contains("LOAD=1"),
            "could not stage the test: {staged}"
        );
        this
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        let restore = if self.had {
            format!("Set ^UnitTestRoot=\"{}\"", self.old)
        } else {
            "Kill ^UnitTestRoot".to_string()
        };
        self.container.session(
            "USER",
            &format!(
                "Do ##class(%Dictionary.ClassDefinition).%DeleteId(\"{TEST_CLASS}\")\n\
                 Do ##class(%File).RemoveDirectoryTree(\"{}\")\n{restore}",
                self.root
            ),
        );
    }
}

/// Fixtures in over HTTP as the primary, and the guarantee that no monitor is running.
async fn setup() -> IrisTools {
    let tools = IrisTools::for_test_gates_open(Some(conn()), Toolset::Merged).expect("tools");
    let (count, active) = monitor_state().await;
    assert!(
        count == 0 && !active,
        "a line monitor is already running on iris-dev-iris ({count} routines, active={active}). \
         It is not this test's, so it is not stopped."
    );
    for (name, content) in FIXTURES {
        let r = tools
            .call_for_test(
                "iris_doc",
                json!({"mode": "put", "name": name, "content": content, "compile": true, "namespace": "USER"}),
            )
            .await
            .expect("iris_doc answers");
        assert_ne!(r.is_error, Some(true), "put {name}: {:?}", body(&r));
    }
    tools
}

async fn teardown(tools: &IrisTools) {
    if running().await {
        stop_own_monitor().await;
    }
    for (name, _) in FIXTURES.iter().rev() {
        let _ = tools
            .call_for_test(
                "iris_doc",
                json!({"mode": "delete", "name": name, "namespace": "USER"}),
            )
            .await;
    }
}

/// Tools whose default connection is `container` alone, with the operator's service account in the
/// environment (set by the caller), under an operator file that opens the gates.
pub async fn docker_only_tools(extra_operator_file: &str) -> (IrisTools, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let home = root.join("home");
    let proj = root.join("proj");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(
        home.join(CONFIG_FILE_NAME),
        "write_tools_enabled = true\ndestructive_tools_enabled = true\n\n\
         [policy.default]\nmcpTemplate = \"dev\"\nwriteTools = true\ndestructiveTools = true\ndataPolicy = \"allow\"\n"
            .to_string()
            + extra_operator_file,
    )
    .unwrap();
    let inputs = LoadInputs {
        cwd: proj,
        home: Some(home),
        ..Default::default()
    };
    let snapshot = ConfigSnapshot::load(&inputs);
    let declared = snapshot.declared_gates();
    let conn = IrisConnection::new(
        "http://127.0.0.1:1",
        "USER",
        "_SYSTEM",
        "SYS",
        DiscoverySource::ExplicitFlag,
    );
    let tools = IrisTools::with_registry_and_toolset(
        Some(conn),
        SkillRegistry::new(),
        Toolset::Merged,
        None,
        None,
        true,
        declared,
    )
    .unwrap();
    tools.set_config(inputs, snapshot);
    (tools, dir)
}

async fn iris_test_with_coverage(tools: &IrisTools) -> Value {
    let r = tools
        .call_gated(
            "iris_test",
            json!({"pattern": "IadCov172.Tests", "namespace": "USER", "test_type": "testcase",
                   "coverage": true, "coverage_classes": ["IadCov172.Target"]}),
        )
        .await
        .expect("iris_test answers");
    body(&r)
}

#[tokio::test]
#[ignore = "live IRIS on iris-dev-iris"]
async fn the_coverage_report_runs_as_the_service_account_and_not_the_os_user() {
    let c = Container::live();
    let acct = Account::create(&c, "iadT172Cov1", "Pw172Cov1x", RESTRICTED);
    let setup_tools = setup().await;
    let _staged = Staged::new(&c);

    let mut env = EnvGuard::clean();
    env.set("IRIS_CONTAINER", &c.name);
    env.set("IRIS_SERVICE_USERNAME", &acct.user);
    env.set("IRIS_SERVICE_PASSWORD", "Pw172Cov1x");
    let (tools, _dir) = docker_only_tools("").await;
    let b = iris_test_with_coverage(&tools).await;
    drop(env);

    // Teardown first, so a failed assertion leaves nothing behind.
    let monitor_left = running().await;
    teardown(&setup_tools).await;

    // The account holds no access to IRISSYS, so the monitor refuses it at the start, and the
    // report must refuse it too. Run as the OS user, the report answered with a number.
    let cov = &b["coverage"];
    assert_eq!(
        cov["error_code"], "COVERAGE_PRIVILEGE_DENIED",
        "the report did not run as {}: {b}",
        acct.user
    );
    assert!(
        cov["error"].as_str().unwrap_or("").contains(&acct.user),
        "the refusal names another account: {cov}"
    );
    assert!(!monitor_left, "a monitor was left running: {b}");
}

#[tokio::test]
#[ignore = "live IRIS on iris-dev-iris"]
async fn an_account_the_monitor_admits_gets_a_report_and_the_monitor_is_stopped() {
    let c = Container::live();
    let acct = Account::create(&c, "iadT172Cov2", "Pw172Cov2x", RESTRICTED);
    acct.grant(MONITOR);
    let setup_tools = setup().await;
    let _staged = Staged::new(&c);

    let mut env = EnvGuard::clean();
    env.set("IRIS_CONTAINER", &c.name);
    env.set("IRIS_SERVICE_USERNAME", &acct.user);
    env.set("IRIS_SERVICE_PASSWORD", "Pw172Cov2x");
    let (tools, _dir) = docker_only_tools("").await;
    let b = iris_test_with_coverage(&tools).await;
    drop(env);

    let monitor_left = running().await;
    teardown(&setup_tools).await;

    assert_eq!(b["passed"], 1, "the test did not run as {}: {b}", acct.user);
    let classes = b["coverage"]["classes"]
        .as_array()
        .unwrap_or_else(|| panic!("no coverage report: {b}"));
    let target = classes
        .iter()
        .find(|c| c["class"] == "IadCov172.Target")
        .unwrap_or_else(|| panic!("IadCov172.Target not in {classes:?}"));
    assert!(
        target["hit"].as_u64().unwrap_or(0) > 0,
        "no line of the target was hit: {target}"
    );
    assert!(
        !monitor_left,
        "the service account's stop did not stop the monitor"
    );
}

/// Round 5: another session's line monitor is running when `iris_test` asks for coverage. The start
/// is refused (`MONITOR_IN_USE`), and the call leaves that monitor alone: it neither reports from it
/// nor stops it.
#[tokio::test]
#[ignore = "live IRIS on iris-dev-iris"]
async fn a_monitor_another_session_started_is_not_read_or_stopped_by_iris_test() {
    let c = Container::live();
    let acct = Account::create(&c, "iadT172Cov3", "Pw172Cov3x", RESTRICTED);
    acct.grant(MONITOR);
    let setup_tools = setup().await;
    let _staged = Staged::new(&c);

    let started = c.session(
        "USER",
        "Set sc=##class(%Monitor.System.LineByLine).Start($lb(\"IadCov172.Target.*\"),\"\",\"\") \
         Write \"STARTED|\"_$System.Status.IsOK(sc),!",
    );
    let mut env = EnvGuard::clean();
    env.set("IRIS_CONTAINER", &c.name);
    env.set("IRIS_SERVICE_USERNAME", &acct.user);
    env.set("IRIS_SERVICE_PASSWORD", "Pw172Cov3x");
    let (tools, _dir) = docker_only_tools("").await;
    let b = if started.contains("STARTED|1") {
        iris_test_with_coverage(&tools).await
    } else {
        Value::Null
    };
    drop(env);

    let still_running = running().await;
    // Ends the monitor the test started, before anything is asserted.
    teardown(&setup_tools).await;

    assert!(
        started.contains("STARTED|1"),
        "the stand-in monitor did not start: {started}"
    );
    assert_eq!(b["passed"], 1, "the tests still run: {b}");
    assert_eq!(
        b["coverage"]["error_code"], "MONITOR_IN_USE",
        "the call read the other session's monitor: {b}"
    );
    assert!(
        still_running,
        "iris_test stopped a monitor it did not start: {b}"
    );
}

/// Round 6 (adversarial review): `iris_coverage` stop, report and check resolved as the primary,
/// which on a docker-only default is the container's OS user, so a call from a restricted service
/// account's session ended another session's monitor. They now run as the service account, and
/// the monitor's own privilege check refuses an account without access to IRISSYS.
#[tokio::test]
#[ignore = "live IRIS on iris-dev-iris"]
async fn iris_coverage_stop_runs_as_the_service_account_and_cannot_end_anothers_monitor() {
    let c = Container::live();
    let acct = Account::create(&c, "iadT172Cov4", "Pw172Cov4x", RESTRICTED);
    let setup_tools = setup().await;

    let started = c.session(
        "USER",
        "Set sc=##class(%Monitor.System.LineByLine).Start($lb(\"IadCov172.Target.*\"),\"\",\"\") \
         Write \"STARTED|\"_$System.Status.IsOK(sc),!",
    );
    let mut env = EnvGuard::clean();
    env.set("IRIS_CONTAINER", &c.name);
    env.set("IRIS_SERVICE_USERNAME", &acct.user);
    env.set("IRIS_SERVICE_PASSWORD", "Pw172Cov4x");
    let (tools, _dir) = docker_only_tools("").await;
    let mut answers = Vec::new();
    if started.contains("STARTED|1") {
        for mode in ["stop", "report", "check"] {
            let r = tools
                .call_gated("iris_coverage", json!({"mode": mode, "namespace": "USER"}))
                .await
                .expect("iris_coverage answers");
            answers.push((mode, body(&r)));
        }
    }
    drop(env);

    let still_running = running().await;
    teardown(&setup_tools).await;

    assert!(
        started.contains("STARTED|1"),
        "the stand-in monitor did not start: {started}"
    );
    let stop = &answers[0].1;
    assert_ne!(stop["success"], json!(true), "stop went through: {stop}");
    assert!(
        still_running,
        "the account without IRISSYS ended another session's monitor: {answers:?}"
    );
    for (mode, b) in &answers {
        assert_ne!(
            b["identity"]["user"].as_str().map(str::to_lowercase),
            Some("irisowner".to_string()),
            "{mode} ran as the container's OS user: {b}"
        );
    }
}
