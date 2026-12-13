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
use iris_agentic_dev_core::tools::exec::TERMINAL_UTF8_IO;

const GLOBAL: &str = "^IadT222";
const USER: &str = "iadT222";

/// The terminal path sends no credentials: `docker exec` runs as the container's OS user, and the
/// service account is reached with the one-argument `Login`. The connection's password is never
/// read here; it is taken from the environment only so that none is written down.
fn conn() -> IrisConnection {
    IrisConnection::new(
        "http://127.0.0.1:1",
        "USER",
        "_SYSTEM",
        std::env::var("IRIS_PASSWORD").unwrap_or_default(),
        DiscoverySource::ExplicitFlag,
    )
}

/// A password for the scratch account, made per run. The test never logs in with it.
fn scratch_password() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or_default();
    format!("Iad{}x{nanos}", std::process::id())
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

/// What one call stored and the next wrote back: the stored value's length and code points, the
/// `V=` line, and who the terminal said ran each call.
struct Seen {
    stored: String,
    written: String,
    ran_as: Vec<Option<String>>,
}

const STORED: &str = "4,26085,26412,35486,233";
const WRITTEN: &str = "日本語é|日本語";

async fn round_trip(container: &Container, login: Option<&str>) -> Seen {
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
    let first = out.ran_as;
    let stored = stored(container);

    // Out: characters above 127 come back as themselves, not `?` or U+FFFD.
    let out = c
        .execute_terminal(
            &format!("Write \"V=\",{GLOBAL},\"|\",$C(26085,26412,35486),!"),
            "USER",
            &t,
        )
        .await
        .expect("the write must run");
    let written = out
        .text
        .lines()
        .find_map(|l| l.trim().strip_prefix("V="))
        .unwrap_or_else(|| panic!("no V= line in {:?}", out.text))
        .to_string();

    container.session("USER", &format!("Kill {GLOBAL}"));
    Seen {
        stored,
        written,
        ran_as: vec![first, out.ran_as],
    }
}

#[tokio::test]
#[ignore]
async fn non_ascii_round_trips_on_the_terminal_without_a_service_account() {
    let seen = round_trip(&Container::live(), None).await;
    assert_eq!(seen.stored, STORED);
    assert_eq!(seen.written, WRITTEN);
    assert!(seen.ran_as.iter().all(Option::is_some), "{:?}", seen.ran_as);
}

/// The table is set before the login guard drops to the service account; the drop must keep it.
#[tokio::test]
#[ignore]
async fn non_ascii_round_trips_on_the_terminal_as_the_service_account() {
    let container = Container::live();
    // 2026.3 also asks for `%Development_Shell:USE` before the terminal runs a line; 2026.2 has no
    // such resource.
    let shell = container
        .session(
            "%SYS",
            "Write \"EX=\",##class(Security.Resources).Exists(\"%Development_Shell\"),!",
        )
        .contains("EX=1");
    let resources = if shell {
        "%DB_USER:RW,%Development:U,%Development_Shell:U"
    } else {
        "%DB_USER:RW,%Development:U"
    };
    let _acct = Account::create(&container, USER, &scratch_password(), resources);
    let seen = round_trip(&container, Some(USER)).await;
    assert_eq!(seen.stored, STORED);
    assert_eq!(seen.written, WRITTEN);
    assert!(
        seen.ran_as
            .iter()
            .all(|u| u.as_deref().is_some_and(|u| u.eq_ignore_ascii_case(USER))),
        "{:?}",
        seen.ran_as
    );
}

/// The UTF-8 call shares its line with the login guard. If it raised an error, the terminal would drop
/// the rest of the line, guard included. Here the call inside the `Try` fails on purpose, and the
/// rest of the line must still run.
#[tokio::test]
#[ignore]
async fn a_failing_utf8_call_does_not_skip_the_rest_of_its_line() {
    let container = Container::live();
    let failing = TERMINAL_UTF8_IO.replace(
        "%SYS.NLS.Device).SetIO(\"UTF8\")",
        "Iad222.NoSuchClass).X()",
    );
    assert_ne!(
        failing, TERMINAL_UTF8_IO,
        "the call to replace is not in the line"
    );
    // Written in two parts, so the line IRIS echoes with an error does not hold the marker.
    let out = container.session(
        "USER",
        &format!("{failing} Write \"IAD222-\",\"SAME-LINE\",!"),
    );
    assert!(
        out.lines().any(|l| l.trim() == "IAD222-SAME-LINE"),
        "the rest of the line did not run: {out}"
    );
}
