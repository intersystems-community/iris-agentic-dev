//! S7: one CSP cookie store per (endpoint, user), for the primary identity too.
//!
//! IRIS reads `CSPSESSIONID` before `Authorization`, so two accounts on one host that shared a jar
//! would run in whichever session logged in first. These tests cover the store and the client
//! wiring with a local listener that only plays the web server's cookie part; what IRIS does with
//! the cookie is the live test's job (`test_primary_session_171_live`).

use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
use iris_agentic_dev_core::iris::csp_session::{
    all_logout_urls, password_fingerprint, primary_identity_key, shared_cookie_store,
    store_for_identity, store_for_primary,
};
use iris_agentic_dev_core::iris::http::{call_client_ref, ClientKind, TlsSetting};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::Arc;

#[test]
fn one_store_per_endpoint_and_user() {
    let a = store_for_primary("http://h171.example:52773", "alice", "pw");
    assert!(Arc::ptr_eq(
        &a,
        &store_for_primary("http://h171.example:52773/", "ALICE", "pw")
    ));
    assert!(!Arc::ptr_eq(
        &a,
        &store_for_primary("http://h171.example:52773", "bob", "pw")
    ));
    assert!(!Arc::ptr_eq(
        &a,
        &store_for_primary("http://h171.example:52774", "alice", "pw")
    ));
    assert!(!Arc::ptr_eq(&a, &shared_cookie_store()));
    assert!(!Arc::ptr_eq(
        &a,
        &store_for_identity("http://h171.example:52773|alice")
    ));
}

/// A second entry for the same account with another password gets a store of its own, so it
/// never sends the session the first entry opened: IRIS answers the cookie before it reads the
/// password, and the second entry would run as the account without knowing its password.
#[test]
fn another_password_for_the_same_account_gets_another_store() {
    let right = store_for_primary("http://h172.example:52773", "alice", "right");
    assert!(Arc::ptr_eq(
        &right,
        &store_for_primary("http://h172.example:52773", "alice", "right")
    ));
    assert!(!Arc::ptr_eq(
        &right,
        &store_for_primary("http://h172.example:52773", "alice", "wrong")
    ));
    assert!(!Arc::ptr_eq(
        &right,
        &store_for_primary("http://h172.example:52773", "alice", "")
    ));
}

/// The key names the credential without holding it.
#[test]
fn the_store_key_does_not_hold_the_password() {
    let key = primary_identity_key("http://h172.example:52773", "alice", "s3cret-172-pw");
    assert!(!key.contains("s3cret-172-pw"), "{key}");
    assert_eq!(
        key,
        primary_identity_key("http://h172.example:52773", "alice", "s3cret-172-pw")
    );
    assert_ne!(
        password_fingerprint("s3cret-172-pw"),
        password_fingerprint("s3cret-172-pX")
    );
}

/// A listener that answers every request with a `CSPSESSIONID` cookie named for the user in
/// the request's `Authorization` header, and records each request's `Cookie` header.
/// The user a request named and the `Cookie` header it carried, in arrival order.
type Seen = Arc<std::sync::Mutex<Vec<(String, Option<String>)>>>;

fn cookie_server() -> (u16, Seen) {
    use base64::Engine;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { return };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let (mut user, mut cookie) = (String::new(), None);
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                let lower = line.to_ascii_lowercase();
                if lower.starts_with("cookie:") {
                    cookie = Some(line["cookie:".len()..].trim().to_string());
                }
                if lower.starts_with("authorization: basic ") {
                    let b64 = line.trim()["authorization: basic ".len()..].to_string();
                    let raw = base64::engine::general_purpose::STANDARD
                        .decode(b64)
                        .unwrap_or_default();
                    user = String::from_utf8_lossy(&raw)
                        .split(':')
                        .next()
                        .unwrap_or_default()
                        .to_string();
                }
            }
            log.lock().unwrap().push((user.clone(), cookie));
            let mut stream = stream;
            let _ = stream.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nSet-Cookie: CSPSESSIONID-SP-0-UP-api-atelier-=SESSION{user}; path=/api/atelier/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                )
                .as_bytes(),
            );
        }
    });
    (port, seen)
}

fn conn(port: u16, user: &str) -> IrisConnection {
    IrisConnection::new(
        format!("http://127.0.0.1:{port}"),
        "USER",
        user,
        "pw",
        DiscoverySource::ExplicitFlag,
    )
}

async fn get_as(client: &reqwest::Client, c: &IrisConnection) {
    client
        .get(c.atelier_url("/"))
        .basic_auth(&c.username, Some(&c.password))
        .send()
        .await
        .unwrap();
}

#[tokio::test]
async fn two_accounts_on_one_host_never_send_each_others_cookie() {
    let (port, seen) = cookie_server();
    let (a, b) = (conn(port, "acct171a"), conn(port, "acct171b"));
    let (ca, cb) = (
        a.client(ClientKind::Call).unwrap(),
        b.client(ClientKind::Call).unwrap(),
    );

    get_as(&ca, &a).await;
    get_as(&cb, &b).await;
    get_as(&ca, &a).await;
    get_as(&cb, &b).await;

    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 4);
    assert_eq!(seen[0].1, None, "first request has no cookie");
    assert_eq!(
        seen[1].1, None,
        "b's first request must not carry a's session: {seen:?}"
    );
    assert!(
        seen[2]
            .1
            .as_deref()
            .is_some_and(|c| c.contains("SESSIONacct171a") && !c.contains("171b")),
        "{seen:?}"
    );
    assert!(
        seen[3]
            .1
            .as_deref()
            .is_some_and(|c| c.contains("SESSIONacct171b") && !c.contains("171a")),
        "{seen:?}"
    );
    // Logout on exit still reaches both sessions.
    let urls = all_logout_urls();
    assert!(
        urls.iter()
            .any(|u| u.starts_with(&format!("http://127.0.0.1:{port}/api/atelier/"))),
        "{urls:?}"
    );
}

#[tokio::test]
async fn the_per_call_client_of_a_connection_keeps_the_same_separation() {
    let (port, seen) = cookie_server();
    let (a, b) = (conn(port, "acct171c"), conn(port, "acct171d"));
    let tls = TlsSetting::default();
    let ca = call_client_ref(&tls, &a.base_url, &a.username, &a.password).unwrap();
    let cb = call_client_ref(&tls, &b.base_url, &b.username, &b.password).unwrap();
    get_as(ca, &a).await;
    get_as(cb, &b).await;
    get_as(ca, &a).await;
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen[1].1, None, "{seen:?}");
    assert!(
        seen[2]
            .1
            .as_deref()
            .is_some_and(|c| c.contains("SESSIONacct171c")),
        "{seen:?}"
    );
}

/// F3 (Frank's 1.7.2 review): the fingerprint is a keyed MAC with a documented algorithm, not std's
/// unspecified `RandomState`. It is stable inside the process, differs for another password, holds
/// no part of the password, and is a full-width tag, so two passwords do not collide by chance.
#[test]
fn the_password_fingerprint_is_a_full_width_keyed_tag() {
    let a = password_fingerprint("fp-pw-172-a");
    assert_eq!(a, password_fingerprint("fp-pw-172-a"));
    assert_ne!(a, password_fingerprint("fp-pw-172-b"));
    assert_eq!(a.len(), 64, "a 256-bit tag in hex: {a}");
    assert!(a.bytes().all(|b| b.is_ascii_hexdigit()), "{a}");
    assert!(!a.contains("fp-pw"), "{a}");
    assert_ne!(
        password_fingerprint(""),
        password_fingerprint(" "),
        "an empty password still has a tag of its own"
    );
}

/// F4 (Frank's 1.7.2 review): a client is kept for the life of the process for each password an
/// account is asked for, so a loop of `iris_add_server` plus `iris_reload_pool` with new passwords
/// would grow without limit. An account gets at most 8 distinct passwords' clients; the same
/// password again is the client it already has.
#[test]
fn an_account_holds_a_bounded_number_of_password_clients() {
    let tls = TlsSetting::default();
    let base = "http://h172-bound.example:52773";
    let mut first = None;
    for i in 0..8 {
        let c = call_client_ref(&tls, base, "bound", &format!("pw-{i}")).expect("within the bound");
        first.get_or_insert(c as *const _);
    }
    let again = call_client_ref(&tls, base, "bound", "pw-0").expect("a known password");
    assert_eq!(
        again as *const _,
        first.unwrap(),
        "the same password, the same client"
    );
    let err = call_client_ref(&tls, base, "bound", "pw-8").expect_err("a ninth password");
    assert!(err.to_string().contains("TOO_MANY_CREDENTIALS"), "{err}");
    // Another account is its own count.
    assert!(call_client_ref(&tls, base, "other", "pw-0").is_ok());
}
