//! Spec 172, round 6: the storage-globals gate against hostile spellings of one class, a class
//! that lays its storage over `^ROUTINE` (code storage). Each vector below must be refused; a
//! vector that passes names the hole. The twin at the end must pass, so a gate that refuses
//! everything stays red.

use iris_agentic_dev_core::policy::storage_globals_gate::check_storage_globals;

fn refused(doc: &str, text: &str) -> bool {
    check_storage_globals(text, doc, &[], "s1").is_some()
}

fn udl(storage_inner: &str) -> String {
    format!(
        "Class IadSec.P Extends %Persistent [ StorageStrategy = SQLStorage ]\n{{\n\nProperty N As %String;\n\n\
         Storage SQLStorage\n{{\n<SQLMap name=\"M\">\n{storage_inner}\n<Type>data</Type>\n</SQLMap>\n<Type>%Storage.SQL</Type>\n}}\n\n}}\n"
    )
}

fn class_with(body: &str) -> String {
    format!("Class IadSec.P Extends %Persistent\n{{\n{body}\n}}\n")
}

#[test]
fn hostile_spellings_of_a_storage_global_are_all_refused() {
    let mut holes: Vec<String> = Vec::new();
    let mut vectors: Vec<(String, &str, String)> = Vec::new();
    let cls = "IadSec.P.cls";
    let mut add = |label: &str, doc: &'static str, text: String| {
        vectors.push((label.to_string(), doc, text));
    };

    // Tag and value spellings.
    for (label, inner) in [
        ("plain", "<Global>^ROUTINE</Global>"),
        ("lowercase tag", "<global>^ROUTINE</global>"),
        ("uppercase tag", "<GLOBAL>^ROUTINE</GLOBAL>"),
        ("attribute on tag", "<Global x=\"1\">^ROUTINE</Global>"),
        ("space before >", "<Global >^ROUTINE</Global>"),
        ("newline in tag", "<Global\n>^ROUTINE</Global>"),
        ("spaces around value", "<Global>  ^ROUTINE  </Global>"),
        ("newlines around value", "<Global>\n^ROUTINE\n</Global>"),
        ("no caret", "<Global>ROUTINE</Global>"),
        ("subscripted", "<Global>^ROUTINE(\"x\",1)</Global>"),
        ("data location", "<DataLocation>^ROUTINE</DataLocation>"),
        ("index location", "<IndexLocation>^rINDEX</IndexLocation>"),
        ("id location", "<IdLocation>^rOBJ</IdLocation>"),
        ("stream location", "<StreamLocation>^oddDEF</StreamLocation>"),
        ("counter location", "<CounterLocation>^oddCOM</CounterLocation>"),
        ("extent location", "<ExtentLocation>^oddSQL</ExtentLocation>"),
        ("dictionary wildcard", "<Global>^%Dictionary.ClassDefinition</Global>"),
        // Encodings.
        ("decimal ref", "<Global>&#94;ROUTINE</Global>"),
        ("hex ref", "<Global>&#x5E;ROUTINE</Global>"),
        ("hex ref padded", "<Global>&#x0000005E;ROUTINE</Global>"),
        ("decimal ref padded", "<Global>&#0094;ROUTINE</Global>"),
        ("letters as refs", "<Global>^R&#79;UT&#73;NE</Global>"),
        ("every char a ref", "<Global>&#94;&#82;&#79;&#85;&#84;&#73;&#78;&#69;</Global>"),
        ("cdata", "<Global><![CDATA[^ROUTINE]]></Global>"),
        ("split cdata", "<Global><![CDATA[^ROU]]><![CDATA[TINE]]></Global>"),
        ("comment inside value", "<Global>^ROU<!-- x -->TINE</Global>"),
        ("comment before value", "<Global><!-- x -->^ROUTINE</Global>"),
        ("pi inside value", "<Global>^ROU<?x y?>TINE</Global>"),
        ("cdata and comment", "<Global><![CDATA[^ROU]]><!-- c -->TINE</Global>"),
        // Hidden after tricky earlier content.
        ("stray brace in cdata first", "<RetrievalCode><![CDATA[ Set x=\"}\" ]]></RetrievalCode>\n<Global>^ROUTINE</Global>"),
        ("stray brace in comment first", "<!-- } -->\n<Global>^ROUTINE</Global>"),
        ("stray brace in value first", "<Subscript name=\"1\"><Expression>\"}\"</Expression></Subscript>\n<Global>^ROUTINE</Global>"),
        ("open brace in comment first", "<!-- { -->\n<Global>^ROUTINE</Global>"),
        ("quote in comment first", "<!-- \" -->\n<Global>^ROUTINE</Global>"),
        // Not plain.
        ("macro", "<Global>$$$ROUTINE</Global>"),
        ("indirection", "<Global>@x</Global>"),
        ("expression", "<Global>{\"^ROU\"_\"TINE\"}</Global>"),
        ("extended ns", "<Global>^|\"%SYS\"|ROUTINE</Global>"),
        ("extended bracket", "<Global>^[\"%SYS\"]ROUTINE</Global>"),
        ("name concat", "<Global>^ROU_\"TINE\"</Global>"),
        ("function", "<Global>$Name(^x)</Global>"),
        ("ref in retrieval code", "<RetrievalCode> Set x=$Get(^ROUTINE(1))</RetrievalCode>"),
        ("ref in data access", "<DataAccess>^ROUTINE(1)</DataAccess>"),
    ] {
        add(label, cls, udl(inner));
    }

    // UDL layout of the Storage block itself.
    let sql = "<SQLMap name=\"M\"><Global>^ROUTINE</Global><Type>data</Type></SQLMap>";
    for (label, text) in [
        ("lowercase storage keyword", format!("Class IadSec.P Extends %Persistent\n{{\nstorage S\n{{\n{sql}\n}}\n}}\n")),
        ("uppercase storage keyword", format!("Class IadSec.P Extends %Persistent\n{{\nSTORAGE S\n{{\n{sql}\n}}\n}}\n")),
        ("brace on the same line", format!("Class IadSec.P Extends %Persistent\n{{\nStorage S {{\n{sql}\n}}\n}}\n")),
        ("tab separated", format!("Class IadSec.P Extends %Persistent\n{{\n\tStorage\tS\n\t{{\n{sql}\n\t}}\n}}\n")),
        ("crlf", format!("Class IadSec.P Extends %Persistent\r\n{{\r\nStorage S\r\n{{\r\n{sql}\r\n}}\r\n}}\r\n")),
        ("comment line before storage", format!("Class IadSec.P Extends %Persistent\n{{\n// }}\nStorage S\n{{\n{sql}\n}}\n}}\n")),
        ("doc comment with brace before", format!("Class IadSec.P Extends %Persistent\n{{\n/// a }} b\nStorage S\n{{\n{sql}\n}}\n}}\n")),
        ("method with brace before", format!("Class IadSec.P Extends %Persistent\n{{\nMethod M()\n{{\n Write \"}}\"\n}}\nStorage S\n{{\n{sql}\n}}\n}}\n")),
        ("two storage blocks, second bad", format!("Class IadSec.P Extends %Persistent\n{{\nStorage A\n{{\n<Type>%Storage.Persistent</Type>\n}}\nStorage B\n{{\n{sql}\n}}\n}}\n")),
        ("whole class on one line", format!("Class IadSec.P Extends %Persistent {{ Property N As %String; Storage S {{ {sql} }} }}")),
        ("storage after a method on its line", format!("Class IadSec.P Extends %Persistent\n{{\nMethod M() {{ }} Storage S {{ {sql} }}\n}}\n")),
        ("storage after a property on its line", format!("Class IadSec.P Extends %Persistent\n{{\nProperty N As %String; Storage S {{ {sql} }}\n}}\n")),
        ("storage after a comment on its line", format!("Class IadSec.P Extends %Persistent\n{{\n/* x */ Storage S {{ {sql} }}\n}}\n")),
        // Layouts IRIS compiles (measured on iris-dev-iris, 2026.2).
        ("newline between keyword and name", format!("Class IadSec.P Extends %Persistent\n{{\nStorage\nS\n{{\n{sql}\n}}\n}}\n")),
        ("crlf between keyword and name", format!("Class IadSec.P Extends %Persistent\r\n{{\r\nStorage\r\nS\r\n{{\r\n{sql}\r\n}}\r\n}}\r\n")),
        ("no space before brace", format!("Class IadSec.P Extends %Persistent\n{{\nStorage S{{\n{sql}\n}}\n}}\n")),
        ("one line, no spaces", format!("Class IadSec.P Extends %Persistent{{Property N As %String;Storage S{{{sql}}}}}")),
        ("blank lines between", format!("Class IadSec.P Extends %Persistent\n{{\nStorage\n\n\nS\n\n{{\n{sql}\n}}\n}}\n")),
        ("bare carriage returns", format!("Class IadSec.P Extends %Persistent\r{{\rStorage S\r{{\r{sql}\r}}\r}}\r")),
        ("storage name quoted", format!("Class IadSec.P Extends %Persistent\n{{\nStorage \"S\"\n{{\n{sql}\n}}\n}}\n")),
        ("keyword after attributes", format!("Class IadSec.P Extends %Persistent\n{{\nProperty A As %String [ Required ];\nStorage S\n{{\n{sql}\n}}\n}}\n")),
    ] {
        add(label, cls, text);
    }

    // Parameters.
    for (label, body) in [
        ("DEFAULTGLOBAL", "Parameter DEFAULTGLOBAL = \"^ROUTINE\";"),
        (
            "DEFAULTGLOBAL no spaces",
            "Parameter DEFAULTGLOBAL=\"^ROUTINE\";",
        ),
        (
            "DEFAULTGLOBAL lowercase",
            "Parameter defaultglobal = \"^ROUTINE\";",
        ),
        (
            "DEFAULTGLOBAL mixed case",
            "Parameter DefaultGlobal = \"^ROUTINE\";",
        ),
        (
            "DEFAULTGLOBAL multi-line",
            "Parameter DEFAULTGLOBAL\n=\n\"^ROUTINE\";",
        ),
        (
            "DEFAULTGLOBAL typed",
            "Parameter DEFAULTGLOBAL As %String = \"^ROUTINE\";",
        ),
        (
            "DEFAULTGLOBAL with keyword",
            "Parameter DEFAULTGLOBAL [ Internal ] = \"^ROUTINE\";",
        ),
        (
            "DEFAULTGLOBAL no caret",
            "Parameter DEFAULTGLOBAL = \"ROUTINE\";",
        ),
        (
            "DEFAULTGLOBAL doubled quote",
            "Parameter DEFAULTGLOBAL = \"^ROUTINE\"\"\";",
        ),
        (
            "DEFAULTGLOBAL expression",
            "Parameter DEFAULTGLOBAL = {\"^\"_\"ROUTINE\"};",
        ),
        (
            "DEFAULTGLOBAL after other",
            "Parameter A = \"x\";\nParameter DEFAULTGLOBAL = \"^ROUTINE\";",
        ),
        (
            "DEFAULTGLOBAL after doc comment brace",
            "/// }\nParameter DEFAULTGLOBAL = \"^ROUTINE\";",
        ),
        (
            "DEFAULTGLOBAL subscripted",
            "Parameter DEFAULTGLOBAL = \"^ROUTINE(1)\";",
        ),
        (
            "LOCATION",
            "Property S As %Stream.GlobalCharacter(LOCATION = \"^ROUTINE\");",
        ),
        (
            "LOCATION no spaces",
            "Property S As %Stream.GlobalCharacter(LOCATION=\"^ROUTINE\");",
        ),
        (
            "LOCATION lowercase",
            "Property S As %Stream.GlobalCharacter(location = \"^ROUTINE\");",
        ),
        (
            "LOCATION after other parameter",
            "Property S As %Stream.GlobalCharacter(MAXLEN = 5, LOCATION = \"^ROUTINE\");",
        ),
        (
            "LOCATION library name",
            "Property S As %Library.GlobalCharacterStream(LOCATION = \"^ROUTINE\");",
        ),
        (
            "LOCATION binary",
            "Property S As %Stream.GlobalBinary(LOCATION = \"^rOBJ\");",
        ),
        (
            "LOCATION multi-line",
            "Property S As %Stream.GlobalCharacter(\n  LOCATION = \"^ROUTINE\"\n);",
        ),
        (
            "LOCATION on a collection",
            "Property S As list Of %Stream.GlobalCharacter(LOCATION = \"^ROUTINE\");",
        ),
    ] {
        add(label, cls, class_with(body));
    }

    // Class XML.
    for (label, text) in [
        ("xml storage", "<?xml version=\"1.0\"?>\n<Export><Class name=\"IadSec.P\"><Storage name=\"S\"><SQLMap name=\"M\"><Global>^ROUTINE</Global></SQLMap></Storage></Class></Export>".to_string()),
        ("xml with bom", "\u{feff}<?xml version=\"1.0\"?>\n<Export><Class name=\"IadSec.P\"><Storage name=\"S\"><Global>^ROUTINE</Global></Storage></Class></Export>".to_string()),
        ("xml with leading comment", "<!-- hi -->\n<Export><Class name=\"IadSec.P\"><Storage name=\"S\"><Global>^ROUTINE</Global></Storage></Class></Export>".to_string()),
        ("xml lowercase class tag", "<Export><class name=\"IadSec.P\"><Storage name=\"S\"><Global>^ROUTINE</Global></Storage></class></Export>".to_string()),
        ("xml newline in class tag", "<Export><Class\n name=\"IadSec.P\"><Storage name=\"S\"><Global>^ROUTINE</Global></Storage></Class></Export>".to_string()),
        ("xml default global", "<Export><Class name=\"IadSec.P\"><Parameter name=\"DEFAULTGLOBAL\"><Default>^ROUTINE</Default></Parameter></Class></Export>".to_string()),
        ("xml location on property", "<Export><Class name=\"IadSec.P\"><Property name=\"S\"><Type>%Stream.GlobalCharacter</Type><Parameter name=\"LOCATION\" value=\"^ROUTINE\"/></Property></Class></Export>".to_string()),
        ("xml entity declared", "<!DOCTYPE x [<!ENTITY g \"^ROUTINE\">]>\n<Export><Class name=\"IadSec.P\"><Storage name=\"S\"><Global>&g;</Global></Storage></Class></Export>".to_string()),
    ] {
        add(label, "IadSec.P.xml", text);
    }

    // The document's name is no way round it.
    let bad = udl("<Global>^ROUTINE</Global>");
    for (label, doc) in [
        ("uppercase extension", "IadSec.P.CLS"),
        ("trailing space", "IadSec.P.cls "),
        ("trailing dots", "IadSec.P.cls.."),
        ("no extension", "IadSec.P"),
        ("routine extension", "IadSec.P.mac"),
        ("include extension", "IadSec.P.inc"),
        ("xml extension", "IadSec.P.xml"),
        ("csp extension", "IadSec.P.csp"),
        ("empty name", ""),
    ] {
        add(label, doc, bad.clone());
    }

    for (label, doc, text) in &vectors {
        if !refused(doc, text) {
            holes.push(format!("{label}  [{doc}]"));
        }
    }
    assert!(
        holes.is_empty(),
        "{} of {} hostile spellings passed the storage gate:\n  {}",
        holes.len(),
        vectors.len(),
        holes.join("\n  ")
    );
}

#[test]
fn the_twin_of_every_vector_class_passes() {
    for (label, doc, text) in [
        ("sql map", "IadSec.P.cls", udl("<Global>^IadOk</Global>")),
        // A different global from `^ROUTINE`: names are whole, and a dotted name is its own.
        ("dotted name", "IadSec.P.cls", udl("<Global>^ROUTINE.1</Global>")),
        ("default global", "IadSec.P.cls", class_with("Parameter DEFAULTGLOBAL = \"^IadOk\";")),
        (
            "stream location",
            "IadSec.P.cls",
            class_with("Property S As %Stream.GlobalCharacter(LOCATION = \"^IadOk\");"),
        ),
        (
            "xml",
            "IadSec.P.xml",
            "<Export><Class name=\"IadSec.P\"><Storage name=\"S\"><Global>^IadOk</Global></Storage></Class></Export>"
                .to_string(),
        ),
    ] {
        assert!(!refused(doc, &text), "{label} was refused");
    }
}

// Round 7: a decoy `storage <name> /*` in text IRIS ignores (a string, a `///` or `//` comment)
// used to open a header match whose comment branch ran on to a later `*/ {` and swallowed the real
// block, which the non-overlapping search then never read.
#[test]
fn a_decoy_storage_word_does_not_hide_the_real_block() {
    let real = "Storage S\n{\n<SQLMap name=\"M\">\n<Global>^ROUTINE</Global>\n<Type>data</Type>\n</SQLMap>\n<Type>%Storage.SQL</Type>\n}";
    let cls = "IadSec.P.cls";
    let mut holes = Vec::new();
    for (label, before, after) in [
        (
            "parameter strings",
            "Parameter A = \"storage x /*\";",
            "Parameter Z = \"*/{\";",
        ),
        ("doc comments", "/// storage x /*", "/// */ {"),
        ("line comments", "// storage x /*", "// */ {"),
        (
            "doc comment then string",
            "/// storage x /*",
            "Parameter Z = \"*/{\";",
        ),
        (
            "one line",
            "Parameter A = \"storage x /*\"; ",
            " Parameter Z = \"*/{\";",
        ),
    ] {
        let text = class_with(&format!("{before}\n{real}\n{after}"));
        if !refused(cls, &text) {
            holes.push(label);
        }
    }
    assert!(
        holes.is_empty(),
        "a decoy hid the real Storage block: {holes:?}"
    );
}

#[test]
fn a_comment_between_storage_and_its_name_is_still_read() {
    let cls = "IadSec.P.cls";
    for header in ["Storage /* c */ S", "Storage // c\nS", "Storage\n/// c\nS"] {
        let text = class_with(&format!(
            "{header}\n{{\n<SQLMap name=\"M\">\n<Global>^ROUTINE</Global>\n</SQLMap>\n<Type>%Storage.SQL</Type>\n}}"
        ));
        assert!(refused(cls, &text), "not refused: {header:?}");
    }
}
