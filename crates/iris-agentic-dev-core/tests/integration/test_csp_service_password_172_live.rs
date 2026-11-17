//! A server entry naming a service account with a wrong `service_password` does not ride the
//! account's CSP session.
//!
//! The service account's client was keyed by endpoint and user, so a second entry naming the same
//! account with any password, saved by `iris_add_server` and activated by `iris_reload_pool`, sent
//! the first entry's `CSPSESSIONID` and IRIS ran the agent's code as that account. The key holds a
//! fingerprint of the password too, so the wrong one gets its own client and IRIS checks it.
//!
//! It creates an account, so it runs on a throwaway IRIS, never `iris-dev-iris`. Start one with
//! `docker run` and a CPF merge that clears `_SYSTEM`'s password change (no terminal needed; the
//! account is created over Atelier as `_SYSTEM`), then:
//!
//! IAD_CSP172_SVC_PORT=39783 cargo test --features testing --test integration \
//!   test_csp_service_password_172_live -- --include-ignored --test-threads=1

use iris_agentic_dev_core::iris::config_sources::{ConfigSnapshot, LoadInputs, CONFIG_FILE_NAME};
use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
use iris_agentic_dev_core::skills::SkillRegistry;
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
    let Ok(port) = std::env::var("IAD_CSP172_SVC_PORT") else {
        panic!("IAD_CSP172_SVC_PORT must name a throwaway IRIS's web port (this test creates an account)");
    };
    let port: u16 = port.parse().expect("a port number");
    let pass =
        std::env::var("IRIS_PASSWORD").expect("IRIS_PASSWORD must be set for the throwaway IRIS");
    let conn = IrisConnection::new(
        format!("http://127.0.0.1:{port}"),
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
                serde_json::json!({"name": name, "host": "127.0.0.1", "port": port,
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
