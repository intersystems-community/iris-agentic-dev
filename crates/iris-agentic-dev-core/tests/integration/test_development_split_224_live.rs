//! #224: the resources connecting.md names for a service account, measured on the live container.
//!
//! Some IRIS versions (2026.3 among them) split `%Development` into `%Development_IDE`,
//! `%Development_CodeModify`, `%Development_Shell` and three more; others (2026.2 and earlier, and some
//! builds after 2026.3) have `%Development` only. Each test reads whether the container has the
//! split and asserts what the docs say for that kind of instance. Run against one of each:
//!
//! `IRIS_HOST=localhost IRIS_WEB_PORT=52780 cargo test --features testing --test integration development_split_224 -- --ignored --test-threads=1`

use crate::support_identity_141::{Account, Container};
use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection, TerminalTarget};
use iris_agentic_dev_core::testing::{iris_client, LiveTarget};

const USER: &str = "iadT224";

/// A password for the scratch account, made per run.
fn scratch_password() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or_default();
    format!("Iad{}x{nanos}", std::process::id())
}

/// Whether this IRIS has the split `%Development_*` resources.
fn has_split(container: &Container) -> bool {
    container
        .session(
            "%SYS",
            "Write \"EX=\",##class(Security.Resources).Exists(\"%Development_CodeModify\"),!",
        )
        .contains("EX=1")
}

/// Without the split a role cannot name the new resources, so one role cannot serve both kinds.
#[tokio::test]
#[ignore]
async fn a_role_naming_a_split_resource_exists_only_where_iris_has_the_split() {
    let container = Container::live();
    let split = has_split(&container);
    let out = container.session(
        "%SYS",
        "Set sc=##class(Security.Roles).Create(\"iadT224Rl\",\"\",\"%Development_IDE:U\") \
         Write \"C=\",$S(sc=1:\"OK\",1:$SYSTEM.Status.GetErrorCodes(sc)),! \
         Do ##class(Security.Roles).Delete(\"iadT224Rl\")",
    );
    let want = if split { "C=OK" } else { "C=892" };
    assert!(out.contains(want), "split={split}, want {want}: {out}");
}

/// The Atelier path with the role connecting.md gives for this instance.
#[tokio::test]
#[ignore]
async fn the_documented_atelier_role_for_this_instance_runs_code() {
    let container = Container::live();
    let development = if has_split(&container) {
        "%Development_IDE:U,%Development_CodeModify:U"
    } else {
        "%Development:U"
    };
    let pw = scratch_password();
    let _acct = Account::create(&container, USER, &pw, &format!("%DB_USER:RW,{development}"));
    let t = LiveTarget::from_env();
    let conn = IrisConnection::new(
        format!("http://{}:{}", t.host, t.web_port),
        "USER",
        USER,
        &pw,
        DiscoverySource::EnvVar,
    );

    let out = conn
        .execute_via_generator("Write $USERNAME", "USER", &iris_client(USER, &pw))
        .await
        .expect("the documented role must run code");
    assert!(out.trim().eq_ignore_ascii_case(USER), "{out:?}");
}

/// The docker exec terminal with the role connecting.md gives for this instance.
#[tokio::test]
#[ignore]
async fn the_documented_terminal_role_for_this_instance_runs_code() {
    let container = Container::live();
    let development = if has_split(&container) {
        "%Development_Shell:U"
    } else {
        "%Development:U"
    };
    let pw = scratch_password();
    let _acct = Account::create(&container, USER, &pw, &format!("%DB_USER:RW,{development}"));
    let conn = IrisConnection::new(
        "http://127.0.0.1:1",
        "USER",
        "_SYSTEM",
        std::env::var("IRIS_PASSWORD").unwrap_or_default(),
        DiscoverySource::ExplicitFlag,
    );
    let target = TerminalTarget {
        container: container.name.clone(),
        ssh_host: None,
        login: Some(USER.to_string()),
        ssh_strict: false,
    };

    let out = conn
        .execute_terminal("Write \"WHO=\",$USERNAME,!", "USER", &target)
        .await
        .expect("the documented role must run code on the terminal");
    assert!(
        out.ran_as
            .as_deref()
            .is_some_and(|u| u.eq_ignore_ascii_case(USER)),
        "{out:?}"
    );
}
