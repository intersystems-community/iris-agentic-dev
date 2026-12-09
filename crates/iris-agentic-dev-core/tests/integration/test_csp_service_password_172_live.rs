//! A server entry naming a service account with a wrong `service_password` does not ride the
//! account's CSP session.
//!
//! The service account's client was keyed by endpoint and user, so a second entry naming the same
//! account with any password, saved by `iris_add_server` and activated by `iris_reload_pool`, sent
//! the first entry's `CSPSESSIONID` and IRIS ran the agent's code as that account. The key holds a
//! fingerprint of the password too, so the wrong one gets its own client and IRIS checks it.
//!
//! It creates an account, so it runs on the throwaway IRIS (`testing::ThrowawayIris`), never
//! `iris-dev-iris`. The two entries name the container's bridge address: an entry at the primary
//! connection's address is the default under another name and never uses an account of its own
//! (1.7.2), so a loopback entry would test nothing.
//!
//! cargo test --features testing --test integration \
//!   test_csp_service_password_172_live -- --include-ignored --test-threads=1

use iris_agentic_dev_core::iris::config_sources::{ConfigSnapshot, LoadInputs, CONFIG_FILE_NAME};
use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
use iris_agentic_dev_core::skills::SkillRegistry;
use iris_agentic_dev_core::testing::{ThrowawayIris, THROWAWAY_IRIS_NAME};
use iris_agentic_dev_core::tools::{IrisTools, Toolset};

const USER: &str = "iadsvc172";
const PASSWORD: &str = "Pw172svcRight";
const RIGHT: &str = "iad-csp-svc-right-172";
const WRONG: &str = "iad-csp-svc-wrong-172";

fn json(r: Result<rmcp::model::CallToolResult, String>) -> serde_json::Value {
    let text = r.unwrap().content[0].as_text().unwrap().text.clone();
    serde_json::from_str(&text).unwrap()
}

#[tokio::test]
#[ignore]
async fn a_wrong_service_password_does_not_ride_the_accounts_session() {
    let Some(iris) = ThrowawayIris::start() else {
        return;
    };
    let pass = iris.password.to_string();
    let inspect = std::process::Command::new("docker")
        .args([
            "inspect",
            "-f",
            "{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}",
            THROWAWAY_IRIS_NAME,
        ])
        .output()
        .expect("must run the docker CLI");
    let bridge = String::from_utf8_lossy(&inspect.stdout).trim().to_string();
    assert!(
        !bridge.is_empty(),
        "premise: the throwaway's bridge address"
    );
    let conn = IrisConnection::new(
        format!("http://{}:{}", iris.host, iris.web_port),
        "USER",
        "_SYSTEM",
        pass.clone(),
        DiscoverySource::EnvVar,
    );
    // A pool member with no `[policy.<name>]` gets the strict default, which refuses
    // `iris_execute`; the operator file opens both entries, as an operator would.
    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let (home, proj) = (root.join("home"), root.join("proj"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&proj).unwrap();
    let open = "mcpTemplate = \"dev\"\nwriteTools = true\ndestructiveTools = true\ndataPolicy = \"allow\"\n";
    std::fs::write(
        home.join(CONFIG_FILE_NAME),
        format!(
            "write_tools_enabled = true\ndestructive_tools_enabled = true\n\n\
             [policy.default]\n{open}\n[policy._env]\n{open}\n[policy.{RIGHT}]\n{open}\n[policy.{WRONG}]\n{open}"
        ),
    )
    .unwrap();
    let inputs = LoadInputs {
        cwd: proj,
        home: Some(home),
        ..Default::default()
    };
    let snapshot = ConfigSnapshot::load(&inputs);
    let declared = snapshot.declared_gates();
    let t = IrisTools::with_registry_and_toolset(
        Some(conn),
        SkillRegistry::new(),
        Toolset::Merged,
        None,
        None,
        true,
        declared,
    )
    .unwrap();
    t.set_config(inputs, snapshot);
    let exec = |code: String, server: Option<&str>| {
        let mut args = serde_json::json!({"code": code});
        if let Some(s) = server {
            args["server"] = s.into();
        }
        t.call_gated("iris_execute", args)
    };

    // The account, created as _SYSTEM on the primary connection (no service account set there).
    let made = json(
        exec(
            format!(
                "New $NAMESPACE Set $NAMESPACE=\"%SYS\" \
                 Do ##class(Security.Users).Delete(\"{USER}\"),##class(Security.Roles).Delete(\"{USER}Rl\") \
                 Set r=##class(Security.Roles).Create(\"{USER}Rl\",\"iad 172\",\"%DB_USER:RW,%DB_IRISSYS:R,%Development:U\") \
                 Set u=##class(Security.Users).Create(\"{USER}\",\"{USER}Rl\",\"{PASSWORD}\") \
                 Kill p Set p(\"ChangePassword\")=0 Set m=##class(Security.Users).Modify(\"{USER}\",.p) \
                 Write \"R=\",r,\" U=\",u,\" M=\",m"
            ),
            None,
        )
        .await,
    );
    let out = made.to_string();
    assert!(
        out.contains("R=1") && out.contains("U=1") && out.contains("M=1"),
        "premise: the account: {made}"
    );

    for (name, service_password) in [(RIGHT, PASSWORD), (WRONG, "not-the-password-172")] {
        let added = json(
            t.call_gated(
                "iris_add_server",
                serde_json::json!({"name": name, "host": bridge, "port": 52773,
                    "namespace": "USER", "username": "_SYSTEM", "password": pass,
                    "service_username": USER, "service_password": service_password}),
            )
            .await,
        );
        assert_eq!(added["added"], true, "premise: {added}");
    }
    let reloaded = json(
        t.call_gated("iris_reload_pool", serde_json::json!({}))
            .await,
    );
    assert_eq!(reloaded["success"], true, "premise: {reloaded}");

    // The right password opens the account's session.
    let own = json(exec("Write $USERNAME".into(), Some(RIGHT)).await);
    let rode = json(exec("Write $USERNAME".into(), Some(WRONG)).await);

    for name in [RIGHT, WRONG] {
        let removed = json(
            t.call_gated("iris_remove_server", serde_json::json!({"name": name}))
                .await,
        );
        assert_eq!(removed["removed"], true, "cleanup: {removed}");
    }
    let _ = exec(
        format!(
            "New $NAMESPACE Set $NAMESPACE=\"%SYS\" \
             Do ##class(Security.Users).Delete(\"{USER}\"),##class(Security.Roles).Delete(\"{USER}Rl\")"
        ),
        None,
    )
    .await;

    assert!(
        own.to_string().contains(USER),
        "premise: the right password runs as the account: {own}"
    );
    assert!(
        rode["success"] != true
            && rode["http_error"]
                .as_str()
                .unwrap_or_default()
                .contains("401"),
        "the wrong service_password ran as the account through its session: {rode}"
    );
}
