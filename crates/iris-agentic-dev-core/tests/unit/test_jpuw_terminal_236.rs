//! #236: on the docker exec path, IRIS under `jpuw` writes the compiler's errors and the connect
//! banner in Japanese. The outputs below were captured from IRIS 2026.3 under `jpuw` and `enuw`.

use iris_agentic_dev_core::iris::connection::strip_iris_banner;
use iris_agentic_dev_core::tools::terminal_compile_failed;

const MISSING_JPUW: &str = "ノード: 137f09d3b79c インスタンス: IRIS\n\n\n\n12/10/2026 23:13:28 に修飾子 'cuk' でコンパイルを開始しました。\nエラー #5351: クラス 'No.Such.Class' は存在しません\nクラスをスキップしています No.Such.Class\n0.001s のコンパイル中に 1 エラーを検出しました。";
const MISSING_ENUW: &str = "Compilation started on 12/10/2026 23:13:33 with qualifiers 'cuk'\nERROR #5351: Class 'No.Such.Class' does not exist.\nSkipping class No.Such.Class\nDetected 1 errors during compilation in 0.001s.";
const CLEAN_JPUW: &str = "12/10/2026 23:13:29 に修飾子 'cuk' でコンパイルを開始しました。\nコンパイルが正常に終了しました (所要時間: 0.000秒)。";
const CLEAN_ENUW: &str = "Compilation started on 12/10/2026 23:13:34 with qualifiers 'cuk'\nCompilation finished successfully in 0.000s.";

#[test]
fn a_failed_compile_under_jpuw_is_a_failure() {
    assert!(terminal_compile_failed(MISSING_JPUW));
}

#[test]
fn a_failed_compile_under_enuw_is_a_failure() {
    assert!(terminal_compile_failed(MISSING_ENUW));
}

#[test]
fn a_clean_compile_is_not_a_failure() {
    assert!(!terminal_compile_failed(CLEAN_JPUW));
    assert!(!terminal_compile_failed(CLEAN_ENUW));
}

#[test]
fn the_jpuw_banner_is_stripped() {
    let raw = "ノード: 137f09d3b79c インスタンス: IRIS\n\n\nUSER>\nA:B\nUSER>\n";
    assert_eq!(strip_iris_banner(raw).trim(), "A:B");
}

#[test]
fn the_enuw_banner_is_still_stripped() {
    let raw = "Node: 623b3f50a2b5, Instance: IRIS\n\nUSER>\nA:B\nUSER>\n";
    assert_eq!(strip_iris_banner(raw).trim(), "A:B");
}

#[test]
fn a_written_line_that_looks_like_the_banner_after_the_prompt_stays() {
    let raw = "USER>\nノード: x インスタンス: y\nUSER>\n";
    assert_eq!(strip_iris_banner(raw).trim(), "ノード: x インスタンス: y");
}
