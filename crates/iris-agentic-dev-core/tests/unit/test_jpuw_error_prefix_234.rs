//! Issue 234: Atelier puts a refused write or delete in `result.status` with an empty
//! `status.errors`, and IRIS localizes the word that starts it. Under `jpuw` it is `エラー`, which
//! the check did not read as an error, so `iris_doc` reported `success: true` for a class that was
//! never saved or never deleted.
//!
//! The bodies below are Atelier's replies, captured on IRIS 2026.3 under `enuw` and `jpuw` with a
//! source-control class that refuses in `OnBeforeSave` and `OnBeforeDelete`.

use iris_agentic_dev_core::iris::connection::{
    check_atelier_put_errors, delete_outcome, DeleteOutcome,
};
use reqwest::StatusCode;

const PUT_REFUSED_JPUW: &str = r#"{"status":{"errors":[],"summary":""},"console":[],"result":{"name":"Iad234.Target.cls","db":"","ts":"","cat":"CLS","enc":false,"content":"","status":"エラー #16008: 'Iad234.Target.cls' のテキストを読み込めません\r\nエラー #16000: 行:0 オフセット:0 エラー 'エラー #5001: blocked by Iad234.ScmHook'"}}"#;
const PUT_REFUSED_ENUW: &str = r#"{"status":{"errors":[],"summary":""},"console":[],"result":{"name":"Iad234.Target.cls","db":"","ts":"","cat":"CLS","enc":false,"content":"","status":"ERROR #16008: Unable to save text for 'Iad234.Target.cls'\r\nERROR #16000: Line:0 Offset:0 Error 'ERROR #5001: blocked by Iad234.ScmHook'"}}"#;
const PUT_SAVED: &str = r#"{"status":{"errors":[],"summary":""},"console":[],"result":{"name":"Iad234.Target.cls","db":"USER","ts":"2026-12-10 21:23:30.113","upd":false,"cat":"CLS","status":"","enc":false,"flags":0,"content":[]}}"#;
const DELETE_REFUSED_JPUW: &str = r#"{"status":{"errors":[],"summary":""},"console":["","クラスを削除中 Iad234.Target","エラー #5001: blocked by Iad234.ScmHook"],"result":{"name":"Iad234.Target.cls","db":"","ts":"","cat":"CLS","enc":false,"content":"","status":"エラー #5001: blocked by Iad234.ScmHook"}}"#;
const DELETE_DONE_JPUW: &str = r#"{"status":{"errors":[],"summary":""},"console":["","クラスを削除中 Iad234.Target"],"result":{"name":"Iad234.Target.cls","db":"USER","ts":"","cat":"CLS","status":"","enc":false,"flags":0,"content":[]}}"#;

fn json(s: &str) -> serde_json::Value {
    serde_json::from_str(s).unwrap()
}

#[test]
fn a_put_refused_under_jpuw_is_an_error() {
    let err = check_atelier_put_errors(&json(PUT_REFUSED_JPUW)).expect("refusal read as success");
    assert!(err.starts_with("エラー #16008"), "{err}");
    assert!(
        err.contains("エラー #5001: blocked by Iad234.ScmHook"),
        "{err}"
    );
}

#[test]
fn a_put_refused_under_enuw_is_still_an_error() {
    let err = check_atelier_put_errors(&json(PUT_REFUSED_ENUW)).expect("refusal read as success");
    assert!(err.starts_with("ERROR #16008"), "{err}");
}

#[test]
fn a_saved_put_is_not_an_error() {
    assert_eq!(check_atelier_put_errors(&json(PUT_SAVED)), None);
}

#[test]
fn a_delete_refused_under_jpuw_is_refused() {
    match delete_outcome(StatusCode::OK, DELETE_REFUSED_JPUW) {
        DeleteOutcome::Refused(text) => {
            assert_eq!(text, "エラー #5001: blocked by Iad234.ScmHook")
        }
        other => panic!("refusal read as {}", other.why()),
    }
}

#[test]
fn a_delete_done_under_jpuw_is_gone() {
    assert!(delete_outcome(StatusCode::OK, DELETE_DONE_JPUW).is_gone());
}

/// Only the prefix decides: `result.status` text that does not start with an error word stays a
/// success, in either language, as it did before.
#[test]
fn other_result_status_text_is_not_an_error() {
    for status in [
        "OK",
        "保存しました",
        "note: ERROR mentioned later",
        "情報: エラーではありません",
    ] {
        let body = serde_json::json!({"status": {"errors": []}, "result": {"status": status}});
        assert_eq!(check_atelier_put_errors(&body), None, "{status}");
    }
}
