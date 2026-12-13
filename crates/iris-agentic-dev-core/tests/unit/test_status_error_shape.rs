//! A `%Status` error text is read by its shape, one word, a space and `#<code>:`, because IRIS
//! writes the word in the locale's language (review of #235 and #238). The texts below are what
//! `$SYSTEM.Status.GetErrorText` returned on IRIS 2026.2 and 2026.3, and the compile outputs were
//! captured on IRIS 2026.2 under `deuw` and 2026.1 under `fraw`.

use iris_agentic_dev_core::iris::connection::{
    check_atelier_put_errors, delete_outcome, is_status_error_text, DeleteOutcome,
};
use iris_agentic_dev_core::tools::terminal_compile_failed;

const ERROR_5351: &[(&str, &str)] = &[
    ("en", "ERROR #5351: Class 'No.Such.Class' does not exist."),
    ("ja", "エラー #5351: クラス 'No.Such.Class' は存在しません"),
    ("de", "FEHLER #5351: Klasse 'No.Such.Class' existiert nicht"),
    ("fr", "ERREUR #5351: La classe 'No.Such.Class' n'existe pas"),
    ("es", "ERROR #5351: No existe la clase 'No.Such.Class'"),
    ("pt-br", "ERRO #5351: A classe 'No.Such.Class' não existe"),
    ("ru", "ОШИБКА #5351: Класс 'No.Such.Class' не существует"),
    ("zh-cn", "错误 #5351: 类'No.Such.Class'不存在."),
    ("it", "ERRORE #5351: La classe 'No.Such.Class' non esiste"),
    (
        "ko",
        "오류 #5351: 클래스 'No.Such.Class'이 존재하지 않습니다.",
    ),
    ("nl", "FOUT #5351: Klasse 'No.Such.Class' bestaat niet"),
    ("uk", "ПОМИЛКА #5351: Клас 'No.Such.Class' не існує."),
    // `araw`: IRIS translates only the word.
    ("ar", "خطأ #5351: Class 'No.Such.Class' does not exist."),
];

#[test]
fn a_status_error_in_every_language_is_an_error() {
    for (lang, text) in ERROR_5351 {
        assert!(is_status_error_text(text), "{lang}: {text}");
    }
}

#[test]
fn text_without_the_shape_is_not_an_error() {
    for text in [
        "",
        "OK",
        "保存しました",
        "note: ERROR mentioned later",
        "情報: エラーではありません",
        "Compilation finished successfully in 0.000s.",
        // The compiler's own line: not translated, and caught by `terminal_compile_failed` as ERROR.
        "ERROR: Demo.Bad.cls(Run+2) #1054: Invalid expression : '}' : Offset:13",
        // A warning line starts with a count.
        "  2 WARNING #5559:3: some warning",
        "ERROR #: no code",
        "ERROR #12 no colon",
    ] {
        assert!(!is_status_error_text(text), "{text:?}");
    }
}

#[test]
fn leading_whitespace_is_allowed() {
    assert!(is_status_error_text("  FEHLER #16008: Text"));
}

fn put_reply(status: &str) -> serde_json::Value {
    serde_json::json!({
        "status": {"errors": [], "summary": ""},
        "console": [],
        "result": {"name": "Demo.Target.cls", "status": status}
    })
}

#[test]
fn a_put_refused_under_deuw_and_fraw_is_an_error() {
    for status in [
        "FEHLER #16008: Text für 'Demo.Target.cls' kann nicht geladen werden.",
        "ERREUR #16008: Impossible de charger le texte pour « Demo.Target.cls »",
    ] {
        let err = check_atelier_put_errors(&put_reply(status)).expect("refusal read as success");
        assert_eq!(err, status);
    }
}

#[test]
fn a_delete_refused_under_deuw_is_refused() {
    let body = put_reply("FEHLER #5001: Demo.Target.cls").to_string();
    match delete_outcome(reqwest::StatusCode::OK, &body) {
        DeleteOutcome::Refused(text) => assert_eq!(text, "FEHLER #5001: Demo.Target.cls"),
        other => panic!("refusal read as {other:?}"),
    }
}

const MISSING_DEUW: &str = "Kompilierung begonnen am 12/13/2026 07:09:22 mit Qualifizierern 'cuk'\nFEHLER #5351: Klasse 'Demo.NoSuchClass' existiert nicht\nSkipping class Demo.NoSuchClass\n1 Fehler während der Kompilierung in 0.001s erkannt.";
const MISSING_FRAW: &str = "Compilation démarrée sur 12/13/2026 07:09:35 avec qualificateurs cuk\nERREUR #5351: La classe 'Demo.NoSuchClass' n'existe pas\nSkipping class Demo.NoSuchClass\nErreurs 1 détectées lors de la compilation dans 0.001s.";
const SYNTAX_DEUW: &str = "Kompilierung begonnen am 12/13/2026 07:30:25 mit Qualifizierern 'cuk'\nKompilieren der Klasse Demo.Bad\nKompilieren der Routine Demo.Bad.1\nERROR: Demo.Bad.cls(Run+2) #1054: Invalid expression : '}' : Offset:13 [Run+1^Demo.Bad.1]\n TEXT:     Set x = }\n1 Fehler während der Kompilierung in 0.008s erkannt.";
const CLEAN_DEUW: &str = "Kompilierung begonnen am 12/13/2026 07:31:48 mit Qualifizierern 'cuk'\nKompilieren der Klasse Demo.Ok\nKompilieren der Routine Demo.Ok.1\nKompilierung nach 0.013s erfolgreich abgeschlossen.";

#[test]
fn a_failed_terminal_compile_under_deuw_and_fraw_is_a_failure() {
    assert!(terminal_compile_failed(MISSING_DEUW));
    assert!(terminal_compile_failed(MISSING_FRAW));
}

#[test]
fn a_syntax_error_is_still_a_failure_in_any_locale() {
    assert!(terminal_compile_failed(SYNTAX_DEUW));
}

#[test]
fn a_clean_terminal_compile_under_deuw_is_not_a_failure() {
    assert!(!terminal_compile_failed(CLEAN_DEUW));
}
