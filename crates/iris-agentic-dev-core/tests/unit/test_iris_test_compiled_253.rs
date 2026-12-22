//! #253: `iris_test` runs compiled test classes when iad makes the run root.
//!
//! With no `^UnitTestRoot`, iad points the global at an empty directory of its own. `RunTest`
//! finds no suite in an empty directory unless it gets `/norecursive`, and with `/noload` it runs
//! only the classes named in the test case piece of the spec. So on its own root iad looks up the
//! compiled, non-abstract `%UnitTest.TestCase` subclasses the pattern names and passes them as
//! `:A;B` with `/norecursive`. A root the instance already has keeps the spec as it was.

use iris_agentic_dev_core::tools::{build_test_run_code, test_run_flags};

fn line_with<'a>(code: &'a str, needle: &str) -> &'a str {
    code.lines()
        .find(|l| l.contains(needle))
        .unwrap_or_else(|| panic!("no line with `{needle}` in:\n{code}"))
}

#[test]
fn the_manager_gets_the_spec_and_flags_the_run_decided() {
    let code = build_test_run_code("MyApp.Tests", test_run_flags(), "tok", false);
    assert!(
        code.contains("##class(%UnitTest.Manager).RunTest(iadSpec,iadFlags,\"tok\")"),
        "{code}"
    );
    let init = line_with(&code, "Set iadRootWas=");
    assert!(init.contains("iadSpec=\"MyApp.Tests\""), "{init}");
    assert!(
        init.contains("iadFlags=\"/verbose=1/nodelete/noload\""),
        "{init}"
    );
}

#[test]
fn only_a_run_on_its_own_root_looks_up_the_compiled_classes() {
    let code = build_test_run_code("MyApp.Tests", test_run_flags(), "tok", false);
    let lookup = line_with(&code, "%Dictionary.CompiledClass");
    assert!(
        lookup.trim_start().starts_with("If iadRootOwn,"),
        "{lookup}"
    );
    // A spec that already names its test case (`Pkg:Class`) is left as it is.
    assert!(lookup.contains("'[\":\""), "{lookup}");
    for needle in [
        "%UnitTest.TestCase",
        "Abstract",
        "Set iadSpec=\":\"_iadCls",
        "iadFlags=iadFlags_\"/norecursive\"",
    ] {
        assert!(lookup.contains(needle), "lookup lacks {needle}: {lookup}");
    }
    // After the root is made, before the job runs.
    let made = code.find("Set ^UnitTestRoot=iadRoot").unwrap();
    let at = code.find("%Dictionary.CompiledClass").unwrap();
    let job = code.find(" Job ").unwrap();
    assert!(made < at && at < job, "{code}");
}

#[test]
fn a_test_production_does_not_look_up_classes() {
    let code = build_test_run_code("MyApp.ProdTest", test_run_flags(), "tok", true);
    assert!(!code.contains("%Dictionary.CompiledClass"), "{code}");
    assert!(code.contains("##class(MyApp.ProdTest).Run()"), "{code}");
}

#[test]
fn the_lookup_keeps_the_pattern_data() {
    let code = build_test_run_code("X\" Kill ^Y Set z=\"", test_run_flags(), "tok", false);
    let lookup = line_with(&code, "%Dictionary.CompiledClass");
    assert!(!lookup.contains("X\" Kill"), "{lookup}");
    assert!(lookup.contains("X\"\" Kill"), "{lookup}");
}
