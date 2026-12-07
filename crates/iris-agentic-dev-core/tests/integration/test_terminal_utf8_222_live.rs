//! #222: non-ASCII through the terminal path (`docker exec` into `iris session`).
//!
//! iad writes the code as UTF-8 and reads the output as UTF-8. Under `enuw` the terminal starts
//! with the `RAW` table, so before the fix `"日本語"` was stored as its 9 UTF-8 bytes and
//! `Write $C(26085,26412,35486)` came back as `???`. The stored value is checked from a separate
//! session that prints only ASCII, so the check does not depend on the table iad sets.
//!
//! Locale-agnostic: the same assertions hold under `enuw` and `jpuw`. Point `IRIS_CONTAINER` at
//! a `jpuw` container to measure that side.
//!
//! `cargo test --features testing --test integration terminal_utf8_222 -- --ignored --test-threads=1`

use crate::support_identity_141::{Account, Container};
use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection, TerminalTarget};

const GLOBAL: &str = "^IadT222";
const USER: &str = "iadT222";
const PW: &str = "Pw222x";

fn conn() -> IrisConnection {
    IrisConnection::new(
        "http://127.0.0.1:1",
        "USER",
        "_SYSTEM",
        "SYS",
        DiscoverySource::ExplicitFlag,
    )
}

fn target(container: &Container, login: Option<&str>) -> TerminalTarget {
    TerminalTarget {
        container: container.name.clone(),
        ssh_host: None,
        login: login.map(str::to_string),
        ssh_strict: false,
    }
}

/// Length and code points of the stored value, read in a session of its own.
fn stored(container: &Container) -> String {
    let out = container.session(
        "USER",
        &format!(
            "Set v=$Get({GLOBAL}),s=$L(v) For i=1:1:$L(v) Set s=s_\",\"_$A(v,i)\nWrite \"S=\",s,!"
        ),
    );
    out.lines()
        .find_map(|l| l.trim().strip_prefix("S="))
        .unwrap_or("NO-ANSWER")
        .to_string()
}

async fn round_trip(container: &Container, login: Option<&str>) {
    let c = conn();
    let t = target(container, login);
    container.session("USER", &format!("Kill {GLOBAL}"));

    // In: a literal in the code is stored as the characters it spells.
    let out = c
        .execute_terminal(
            &format!("Set {GLOBAL}=\"日本語é\" Write \"OK\",!"),
            "USER",
            &t,
        )
        .await
        .expect("the set must run");
    assert!(out.text.contains("OK"), "{out:?}");
    match login {
        Some(user) => assert!(
            out.ran_as
                .as_deref()
                .is_some_and(|u| u.eq_ignore_ascii_case(user)),
            "{out:?}"
        ),
        None => assert!(out.ran_as.is_some(), "{out:?}"),
    }
    assert_eq!(stored(container), "4,26085,26412,35486,233");

    // Out: characters above 127 come back as themselves, not `?` or U+FFFD.
    let out = c
        .execute_terminal(
            &format!("Write \"V=\",{GLOBAL},\"|\",$C(26085,26412,35486),!"),
            "USER",
            &t,
        )
        .await
        .expect("the write must run");
    let v = out
        .text
        .lines()
        .find_map(|l| l.trim().strip_prefix("V="))
        .unwrap_or_else(|| panic!("no V= line in {:?}", out.text));
    assert_eq!(v, "日本語é|日本語");

    container.session("USER", &format!("Kill {GLOBAL}"));
}

#[tokio::test]
#[ignore]
async fn non_ascii_round_trips_on_the_terminal_without_a_service_account() {
    round_trip(&Container::live(), None).await;
}

/// The table is set before the login guard drops to the service account; the drop must keep it.
#[tokio::test]
#[ignore]
async fn non_ascii_round_trips_on_the_terminal_as_the_service_account() {
    let container = Container::live();
    // 2026.3 also asks for `%Development_SHELL:USE` before the terminal runs a line; 2026.2 has no
    // such resource.
    let shell = container
        .session(
            "%SYS",
            "Write \"EX=\",##class(Security.Resources).Exists(\"%Development_SHELL\"),!",
        )
        .contains("EX=1");
    let resources = if shell {
        "%DB_USER:RW,%Development:U,%Development_SHELL:U"
    } else {
        "%DB_USER:RW,%Development:U"
    };
    let _acct = Account::create(&container, USER, PW, resources);
    round_trip(&container, Some(USER)).await;
}
