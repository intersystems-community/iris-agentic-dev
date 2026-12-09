//! Spec 172, review round 2 (B-1 compile gate): the class XML scanner reads the text a parser
//! would see, and the gate reads a document name as Atelier does.
//!
//! The storage gate already decoded character references, CDATA and comments before it looked
//! (`c96a044d`); the compile-time gate matched raw text, so the same disguises got past it on the
//! stored-source path, which runs only this gate. Every refusal here has an allowed twin.

use iris_agentic_dev_core::policy::code_edit_gate::{
    check_compile_time_code_mode, included_documents,
};

fn xml_class(member: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<Export generator=\"IRIS\" version=\"26\">\n\
         <Class name=\"My.X\">\n{member}\n</Class>\n</Export>\n"
    )
}

macro_rules! assert_refused {
    ($content:expr, $doc:expr $(,)?) => {{
        let (content, doc): (&str, &str) = ($content, $doc);
        assert!(
            check_compile_time_code_mode(content, doc).is_some(),
            "{doc} should be refused:\n{content}"
        );
    }};
}

macro_rules! assert_allowed {
    ($content:expr, $doc:expr $(,)?) => {{
        let (content, doc): (&str, &str) = ($content, $doc);
        let verdict = check_compile_time_code_mode(content, doc);
        assert!(
            verdict.is_none(),
            "{doc} should be allowed, got {verdict:?}\n{content}"
        );
    }};
}

const GENERATOR_PLAIN: &str = "<Method name=\"G\"><CodeMode>objectgenerator</CodeMode></Method>";

#[test]
fn the_plain_generator_is_still_refused() {
    assert_refused!(&xml_class(GENERATOR_PLAIN), "My.X.cls");
}

#[test]
fn a_character_reference_in_the_mode_name_is_refused() {
    assert_refused!(
        &xml_class("<Method name=\"G\"><CodeMode>&#111;bjectgenerator</CodeMode></Method>"),
        "My.X.cls",
    );
    assert_refused!(
        &xml_class("<Method name=\"G\"><CodeMode>&#x6F;bjectgenerator</CodeMode></Method>"),
        "My.X.cls",
    );
}

#[test]
fn a_zero_padded_reference_is_refused() {
    assert_refused!(
        &xml_class("<Method name=\"G\"><CodeMode>&#0000111;bjectgenerator</CodeMode></Method>"),
        "My.X.cls",
    );
}

#[test]
fn cdata_around_the_mode_name_is_refused() {
    assert_refused!(
        &xml_class("<Method name=\"G\"><CodeMode><![CDATA[objectgenerator]]></CodeMode></Method>"),
        "My.X.cls",
    );
}

#[test]
fn a_comment_inside_the_mode_name_is_refused() {
    assert_refused!(
        &xml_class("<Method name=\"G\"><CodeMode>object<!-- x -->generator</CodeMode></Method>"),
        "My.X.cls",
    );
}

#[test]
fn an_attribute_on_the_element_is_refused() {
    assert_refused!(
        &xml_class("<Method name=\"G\"><CodeMode a=\"1\">objectgenerator</CodeMode ></Method>"),
        "My.X.cls",
    );
}

#[test]
fn a_braced_default_behind_a_reference_is_refused() {
    assert_refused!(
        &xml_class("<Parameter name=\"P\"><Default>&#123;$ZF(-1,\"id\")}</Default></Parameter>"),
        "My.X.cls",
    );
}

#[test]
fn a_parameter_expression_is_refused() {
    // `Expression` is the parameter keyword a braced value compiles to; class XML spells it out.
    for member in [
        "<Parameter name=\"P\"><Expression>$ZF(-1,\"id\")</Expression></Parameter>",
        "<Parameter name=\"P\"><Expression><![CDATA[1+1]]></Expression></Parameter>",
        "<Parameter name=\"P\"><Expression a=\"b\">&#49;+1</Expression></Parameter>",
    ] {
        assert_refused!(&xml_class(member), "My.X.cls");
    }
    assert_allowed!(
        &xml_class("<Parameter name=\"P\"><Expression></Expression></Parameter>"),
        "My.X.cls",
    );
}

#[test]
fn a_projection_with_an_attribute_is_refused() {
    assert_refused!(
        &xml_class("<Projection name=\"P\" type=\"%Projection.X\"/>"),
        "My.X.cls",
    );
}

#[test]
fn a_dtd_that_defines_an_entity_is_refused() {
    let xml = format!(
        "<?xml version=\"1.0\"?>\n<!DOCTYPE Export [<!ENTITY g \"objectgenerator\">]>\n{}",
        xml_class("<Method name=\"G\"><CodeMode>&g;</CodeMode></Method>")
            .trim_start_matches("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n")
    );
    assert_refused!(&xml, "My.X.cls");
}

#[test]
fn an_include_hidden_behind_a_reference_is_found() {
    let xml = xml_class("<IncludeCode>My&#x2E;Inc</IncludeCode>");
    let names = included_documents(&xml, "My.X.cls");
    assert!(
        names.iter().any(|n| n.eq_ignore_ascii_case("My.Inc.inc")),
        "{names:?}"
    );
}

#[test]
fn an_ordinary_class_xml_is_allowed() {
    assert_allowed!(
        &xml_class(
            "<Method name=\"M\"><Implementation><![CDATA[ Quit 1 ]]></Implementation></Method>",
        ),
        "My.X.cls",
    );
    assert_allowed!(
        &xml_class("<Parameter name=\"P\"><Default>plain</Default></Parameter>"),
        "My.X.cls",
    );
}

#[test]
fn a_trailing_dot_or_space_does_not_skip_the_gate() {
    // Atelier drops a trailing dot or space from a document name, so "My.X.cls." is "My.X.cls".
    let xml = xml_class(GENERATOR_PLAIN);
    for name in ["My.X.cls.", "My.X.cls ", "My.X.cls. ", "My.X.CLS.."] {
        assert_refused!(&xml, name);
    }
    let routine = "ROUTINE R\n#Execute Set x=1\n";
    assert_refused!(routine, "R.mac.");
    assert_refused!(routine, "R.inc ");
}

#[test]
fn a_trailing_dot_does_not_hide_the_includes() {
    let udl = "Include My.Inc\nClass My.X {}\n";
    let names = included_documents(udl, "My.X.cls.");
    assert!(
        names.iter().any(|n| n.eq_ignore_ascii_case("My.Inc.inc")),
        "{names:?}"
    );
}

#[test]
fn a_name_that_is_not_code_is_still_left_alone() {
    assert_allowed!("<CodeMode>objectgenerator</CodeMode>", "notes.txt");
    assert_allowed!("<CodeMode>objectgenerator</CodeMode>", "My.X.cls.txt");
}

#[test]
fn a_dtd_after_text_the_decoder_shrinks_is_refused_without_a_panic() {
    // The DTD sits at a raw offset past a comment; decoded, that offset can fall inside a
    // two-byte character, which used to panic when the refusal located the line. Both parities.
    // The comment is in the prolog, the one place a DTD can stand.
    let padding = "x".repeat(30);
    for lead in ["", "a"] {
        let tail = format!("{lead}{}", "é".repeat(40));
        let content = format!(
            "<?xml version=\"1.0\"?>\n<!-- {padding}{tail} --><!DOCTYPE a [<!ENTITY g \"1\">]><Export>{tail}</Export>\n"
        );
        assert_refused!(&content, "My.X.cls");
    }
}
