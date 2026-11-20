//! Spec 172, review round 2 (G3, G4): what the storage gate reads in a `Global`-style element, and
//! how far it follows a character reference.
//!
//! Each refusal has an allowed twin that must pass, so a gate that refuses everything stays red.

use iris_agentic_dev_core::policy::storage_globals_gate::check_storage_globals;
use serde_json::Value;

const DOC: &str = "IadSec.Probe.cls";

fn udl_sql(map_body: &str) -> String {
    format!(
        "Class IadSec.Probe Extends %Persistent [ StorageStrategy = SQLStorage ]\n{{\n\n\
         Property Name As %String;\n\n\
         Index IdKey On Name [ IdKey, Unique ];\n\n\
         Storage SQLStorage\n{{\n<SQLMap name=\"Master\">\n{map_body}\n<Type>data</Type>\n</SQLMap>\n\
         <Type>%Storage.SQL</Type>\n}}\n\n}}\n"
    )
}

fn code(r: &Option<Value>) -> &str {
    r.as_ref()
        .and_then(|v| v["error_code"].as_str())
        .unwrap_or("<passed>")
}

fn check(text: &str) -> Option<Value> {
    check_storage_globals(text, DOC, &[], "s1")
}

#[test]
fn an_ordinary_global_still_passes() {
    assert_eq!(
        code(&check(&udl_sql("<Global>^IadOk</Global>"))),
        "<passed>"
    );
}

#[test]
fn a_location_with_a_less_than_sign_is_not_left_unjudged() {
    // `&lt;` decodes to `<`, which ended the old read of the element at that character.
    for body in [
        "<Global>^IadOk&lt;</Global>",
        "<Global><![CDATA[^IadOk<x]]></Global>",
    ] {
        let r = check(&udl_sql(body));
        assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{body}: {r:?}");
    }
}

#[test]
fn an_element_that_is_opened_and_never_closed_is_refused() {
    let r = check(&udl_sql("<Global>^IadOk"));
    assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{r:?}");
}

#[test]
fn an_empty_element_is_not_a_reference() {
    assert_eq!(
        code(&check(&udl_sql("<Global/>\n<Global>^IadOk</Global>"))),
        "<passed>"
    );
}

#[test]
fn a_bare_indirection_in_map_code_is_refused() {
    let r = check(&udl_sql(
        "<Global>^IadOk</Global>\n<Data name=\"S\">\n<RetrievalCode> s {S}=$G(@g) </RetrievalCode>\n</Data>",
    ));
    assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{r:?}");
}

#[test]
fn a_reference_padded_with_zeros_is_decoded() {
    let zeros = "0".repeat(200);
    for body in [
        format!("<Global>&#{zeros}94;ROUTINE</Global>"),
        format!("<Global>&#x{zeros}5E;ROUTINE</Global>"),
        format!(
            "<Global>^IadOk</Global>\n<Data name=\"S\">\n<RetrievalCode> s {{S}}=$G(&#{zeros}94;ROUTINE({{L1}})) </RetrievalCode>\n</Data>"
        ),
    ] {
        let r = check(&udl_sql(&body));
        assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{body}: {r:?}");
    }
}
