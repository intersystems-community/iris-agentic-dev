//! Storage-globals gate: a class written through `iris_doc` may not lay its storage over a global
//! the other gates keep the agent away from.
//!
//! A class's storage decides which globals its SQL table reads and writes. Before this gate, a
//! class whose SQL map named `<Global>^ROUTINE</Global>` compiled through `iris_doc`, and
//! `iris_query` then read routine names out of `^ROUTINE` with no write tier at all, while
//! `iris_execute` naming `^ROUTINE` is `CODE_EDIT_BLOCKED`. Without `READONLY`, the same class lets
//! `iris_query` write into code storage under the write tier alone.
//!
//! What it reads, in a class document (UDL or class XML) only:
//! - every `Storage` block: the value of each element that names a global (`Global`,
//!   `DataLocation`, `IdLocation`, `IndexLocation`, `StreamLocation`, `CounterLocation`) and every
//!   `^name` anywhere in the block, which covers subscripts, `DataAccess`, `RetrievalCode` and
//!   `SqlIdExpression`. CDATA is unwrapped and XML character references are decoded first.
//! - `Parameter DEFAULTGLOBAL`, with the `D`, `I` and `S` suffixes IRIS adds for default storage.
//! - a `LOCATION` parameter on a property type (`%Stream.GlobalCharacter(LOCATION = "^X")`).
//!
//! Both readers run on every class document, whatever its first characters (class XML can start
//! with a byte-order mark or a comment). A parameter's string value runs to its closing quote with
//! ObjectScript's doubled `""` inside it, and is unescaped before it is judged.
//!
//! Each name is refused if it is a code-storage global (the code-edit gate's own list, a fixed
//! rule) or on the system or the server's blocklist. A value is judged only if it is a plain
//! `^name` with optional subscripts; anything else is refused, because nothing here can say which
//! global it is: indirection (`@`), a braced compile-time expression (`{"^ROU"_"TINE"}`), a macro
//! or `##` form, a function, a concatenation, an extended (`^|ns|`, `^["ns"]`) or implied-namespace
//! reference. A storage region that holds one of those forms anywhere is refused too.
//!
//! The check is lexical, like the code-edit gate. Map code that builds a global name at run time
//! (`Xecute`, concatenation under `@`) gets past it; the boundary that holds is the service
//! account. Method code is not read here: the code-edit and compile-time gates judge code.

use crate::policy::code_edit_gate::{extract_globals, CODE_STORAGE_GLOBALS};
use crate::policy::patterns::first_match;
use crate::policy::system_blocklist_gate::check_system_blocklist;
use regex::Regex;
use serde_json::{json, Value};
use std::sync::OnceLock;

/// Elements whose whole value is a global reference, compared without case.
const GLOBAL_TAGS: &[&str] = &[
    "Global",
    "IdLocation",
    "DataLocation",
    "IndexLocation",
    "StreamLocation",
    "CounterLocation",
    "ExtentLocation",
    "VersionLocation",
    // An index's own location.
    "Location",
];

/// Suffixes IRIS appends to `DEFAULTGLOBAL`: `D`, `I`, `S` and `C` for the standard names, and for
/// `USEEXTENTSET = 1` the extent's own global (`""`), numbered data and index globals (`.1`, `.2`,
/// ...) and `.I` and `.S`. Measured on `iris-dev-iris` (2026.2) for `^IadX172Ext`: `^IadX172Ext`,
/// `^IadX172Ext.1`, `^IadX172Ext.2`, `^IadX172Ext.I`, `^IadX172Ext.S`.
/// The compiler's own source agrees (`%occStorageCompiler`, 2026.3.x): the extent global is
/// `DEFAULTGLOBAL` itself, registered as `<extent>.1`, with `<extent>.S` for streams; a
/// `DEFAULTGLOBAL` that is only a database qualifier (`^|"ns"|`) becomes the prefix of a
/// generated name, and `judge` refuses it with every extended reference.
const DEFAULT_GLOBAL_SUFFIXES: &[&str] = &["", "D", "I", "S", "C", ".1", ".2", ".I", ".S", ".C"];

/// Refuse a class document whose storage names a code-storage or blocklisted global.
///
/// `blocklist` is the target server's `global_blocklist`. Returns the refusal body, or `None` when
/// the document is not a class or names no such global.
pub fn check_storage_globals(
    content: &str,
    doc_name: &str,
    blocklist: &[String],
    server: &str,
) -> Option<Value> {
    if !is_class_document(content, doc_name) {
        return None;
    }
    // A DTD can define an entity that the parser expands and this reader does not, so a document
    // that declares one is refused rather than read.
    if let Some(declaration) = dtd_declaration(content) {
        return Some(refusal(
            "DTD",
            declaration,
            "a DTD declaration",
            server,
            doc_name,
            "declares a DTD or an entity, which the parser would expand into text this check \
             does not read",
        ));
    }
    named_globals(content)
        .into_iter()
        .find_map(|(source, raw)| judge(&source, &raw, blocklist, server, doc_name))
}

/// The DTD or entity declaration in `content` that a gate refuses, if any: `<!doctype` or
/// `<!entity` in any case. Both gates refuse such a document, because the parser expands what it defines
/// into text neither reads.
///
/// In the prolog (after a byte-order mark, whitespace, the XML declaration, processing
/// instructions and comments) any DTD counts. Past it, a DTD counts when it can define something:
/// an entity declaration, or a `<!DOCTYPE` with an internal subset or a `SYSTEM`/`PUBLIC`
/// identifier. How IRIS parses a UDL `Storage` body is not measured, so those are refused
/// wherever they sit. A bare `<!DOCTYPE html>` that a UDL method writes defines nothing and passes.
pub(crate) fn dtd_declaration(content: &str) -> Option<&'static str> {
    if let Some(declaration) = prolog_dtd(content) {
        return Some(declaration);
    }
    let lower = content.to_ascii_lowercase();
    if lower.contains("<!entity") {
        return Some("<!entity");
    }
    lower
        .match_indices("<!doctype")
        .any(|(at, _)| {
            let decl = &lower[at..];
            let decl = decl.split_once('>').map_or(decl, |(head, _)| head);
            decl.contains('[') || decl.contains("system") || decl.contains("public")
        })
        .then_some("<!doctype")
}

/// The DTD or entity declaration that opens `content`'s prolog, if any.
fn prolog_dtd(content: &str) -> Option<&'static str> {
    let mut rest = content.trim_start_matches('\u{feff}');
    loop {
        rest = rest.trim_start();
        let (body, close) = if let Some(body) = rest.strip_prefix("<?") {
            (body, "?>")
        } else if let Some(body) = rest.strip_prefix("<!--") {
            (body, "-->")
        } else {
            break;
        };
        // An instruction or comment that never closes swallows the rest: a parser reads no
        // declaration after it.
        let end = body.find(close)?;
        rest = &body[end + close.len()..];
    }
    ["<!doctype", "<!entity"].into_iter().find(|declaration| {
        rest.as_bytes()
            .get(..declaration.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(declaration.as_bytes()))
    })
}

/// Whether `content` is read as a class: its name ends `.cls` (after the trailing space or dots
/// Atelier drops), or it says it is one. A class document under another name is still a class to
/// whatever compiles it, so the name alone is no way round the gate.
fn is_class_document(content: &str, doc_name: &str) -> bool {
    static CLASS: OnceLock<Regex> = OnceLock::new();
    let name = crate::policy::code_edit_gate::document_kind_name(doc_name);
    if name.ends_with(".cls") {
        return true;
    }
    let says_class = regex(
        &CLASS,
        r"(?im)^[ \t]*class[ \t]+[%\w.]+|<Class\b[^>]*\bname\s*=",
    );
    says_class.is_match(content)
}

/// `(where, reference)` for every global the class names in storage, `DEFAULTGLOBAL` and stream
/// `LOCATION` parameters.
fn named_globals(content: &str) -> Vec<(String, String)> {
    // Both readers, always. Telling class XML from UDL by its first characters let XML behind a
    // byte-order mark or a comment go to the UDL reader, which found no storage in it. Each reader
    // finds nothing in the other form, so the union over-reads, which is the safe side.
    let mut regions = xml_storage_regions(content);
    regions.extend(udl_storage_regions(content));
    // The XML reader runs on the text as written and as a parser would see it, so a name or value
    // written with character references is read either way.
    let mut params = xml_parameters(content);
    params.extend(xml_parameters(&decode_xml_text(content)));
    params.extend(udl_parameters(content));
    let mut out = Vec::new();
    for region in regions {
        let decoded = decode_xml_text(region);
        out.extend(global_tag_values(&decoded));
        out.extend(
            unreadable_forms(&decoded)
                .into_iter()
                .map(|form| ("Storage".to_string(), form.to_string())),
        );
        out.extend(
            extract_globals(&decoded)
                .into_iter()
                .map(|name| ("Storage".to_string(), format!("^{name}"))),
        );
    }
    for (param, value) in params {
        let value = decode_xml_text(&value);
        let value = value.trim();
        if param.eq_ignore_ascii_case("DEFAULTGLOBAL") {
            for suffix in DEFAULT_GLOBAL_SUFFIXES {
                out.push((param.clone(), format!("{value}{suffix}")));
            }
        } else {
            out.push((param, value.to_string()));
        }
    }
    out
}

/// The refusal for one reference, if it earns one.
fn judge(
    source: &str,
    raw: &str,
    blocklist: &[String],
    server: &str,
    doc_name: &str,
) -> Option<Value> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.starts_with('{') {
        return Some(refusal(
            source,
            raw,
            "{",
            server,
            doc_name,
            "is an expression IRIS evaluates when it compiles, so the global it names cannot be \
             checked",
        ));
    }
    if raw.contains('@') {
        return Some(refusal(
            source,
            raw,
            "@",
            server,
            doc_name,
            "names its global through indirection, so the global it reaches cannot be checked",
        ));
    }
    if !is_plain_reference(raw) {
        return Some(refusal(
            source,
            raw,
            "not a plain global name",
            server,
            doc_name,
            "is not a plain `^name` (a macro, a function, an extended or implied-namespace \
             reference, or a name built from parts), so the global it reaches cannot be checked",
        ));
    }
    let reference = if raw.starts_with('^') {
        raw.to_string()
    } else {
        format!("^{raw}")
    };
    for name in extract_globals(&reference) {
        let caret = format!("^{name}");
        if let Some(pattern) = first_match(&caret, CODE_STORAGE_GLOBALS) {
            return Some(refusal(
                source,
                &caret,
                pattern,
                server,
                doc_name,
                "holds class or routine code or system configuration",
            ));
        }
        if let Some(mut body) = check_system_blocklist(&name, blocklist, &[], false, server) {
            body["document"] = json!(doc_name);
            body["storage_source"] = json!(source);
            return Some(body);
        }
    }
    None
}

/// A global reference an agent-written class may name in storage: an optional `^`, a literal
/// name (`%` first or a letter, then letters, digits and dots) and optional subscripts. A
/// preprocessor form, a function, an extended (`^|ns|`, `^[ns]`) or implied-namespace reference,
/// a concatenation or a naked reference is not plain, and nothing here can say which global it
/// reaches.
fn is_plain_reference(raw: &str) -> bool {
    static PLAIN: OnceLock<Regex> = OnceLock::new();
    let plain = regex(
        &PLAIN,
        r"(?s)^\^?%?[A-Za-z][A-Za-z0-9]*(?:\.[A-Za-z0-9]+)*(?:\(.*\))?$",
    );
    plain.is_match(raw) && !raw.contains("$$$") && !raw.contains("##")
}

/// The forms in a storage region that hide which global is meant, each as a value `judge` refuses:
/// a macro or preprocessor form (`$$$`, `##`, a `#` directive) and a reference that is not a name
/// (`^$`, `^|`, `^[`, `^@`, `^(`).
fn unreadable_forms(decoded: &str) -> Vec<&'static str> {
    static DIRECTIVE: OnceLock<Regex> = OnceLock::new();
    let directive = regex(&DIRECTIVE, r"(?m)^[ \t]*#");
    let mut out = Vec::new();
    for (needle, shown) in [
        ("$$$", "$$$"),
        ("##", "##"),
        ("^$", "^$"),
        ("^|", "^|"),
        ("^[", "^["),
        ("^@", "^@"),
        ("^(", "^("),
        // A name read at run time, bare: `$G(@g)`.
        ("@", "@"),
    ] {
        if decoded.contains(needle) {
            out.push(shown);
        }
    }
    if directive.is_match(decoded) {
        out.push("#");
    }
    out
}

fn refusal(
    source: &str,
    global: &str,
    matched: &str,
    server: &str,
    doc_name: &str,
    why: &str,
) -> Value {
    let global = shown_global(global);
    json!({
        "success": false,
        "error_code": "CODE_EDIT_BLOCKED",
        "code_edit_blocked": true,
        "server_name": server,
        "document": doc_name,
        "storage_source": source,
        "global": global,
        "matched": matched,
        "message": format!(
            "Document '{doc_name}' lays its storage over {global} ({source}), which {why}. A \
             class's storage decides which globals its SQL table reads and writes, so a class \
             written through iad may not name a global the code-edit gate keeps the agent away \
             from. Nothing was written."
        ),
        "remediation": "Give the class its own globals: drop the Storage block and let the \
                        compile generate one, or name an application global.",
    })
}

/// The global as a refusal shows it: up to the first `<` or line break, so an unclosed element
/// (`<Global>^X</Glob>`) is not quoted with the rest of the Storage block, and at most 80
/// characters.
fn shown_global(global: &str) -> String {
    let cut = global
        .find(['<', '\n', '\r'])
        .map_or(global, |at| &global[..at])
        .trim();
    if cut.chars().count() > 80 {
        format!("{}...", cut.chars().take(80).collect::<String>())
    } else {
        cut.to_string()
    }
}

// ── Locating storage ─────────────────────────────────────────────────────

fn regex(slot: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    slot.get_or_init(|| Regex::new(pattern).expect("static regex"))
}

/// The body of each UDL `Storage <name> { ... }` block.
///
/// The block ends at the later of two readings of its closing brace: the first `}` outside any
/// XML element, CDATA section, comment or processing instruction, and the `}` that balances a
/// plain count of every brace. Where the two disagree, the longer region is read; a block that
/// never closes is read to the end of the document. Over-reading is the safe side.
fn udl_storage_regions(content: &str) -> Vec<&str> {
    static HEADER: OnceLock<Regex> = OnceLock::new();
    // Comments (`//`, `///`, `/* */`) may sit between the name and the brace. The keyword is
    // found anywhere, not only at the start of a line: IRIS compiles a class written on one line,
    // and one with `Storage` after another member on the same line, or a newline between the keyword and
    // its name, so a line anchor and a spaces-only gap hid the whole block from this reader (measured on `iris-dev-iris`, 2026.2). A word like `storage` in a
    // comment or a string reads a block that is not one, which is the safe side.
    //
    // The header is tried at every occurrence of the keyword, not only where the last match
    // ended. A decoy `storage x /*` in a string or a comment opens a match whose comment branch
    // can run on to a later `*/ {` and take the real block inside it; a non-overlapping search
    // never read that block again (round 7).
    static KEYWORD: OnceLock<Regex> = OnceLock::new();
    let keyword = regex(&KEYWORD, r"(?i)\bstorage\b");
    let header = regex(
        &HEADER,
        r"(?i)\Astorage(?:\s|//[^\n]*\n|/\*[\s\S]*?\*/)+[^\s{/]+[^\r\n{]*(?:\s|//[^\n]*\n|/\*[\s\S]*?\*/)*\{",
    );
    keyword
        .find_iter(content)
        .filter_map(|k| {
            let from_keyword = &content[k.start()..];
            let body = &from_keyword[header.find(from_keyword)?.end()..];
            Some(&body[..udl_block_end(body)])
        })
        .collect()
}

/// Byte length of a storage body that starts just after its opening brace.
fn udl_block_end(body: &str) -> usize {
    match (plain_close(body), xml_close(body)) {
        (Some(p), Some(x)) => p.max(x),
        _ => body.len(),
    }
}

/// The `}` that balances a count of every brace in `body`, opening brace already counted.
fn plain_close(body: &str) -> Option<usize> {
    let mut open: i64 = 1;
    for (i, b) in body.bytes().enumerate() {
        match b {
            b'{' => open += 1,
            b'}' => {
                open -= 1;
                if open == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The first `}` outside every XML element, CDATA section, comment and processing instruction.
/// `None` when the markup is malformed (a stray end tag, markup that never ends) or no such brace
/// exists.
fn xml_close(body: &str) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut depth: i64 = 0;
    let mut i = 0;
    while i < bytes.len() {
        // Markup starts at an ASCII `<`, so `i` is a char boundary whenever it is sliced.
        let markup = if bytes[i] == b'<' {
            skip_markup(body, i)
        } else {
            None
        };
        match markup {
            Some(Markup::Skip(to)) => i = to,
            Some(Markup::Open(to)) => {
                depth += 1;
                i = to;
            }
            Some(Markup::Close(to)) => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
                i = to;
            }
            Some(Markup::Unterminated) => return None,
            None if bytes[i] == b'}' && depth == 0 => return Some(i),
            None => i += 1,
        }
    }
    None
}

enum Markup {
    /// A comment, CDATA section, processing instruction, declaration or self-closing tag; resume
    /// at the offset.
    Skip(usize),
    /// A start tag; resume at the offset.
    Open(usize),
    /// An end tag; resume at the offset.
    Close(usize),
    /// Markup that never ends.
    Unterminated,
}

/// What markup starts at `i`, if any.
fn skip_markup(text: &str, i: usize) -> Option<Markup> {
    let rest = &text[i..];
    if !rest.starts_with('<') {
        return None;
    }
    let until = |open: usize, close: &str| match rest[open..].find(close) {
        Some(k) => Markup::Skip(i + open + k + close.len()),
        None => Markup::Unterminated,
    };
    if rest.starts_with("<!--") {
        return Some(until(4, "-->"));
    }
    if rest.starts_with("<![CDATA[") {
        return Some(until(9, "]]>"));
    }
    if rest.starts_with("<?") {
        return Some(until(2, "?>"));
    }
    if rest.starts_with("<!") {
        return Some(until(2, ">"));
    }
    let close = rest.starts_with("</");
    let name_at = if close { 2 } else { 1 };
    if !rest[name_at..]
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '%')
    {
        // `<` not starting a tag (`x<3` in map code) is text.
        return None;
    }
    // Walk to the tag's `>`, stepping over quoted attribute values.
    let bytes = rest.as_bytes();
    let mut j = name_at;
    let mut quote = None;
    while j < bytes.len() {
        match (quote, bytes[j]) {
            (Some(q), b) if b == q => quote = None,
            (Some(_), _) => {}
            (None, b'"') | (None, b'\'') => quote = Some(bytes[j]),
            (None, b'>') => {
                let to = i + j + 1;
                return Some(if close {
                    Markup::Close(to)
                } else if bytes[j - 1] == b'/' {
                    Markup::Skip(to)
                } else {
                    Markup::Open(to)
                });
            }
            _ => {}
        }
        j += 1;
    }
    Some(Markup::Unterminated)
}

/// Each `<Storage ...> ... </Storage>` element of a class XML document. The end is the first
/// `</Storage` outside CDATA and comments; an element that never closes runs to the end.
fn xml_storage_regions(content: &str) -> Vec<&str> {
    static OPEN: OnceLock<Regex> = OnceLock::new();
    let open = regex(&OPEN, r"(?i)<Storage\b[^>]*>");
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(m) = open.find_at(content, from) {
        let body = &content[m.end()..];
        let end = xml_element_end(body, "</storage");
        out.push(&body[..end]);
        from = m.end() + end;
    }
    out
}

/// Offset of `closer` (lowercase) in `body`, outside CDATA and comments, or the end of `body`.
fn xml_element_end(body: &str, closer: &str) -> usize {
    let lower = body.to_ascii_lowercase();
    let mut i = 0;
    while i < body.len() {
        if lower[i..].starts_with(closer) {
            return i;
        }
        if body[i..].starts_with("<![CDATA[")
            || body[i..].starts_with("<!--")
            || body[i..].starts_with("<?")
        {
            match skip_markup(body, i) {
                Some(Markup::Skip(to)) => {
                    i = to;
                    continue;
                }
                _ => return body.len(),
            }
        }
        i += body[i..].chars().next().map_or(1, char::len_utf8);
    }
    body.len()
}

// ── Reading values ───────────────────────────────────────────────────────

/// The text of an XML fragment as a parser would see it: CDATA unwrapped, comments dropped,
/// character and the five predefined entity references decoded. Tags are kept.
pub(crate) fn decode_xml_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        if let Some(inner) = rest.strip_prefix("<![CDATA[") {
            let (cdata, used) = until_close(inner, "]]>");
            out.push_str(cdata);
            i += "<![CDATA[".len() + used;
            continue;
        }
        if let Some(inner) = rest.strip_prefix("<!--") {
            let (_, used) = until_close(inner, "-->");
            i += "<!--".len() + used;
            continue;
        }
        if let Some(inner) = rest.strip_prefix("<?") {
            // A processing instruction is dropped by a parser, so text on both sides of one is
            // one name.
            let (_, used) = until_close(inner, "?>");
            i += "<?".len() + used;
            continue;
        }
        if rest.starts_with('&') {
            if let Some((ch, len)) = entity(rest) {
                out.push(ch);
                i += len;
                continue;
            }
        }
        let c = rest.chars().next().expect("non-empty");
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// The text of `inner` before `close`, and the bytes it takes up with `close` included. A `close`
/// that never comes takes all of `inner`.
fn until_close<'a>(inner: &'a str, close: &str) -> (&'a str, usize) {
    match inner.find(close) {
        Some(k) => (&inner[..k], k + close.len()),
        None => (inner, inner.len()),
    }
}

/// The character an entity reference at the start of `s` stands for, and its length.
///
/// A numeric reference is read to its own end, however many zeros pad it: a parser reads
/// `&#000...094;` as 94, and a cap on the length left such a reference encoded.
fn entity(s: &str) -> Option<(char, usize)> {
    if let Some(num) = s.strip_prefix("&#") {
        let (digits, radix, prefix) = match num.strip_prefix(['x', 'X']) {
            Some(hex) => (hex, 16, "&#x".len()),
            None => (num, 10, "&#".len()),
        };
        let len = digits
            .bytes()
            .take_while(|b| (*b as char).is_digit(radix))
            .count();
        if digits.as_bytes().get(len) != Some(&b';') {
            return None;
        }
        let code = u32::from_str_radix(&digits[..len], radix).ok()?;
        return Some((char::from_u32(code)?, prefix + len + 1));
    }
    let end = s.bytes().take(12).position(|b| b == b';')?;
    let ch = match &s[1..end] {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "quot" => '"',
        "apos" => '\'',
        _ => return None,
    };
    Some((ch, end + 1))
}

/// `(tag, value)` for each [`GLOBAL_TAGS`] element in decoded storage text.
///
/// The value runs to the element's own end tag, whatever it holds: a `<` that came from `&lt;` or
/// CDATA used to end the read, so such a value was never judged. An element that opens and never
/// closes takes the rest of the text, which no global name matches, so it is refused.
fn global_tag_values(decoded: &str) -> Vec<(String, String)> {
    static OPEN: OnceLock<Regex> = OnceLock::new();
    let open = regex(&OPEN, r"(?i)<\s*([A-Za-z]+)\b([^>]*)>");
    let mut out = Vec::new();
    for caps in open.captures_iter(decoded) {
        let tag = &caps[1];
        if !GLOBAL_TAGS.iter().any(|t| t.eq_ignore_ascii_case(tag)) || caps[2].ends_with('/') {
            continue;
        }
        let start = caps.get(0).map_or(0, |m| m.end());
        let rest = &decoded[start..];
        let close = format!("</{}", tag.to_ascii_lowercase());
        let end = rest.to_ascii_lowercase().find(&close).unwrap_or(rest.len());
        out.push((tag.to_string(), rest[..end].to_string()));
    }
    out
}

/// What `judge` is handed for a parameter typed `COSEXPRESSION`: IRIS evaluates its value as an
/// expression, so the global it names cannot be read from the text.
const EVALUATED_PARAMETER: &str = "{COSEXPRESSION}";

/// `DEFAULTGLOBAL` and `LOCATION` values in a UDL class.
fn udl_parameters(content: &str) -> Vec<(String, String)> {
    static DEFAULT: OnceLock<Regex> = OnceLock::new();
    static LOCATION: OnceLock<Regex> = OnceLock::new();
    // A string value runs to its closing quote, with ObjectScript's doubled `""` inside it; a
    // braced value is a compile-time expression, read whole so `judge` refuses it. The `=` may
    // follow a line break.
    let default = regex(
        &DEFAULT,
        r#"(?im)^[ \t]*parameter[ \t]+(DEFAULTGLOBAL)\b[^=;{]*=\s*(?:"((?:[^"]|"")*)"|(\{[^}]*\}?)|([^;\s\[]+))"#,
    );
    let location = regex(
        &LOCATION,
        r#"(?i)\b(LOCATION)\s*=\s*(?:"((?:[^"]|"")*)"|(\{[^}]*\}?)|([^,)\s]+))"#,
    );
    static EVALUATED: OnceLock<Regex> = OnceLock::new();
    let evaluated = regex(
        &EVALUATED,
        r"(?im)^[ \t]*parameter[ \t]+(DEFAULTGLOBAL)\b[^=;{]*\bCOSEXPRESSION\b",
    );
    let mut out = Vec::new();
    for c in evaluated.captures_iter(content) {
        out.push((c[1].to_ascii_uppercase(), EVALUATED_PARAMETER.to_string()));
    }
    for re in [default, location] {
        for c in re.captures_iter(content) {
            let value = match (c.get(2), c.get(3), c.get(4)) {
                (Some(quoted), _, _) => quoted.as_str().replace("\"\"", "\""),
                (None, Some(braced), _) => braced.as_str().to_string(),
                (None, None, Some(bare)) => bare.as_str().to_string(),
                (None, None, None) => String::new(),
            };
            out.push((c[1].to_ascii_uppercase(), value));
        }
    }
    out
}

/// `DEFAULTGLOBAL` and `LOCATION` values in a class XML document: a parameter's `<Default>` or
/// its `value` attribute.
fn xml_parameters(content: &str) -> Vec<(String, String)> {
    static PARAM: OnceLock<Regex> = OnceLock::new();
    static VALUE: OnceLock<Regex> = OnceLock::new();
    static DEFAULT: OnceLock<Regex> = OnceLock::new();
    let param = regex(
        &PARAM,
        r#"(?is)<Parameter\b[^>]*\bname\s*=\s*["'](DEFAULTGLOBAL|LOCATION)["'][^>]*>"#,
    );
    let value = regex(
        &VALUE,
        r#"(?is)\bvalue\s*=\s*"([^"]*)"|\bvalue\s*=\s*'([^']*)'"#,
    );
    // `<Default>` may carry attributes (`xml:space`) or space before its `>`; an `<Expression>` is
    // evaluated by IRIS at compile time.
    let default = regex(
        &DEFAULT,
        r"(?is)<(?:Default|Expression)\b[^>]*>(.*?)</(?:Default|Expression)\s*>",
    );
    let mut out = Vec::new();
    for c in param.captures_iter(content) {
        let name = c[1].to_ascii_uppercase();
        let open = c.get(0).expect("match");
        let mut evaluated = open.as_str().to_ascii_lowercase().contains("cosexpression");
        if let Some(v) = value.captures(open.as_str()) {
            let v = v.get(1).or_else(|| v.get(2)).map_or("", |m| m.as_str());
            out.push((name.clone(), v.to_string()));
        }
        if !open.as_str().ends_with("/>") {
            let body = &content[open.end()..];
            let body = &body[..xml_element_end(body, "</parameter")];
            evaluated |= body.to_ascii_lowercase().contains("cosexpression");
            for d in default.captures_iter(body) {
                out.push((name.clone(), d[1].to_string()));
            }
        }
        if evaluated {
            // The value is an expression IRIS evaluates, whatever it looks like.
            out.push((name, EVALUATED_PARAMETER.to_string()));
        }
    }
    out
}
