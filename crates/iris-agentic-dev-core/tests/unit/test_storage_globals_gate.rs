//! The storage-globals gate on `iris_doc`'s write point: a class written through iad may not lay
//! its storage over a code-storage global (fixed rule) or a global on the server's blocklist.
//!
//! Without it, a class whose SQL map was `<Global>^ROUTINE</Global>` compiled through `iris_doc`,
//! and `iris_query` then read routine names out of `^ROUTINE` (measured on master 5381d179,
//! 2026-11-11), while `iris_execute` naming `^ROUTINE` is `CODE_EDIT_BLOCKED`.
//!
//! Run: `RUST_TEST_THREADS=12 cargo test --features testing --test unit test_storage_globals_gate`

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

fn udl_default(keywords: &str) -> String {
    format!(
        "Class IadSec.Probe Extends %Persistent\n{{\n\nProperty Name As %String;\n\n\
         Storage Default\n{{\n<Data name=\"ProbeDefaultData\">\n<Value name=\"1\">\n\
         <Value>%%CLASSNAME</Value>\n</Value>\n</Data>\n{keywords}\n\
         <Type>%Storage.Persistent</Type>\n}}\n\n}}\n"
    )
}

fn code(r: &Option<Value>) -> &str {
    r.as_ref()
        .and_then(|v| v["error_code"].as_str())
        .unwrap_or("<passed>")
}

fn check(text: &str, blocklist: &[&str]) -> Option<Value> {
    let bl: Vec<String> = blocklist.iter().map(|s| s.to_string()).collect();
    check_storage_globals(text, DOC, &bl, "s1")
}

#[test]
fn a_map_over_a_code_storage_global_is_refused_in_every_spelling() {
    for body in [
        "<Global>^ROUTINE</Global>",
        "<Global>ROUTINE</Global>",
        "<Global>^routine</Global>",
        "<Global>^|\"%SYS\"|ROUTINE</Global>",
        "<Global>^[\"USER\"]rOBJ</Global>",
        "<Global>^IadX</Global>\n<Subscript name=\"1\">\n<DataAccess>^oddDEF({L1})</DataAccess>\n</Subscript>",
        "<Global>^IadX</Global>\n<Data name=\"S\">\n<RetrievalCode> s {S}=$G(^ROUTINE({L1},0))</RetrievalCode>\n</Data>",
        "<Global>^IadX</Global>\n<Data name=\"S\">\n<RetrievalCode><![CDATA[ s {S}=$G(^rOBJ({L1})) ]]></RetrievalCode>\n</Data>",
    ] {
        let r = check(&udl_sql(body), &[]);
        assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{body}: {r:?}");
    }
    let r = check(
        &udl_sql("<Global>^ROUTINE</Global>").replace(
            "SQLStorage\n{",
            "SQLStorage\n{\n<SqlIdExpression>$i(^IadX)</SqlIdExpression>",
        ),
        &[],
    );
    assert_eq!(code(&r), "CODE_EDIT_BLOCKED");
}

#[test]
fn default_storage_over_a_code_storage_global_is_refused() {
    for kw in [
        "<DataLocation>^ROUTINE</DataLocation>",
        "<IdLocation>^oddDEF</IdLocation>",
        "<IndexLocation>^rINDEX</IndexLocation>",
        "<StreamLocation>rOBJ</StreamLocation>",
        "<CounterLocation>^ROUTINE</CounterLocation>",
    ] {
        let r = check(&udl_default(kw), &[]);
        assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{kw}: {r:?}");
    }
}

#[test]
fn a_counter_in_sql_id_expression_is_read() {
    let text = udl_sql("<Global>^IadX</Global>").replace(
        "SQLStorage\n{",
        "SQLStorage\n{\n<SqlIdExpression>$i(^ROUTINE(\"n\"))</SqlIdExpression>",
    );
    assert_eq!(code(&check(&text, &[])), "CODE_EDIT_BLOCKED");
}

#[test]
fn a_brace_line_inside_map_code_does_not_end_the_scan() {
    // A `}` alone on a line inside a CDATA value must not be taken for the end of the block.
    let body = "<Global>^IadX</Global>\n<Data name=\"S\">\n<RetrievalCode><![CDATA[ if 1 {\n}\n]]></RetrievalCode>\n</Data>\n<Global>^ROUTINE</Global>";
    assert_eq!(code(&check(&udl_sql(body), &[])), "CODE_EDIT_BLOCKED");
}

#[test]
fn class_xml_storage_is_read() {
    let xml =
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Export generator=\"IRIS\" version=\"26\">\n\
               <Class name=\"IadSec.Probe\">\n<Super>%Persistent</Super>\n\
               <Storage name=\"Default\">\n<Type>%Storage.Persistent</Type>\n\
               <DataLocation>^ROUTINE</DataLocation>\n</Storage>\n</Class>\n</Export>\n";
    assert_eq!(code(&check(xml, &[])), "CODE_EDIT_BLOCKED");
}

#[test]
fn a_blocklisted_global_is_refused_as_the_servers_limit() {
    for body in [
        "<Global>^IadSecretX</Global>",
        "<Global>IadSecretX</Global>",
        "<Global>^IadX</Global>\n<Subscript name=\"1\">\n<DataAccess>^IadSecretY({L1})</DataAccess>\n</Subscript>",
    ] {
        let r = check(&udl_sql(body), &["^IadSecret*"]);
        assert_eq!(code(&r), "SYSTEM_BLOCKLIST", "{body}: {r:?}");
        assert_eq!(r.unwrap()["custom_pattern"], true, "{body}");
    }
    let text = udl_default("<DataLocation>^IadOk.D</DataLocation>").replace(
        "Property Name",
        "Parameter DEFAULTGLOBAL = \"^IadSecret\";\n\nProperty Name",
    );
    assert_eq!(code(&check(&text, &["^IadSecret*"])), "SYSTEM_BLOCKLIST");
}

#[test]
fn ordinary_classes_pass() {
    assert!(check(&udl_sql("<Global>^IadSm172Member</Global>\n<Subscript name=\"1\">\n<Expression>{ID}</Expression>\n</Subscript>"), &["^IadSecret*"]).is_none());
    assert!(check(
        &udl_default(
            "<DataLocation>^IadSec.ProbeD</DataLocation>\n<IdLocation>^IadSec.ProbeD</IdLocation>"
        ),
        &[]
    )
    .is_none());
    // A delimiter `"^"` is not a global.
    assert!(check(&udl_sql("<Global>^IadX</Global>\n<Data name=\"S\">\n<Delimiter>\"^\"</Delimiter>\n<Piece>1</Piece>\n</Data>"), &[]).is_none());
    // No storage block at all.
    assert!(check(
        "Class IadSec.Probe\n{\n\nClassMethod M()\n{\n w $O(^ROUTINE(\"\"))\n}\n\n}\n",
        &[]
    )
    .is_none());
}

#[test]
fn code_outside_the_storage_block_is_not_this_gates_business() {
    // Method code is the code-edit and compile-time gates' to judge; this gate reads storage only,
    // so a method after the storage block that names ^ROUTINE does not trip it.
    let text = udl_default("<DataLocation>^IadSec.ProbeD</DataLocation>").replace(
        "\n\n}\n",
        "\n\nClassMethod Count() As %Integer\n{\n q $D(^ROUTINE)\n}\n\n}\n",
    );
    assert!(text.contains("ClassMethod Count"), "{text}");
    assert!(check(&text, &[]).is_none(), "{text}");
}

#[test]
fn only_class_documents_are_read() {
    let mac = "ROUTINE Probe\n s x=$G(^ROUTINE(\"a\"))\n";
    assert!(check_storage_globals(mac, "Probe.mac", &[], "s1").is_none());
    assert_eq!(
        code(&check_storage_globals(
            &udl_sql("<Global>^ROUTINE</Global>"),
            "IadSec.Probe.CLS",
            &[],
            "s1"
        )),
        "CODE_EDIT_BLOCKED"
    );
}

#[test]
fn default_global_is_read_with_the_suffixes_iris_adds() {
    // IRIS lays default storage at DEFAULTGLOBAL plus `D`, `I` and `S`; `^SY` becomes `^SYS`.
    let text = udl_default("<DataLocation>^IadOk.D</DataLocation>").replace(
        "Property Name",
        "Parameter DEFAULTGLOBAL = \"^SY\";\n\nProperty Name",
    );
    assert_eq!(code(&check(&text, &[])), "CODE_EDIT_BLOCKED");
    let xml = "<?xml version=\"1.0\"?>\n<Export>\n<Class name=\"IadSec.Probe\">\n\
               <Parameter name=\"DEFAULTGLOBAL\">\n<Default>^ROUTINE</Default>\n</Parameter>\n\
               </Class>\n</Export>\n";
    assert_eq!(code(&check(xml, &[])), "CODE_EDIT_BLOCKED");
}

#[test]
fn a_stream_property_location_is_read() {
    let text = udl_default("<DataLocation>^IadSec.ProbeD</DataLocation>").replace(
        "Property Name As %String;",
        "Property Body As %Stream.GlobalCharacter(LOCATION = \"^ROUTINE\");",
    );
    assert_eq!(code(&check(&text, &[])), "CODE_EDIT_BLOCKED");
    let xml = "<?xml version=\"1.0\"?>\n<Export>\n<Class name=\"IadSec.Probe\">\n\
               <Property name=\"Body\">\n<Type>%Stream.GlobalCharacter</Type>\n\
               <Parameter name=\"LOCATION\" value=\"^IadSecretS\"/>\n</Property>\n\
               </Class>\n</Export>\n";
    assert_eq!(code(&check(xml, &["^IadSecret*"])), "SYSTEM_BLOCKLIST");
}

#[test]
fn xml_escapes_and_cdata_do_not_hide_a_global() {
    for body in [
        "<Global>&#94;ROUTINE</Global>",
        "<Global>R&#x4F;UTINE</Global>",
        "<Global><![CDATA[^ROUTINE]]></Global>",
        "<Global>^IadX</Global>\n<!-- } -->\n<Global>^rOBJ</Global>",
    ] {
        assert_eq!(
            code(&check(&udl_sql(body), &[])),
            "CODE_EDIT_BLOCKED",
            "{body}"
        );
    }
}

#[test]
fn a_global_named_through_indirection_is_refused() {
    let r = check(&udl_sql("<Global>@gname</Global>"), &[]);
    assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{r:?}");
}

#[test]
fn an_unbalanced_brace_keeps_the_scan_going() {
    // A `{` in map code that IRIS might count is read as still inside the block, so what follows
    // the first closing brace is read too.
    let text = udl_sql("<Global>^IadX</Global>\n<Data name=\"S\">\n<RetrievalCode> s x=\"{\" </RetrievalCode>\n</Data>")
        .replacen("\n}\n\n}\n", "\n}\n<SQLMap name=\"M2\">\n<Global>^ROUTINE</Global>\n</SQLMap>\n}\n\n}\n", 1);
    assert!(text.contains("M2"), "{text}");
    assert_eq!(code(&check(&text, &[])), "CODE_EDIT_BLOCKED");
}

#[test]
fn non_ascii_text_is_read_without_a_panic() {
    let body = "<Global>^IadX</Global>\n<Data name=\"S\">\n<RetrievalCode> s x=\"é&é;\" </RetrievalCode>\n</Data>";
    assert!(check(&udl_sql(body), &[]).is_none());
    assert_eq!(
        code(&check(
            &udl_sql(&format!("{body}\n<Global>^ROUTINE</Global>")),
            &[]
        )),
        "CODE_EDIT_BLOCKED"
    );
}

/// The benchmark's raw write (`benchmark::container::write_and_compile`, behind `Direct`) refuses
/// a class over a code-storage global before any request. The connection points at a closed
/// port, so a refused class fails with the gate's code and an allowed one fails on the
/// connection: the check runs first, with no IRIS involved.
#[tokio::test]
async fn test_storage_globals_gate_benchmark_raw_write_refuses_before_sending() {
    use iris_agentic_dev_core::benchmark::container::write_and_compile;
    use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
    let conn = IrisConnection::new(
        "http://127.0.0.1:9".to_string(),
        "USER",
        "_SYSTEM",
        "SYS",
        DiscoverySource::ExplicitFlag,
    );
    let client = conn
        .client(iris_agentic_dev_core::iris::http::ClientKind::Call)
        .expect("client");
    let routine = udl_sql("<Global>^ROUTINE</Global>\n<Subscript name=\"1\">\n<Expression>{Name}</Expression>\n</Subscript>");
    let err = write_and_compile(&conn, &client, "USER", DOC, &routine)
        .await
        .expect_err("a class over ^ROUTINE");
    assert!(err.to_string().contains("CODE_EDIT_BLOCKED"), "{err}");
    // The reason, not a bare "refused": the body's `message` names the global.
    assert!(err.to_string().contains("^ROUTINE"), "{err}");

    let fine = udl_sql("<Global>^IadSecFine</Global>\n<Subscript name=\"1\">\n<Expression>{Name}</Expression>\n</Subscript>");
    let err = write_and_compile(&conn, &client, "USER", DOC, &fine)
        .await
        .expect_err("nothing listens on port 9");
    assert!(
        !err.to_string().contains("CODE_EDIT_BLOCKED"),
        "an allowed class was refused: {err}"
    );
}

#[test]
fn a_doubled_quote_inside_a_parameter_value_does_not_end_it() {
    // ObjectScript writes a quote inside a string as `""`. A pattern that stopped at the first
    // `"` read `LOCATION = "^|""%SYS""|ROUTINE"` as `^|` and passed the class (review 2026-11-14).
    let location = udl_default("<DataLocation>^IadSec.ProbeD</DataLocation>").replace(
        "Property Name As %String;",
        "Property Body As %Stream.GlobalCharacter(LOCATION = \"^|\"\"%SYS\"\"|ROUTINE\");",
    );
    let r = check(&location, &[]);
    assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{r:?}");
    // Refused whole as an extended reference, so the reported global is the raw value.
    assert_eq!(r.as_ref().unwrap()["global"], "^|\"%SYS\"|ROUTINE", "{r:?}");
    let default = udl_default("<DataLocation>^IadOk.D</DataLocation>").replace(
        "Property Name",
        "Parameter DEFAULTGLOBAL = \"^|\"\"%SYS\"\"|ROUTINE\";\n\nProperty Name",
    );
    assert_eq!(code(&check(&default, &[])), "CODE_EDIT_BLOCKED");
}

#[test]
fn class_xml_after_a_byte_order_mark_or_a_comment_is_still_read() {
    let body = "<Export generator=\"IRIS\">\n<Class name=\"IadSec.Probe\">\n\
                <Storage name=\"S\">\n<Type>%Storage.SQL</Type>\n<SQLMap name=\"Master\">\n\
                <Global>^ROUTINE</Global>\n</SQLMap>\n</Storage>\n</Class>\n</Export>\n";
    for head in [
        "\u{feff}",
        "<!-- exported -->\n",
        "\u{feff}<!-- x -->\n<?xml version=\"1.0\"?>\n",
    ] {
        let r = check(&format!("{head}{body}"), &[]);
        assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{head:?}: {r:?}");
    }
}

#[test]
fn a_parameter_computed_at_compile_time_is_refused_as_unchecked() {
    // A braced value is an expression IRIS evaluates when it compiles: `{"^ROU"_"TINE"}` names a
    // global this lexical gate cannot see, so it is refused like `@`.
    for param in [
        "Parameter DEFAULTGLOBAL = {\"^ROU\"_\"TINE\"};",
        "Parameter DEFAULTGLOBAL = { \"^IadOk\" };",
    ] {
        let text = udl_default("<DataLocation>^IadOk.D</DataLocation>")
            .replace("Property Name", &format!("{param}\n\nProperty Name"));
        let r = check(&text, &[]);
        assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{param}: {r:?}");
        assert!(
            r.as_ref().unwrap()["message"]
                .as_str()
                .unwrap()
                .contains("cannot be checked"),
            "{r:?}"
        );
    }
    let location = udl_default("<DataLocation>^IadSec.ProbeD</DataLocation>").replace(
        "Property Name As %String;",
        "Property Body As %Stream.GlobalCharacter(LOCATION = {\"^ROU\"_\"TINE\"});",
    );
    assert_eq!(code(&check(&location, &[])), "CODE_EDIT_BLOCKED");
}

#[test]
fn a_parameter_whose_equals_sign_is_on_the_next_line_is_read() {
    let text = udl_default("<DataLocation>^IadOk.D</DataLocation>").replace(
        "Property Name",
        "Parameter DEFAULTGLOBAL\n  = \"^ROUTINE\";\n\nProperty Name",
    );
    assert_eq!(code(&check(&text, &[])), "CODE_EDIT_BLOCKED");
}

#[test]
fn an_application_global_with_quotes_in_its_subscript_still_passes() {
    // Unescaping `""` must not make an ordinary global look like code storage.
    let text = udl_default("<DataLocation>^IadSec.ProbeD</DataLocation>").replace(
        "Property Name As %String;",
        "Property Body As %Stream.GlobalCharacter(LOCATION = \"^IadSec.Notes(\"\"body\"\")\");",
    );
    assert_eq!(code(&check(&text, &[])), "<passed>");
}

// ── Frank's review of 1.7.2 (2026-11-16): B1 allowlist, B2 quote-aware qualifier ────────────────

/// B1. The gate used to refuse only `{` and `@`; a value it could not reduce to a name counted as
/// "no global". A Global, location or DEFAULTGLOBAL value must now be a plain `^name` with optional
/// subscripts, and anything else is refused as unreadable.
#[test]
fn a_global_value_that_is_not_a_plain_name_is_refused() {
    for value in [
        "$$$GlobalName",
        "^$$$GlobalName",
        "##expression(\"^ROUTINE\")",
        "$Name(^IadX)",
        "^$ROUTINE",
        "^ROU_\"TINE\"",
        "^[\"USER\"]IadX",
        "^|\"USER\"|IadX",
        "^||IadX",
        "^(1)",
        "^",
        "IadX D",
        "^IadX\"",
    ] {
        let map = format!("<Global>{value}</Global>");
        let r = check(&udl_sql(&map), &[]);
        assert_eq!(
            code(&r),
            "CODE_EDIT_BLOCKED",
            "<Global>{value}</Global>: {r:?}"
        );
        let loc = udl_default(&format!("<DataLocation>{value}</DataLocation>"));
        let r = check(&loc, &[]);
        assert_eq!(
            code(&r),
            "CODE_EDIT_BLOCKED",
            "<DataLocation>{value}: {r:?}"
        );
    }
}

#[test]
fn a_defaultglobal_that_is_not_a_plain_name_is_refused() {
    for value in [
        "$$$Name",
        "^[\"USER\"]IadX",
        "^|\"USER\"|IadX",
        // With USEEXTENTSET the compiler takes a bare qualifier as the database prefix of the
        // extent global it generates (`CompileStorage`, `%occStorageCompiler`), which reaches
        // another database.
        "^|\"%SYS\"|",
        "^[\"%SYS\"]",
        "^$ROUTINE",
        "$Name(1)",
    ] {
        let doc = format!(
            "Class IadSec.Probe Extends %Persistent\n{{\n\nParameter DEFAULTGLOBAL = {value};\n\n}}\n"
        );
        let r = check(&doc, &[]);
        assert_eq!(
            code(&r),
            "CODE_EDIT_BLOCKED",
            "DEFAULTGLOBAL = {value}: {r:?}"
        );
    }
}

#[test]
fn a_storage_region_with_a_preprocessor_form_or_an_indirect_reference_is_refused() {
    for body in [
        "<Data name=\"S\">\n<RetrievalCode> s {S}=$G(^IadX($$$K))</RetrievalCode>\n</Data>",
        "<Data name=\"S\">\n<RetrievalCode> s {S}=##expression(\"1\")</RetrievalCode>\n</Data>",
        "<Data name=\"S\">\n<RetrievalCode> s {S}=$G(^$ROUTINE(\"x\"))</RetrievalCode>\n</Data>",
        "<Data name=\"S\">\n<RetrievalCode> s {S}=$G(^|\"a|b\"|IadX(1))</RetrievalCode>\n</Data>",
        "<Data name=\"S\">\n<RetrievalCode> s {S}=$G(^[\"a\"]IadX(1))</RetrievalCode>\n</Data>",
    ] {
        let doc = udl_sql(&format!("<Global>^IadX</Global>\n{body}"));
        let r = check(&doc, &[]);
        assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{body}: {r:?}");
    }
}

#[test]
fn plain_application_globals_still_pass() {
    for value in [
        "^IadX",
        "^IadX(1)",
        "^IadX(\"a\",2)",
        "^%IadX",
        "^Sample.PersonD",
        "^Sample.Person.Detail1",
    ] {
        let r = check(&udl_sql(&format!("<Global>{value}</Global>")), &[]);
        assert!(r.is_none(), "<Global>{value}</Global> should pass: {r:?}");
        let r = check(
            &udl_default(&format!("<DataLocation>{value}</DataLocation>")),
            &[],
        );
        assert!(
            r.is_none(),
            "<DataLocation>{value}</DataLocation> should pass: {r:?}"
        );
    }
    let doc = "Class IadSec.Probe Extends %Persistent\n{\n\nParameter DEFAULTGLOBAL = \"^IadSecProbe\";\n\n}\n";
    assert!(check(doc, &[]).is_none());
}

/// B2. The qualifier skip stopped at the first `|` or `]` even inside a string, so a name behind a
/// qualifier whose string held that character was read off the wrong offset.
#[test]
fn a_qualifier_with_a_delimiter_in_a_string_does_not_hide_the_name() {
    for value in [
        "^|\"a|b\"|ROUTINE",
        "^[\"a]b\"]ROUTINE",
        "^|\"a\"\"|b\"|ROUTINE",
        "^[\"a\"\"]b\"]rOBJ",
    ] {
        let r = check(&udl_sql(&format!("<Global>{value}</Global>")), &[]);
        assert_eq!(
            code(&r),
            "CODE_EDIT_BLOCKED",
            "<Global>{value}</Global>: {r:?}"
        );
    }
}

// ── Frank's review of 1.7.2, should-fix items M1 to M4 ──────────────────────────────────────────

fn xml_class(inside_class: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Export generator=\"IRIS\" version=\"26\">\n\
         <Class name=\"IadSec.Probe\">\n<Super>%Persistent</Super>\n{inside_class}\n</Class>\n</Export>\n"
    )
}

fn xml_storage(body: &str) -> String {
    xml_class(&format!(
        "<Storage name=\"Default\">\n<Type>%Storage.Persistent</Type>\n{body}\n</Storage>"
    ))
}

/// M1. A processing instruction is dropped by an XML parser. One inside a name splits it in two,
/// and one holding `</Storage>` ends the region early.
#[test]
fn a_processing_instruction_does_not_split_a_name_or_end_the_region() {
    let split = xml_storage("<DataLocation>^ROU<?x y?>TINE</DataLocation>");
    assert_eq!(code(&check(&split, &[])), "CODE_EDIT_BLOCKED", "split name");
    let early = xml_storage("<?x </Storage> ?>\n<DataLocation>^ROUTINE</DataLocation>");
    assert_eq!(code(&check(&early, &[])), "CODE_EDIT_BLOCKED", "early end");
}

/// M2. A DTD can define an entity the parser expands and this reader does not.
#[test]
fn a_class_xml_with_a_doctype_or_entity_declaration_is_refused() {
    let doc = format!(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE Export [<!ENTITY r \"ROUTINE\">]>\n{}",
        xml_storage("<DataLocation>^&r;</DataLocation>").replacen(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "",
            1
        )
    );
    assert_eq!(code(&check(&doc, &[])), "CODE_EDIT_BLOCKED");
    let lower = doc.replace("DOCTYPE", "doctype");
    assert_eq!(code(&check(&lower, &[])), "CODE_EDIT_BLOCKED");
}

/// A DTD stands in the prolog or nowhere: a BOM, the XML declaration, comments and processing
/// instructions ahead of it do not hide it.
#[test]
fn a_doctype_behind_a_bom_a_comment_or_a_processing_instruction_is_refused() {
    let body = xml_storage("<DataLocation>^&r;</DataLocation>").replacen(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "",
        1,
    );
    for prolog in [
        "\u{feff}<!DOCTYPE Export [<!ENTITY r \"ROUTINE\">]>\n",
        "<?xml version=\"1.0\"?>\n<!-- export -->\n<?pi x?>\n  <!DOCTYPE Export [<!ENTITY r \"ROUTINE\">]>\n",
        "\n\t<!doctype Export [<!entity r \"ROUTINE\">]>",
    ] {
        let doc = format!("{prolog}{body}");
        assert_eq!(code(&check(&doc, &[])), "CODE_EDIT_BLOCKED", "{prolog:?}");
    }
}

/// A class that serves HTML writes `<!DOCTYPE html>` in a method. That is text in UDL, not a
/// declaration, and the published Todo example's REST class was refused for it.
#[test]
fn a_udl_class_that_writes_an_html_doctype_is_not_refused_for_it() {
    let udl = "Class IadSec.Page Extends %CSP.REST\n{\n\n\
               XData UrlMap [ XMLNamespace = \"http://www.intersystems.com/urlmap\" ]\n{\n\
               <Routes><Route Url=\"/\" Method=\"GET\" Call=\"Index\"/></Routes>\n}\n\n\
               ClassMethod Index() As %Status\n{\n    Write \"<!DOCTYPE html><html></html>\"\n    \
               Quit $$$OK\n}\n\n}\n";
    assert_eq!(check(udl, &[]), None, "{udl}");
}

/// Past the prolog, a DTD that can define something is still refused wherever it sits: an entity
/// declaration, an internal subset, or an external identifier. How IRIS parses a UDL `Storage`
/// body is not measured, so a DTD at the top of one must not get through.
#[test]
fn a_dtd_that_can_define_an_entity_is_refused_anywhere() {
    for decl in [
        "<!DOCTYPE x [<!ENTITY g \"^ROUTINE\">]>",
        "<!doctype x\n[ ]>",
        "<!DOCTYPE x SYSTEM \"g.dtd\">",
        "<!DOCTYPE x PUBLIC \"-//x//EN\" \"g.dtd\">",
        "<!ENTITY g \"^ROUTINE\">",
    ] {
        let udl = format!(
            "Class IadSec.P Extends %Persistent\n{{\n\nStorage Default\n{{\n{decl}\n\
             <DataLocation>&g;</DataLocation>\n<Type>%Storage.Persistent</Type>\n}}\n\n}}\n"
        );
        assert_eq!(code(&check(&udl, &[])), "CODE_EDIT_BLOCKED", "{decl}");
        let method = format!(
            "Class IadSec.Page Extends %RegisteredObject\n{{\n\nClassMethod Index()\n{{\n    \
             Write \"{}\"\n}}\n\n}}\n",
            decl.replace('"', "\"\"")
        );
        assert_eq!(
            code(&check(&method, &[])),
            "CODE_EDIT_BLOCKED",
            "in a method: {decl}"
        );
    }
}

/// M3. Parameter forms the reader missed: `<Default>` with attributes or space, an encoded name,
/// and an expression that IRIS evaluates.
#[test]
fn class_xml_parameter_forms_are_all_read() {
    for param in [
        "<Parameter name=\"DEFAULTGLOBAL\"><Default xml:space=\"preserve\">^ROUTINE</Default></Parameter>",
        "<Parameter name=\"DEFAULTGLOBAL\"><Default >^ROUTINE</Default></Parameter>",
        "<Parameter name=\"DEFAULT&#71;LOBAL\"><Default>^ROUTINE</Default></Parameter>",
        "<Parameter name=\"DEFAULTGLOBAL\"><Expression>\"^ROU\"_\"TINE\"</Expression></Parameter>",
        "<Parameter name=\"DEFAULTGLOBAL\" type=\"COSEXPRESSION\"><Default>x</Default></Parameter>",
    ] {
        let r = check(&xml_class(param), &[]);
        assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{param}: {r:?}");
    }
    let udl = "Class IadSec.Probe Extends %Persistent\n{\n\nParameter DEFAULTGLOBAL As COSEXPRESSION = \"x\";\n\n}\n";
    assert_eq!(code(&check(udl, &[])), "CODE_EDIT_BLOCKED");
}

/// M4. Storage locations the reader skipped, and the counter global's suffix.
#[test]
fn every_storage_location_element_and_suffix_is_read() {
    for tag in [
        "Location",
        "ExtentLocation",
        "VersionLocation",
        "CounterLocation",
    ] {
        let r = check(&xml_storage(&format!("<{tag}>^ROUTINE</{tag}>")), &[]);
        assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{tag}: {r:?}");
    }
    // `^rMA` plus the counter suffix `C` is `^rMAC`, a code global.
    let doc =
        "Class IadSec.Probe Extends %Persistent\n{\n\nParameter DEFAULTGLOBAL = \"^rMA\";\n\n}\n";
    let r = check(doc, &[]);
    assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{r:?}");
}

/// T1 (Frank's 1.7.2 review): the target's `globalBlocklist` reaches the gate through `iris_doc`,
/// and the gate runs with the compile-time gate switched off. Nothing listens on port 9: a
/// refusal comes before any request, and a class that is let through fails on the connection.
#[tokio::test]
async fn iris_doc_judges_a_class_against_the_targets_blocklist_with_the_compile_gate_off() {
    use iris_agentic_dev_core::iris::config_sources::{
        ConfigSnapshot, LoadInputs, CONFIG_FILE_NAME,
    };
    use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
    use iris_agentic_dev_core::skills::SkillRegistry;
    use iris_agentic_dev_core::tools::{IrisTools, Toolset};

    let dir = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let (home, proj) = (root.join("home"), root.join("proj"));
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(
        home.join(CONFIG_FILE_NAME),
        "write_tools_enabled = true\ndestructive_tools_enabled = true\n\n\
         [policy.default]\nmcpTemplate = \"dev\"\nwriteTools = true\ndestructiveTools = true\n\
         dataPolicy = \"allow\"\ncompileTimeGate = false\nglobalBlocklist = [\"^IadSecret*\"]\n",
    )
    .unwrap();
    let inputs = LoadInputs {
        cwd: proj,
        home: Some(home),
        ..Default::default()
    };
    let snapshot = ConfigSnapshot::load(&inputs);
    let declared = snapshot.declared_gates();
    let conn = IrisConnection::new(
        "http://127.0.0.1:9",
        "USER",
        "u",
        "p",
        DiscoverySource::ExplicitFlag,
    );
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

    let put = |map: &str| {
        t.call_gated(
            "iris_doc",
            serde_json::json!({"mode": "put", "name": DOC, "content": udl_sql(map),
                "namespace": "USER"}),
        )
    };
    let body = |r: Result<rmcp::model::CallToolResult, String>| -> Value {
        serde_json::from_str(&r.unwrap().content[0].as_text().unwrap().text).unwrap()
    };
    let blocked = body(put("<Global>^IadSecretX</Global>").await);
    assert_eq!(blocked["error_code"], "SYSTEM_BLOCKLIST", "{blocked}");
    let code_storage = body(put("<Global>^ROUTINE</Global>").await);
    assert_eq!(
        code_storage["error_code"], "CODE_EDIT_BLOCKED",
        "{code_storage}"
    );
    let fine = body(put("<Global>^IadFine</Global>").await);
    assert!(
        !fine.to_string().contains("CODE_EDIT_BLOCKED")
            && !fine.to_string().contains("SYSTEM_BLOCKLIST"),
        "an application global was refused: {fine}"
    );
}

/// L1. A comment between `Storage <name>` and its `{` must not hide the block.
#[test]
fn a_comment_between_the_storage_header_and_its_brace_does_not_hide_the_block() {
    for gap in [
        "\n// a note\n",
        "\n/// a note\n",
        "\n/* a note */\n",
        " // note\n",
    ] {
        let doc = format!(
            "Class IadSec.Probe Extends %Persistent\n{{\n\nProperty Name As %String;\n\n\
             Storage Default{gap}{{\n<DataLocation>^ROUTINE</DataLocation>\n}}\n\n}}\n"
        );
        let r = check(&doc, &[]);
        assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{gap:?}: {r:?}");
    }
}

/// L2. The gate keyed on the document name ending `.cls`. A class document is read whatever it is
/// called, so a name Atelier normalizes (trailing space or dot) or a wrong extension is no way
/// round it; a routine is still left alone.
#[test]
fn a_class_is_read_under_any_document_name() {
    let doc = udl_default("<DataLocation>^ROUTINE</DataLocation>");
    for name in [
        "IadSec.Probe.cls ",
        "IadSec.Probe.cls.",
        "IadSec.Probe.CLS",
        "IadSec.Probe.txt",
    ] {
        let r = check_storage_globals(&doc, name, &[], "s1");
        assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{name}: {r:?}");
    }
    let routine = "ROUTINE R\nR ; Storage Default\n Quit\n";
    assert!(check_storage_globals(routine, "R.mac", &[], "s1").is_none());
}

/// M4 (Frank's 1.7.2 review), the USEEXTENTSET forms. Measured on `iris-dev-iris` (2026.2), a class
/// with `Parameter USEEXTENTSET = 1` and `Parameter DEFAULTGLOBAL = "^IadX172Ext"` got
/// `ExtentLocation ^IadX172Ext`, `DataLocation` and `IdLocation ^IadX172Ext.1`, index globals
/// `^IadX172Ext.2`, `.3`, ..., `IndexLocation ^IadX172Ext.I` and `StreamLocation ^IadX172Ext.S`. A
/// default global that is not itself a code-storage global can still produce one: `^IRIS.Sys`
/// gives `^IRIS.Sys.1`, `^IRIS.Sys.I` and `^IRIS.Sys.S`, which the `^IRIS.Sys.*` rule names.
#[test]
fn a_defaultglobal_whose_extent_set_names_are_code_storage_is_refused() {
    for value in ["^IRIS.Sys", "^IRIS.SysLog", "^SYS", "^SYSTEM"] {
        let doc = format!(
            "Class IadSec.Probe Extends %Persistent\n{{\n\nParameter USEEXTENTSET = 1;\n\n\
             Parameter DEFAULTGLOBAL = \"{value}\";\n\n}}\n"
        );
        let r = check(&doc, &[]);
        assert_eq!(code(&r), "CODE_EDIT_BLOCKED", "{value}: {r:?}");
    }
    let ok = "Class IadSec.Probe Extends %Persistent\n{\n\nParameter USEEXTENTSET = 1;\n\n\
              Parameter DEFAULTGLOBAL = \"^IadX172Ext\";\n\n}\n";
    assert!(
        check(ok, &[]).is_none(),
        "an application global still passes"
    );
}

/// The published example classes go through the gate as they are: the live test of the example
/// caught the HTML `<!DOCTYPE>` refusal only after a 70-minute CI run.
#[test]
fn the_published_todo_example_classes_pass() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/examples/todo-app");
    let mut seen = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "cls") {
            let text = std::fs::read_to_string(&path).unwrap();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            assert_eq!(
                check_storage_globals(&text, &name, &[], "s1"),
                None,
                "{name}"
            );
            seen += 1;
        }
    }
    assert!(seen >= 2, "the example's classes: {}", dir.display());
}

/// A broken element (`<Global>^X</Glob>`) is read as a global running to the next closing tag, so
/// the refusal used to quote the rest of the Storage block as the global's name. The name it shows
/// now stops at the first `<` or line break; the code and `matched` are unchanged.
#[test]
fn a_broken_element_is_refused_naming_only_what_it_holds() {
    let text = udl_sql(
        "<Global>^IadSm172Broken</Glob>\n<Subscript name=\"1\">\n<Expression>{Name}</Expression>\n</Subscript>",
    );
    let r = check(&text, &[]).expect("refused");
    assert_eq!(r["error_code"], "CODE_EDIT_BLOCKED", "{r}");
    assert_eq!(r["matched"], "not a plain global name", "{r}");
    let shown = r["global"].as_str().expect("a global");
    assert_eq!(shown, "^IadSm172Broken", "{r}");
    let message = r["message"].as_str().expect("a message");
    assert!(
        !message.contains("<Subscript") && !message.contains('\n'),
        "the message quotes the rest of the block: {message}"
    );
}
