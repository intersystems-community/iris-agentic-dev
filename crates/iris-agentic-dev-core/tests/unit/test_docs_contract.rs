//! Spec 085 US5 (T050–T055) — the documentation contract.
//!
//! A documented security control with no reader is worse than no control. The reporter for this
//! spec read `write_allowed_servers` out of `docs/tools.md`, put it in their toml, got no error,
//! and believed their writes were confined to two servers. The key is not a field on any config
//! struct, so serde dropped it silently — the #110 pattern, applied to a security boundary.
//!
//! So: pull the identifiers out of the shipped surfaces and require each one to exist in
//! `crates/*/src`. Seven extractors, because "exists" means something different for each kind:
//!
//! | Extractor         | What it pulls out                       | "Exists" means                    |
//! | ----------------- | --------------------------------------- | --------------------------------- |
//! | error codes       | `SCREAMING_SNAKE_CASE` tokens           | emitted as a string literal       |
//! | config keys       | `### \`key\`` headings, toml fences     | deserializes **and** has a reader |
//! | env vars          | `IRIS_*` / `IAD_*` / `OBJECTSCRIPT_*`   | read, not merely written          |
//! | tool parameters   | rows of tables headed `Parameter`       | present in the tool's inputSchema |
//! | `iris_admin` args | rows of tables headed `Action`          | a key the dispatch looks up       |
//! | skill inventory   | rows of the `docs/skills.md` table      | present in `EMBEDDED_SKILLS`      |
//! | counts            | the `read_only_hint` sentence           | equals what the router registers  |
//!
//! The parameter extractor requires the header's first cell to be literally `Parameter`, which is
//! why `iris_admin` needs its own: its per-action tables are headed `Action`, so for three releases
//! they documented `type_filter`, `namespace_filter` and `name_filter` for actions that read
//! `type`, `namespace` and `name`, and nothing noticed.
//!
//! Presence in the sources is deliberately not the test for config keys and env vars.
//! `IRIS_DESTRUCTIVE_TOOLS_ENABLED` was in the sources for five releases — as a `set_var` with no
//! corresponding read. A presence grep is green on the exact defect this spec exists to fix.
//!
//! An identifier that is documented ahead of its implementation carries `PLANNED(spec-NNN)` on the
//! same line, and the marker has to name a spec directory that exists. Exemptions live inline in
//! the documentation, where the reader of the documentation sees them, rather than in a list buried
//! in this file.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use regex::Regex;

use iris_agentic_dev_core::iris::connection::{DiscoverySource, IrisConnection};
use iris_agentic_dev_core::iris::workspace_config::load_fleet_config_from_str;
use iris_agentic_dev_core::tools::write_gate::DeclaredGates;
use iris_agentic_dev_core::tools::{IrisTools, Toolset};

// ── the two sides of the contract ────────────────────────────────────────────

/// `CARGO_MANIFEST_DIR` is `<root>/crates/iris-agentic-dev-core`, so the root is two up. This is a
/// source-tree test by nature — it reads the docs and the sources — so a build-time path is the
/// right tool here, unlike in shipped code where it is a bug.
fn repo_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .and_then(Path::parent)
        .expect("CARGO_MANIFEST_DIR should be <root>/crates/<crate>")
        .to_path_buf()
}

fn walk(dir: &Path, keep: &dyn Fn(&Path) -> bool, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, keep, out);
        } else if keep(&p) {
            out.push(p);
        }
    }
}

/// Every markdown surface a user can read without cloning the repo: the two reference documents and
/// every bundled skill.
fn all_doc_files() -> Vec<PathBuf> {
    let root = repo_root();
    let mut files = vec![
        root.join("docs/tools.md"),
        root.join("docs/connecting.md"),
        root.join("docs/agent-attribution.md"),
    ];
    let mut skills = Vec::new();
    walk(
        &root.join("skills"),
        &|p| p.file_name().is_some_and(|n| n == "SKILL.md"),
        &mut skills,
    );
    skills.sort();
    files.extend(skills);
    for f in &files {
        assert!(
            f.is_file(),
            "{} is missing — this test reads the shipped docs, so a moved file makes every \
             extractor below pass by finding nothing",
            f.display()
        );
    }
    files
}

/// Does this bundled skill document *iad itself*, as opposed to IRIS, ObjectScript or SQL?
///
/// Mechanical rule rather than a hand-kept list: the skill named `iris-agentic-dev` is the one whose
/// subject is this server's own controls, so it is held to the same contract as `docs/`.
fn documents_iad(path: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(path) else {
        return false;
    };
    text.lines().any(|l| l.trim() == "name: iris-agentic-dev")
}

/// The surfaces this contract applies to: the reference docs plus the bundled skill that documents
/// iad's own controls (FR-016a).
///
/// The other 37 bundled skills document IRIS, ObjectScript and SQL. Their screaming-snake tokens are
/// IRIS syntax (`TO_VECTOR`, `VECTOR_COSINE`, `SESSION_USER`) and container environment variables
/// (`ISC_CPF_MERGE_FILE`, `IRIS_LICENSE_KEY`, `TC_HOST`) — identifiers owned by IRIS, not emitted or
/// read by this binary, so requiring them to exist in `crates/*/src` would report ~25 failures that
/// are all correct documentation. They are named out loud in
/// [`the_contract_scope_is_stated_out_loud`] rather than dropped quietly.
fn contract_doc_files() -> Vec<PathBuf> {
    all_doc_files()
        .into_iter()
        .filter(|p| !p.ends_with("SKILL.md") || documents_iad(p))
        .collect()
}

fn rel(path: &Path) -> String {
    let root = repo_root();
    path.strip_prefix(&root)
        .unwrap_or(path)
        .display()
        .to_string()
}

/// Documents checked by a single narrow test rather than by the identifier extractors.
///
/// `docs/skills.md` is deliberately not in [`contract_doc_files`]: its subject is the bundled
/// skills, so its screaming-snake tokens are IRIS syntax (`VECTOR_COSINE`, `TO_VECTOR`,
/// `ISC_CPF_MERGE_FILE`) for exactly the reason the bundled skills themselves are out of scope.
/// One claim in it *is* about iad — the inventory table, which agents read as the list of skills
/// that exist — and [`the_skill_inventory_lists_every_bundled_skill`] checks that claim alone.
const NARROWLY_CHECKED_DOCS: &[&str] = &["docs/skills.md"];

/// The scope decision above, asserted and printed. A contract that silently covers three files out
/// of thirty-nine reads as "the docs are checked" when it is not.
#[test]
fn the_contract_scope_is_stated_out_loud() {
    let all = all_doc_files();
    let in_scope: Vec<String> = contract_doc_files().iter().map(|p| rel(p)).collect();
    let skipped: Vec<String> = all
        .iter()
        .filter(|p| !contract_doc_files().contains(p))
        .map(|p| rel(p))
        .collect();

    assert_eq!(
        in_scope,
        vec![
            "docs/tools.md".to_string(),
            "docs/connecting.md".to_string(),
            "docs/agent-attribution.md".to_string(),
            "skills/skills/iris-agentic-dev/SKILL.md".to_string(),
        ],
        "the identifier contract covers iad's own surfaces; if one was renamed the extractors below \
         are reading less than they claim"
    );
    assert!(
        !skipped.is_empty(),
        "no bundled skill was skipped, which means either the skills moved or this scope note is \
         describing a filter that no longer does anything"
    );
    for doc in NARROWLY_CHECKED_DOCS {
        assert!(
            repo_root().join(doc).is_file(),
            "{doc} is named as narrowly checked but does not exist — the test that reads it would \
             panic, and the scope note here would be describing nothing"
        );
    }
    eprintln!(
        "note: the identifier contract covers {} file(s): {}.\n\
         note: {} bundled skill(s) are OUT of scope — they document IRIS/ObjectScript/SQL, whose \
         SCREAMING_SNAKE tokens are IRIS syntax and container env vars, not iad identifiers: {}\n\
         note: {} further file(s) are checked by one narrow test each, not by the identifier \
         extractors: {}\n\
         note: inside docs/tools.md, parameter tables are checked by \
         every_documented_tool_parameter_is_in_the_input_schema and the `iris_admin` per-action \
         tables by every_iris_admin_action_parameter_is_read_by_the_dispatch — two extractors, \
         because the two table shapes have different header rows.",
        in_scope.len(),
        in_scope.join(", "),
        skipped.len(),
        skipped.join(", "),
        NARROWLY_CHECKED_DOCS.len(),
        NARROWLY_CHECKED_DOCS.join(", ")
    );
}

/// Every `.rs` file under `crates/*/src`, concatenated. Tests are excluded on purpose: a code that
/// only ever appears in an assertion is not a code the binary can return.
fn sources() -> &'static str {
    static SRC: OnceLock<String> = OnceLock::new();
    SRC.get_or_init(|| {
        let root = repo_root();
        let mut files = Vec::new();
        for crate_dir in std::fs::read_dir(root.join("crates"))
            .expect("crates/ must be readable")
            .flatten()
        {
            walk(
                &crate_dir.path().join("src"),
                &|p| p.extension().is_some_and(|e| e == "rs"),
                &mut files,
            );
        }
        assert!(
            files.len() > 20,
            "only {} rust source file(s) found under crates/*/src — the sources side of this \
             contract is empty and every check below would pass for free",
            files.len()
        );
        files.sort();
        let mut blob = String::new();
        for f in files {
            blob.push_str(&std::fs::read_to_string(&f).unwrap_or_default());
            blob.push('\n');
        }
        blob
    })
}

// ── documentation lines, and the inline exemption ────────────────────────────

/// One line of one shipped document. Carried through the extractors so a failure names the file and
/// line rather than just the identifier.
#[derive(Clone)]
struct Line {
    file: String,
    no: usize,
    text: String,
}

impl Line {
    fn at(&self) -> String {
        format!("{}:{}", self.file, self.no)
    }
}

const EXEMPT_MARKER: &str = "PLANNED(spec-";

/// The spec id an exemption marker cites, if the line carries one.
///
/// Pure so it can be tested on synthetic input: the real docs may legitimately carry no markers at
/// all, and a mechanism only exercised by whatever happens to be in the tree today is a mechanism
/// that breaks silently the first time someone needs it.
fn planned_marker(text: &str) -> Option<String> {
    let start = text.find(EXEMPT_MARKER)? + EXEMPT_MARKER.len();
    let rest = &text[start..];
    let end = rest.find(')')?;
    let id = rest[..end].trim();
    (!id.is_empty()).then(|| id.to_string())
}

fn is_exempt(text: &str) -> bool {
    planned_marker(text).is_some()
}

fn lines_of(files: Vec<PathBuf>) -> Vec<Line> {
    let mut out = Vec::new();
    for path in files {
        let file = rel(&path);
        let text = std::fs::read_to_string(&path).expect("doc must be readable");
        for (i, l) in text.lines().enumerate() {
            out.push(Line {
                file: file.clone(),
                no: i + 1,
                text: l.to_string(),
            });
        }
    }
    out
}

/// Every line of every shipped markdown surface, exemptions included. Used by the exemption test,
/// which validates markers repo-wide even where the identifier contract does not reach.
fn all_doc_lines() -> Vec<Line> {
    lines_of(all_doc_files())
}

/// The lines the contract applies to — in-scope files, minus the ones claiming an exemption.
fn contract_lines() -> Vec<Line> {
    lines_of(contract_doc_files())
        .into_iter()
        .filter(|l| !is_exempt(&l.text))
        .collect()
}

// ── the router side ──────────────────────────────────────────────────────────

fn offline_conn() -> IrisConnection {
    IrisConnection::new(
        "http://localhost:52780",
        "USER",
        "_SYSTEM",
        "SYS",
        DiscoverySource::ExplicitFlag,
    )
}

/// Tools, annotations and schemas from every surface the binary can serve, unioned.
///
/// The docs describe the product, not one toolset: `iris_admin` exists only in Merged, the four
/// skill stubs only in Baseline. Checking a single tier would let a documented tool go unverified
/// because the fixture happened not to register it.
struct Router {
    input_schemas: BTreeMap<String, serde_json::Value>,
    annotations: BTreeMap<String, serde_json::Value>,
}

fn router() -> &'static Router {
    static R: OnceLock<Router> = OnceLock::new();
    R.get_or_init(|| {
        let mut input_schemas = BTreeMap::new();
        let mut annotations = BTreeMap::new();
        for toolset in [Toolset::Baseline, Toolset::Nostub, Toolset::Merged] {
            for no_skills in [false, true] {
                let tools = IrisTools::with_registry_and_toolset(
                    Some(offline_conn()),
                    iris_agentic_dev_core::skills::SkillRegistry::new(),
                    toolset,
                    None,
                    None,
                    no_skills,
                    DeclaredGates {
                        write_tools_enabled: Some(true),
                        destructive_tools_enabled: Some(true),
                        ..Default::default()
                    },
                )
                .expect("IrisTools construction must not fail");
                for name in tools.registered_tool_names() {
                    if let Some(s) = tools.tool_input_schema(&name) {
                        input_schemas.insert(name.clone(), s);
                    }
                    if let Some(a) = tools.tool_annotations(&name) {
                        annotations.insert(name, a);
                    }
                }
            }
        }
        assert!(
            input_schemas.len() > 50,
            "only {} tools were read off the router — the schema side of this contract is empty",
            input_schemas.len()
        );
        Router {
            input_schemas,
            annotations,
        }
    })
}

fn tool_names() -> BTreeSet<&'static str> {
    router().input_schemas.keys().map(|s| s.as_str()).collect()
}

// ── T050: error codes ────────────────────────────────────────────────────────

fn screaming_idents(text: &str) -> Vec<&str> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\b[A-Z][A-Z0-9]*(?:_[A-Z0-9]+)+\b").unwrap());
    re.find_iter(text).map(|m| m.as_str()).collect()
}

/// Screaming-snake tokens that are prose, IRIS syntax, or third-party names rather than something
/// iad emits. Kept short on purpose: every entry here is a hole in the check.
const NOT_OUR_CODES: &[&str] = &[
    // ObjectScript / IRIS / SQL vocabulary that happens to be shaped like an error code.
    "ORDER_BY",
    "SELECT_TOP",
    "SQL_CODE",
    // HTTP and protocol words used as prose.
    "NOT_FOUND",
    // Third-party env/CI names documented for context, not emitted by iad.
    "GITHUB_TOKEN",
    // An IRIS `CSP.ini` section name (`[APP_PATH:/api]`) quoted in the IIS setup instructions.
    "APP_PATH",
    // A literal mirror set name used in an iris_admin example — not an error code iad emits.
    "DR_SET",
];

/// Is this token an environment variable rather than an error code?
///
/// Shape alone is not enough — `IRIS_UNREACHABLE` is an error code and `IRIS_WEB_PORT` is a
/// variable, and both match the prefix. So ask the sources: a token the binary passes to
/// `env::var`/`set_var` is a variable, and [`every_documented_env_var_is_read_somewhere`] holds it to
/// the harder standard. Everything else is checked here as a code. The two tests partition the
/// tokens between them, so none falls through both.
fn is_env_var(tok: &str) -> bool {
    ((tok.starts_with("IRIS_") || tok.starts_with("IAD_") || tok.starts_with("OBJECTSCRIPT_"))
        && env_var_mentions(tok)
            .iter()
            .any(|m| *m == Mention::Read || *m == Mention::Written))
        || plugin_script_reads(tok)
}

/// The plugin's hook scripts (`scripts/*.sh`), which ship with the Claude Code plugin and read
/// variables of their own (`IRIS_DEV_NUDGE`, `IRIS_AUTO_COMPILE`, `XDG_STATE_HOME`).
fn plugin_scripts() -> &'static str {
    static SRC: OnceLock<String> = OnceLock::new();
    SRC.get_or_init(|| {
        let mut files = Vec::new();
        walk(
            &repo_root().join("scripts"),
            &|p| p.extension().is_some_and(|e| e == "sh"),
            &mut files,
        );
        files.sort();
        files
            .iter()
            .map(|f| std::fs::read_to_string(f).unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n")
    })
}

/// Does shell source expand `$name` or `${name...}`? A name that only appears in a comment or a
/// string does not count, and `$NAMEX` is another variable.
fn script_reads_in(src: &str, name: &str) -> bool {
    let re = Regex::new(&format!(
        r"\$\{{?{}(?:[^A-Za-z0-9_]|$)",
        regex::escape(name)
    ))
    .unwrap();
    src.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .any(|l| re.is_match(l))
}

fn plugin_script_reads(name: &str) -> bool {
    script_reads_in(plugin_scripts(), name)
}

/// A variable a shipped plugin script reads is read, so the docs may name it. A mention in a
/// comment, or a longer name that starts with it, is not a read.
#[test]
fn a_variable_a_plugin_script_expands_counts_as_read() {
    assert!(script_reads_in(
        r#"case "${IRIS_DEV_NUDGE:-}" in"#,
        "IRIS_DEV_NUDGE"
    ));
    assert!(script_reads_in(
        r#"[[ "$IRIS_AUTO_COMPILE" == x ]]"#,
        "IRIS_AUTO_COMPILE"
    ));
    assert!(script_reads_in("x=$XDG_STATE_HOME", "XDG_STATE_HOME"));
    assert!(!script_reads_in(
        "# unset IRIS_DEV_NUDGE to stop it",
        "IRIS_DEV_NUDGE"
    ));
    assert!(!script_reads_in("echo $IRIS_DEV_NUDGEX", "IRIS_DEV_NUDGE"));
    assert!(!script_reads_in("echo IRIS_DEV_NUDGE", "IRIS_DEV_NUDGE"));
    assert!(
        plugin_script_reads("IRIS_DEV_NUDGE"),
        "scripts/iad-nudge.sh reads it"
    );
    assert!(!plugin_script_reads("IRIS_NOT_A_REAL_VARIABLE"));
}

/// Does the source hold `tok` as a string literal of its own (`"CODE"`) or at the start of one
/// (`"CODE: message"`)? Both are emitted: the second is the message of an `McpError`.
fn emits_code(src: &str, tok: &str) -> bool {
    src.contains(&format!("\"{tok}\"")) || src.contains(&format!("\"{tok}:"))
}

/// The two forms `"CODE"` and `"CODE: message"` both reach the client; the second is how
/// `McpError::invalid_request` carries a code (`LLM_UNAVAILABLE`, `IRIS_UNREACHABLE`).
#[test]
fn emits_code_reads_both_forms_and_nothing_else() {
    assert!(emits_code(
        r#"json!({"error_code": "INVALID_OUTPUT"})"#,
        "INVALID_OUTPUT"
    ));
    assert!(emits_code(
        r#"invalid_request("LLM_UNAVAILABLE: Set it", None)"#,
        "LLM_UNAVAILABLE"
    ));
    assert!(emits_code(
        r#"format!("LLM_TIMEOUT: {}", e)"#,
        "LLM_TIMEOUT"
    ));
    // A longer code, a code that ends in this one, and a comment do not count.
    assert!(!emits_code(r#""LLM_UNAVAILABLE_X""#, "LLM_UNAVAILABLE"));
    assert!(!emits_code(
        r#""XLLM_UNAVAILABLE: set it""#,
        "LLM_UNAVAILABLE"
    ));
    assert!(!emits_code("// returns LLM_UNAVAILABLE", "LLM_UNAVAILABLE"));
}

/// T050 / FR-015, FR-016a. Every error code the docs name is emitted somewhere in the binary.
#[test]
fn every_documented_error_code_is_emitted_by_the_binary() {
    let src = sources();
    let mut missing: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut checked: BTreeSet<String> = BTreeSet::new();

    for line in contract_lines() {
        for tok in screaming_idents(&line.text) {
            if NOT_OUR_CODES.contains(&tok) || is_env_var(tok) {
                continue;
            }
            checked.insert(tok.to_string());
            if !emits_code(src, tok) {
                missing.entry(tok.to_string()).or_default().push(line.at());
            }
        }
    }

    assert!(
        missing.is_empty(),
        "{} documented identifier(s) are emitted nowhere in crates/*/src. Either the binary should \
         emit them, or the documentation is describing a control that does not exist — delete it, \
         or mark the line PLANNED(spec-NNN) citing the spec that will implement it:\n  {}",
        missing.len(),
        missing
            .iter()
            .map(|(k, v)| format!("{k} — {}", v.join(", ")))
            .collect::<Vec<_>>()
            .join("\n  ")
    );

    // An extractor that stops matching passes silently. The three in-scope docs yield 54
    // screaming-snake tokens; 21 of them are env vars that
    // [`every_documented_env_var_is_read_somewhere`] owns and one is IRIS syntax, leaving 32 codes
    // here. The floor sits under that so deleting a code is fine and losing the regex is not.
    assert!(
        checked.len() >= 25,
        "only {} candidate identifier(s) were extracted from {} doc line(s) — the extractor has \
         stopped reading the documentation and this test is now asserting nothing",
        checked.len(),
        contract_lines().len()
    );
}

// ── T051: config keys ────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct KeyMention {
    key: String,
    /// The literal right-hand side when the mention came from a toml fence — the docs know the
    /// type, so the deserialization probe should use it rather than guess.
    value: Option<String>,
    at: String,
}

fn strip_inline_comment(value: &str) -> &str {
    match value.find(" #") {
        // Only when the value is not itself a quoted string containing a hash.
        Some(i) if value.matches('"').count().is_multiple_of(2) => value[..i].trim_end(),
        _ => value.trim_end(),
    }
}

/// Level-3 heading text with the markdown and the ☠ / 🔒 / ✦ markers taken off.
fn heading_subject(text: &str) -> Option<String> {
    let rest = text.strip_prefix("### ")?;
    let subject = rest
        .trim()
        .trim_start_matches('`')
        .split('`')
        .next()
        .unwrap_or("")
        .trim();
    (!subject.is_empty()).then(|| subject.to_string())
}

fn is_snake_key(s: &str) -> bool {
    !s.is_empty()
        && s.contains('_')
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Config keys the docs claim exist: level-3 headings naming a snake_case key that is not a tool,
/// plus top-level assignments inside toml fences.
///
/// Keys inside a `[table]` block are skipped — `[instance.dev]` and `[policy.prod]` keys belong to
/// nested structures whose validity a single top-level probe cannot decide. That is a stated gap,
/// not an oversight: the security keys this spec is about are all top-level.
fn documented_config_keys() -> Vec<KeyMention> {
    static ASSIGN: OnceLock<Regex> = OnceLock::new();
    let assign = ASSIGN.get_or_init(|| Regex::new(r"^([a-z][a-z0-9_]*)\s*=\s*(\S.*)$").unwrap());

    let tools = tool_names();
    let mut out = Vec::new();
    let mut in_toml_fence = false;
    let mut in_table = false;
    let mut fence_file = String::new();

    for line in contract_lines() {
        let t = line.text.trim();
        if line.file != fence_file {
            // A fence never spans two files; resetting keeps one unterminated fence from swallowing
            // the next document.
            in_toml_fence = false;
            in_table = false;
            fence_file = line.file.clone();
        }
        if t.starts_with("```") {
            if in_toml_fence {
                in_toml_fence = false;
                in_table = false;
            } else {
                in_toml_fence = t.starts_with("```toml");
                in_table = false;
            }
            continue;
        }

        if in_toml_fence {
            if t.starts_with('[') {
                in_table = true;
                continue;
            }
            if in_table || t.starts_with('#') {
                continue;
            }
            if let Some(c) = assign.captures(t) {
                out.push(KeyMention {
                    key: c[1].to_string(),
                    value: Some(strip_inline_comment(&c[2]).to_string()),
                    at: line.at(),
                });
            }
            continue;
        }

        if let Some(subject) = heading_subject(&line.text) {
            if is_snake_key(&subject) && !tools.contains(subject.as_str()) {
                out.push(KeyMention {
                    key: subject,
                    value: None,
                    at: line.at(),
                });
            }
        }
    }
    out
}

/// Does `key` reach a field of the config structure at all?
///
/// Parses a one-line toml through the real entry point and compares the resulting struct against
/// the empty parse. Identical means serde dropped the key on the floor — which is not an error, and
/// is exactly how a documented security key can have no effect.
fn key_deserializes(key: &str, value: Option<&str>) -> bool {
    let baseline = format!(
        "{:?}",
        load_fleet_config_from_str("").expect("empty toml must parse")
    );
    let mut candidates: Vec<String> = Vec::new();
    if let Some(v) = value {
        candidates.push(v.to_string());
    }
    // The documented value may be the wrong shape for a probe (a multi-line table, a placeholder),
    // so a key is only reported phantom when no plausible type reaches a field either.
    candidates.extend(
        ["true", "\"probe\"", "1", "[\"probe\"]"]
            .iter()
            .map(|s| s.to_string()),
    );
    for v in candidates {
        if let Ok(cfg) = load_fleet_config_from_str(&format!("{key} = {v}\n")) {
            if format!("{cfg:?}") != baseline {
                return true;
            }
        }
    }
    false
}

/// T051 / FR-014. Every documented config key is a real field **and** something reads it.
#[test]
fn every_documented_config_key_deserializes_and_is_read() {
    let src = sources();
    let mut phantom: Vec<String> = Vec::new();
    let mut unread: Vec<String> = Vec::new();
    let mut checked: BTreeSet<String> = BTreeSet::new();

    for m in documented_config_keys() {
        if !checked.insert(m.key.clone()) {
            continue;
        }
        if !key_deserializes(&m.key, m.value.as_deref()) {
            phantom.push(format!(
                "{} ({}) — no field of the config structure accepts it; serde ignores the key",
                m.key, m.at
            ));
            continue;
        }
        // A field with no reader is the IRIS_DESTRUCTIVE_TOOLS_ENABLED shape: it parses, it is
        // reported, and nothing acts on it. Field access is the proxy — a struct literal or a
        // Default impl mentions the name without ever reading it.
        if !src.contains(&format!(".{}", m.key)) {
            unread.push(format!(
                "{} ({}) — deserializes, but nothing in crates/*/src reads `.{}`",
                m.key, m.at, m.key
            ));
        }
    }

    assert!(
        phantom.is_empty() && unread.is_empty(),
        "{} documented config key(s) do not do what the documentation says:\n  {}",
        phantom.len() + unread.len(),
        phantom
            .iter()
            .chain(unread.iter())
            .cloned()
            .collect::<Vec<_>>()
            .join("\n  ")
    );
    assert!(
        checked.len() >= 10,
        "only {checked:?} config key(s) were extracted — the extractor has stopped reading the toml \
         fences and headings"
    );
}

// ── T052: environment variables ──────────────────────────────────────────────

fn documented_env_vars() -> BTreeMap<String, Vec<String>> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\b(?:IRIS|IAD|OBJECTSCRIPT)_[A-Z0-9_]+\b").unwrap());
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in contract_lines() {
        for m in re.find_iter(&line.text) {
            out.entry(m.as_str().to_string())
                .or_default()
                .push(line.at());
        }
    }
    out
}

/// How the sources mention an env-var name, judged by what immediately precedes the literal.
#[derive(Debug, PartialEq)]
enum Mention {
    /// `env::var("X")`, `env::var_os("X")`, clap's `env = "X"` — something acts on the value.
    Read,
    /// `set_var("X")` / `remove_var("X")` — the process writes or clears it and may never read it.
    Written,
    /// A plain string literal: a comment, a doc string, or a token that is not an env var at all.
    /// Says nothing either way about reading.
    Other,
}

fn classify_mention(before: &str) -> Mention {
    let tail = before.trim_end();
    // `set_var(` and `remove_var(` both end in `var(`, so they have to be tested first or every
    // write would be classified as a read and this whole test would assert nothing.
    if tail.ends_with("set_var(") || tail.ends_with("remove_var(") {
        Mention::Written
    } else if tail.ends_with("var(")
        || tail.ends_with("var_os(")
        || tail.ends_with("env!(")
        || tail.ends_with("env =")
        || tail.ends_with("env=")
        // The one in-repo helper that takes a variable *name* as an argument and reads it:
        // `log_store::read_inline_threshold(env_var, default)`. Verified as the only such wrapper
        // (`grep -rn 'env::var[_a-z]*([a-z]' crates/*/src` matches its body and nothing else), so
        // this list stays short by construction rather than by hope.
        || tail.ends_with("read_inline_threshold(")
    {
        Mention::Read
    } else {
        Mention::Other
    }
}

fn env_var_mentions(name: &str) -> Vec<Mention> {
    let needle = format!("\"{name}\"");
    let src = sources();
    let mut out = Vec::new();
    let mut from = 0usize;
    while let Some(i) = src[from..].find(&needle) {
        let at = from + i;
        let window = &src[at.saturating_sub(32)..at];
        out.push(classify_mention(window));
        from = at + needle.len();
    }
    out
}

/// T052 / FR-015. Every documented environment variable is *read*, not merely written.
///
/// The distinction is the whole point. `IRIS_DESTRUCTIVE_TOOLS_ENABLED` was documented as the
/// environment form of the destructive gate, was present in the sources, and was only ever a
/// `set_var` — so every grep-shaped check was green while the variable did nothing at all.
#[test]
fn every_documented_env_var_is_read_somewhere() {
    // The classifier is the whole test; a regression in it is invisible from the outside.
    assert_eq!(classify_mention("    std::env::var("), Mention::Read);
    assert_eq!(classify_mention("        env::var_os("), Mention::Read);
    assert_eq!(
        classify_mention("    unsafe { env::set_var("),
        Mention::Written
    );
    assert_eq!(
        classify_mention("        env::remove_var("),
        Mention::Written
    );
    assert_eq!(
        classify_mention("    log_store::read_inline_threshold("),
        Mention::Read
    );
    assert_eq!(classify_mention("    return err("), Mention::Other);

    let mut bad: Vec<String> = Vec::new();
    let mut not_a_variable: Vec<String> = Vec::new();
    let documented = documented_env_vars();

    for (name, at) in &documented {
        let mentions = env_var_mentions(name);
        if mentions.contains(&Mention::Read) || plugin_script_reads(name) {
            continue;
        }
        // The `IRIS_` prefix also fits error codes (`IRIS_UNREACHABLE`) and header names. A token
        // that appears as a plain literal is *something* the binary emits, so it is T050's business,
        // not this test's. Only "written and never read" and "absent entirely" are this test's
        // failures — which is exactly the IRIS_DESTRUCTIVE_TOOLS_ENABLED shape.
        if mentions.contains(&Mention::Other) {
            not_a_variable.push(format!("{name} ({})", at.join(", ")));
            continue;
        }
        let why = if mentions.is_empty() {
            "the name does not appear as a string literal anywhere in crates/*/src"
        } else {
            "only ever written with set_var/remove_var, never read — the documented variable has no \
             effect"
        };
        bad.push(format!("{name} ({}) — {why}", at.join(", ")));
    }

    assert!(
        bad.is_empty(),
        "{} documented environment variable(s) are not read by the binary:\n  {}\n\
         Reading means `env::var(\"NAME\")`, `env::var_os`, clap's `env = \"NAME\"`, \
         `log_store::read_inline_threshold`, or `$NAME` in a plugin script (`scripts/*.sh`).",
        bad.len(),
        bad.join("\n  ")
    );
    assert!(
        documented.len() >= 10,
        "only {} environment variable(s) were extracted from the docs — the extractor has stopped \
         matching",
        documented.len()
    );
    if !not_a_variable.is_empty() {
        eprintln!(
            "note: {} token(s) matched the env-var shape but are emitted as plain literals (error \
             codes, header names), so they were checked as codes instead: {}",
            not_a_variable.len(),
            not_a_variable.join(", ")
        );
    }
}

// ── T053: tool parameters ────────────────────────────────────────────────────

#[derive(Debug)]
struct ParamMention {
    /// Every tool the parameter's section covers. Usually one; a heading like
    /// `### \`kb\` / \`kb_index\` / \`kb_recall\`` covers three, and `workspace_path` is a real
    /// parameter of the second one. Treating that as a parameter of `kb` alone reports a defect that
    /// is not there.
    tools: Vec<String>,
    param: String,
    at: String,
    /// The whole table row, cells joined by ` | `. Kept so a value-set check can read the default and
    /// description columns without parsing the table a second time.
    row: String,
}

fn table_cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_start_matches('|')
        .trim_end_matches('|')
        .split('|')
        .map(|c| c.trim().trim_matches('`').trim().to_string())
        .collect()
}

/// Could this table cell be a parameter name? `snake_case` and `camelCase` both, because the wire
/// names are not uniform — `iris_message_body` really does take `acknowledgePhi`. Anything with a
/// space, a quote or an `=` is prose or a `mode="put"` qualifier.
fn is_param_ident(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The registered tools a `### ` heading names, in order.
fn heading_tools(text: &str) -> Vec<String> {
    let Some(rest) = text.strip_prefix("### ") else {
        return Vec::new();
    };
    let tools = tool_names();
    rest.split('`')
        .map(str::trim)
        .filter(|s| tools.contains(s))
        .map(|s| s.to_string())
        .collect()
}

/// A bold label that names one registered tool, as in `**kb_index**:` — a sub-heading that narrows a
/// multi-tool section to a single tool. `**\`action=list\`**` names an action, not a tool, and leaves
/// the section as it was.
fn bold_tool_label(text: &str) -> Option<String> {
    let t = text.trim().trim_end_matches(':');
    let inner = t.strip_prefix("**")?.strip_suffix("**")?.trim_matches('`');
    tool_names().contains(inner).then(|| inner.to_string())
}

/// Parameter rows under a level-3 heading that names a registered tool.
///
/// A table only counts when its own header row starts with `Parameter` — tool sections also carry
/// tables of modes, actions and error codes, and reading those as parameters would produce
/// failures about identifiers nobody claimed were parameters.
fn documented_tool_params() -> Vec<ParamMention> {
    let mut out = Vec::new();
    let mut section: Vec<String> = Vec::new();
    let mut current: Vec<String> = Vec::new();
    let mut in_param_table = false;

    for line in contract_lines() {
        if line.text.starts_with("### ") {
            section = heading_tools(&line.text);
            current = section.clone();
            in_param_table = false;
            continue;
        }
        if line.text.starts_with("## ") || line.text.starts_with("# ") {
            section.clear();
            current.clear();
            in_param_table = false;
            continue;
        }
        if let Some(narrowed) = bold_tool_label(&line.text) {
            if section.contains(&narrowed) {
                current = vec![narrowed];
                in_param_table = false;
                continue;
            }
        }
        if current.is_empty() {
            continue;
        }
        let tool = current.clone();
        let t = line.text.trim();
        if !t.starts_with('|') {
            in_param_table = false;
            continue;
        }
        let cells = table_cells(t);
        let first = cells.first().cloned().unwrap_or_default();
        if first.eq_ignore_ascii_case("parameter") {
            in_param_table = true;
            continue;
        }
        if !in_param_table || first.chars().all(|c| c == '-' || c == ':') {
            continue;
        }
        // `mode="put"` style qualifiers and prose in the first cell are not parameter names.
        if is_param_ident(&first) {
            out.push(ParamMention {
                tools: tool,
                param: first,
                at: line.at(),
                row: cells.join(" | "),
            });
        }
    }
    out
}

/// T053 / FR-016b. Every documented parameter is in the tool's advertised input schema.
///
/// The schema is what a conforming client reads before it builds a call, so a parameter missing
/// from it cannot be passed — `stream_inspect`'s documented `max_chars` was never a field on the
/// request struct, which means callers asking for 10 000 characters silently got 2 000.
///
/// The schema now answers this for all 81 tools (113 FR-012). It used to answer for 50: the rest
/// advertised an open object, and this test fell through to grepping the handler body for the
/// parameter name. That fallback is gone, and `the_schema_is_the_only_source_this_test_consults`
/// keeps it gone — while it existed, "documented but undeclared" was a state the suite tolerated,
/// which is the state `max_chars` shipped in.
#[test]
fn every_documented_tool_parameter_is_in_the_input_schema() {
    let schemas = &router().input_schemas;
    let mut missing: Vec<String> = Vec::new();
    let mut checked = 0usize;
    let mut undeclared: BTreeSet<String> = BTreeSet::new();

    for m in documented_tool_params() {
        let mut accepted = false;
        let mut examined = false;
        let mut declares: BTreeSet<String> = BTreeSet::new();

        for tool in &m.tools {
            let Some(schema) = schemas.get(tool) else {
                continue;
            };
            // No `properties` key at all. Unreachable — `tests/binary/schema_census.rs` asserts the
            // count of such tools is zero — and collected rather than skipped so that if it does
            // return, this test fails instead of quietly checking nothing.
            let Some(props) = schema.get("properties").and_then(|p| p.as_object()) else {
                undeclared.insert(tool.clone());
                continue;
            };
            examined = true;
            declares.extend(props.keys().cloned());
            accepted |= props.contains_key(&m.param);
        }

        if !examined {
            continue;
        }
        checked += 1;
        if !accepted {
            missing.push(format!(
                "{:?}({}) at {} — the input schema of {:?} declares {declares:?}",
                m.tools, m.param, m.at, m.tools
            ));
        }
    }

    assert!(
        missing.is_empty(),
        "{} documented parameter(s) cannot actually be passed:\n  {}",
        missing.len(),
        missing.join("\n  ")
    );
    assert!(
        checked >= 100,
        "only {checked} documented parameter(s) were checked — the extractor has stopped reading \
         the parameter tables"
    );
    assert!(
        undeclared.is_empty(),
        "{} tool(s) advertise no `properties` at all, so their documented parameters cannot be \
         checked against a schema: {undeclared:?}",
        undeclared.len()
    );
}

/// FR-012. The escape hatch stays deleted.
///
/// A test that can answer "the handler reads it" when the schema says otherwise is a test that
/// permits an undeclared parameter, and the fallback survived one bug report already. Asserting on
/// this file's own text is blunt, but it is the only thing that fails when someone reintroduces the
/// fallback to make a stubborn tool pass — a deleted code path leaves nothing else to assert on.
///
/// `handler_body` itself stays: `every_iris_admin_action_parameter_is_read_by_the_dispatch` reads
/// the dispatch source to check the per-action tables, which no input schema can answer because
/// those parameters are conditional on `action`. What must not come back is calling it from the
/// schema check.
#[test]
fn the_schema_is_the_only_source_this_test_consults() {
    let this_file = include_str!("test_docs_contract.rs");
    let schema_check = this_file
        .split("fn every_documented_tool_parameter_is_in_the_input_schema()")
        .nth(1)
        .expect("the schema check must still exist under its own name");
    // Up to the function's closing brace at column zero — not to the next `#[test]`, which would
    // swallow the doc comment of the test below and its mention of the thing being forbidden.
    let body = schema_check
        .split("\n}\n")
        .next()
        .expect("split always yields one element");
    assert!(
        !body.contains("handler_body"),
        "the handler-body fallback is back in the schema check — an undeclared parameter can pass \
         again by being mentioned in the handler"
    );

    // And one call site, not two: the iris_admin action-table test.
    assert_eq!(
        this_file.matches("handler_body(\"").count(),
        1,
        "handler_body has grown a second caller; if that caller is a schema check, FR-012 is undone"
    );
}

/// The body of the `#[tool]` method that serves `tool`, up to the next method.
///
/// Only for parameters no input schema can declare: `iris_admin`'s per-action tables document names
/// that are meaningful for one `action` and absent for the rest, so the evidence that one is honoured
/// is the literal appearing in the dispatch. Not a schema fallback — see
/// `the_schema_is_the_only_source_this_test_consults`.
fn handler_body(tool: &str) -> Option<&'static str> {
    let src = sources();
    let start = src.find(&format!("async fn {tool}("))?;
    let rest = &src[start..];
    let end = rest[1..]
        .find("    async fn ")
        .map(|i| i + 1)
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

// ── T054: the annotation counts ──────────────────────────────────────────────

fn documented_annotation_count(annotation: &str) -> (usize, String) {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"(\d+)\s+tools?\b").unwrap());
    for line in contract_lines() {
        let t = line.text.trim();
        if t.starts_with('|') && t.contains(&format!("`{annotation}`")) {
            if let Some(c) = re.captures(t) {
                return (c[1].parse().expect("digits"), line.at());
            }
            panic!(
                "the {annotation} row at {} no longer states a tool count — T054 has nothing to \
                 compare against: {t}",
                line.at()
            );
        }
    }
    panic!("no `{annotation}` row found in the annotations table — it moved or was renamed");
}

fn annotated_count(key: &str) -> BTreeSet<String> {
    router()
        .annotations
        .iter()
        .filter(|(_, a)| a.get(key).and_then(|v| v.as_bool()) == Some(true))
        .map(|(n, _)| n.clone())
        .collect()
}

/// T054 / FR-016. The counts in the annotations table match the router.
///
/// Every identifier in that sentence is real and the sentence is still wrong: it claims 57
/// read-only tools, and `c641d79` stripped `read_only_hint` from six mutating tools without
/// touching the prose. No extractor above can see this — the number is not an identifier.
#[test]
fn the_annotation_counts_match_the_router() {
    for (doc_key, wire_key) in [
        ("read_only_hint", "readOnlyHint"),
        ("destructive_hint", "destructiveHint"),
    ] {
        let (documented, at) = documented_annotation_count(doc_key);
        let actual = annotated_count(wire_key);
        assert_eq!(
            documented,
            actual.len(),
            "{at} says {documented} tools carry {doc_key}; the router declares it on {}: {:?}",
            actual.len(),
            actual
        );
    }
}

/// The `destructive_hint` row names its tools as well as counting them, and a name is checkable.
/// A count that matches while the list is wrong is still a lie about which tools need confirmation.
#[test]
fn the_destructive_hint_row_names_the_right_tools() {
    let actual = annotated_count("destructiveHint");
    let row = contract_lines()
        .into_iter()
        .find(|l| {
            let t = l.text.trim();
            t.starts_with('|') && t.contains("`destructive_hint`")
        })
        .expect("the destructive_hint row must exist");

    let named: BTreeSet<String> = screaming_or_snake_idents(&row.text)
        .into_iter()
        .filter(|s| actual.contains(s) || router().annotations.contains_key(s))
        .collect();

    assert_eq!(
        named,
        actual,
        "{} names {:?} as the destructive tools; the router declares destructiveHint on {:?}",
        row.at(),
        named,
        actual
    );
}

/// Backticked snake_case tokens on a line — the shape tool names take in the docs.
fn screaming_or_snake_idents(text: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"`([a-z][a-z0-9_]*)`").unwrap());
    re.captures_iter(text)
        .map(|c| c[1].to_string())
        .filter(|s| is_snake_key(s))
        .collect()
}

// ── T055: the inline exemption ───────────────────────────────────────────────

/// T055. `PLANNED(spec-NNN)` skips a line, and the marker has to cite a spec that exists.
///
/// Exercised on synthetic input as well as the real docs: the tree may carry no markers at all
/// today, and an escape hatch that is only tested when someone happens to use it is one that
/// silently stops working.
#[test]
fn the_planned_exemption_parses_and_must_cite_a_real_spec() {
    assert_eq!(
        planned_marker("returns `WRITE_SERVER_NOT_ALLOWED` PLANNED(spec-074)").as_deref(),
        Some("074")
    );
    assert_eq!(planned_marker("returns `WRITE_TOOLS_DISABLED`"), None);
    assert_eq!(planned_marker("PLANNED(spec-"), None, "unterminated marker");
    assert_eq!(planned_marker("PLANNED(spec-)"), None, "empty spec id");
    assert!(is_exempt("x PLANNED(spec-074) y"));
    assert!(!is_exempt("PLANNED but not the marker"));

    // A line claiming an exemption is genuinely removed from the contract.
    let exempted = "the fictional `NEVER_IMPLEMENTED_CODE` PLANNED(spec-074)";
    assert!(screaming_idents(exempted).contains(&"NEVER_IMPLEMENTED_CODE"));
    assert!(
        is_exempt(exempted),
        "the extractor sees the identifier; the exemption is what keeps it out of the check"
    );

    let specs = repo_root().join("specs");
    let dirs: Vec<String> = std::fs::read_dir(&specs)
        .expect("specs/ must be readable")
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();

    let mut dangling: Vec<String> = Vec::new();
    let mut used = 0usize;
    for line in all_doc_lines() {
        let Some(id) = planned_marker(&line.text) else {
            continue;
        };
        used += 1;
        if !dirs
            .iter()
            .any(|d| d.starts_with(&format!("{id}-")) || *d == id)
        {
            dangling.push(format!(
                "{} cites spec-{id}, which is not a directory under specs/",
                line.at()
            ));
        }
    }
    assert!(
        dangling.is_empty(),
        "{} exemption marker(s) cite a spec that does not exist — an exemption pointing at nothing \
         is an identifier with no plan:\n  {}",
        dangling.len(),
        dangling.join("\n  ")
    );
    eprintln!("note: {used} PLANNED(spec-NNN) exemption(s) in use across the shipped docs");
}

/// T022 (spec-086) — every `docs/<file>.md` path cited in `crates/*/src` must resolve
/// to an actual file. A dangling reference in a doc comment (like the `docs/agent-attribution.md`
/// reference in `connection.rs:51` before the guide existed) is a broken promise to the reader.
#[test]
fn doc_links_in_source_resolve() {
    let root = repo_root();
    let src_root = root.join("crates");

    // Collect all source files under crates/*/src.
    let mut src_files = Vec::new();
    walk(
        &src_root,
        &|p| {
            p.extension().is_some_and(|e| e == "rs")
                && p.components().any(|c| c.as_os_str() == "src")
        },
        &mut src_files,
    );

    let doc_link_re = Regex::new(r"docs/([a-z0-9_-]+\.md)").unwrap();
    let mut dangling: Vec<String> = Vec::new();

    for src in &src_files {
        let Ok(text) = std::fs::read_to_string(src) else {
            continue;
        };
        for (lineno, line) in text.lines().enumerate() {
            for cap in doc_link_re.captures_iter(line) {
                let rel_path = cap.get(0).unwrap().as_str();
                let full = root.join(rel_path);
                if !full.is_file() {
                    dangling.push(format!(
                        "{}:{} → {} (file missing)",
                        src.strip_prefix(&root).unwrap_or(src).display(),
                        lineno + 1,
                        rel_path
                    ));
                }
            }
        }
    }

    assert!(
        dangling.is_empty(),
        "{} dangling docs/ reference(s) in crates/*/src — a doc comment that points at a missing \
         file breaks the reader's trust:\n  {}",
        dangling.len(),
        dangling.join("\n  ")
    );
}

/// T044 (spec-086) — `docs/agent-attribution.md` must contain the required headings for US4:
/// a "Restricting agents" section and an explicit disclaimer about client-side gates.
///
/// The section heading anchors the promise; the disclaimer text ensures nobody reads the
/// write/destructive gates as "limit agents on an environment" (they can't — they run in the
/// agent's own process and are ignored by any other caller).
#[test]
fn agent_attribution_doc_has_required_us4_content() {
    let root = repo_root();
    let doc_path = root.join("docs/agent-attribution.md");
    let text = std::fs::read_to_string(&doc_path)
        .unwrap_or_else(|e| panic!("cannot read docs/agent-attribution.md: {e}"));

    // Required heading: the "Restricting agents" section must exist.
    assert!(
        text.contains("## Restricting agents"),
        "docs/agent-attribution.md must contain a '## Restricting agents' section (US4 T045)"
    );

    // Required disclaimer: the guide must explicitly state that client-side gates run
    // in the agent's own process and are bypassed by other callers (FR-014).
    assert!(
        text.contains("agent's own process") || text.contains("agent process"),
        "docs/agent-attribution.md must state that write/destructive gates run in the agent's own \
         process and cannot enforce environment-level restrictions (FR-014)"
    );

    // Required: the guide must lead with IRIS-side controls (credentials/roles) before
    // or alongside any mention of client-side options.
    assert!(
        text.contains("credentials") && text.contains("roles"),
        "docs/agent-attribution.md must describe IRIS credentials and roles as the primary \
         enforcement mechanism (US4 T044)"
    );
}

// ── the `iris_admin` per-action tables ───────────────────────────────────────

/// Split a markdown table row on `|` without touching the cell contents.
///
/// [`table_cells`] strips backticks off each end of every cell, which is right for a one-token
/// cell and wrong for a parameter list: `` `username`, `password` (required) `` loses the opening
/// backtick of the first name, so a backtick-anchored extractor silently drops it.
fn raw_table_cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_start_matches('|')
        .trim_end_matches('|')
        .split('|')
        .map(|c| c.trim().to_string())
        .collect()
}

/// Backticked identifiers in a cell that sit outside any parentheses.
///
/// The parameter cells qualify each name with a parenthesised type and default, and those
/// qualifiers are backticked too — `` `confirm` (bool, required — must be `true`) ``,
/// `` `username` (default `_SYSTEM`) ``, `` `time_range` (`{from, to}` ISO8601) ``. Collecting
/// every backticked token would demand the dispatch read arguments named `true` and `from, to`.
/// Paren depth is the whole distinction, so it is asserted directly in the test below.
fn top_level_backticked_idents(cell: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut current: Option<String> = None;
    for c in cell.chars() {
        match c {
            '`' => match current.take() {
                Some(tok) => {
                    if depth == 0 && is_param_ident(&tok) {
                        out.push(tok);
                    }
                }
                None => current = Some(String::new()),
            },
            '(' if current.is_none() => depth += 1,
            ')' if current.is_none() => depth -= 1,
            _ => {
                if let Some(tok) = current.as_mut() {
                    tok.push(c);
                }
            }
        }
    }
    out
}

/// Parameter names claimed by the `iris_admin` per-action tables in `docs/tools.md`.
///
/// These tables were never checked by [`documented_tool_params`], which only reads tables whose
/// header's first cell is literally `Parameter` — these say `Action`. `iris_admin` takes
/// `AnyParams` and looks every argument up by key, so a name the dispatch does not read is
/// dropped with no error: the table documented `type_filter`, `namespace_filter` and
/// `name_filter` for three actions that read `type`, `namespace` and `name`, and an agent
/// following it got the entire unfiltered result set back and no complaint.
fn documented_iris_admin_action_params() -> Vec<ParamMention> {
    let mut out = Vec::new();
    let mut in_iris_admin = false;
    let mut in_action_table = false;

    for line in contract_lines() {
        if line.text.starts_with("### ") {
            in_iris_admin = heading_tools(&line.text).iter().any(|t| t == "iris_admin");
            in_action_table = false;
            continue;
        }
        if line.text.starts_with("## ") || line.text.starts_with("# ") {
            in_iris_admin = false;
            in_action_table = false;
            continue;
        }
        if !in_iris_admin {
            continue;
        }
        let t = line.text.trim();
        if !t.starts_with('|') {
            in_action_table = false;
            continue;
        }
        let cells = raw_table_cells(t);
        let first = cells.first().cloned().unwrap_or_default();
        if first.eq_ignore_ascii_case("action") {
            in_action_table = true;
            continue;
        }
        if !in_action_table || first.chars().all(|c| c == '-' || c == ':') {
            continue;
        }
        let Some(params) = cells.get(1) else { continue };
        for param in top_level_backticked_idents(params) {
            out.push(ParamMention {
                tools: vec!["iris_admin".to_string()],
                param,
                at: line.at(),
                row: cells.join(" | "),
            });
        }
    }
    out
}

/// Every parameter the `iris_admin` per-action tables name is a key the dispatch looks up.
///
/// The dispatch reads `p.get("<key>")` out of an open map, so the input schema cannot answer this
/// and neither can serde: an unrecognised key is not an error, it is simply absent, and the action
/// runs unfiltered. That is how `iris_admin(action="database_status", name_filter="MYAPP")` came to
/// return every database on the instance while looking exactly like a successful filtered query.
#[test]
fn every_iris_admin_action_parameter_is_read_by_the_dispatch() {
    // Paren depth is the entire reason this extractor does not demand a key named `true`.
    assert_eq!(
        top_level_backticked_idents("`confirm` (bool, required — must be `true`)"),
        vec!["confirm".to_string()]
    );
    assert_eq!(
        top_level_backticked_idents("`username` (default `_SYSTEM`), `new_password` (optional)"),
        vec!["username".to_string(), "new_password".to_string()]
    );
    assert!(top_level_backticked_idents("—").is_empty());

    let body = handler_body("iris_admin")
        .expect("the iris_admin dispatch must be locatable as `async fn iris_admin(`");
    let documented = documented_iris_admin_action_params();

    let mut missing: Vec<String> = Vec::new();
    for m in &documented {
        if !body.contains(&format!("\"{}\"", m.param)) {
            missing.push(format!(
                "{} at {} — the iris_admin dispatch never looks up \"{}\", so the argument is \
                 dropped and the action runs as if it were absent",
                m.param, m.at, m.param
            ));
        }
    }

    assert!(
        missing.is_empty(),
        "{} parameter(s) in the iris_admin per-action tables are not keys the dispatch reads:\n  {}",
        missing.len(),
        missing.join("\n  ")
    );
    // The three action tables carry 25 distinct parameter names across ~25 rows. A floor well
    // under that lets a name be deleted but not the extractor: if the header row is renamed or the
    // tables move, this test would otherwise pass by reading nothing at all.
    assert!(
        documented.len() >= 20,
        "only {} parameter mention(s) were extracted from the iris_admin action tables — the \
         extractor has stopped reading them and this test is asserting nothing",
        documented.len()
    );
}

// ── the bundled-skill inventory in docs/skills.md ────────────────────────────

/// Skill names in the `## Skill inventory` table of `docs/skills.md`.
fn documented_skill_inventory() -> BTreeSet<String> {
    let path = repo_root().join("docs/skills.md");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read docs/skills.md: {e}"));

    let mut out = BTreeSet::new();
    let mut in_section = false;
    for line in text.lines() {
        if line.starts_with("## ") {
            in_section = line.trim() == "## Skill inventory";
            continue;
        }
        if !in_section {
            continue;
        }
        let t = line.trim();
        if !t.starts_with('|') {
            continue;
        }
        let first = table_cells(t).first().cloned().unwrap_or_default();
        if first.eq_ignore_ascii_case("skill") || first.chars().all(|c| c == '-' || c == ':') {
            continue;
        }
        if !first.is_empty() {
            out.insert(first);
        }
    }
    out
}

/// The inventory table lists exactly the skills in `EMBEDDED_SKILLS`, both directions.
///
/// Agents treat a short inventory as the set of skills that exist and reimplement from scratch
/// rather than asking for one that is not on it, so an incomplete table hides working skills as
/// effectively as deleting them. The table listed 14 of the 34 shipped skills. Comparing both
/// directions matters: a missing row is the defect that shipped, and a leftover row for a deleted
/// skill sends the agent to `skill(action="describe")` for something that answers `count: 0`.
#[test]
fn the_skill_inventory_lists_every_bundled_skill() {
    let embedded: BTreeSet<String> = iris_agentic_dev_core::skills::bundled::embedded_skill_dirs()
        .into_iter()
        .map(|s| s.to_string())
        .collect();
    let documented = documented_skill_inventory();

    let undocumented: Vec<&String> = embedded.difference(&documented).collect();
    let phantom: Vec<&String> = documented.difference(&embedded).collect();

    assert!(
        undocumented.is_empty(),
        "{} bundled skill(s) ship in the binary but are absent from the docs/skills.md inventory, \
         so an agent reading that table concludes they do not exist: {:?}",
        undocumented.len(),
        undocumented
    );
    assert!(
        phantom.is_empty(),
        "{} skill(s) are listed in the docs/skills.md inventory but are not in EMBEDDED_SKILLS — \
         `skill_describe` will answer NOT_FOUND for them: {:?}",
        phantom.len(),
        phantom
    );
    assert!(
        embedded.len() >= 30,
        "only {} embedded skill(s) were read — EMBEDDED_SKILLS is the source of truth for this \
         test and it appears empty",
        embedded.len()
    );
}

// ── #167: which tool reads a bundled skill ───────────────────────────────────

/// `skill(action="describe")` reads `^SKILLS(name)` on the server and nothing else, so for every
/// bundled skill it answers NOT_FOUND. `skill_describe` is the tool that looks in the binary first.
const ISKILLS_ONLY_DESCRIBE: &str = "action=\"describe\"";

fn bundled_skill_names() -> BTreeSet<String> {
    iris_agentic_dev_core::skills::bundled::embedded_skill_dirs()
        .into_iter()
        .map(|s| s.to_string())
        .collect()
}

/// The instructions every agent receives at `initialize` send it to the tool that can find the
/// skills they name.
///
/// They said "call skill(action=\"describe\") for objectscript-guardrails and objectscript-review",
/// and both are bundled, so an agent that did as told got NOT_FOUND before writing any ObjectScript
/// (#167). The string is read from `get_info()`, the value the server sends, not from the source.
#[test]
fn the_initialize_instructions_send_bundled_skills_to_skill_describe() {
    use rmcp::ServerHandler;

    let tools = IrisTools::new(None).expect("IrisTools::new");
    let instructions = tools
        .get_info()
        .instructions
        .expect("get_info() carries instructions");

    let named: Vec<String> = bundled_skill_names()
        .into_iter()
        .filter(|s| instructions.contains(s.as_str()))
        .collect();
    assert!(
        !named.is_empty(),
        "the instructions name no bundled skill, so this test checks nothing: {instructions}"
    );
    assert!(
        !instructions.contains(ISKILLS_ONLY_DESCRIBE),
        "the instructions send the agent to skill(action=\"describe\"), which reads only ^SKILLS \
         and answers NOT_FOUND for the bundled skills they name ({named:?}): {instructions}"
    );
    assert!(
        instructions.contains("skill_describe"),
        "the instructions name bundled skills ({named:?}) without naming skill_describe, the tool \
         that reads them: {instructions}"
    );

    // Every `name(` in the instructions is a tool call an agent will copy, so it must exist.
    let registered = tools.registered_tool_names();
    let call = Regex::new(r"\b([a-z][a-z0-9_]*)\(").unwrap();
    let unknown: Vec<&str> = call
        .captures_iter(&instructions)
        .map(|c| c.get(1).unwrap().as_str())
        .filter(|n| !registered.contains(*n))
        .collect();
    assert!(
        unknown.is_empty(),
        "the instructions call tool(s) the server does not register: {unknown:?}"
    );
    assert!(
        registered.contains("skill_describe"),
        "skill_describe is not registered, so the instructions point at nothing"
    );
}

/// The `skill` tool's own description says what its `describe` reads, so an agent choosing between
/// `skill` and `skill_describe` for a bundled skill is told which one finds it. It said "returns one
/// skill", which is how the instructions above came to send agents to the wrong one.
#[test]
fn the_skill_tool_says_it_reads_only_the_skills_global() {
    let tools = IrisTools::new(None).expect("IrisTools::new");
    let description = tools
        .tool_catalogue()
        .into_iter()
        .find(|t| t.name == "skill")
        .and_then(|t| t.description)
        .expect("the skill tool is registered with a description");
    for needed in ["^SKILLS", "skill_describe"] {
        assert!(
            description.contains(needed),
            "the skill tool's description does not mention {needed}, so nothing tells an agent \
             that action=describe misses every bundled skill: {description}"
        );
    }
}

/// The same mistake in the docs: an example that passes a bundled skill to
/// `skill(action="describe", name=...)` teaches a call that answers NOT_FOUND.
#[test]
fn no_doc_describes_a_bundled_skill_through_the_skills_global() {
    let bundled = bundled_skill_names();
    let call =
        Regex::new(r#"skill\(\s*action\s*=\s*"describe"\s*,\s*name\s*=\s*"([^"]+)""#).unwrap();
    let root = repo_root();
    let mut files = all_doc_files();
    files.extend(["README.md", "CLAUDE.md", "docs/skills.md"].map(|f| root.join(f)));

    let mut hits = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        for (n, line) in text.lines().enumerate() {
            for c in call.captures_iter(line) {
                let name = &c[1];
                if bundled.contains(name) {
                    hits.push(format!("{}:{}: {name}", f.display(), n + 1));
                }
            }
        }
    }
    assert!(
        hits.is_empty(),
        "these examples pass a bundled skill to skill(action=\"describe\"), which reads only \
         ^SKILLS and answers NOT_FOUND; use skill_describe(name=...) instead: {hits:#?}"
    );
}

// ── FR-009: the four-way parameter audit ─────────────────────────────────────

/// The pre-conversion read set of the 31 `AnyParams` tools, parsed out of
/// `specs/113-typed-tool-schemas/data-model.md`.
///
/// This is the fourth column, and it is the only one that cannot be regenerated from the code. The
/// other three all read today's tree, so a parameter dropped during the conversion would vanish
/// from the schema and from the handler at once and the remaining comparisons would agree with
/// each other about a tool that lost a parameter. The table was extracted from the handlers before
/// any struct existed; it is the receipt.
fn frozen_inventory() -> BTreeMap<String, BTreeSet<String>> {
    let path = repo_root().join("specs/113-typed-tool-schemas/data-model.md");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("must read {}: {e}", path.display()));
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let tools = tool_names();
    for line in text.lines() {
        let t = line.trim();
        if !t.starts_with('|') {
            continue;
        }
        let cells = raw_table_cells(t);
        // tool | line | parameters read | n
        if cells.len() != 4 {
            continue;
        }
        let tool = cells[0].trim().trim_matches('`').to_string();
        if !tools.contains(tool.as_str()) || cells[1].trim().parse::<u32>().is_err() {
            continue;
        }
        let params: BTreeSet<String> = cells[2]
            .split(',')
            .map(|p| p.trim().trim_matches('`').to_string())
            .filter(|p| is_param_ident(p))
            .collect();
        let claimed: usize = cells[3].trim().parse().unwrap_or_else(|_| {
            panic!("the inventory row for `{tool}` must end with the parameter count")
        });
        assert_eq!(
            params.len(),
            claimed,
            "the inventory row for `{tool}` claims {claimed} parameters but lists {}: {params:?}",
            params.len()
        );
        out.insert(tool, params);
    }
    assert_eq!(
        out.len(),
        31,
        "the frozen inventory must cover all 31 converted tools, parsed {}: {:?}",
        out.len(),
        out.keys().collect::<Vec<_>>()
    );
    out
}

/// Advertised property names for one tool, straight off the router.
fn advertised(tool: &str) -> BTreeSet<String> {
    router()
        .input_schemas
        .get(tool)
        .and_then(|s| s.get("properties"))
        .and_then(|p| p.as_object())
        .map(|p| p.keys().cloned().collect())
        .unwrap_or_default()
}

/// Every documented parameter that no tool named by its heading advertises.
///
/// Evaluated per mention rather than per tool: `### \`kb\` / \`kb_index\` / \`kb_recall\`` documents
/// one table for three tools, and `top_k` belongs to exactly one of them. Crediting the mention to
/// each tool in the heading and then requiring each to advertise it reports four disagreements that
/// are not there — which is the first thing this test did.
fn documented_but_unadvertised() -> Vec<String> {
    let mut out = Vec::new();
    for m in documented_tool_params() {
        let known: Vec<&String> = m
            .tools
            .iter()
            .filter(|t| router().input_schemas.contains_key(*t))
            .collect();
        if known.is_empty() {
            continue;
        }
        if !known.iter().any(|t| advertised(t).contains(&m.param)) {
            out.push(format!(
                "{:?}: docs/tools.md promises `{}` at {} and none of them advertises it",
                m.tools, m.param, m.at
            ));
        }
    }
    out
}

/// Parameters a handler reads that no schema needs to advertise, because something upstream of the
/// handler consumes them.
///
/// Empty, and it should stay that way. `global_kill`'s `confirm_token` looked like a candidate — the
/// destructive gate reads it before dispatch — but the tool advertises it anyway, which is the right
/// answer: a caller has to be able to discover the token parameter to satisfy the gate. Any addition
/// here has to argue why a parameter the code honours must stay invisible to clients.
const READ_ELSEWHERE: &[(&str, &str)] = &[];

#[test]
fn the_four_parameter_sources_agree_for_every_tool() {
    use iris_agentic_dev_core::testing::{handler_uses_field, read_keys};

    let frozen = frozen_inventory();
    let all: Vec<String> = router().input_schemas.keys().cloned().collect();

    let mut problems: Vec<String> = Vec::new();
    let mut checked = 0usize;

    for tool in &all {
        let adv = advertised(tool);
        let read = read_keys(tool);
        checked += 1;

        // 1. Read but not advertised — the handler honours a parameter no client can discover, and
        //    with `deny_unknown_fields` in place it can no longer even be sent.
        let hidden: Vec<&String> = read
            .difference(&adv)
            .filter(|p| !READ_ELSEWHERE.contains(&(tool.as_str(), p.as_str())))
            .collect();
        if !hidden.is_empty() {
            problems.push(format!(
                "{tool}: reads {hidden:?} but does not advertise them — unreachable, and now \
                 rejected by serde"
            ));
        }

        // 2. Advertised but nothing in the handler touches it. `read_keys` and the schema can share
        //    a source once a tool is typed, so this reads the handler body directly.
        //    `confirm` is the exception, and argued: the pipeline's role gate consumes it before any
        //    handler runs (spec 141, R1 D5), so for an IRIS-kind tool a handler that never mentions
        //    it is not a promise without a reader. The tool advertises it so a caller can find it.
        //    The server argument is the other: the pipeline resolves the target the row names
        //    (`Arg`, `ArgOrPending`, `Args`, `Name`) before the handler runs and hands it over
        //    through the accessors, so the handler never names it.
        let consumed_by_role_gate = |p: &str| {
            use iris_agentic_dev_core::tools::write_gate::{
                TargetKind, TargetSource, CLASSIFICATION,
            };
            let Some(row) = CLASSIFICATION.iter().find(|r| r.tool == tool.as_str()) else {
                return false;
            };
            let names_it = match row.target {
                TargetSource::Arg(a) | TargetSource::ArgOrPending(a) | TargetSource::Name(a) => {
                    a == p
                }
                TargetSource::Args(list) => list.contains(&p),
                TargetSource::Session | TargetSource::Default => false,
            };
            names_it || (p == "confirm" && row.kind == TargetKind::Iris)
        };
        let dead: Vec<&String> = adv
            .difference(&read)
            .filter(|p| !handler_uses_field(tool, p) && !consumed_by_role_gate(p))
            .collect();
        if !dead.is_empty() {
            problems.push(format!(
                "{tool}: advertises {dead:?} and no line of the handler mentions them — this is \
                 the `max_chars` shape: a promise with no reader"
            ));
        }

        // 3. In the pre-conversion inventory but not advertised — a parameter the conversion lost.
        if let Some(before) = frozen.get(tool) {
            let lost: Vec<&String> = before.difference(&adv).collect();
            if !lost.is_empty() {
                problems.push(format!(
                    "{tool}: read {lost:?} before the conversion and does not advertise them now — \
                     a working call this feature broke"
                ));
            }
        }
    }

    // 4. Documented but advertised by none of the tools its heading names.
    problems.extend(documented_but_unadvertised());

    assert!(
        problems.is_empty(),
        "{} parameter disagreement(s) across {checked} tools:\n  {}",
        problems.len(),
        problems.join("\n  ")
    );
    assert!(
        checked >= 81,
        "only {checked} tools were audited; the comparison must cover the whole surface or a \
         missing tool reads as agreement"
    );
}

/// The `max_chars` guard, docs and source halves.
///
/// `stream_inspect` shipped documented with a `max_chars` parameter that no code read, so a caller
/// asking for 10 000 characters got the whole stream and no warning. Spec 141 (T199) made the cap
/// real, and this keeps the three halves together: `docs/tools.md` has the row, the params struct
/// declares the field, and `stream_inspect_impl` reads it. The schema half is
/// `stream_inspect_declares_exactly_five_parameters` in `tests/binary/schema_batch7.rs`. Removing
/// the reader while the row stays brings the original bug back, and fails here.
#[test]
fn max_chars_is_documented_declared_and_read() {
    let docs = std::fs::read_to_string(repo_root().join("docs/tools.md")).expect("docs/tools.md");
    assert!(
        docs.lines()
            .any(|l| l.starts_with("| `max_chars`") && l.contains("integer")),
        "docs/tools.md has no `max_chars` row in a parameter table"
    );

    let src = iris_agentic_dev_core::testing::rust_sources();
    assert!(
        src.contains("pub max_chars: Option<u32>"),
        "`StreamInspectParams` no longer declares `max_chars`"
    );
    assert!(
        src.contains("max_chars: Option<u32>,\n    namespace: &str,"),
        "`stream_inspect_impl` no longer takes `max_chars`, so nothing reads the declared cap"
    );
    assert!(
        src.contains("tLeft={max_chars}"),
        "the generated ObjectScript no longer counts the read down from `max_chars`"
    );
    // The docs half is only worth anything if the extractor would have seen the row. Assert the
    // parameter table for `stream_inspect` is still being found, so a renamed heading cannot turn
    // this test into a check that a file contains a word.
    let mentions = documented_tool_params()
        .into_iter()
        .filter(|m| m.tools.iter().any(|t| t == "stream_inspect"))
        .count();
    assert!(
        mentions >= 4,
        "only {mentions} documented parameter(s) were found for stream_inspect — the docs table is \
         no longer being parsed, so the `max_chars` row check above proves nothing"
    );
}

/// Quoted value tokens in a docs table row: `` `"INT"` `` yields `INT`.
///
/// Only the backtick-and-quote form counts. `docs/tools.md` uses it for literal parameter values and
/// nothing else, so it separates "here are the values" from prose that happens to mention a word.
fn quoted_values(row: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut rest = row;
    while let Some(start) = rest.find("`\"") {
        let after = &rest[start + 2..];
        match after.find("\"`") {
            Some(end) => {
                let value = &after[..end];
                if !value.is_empty() && !value.contains('`') {
                    out.insert(value.to_string());
                }
                rest = &after[end + 2..];
            }
            None => break,
        }
    }
    out
}

/// FR-006, docs side. Where a parameter advertises an `enum`, the docs may not offer a value outside
/// it.
///
/// `iris_doc.compiled_type` is why this exists (audit row F14): the table offered `"INT"` and `"OBJ"`,
/// the handler answers `INVALID_PARAMS` for `"OBJ"`, and nothing compared the two. The enum contract
/// test proves the declared set matches the handler's branches; this proves the docs match the
/// declared set. Without it, the prose can drift back into promising a value that always fails.
#[test]
fn no_documented_value_falls_outside_the_declared_enum() {
    let schemas = &router().input_schemas;
    let mut problems: Vec<String> = Vec::new();
    let mut checked = 0usize;

    for m in documented_tool_params() {
        for tool in &m.tools {
            let Some(schema) = schemas.get(tool) else {
                continue;
            };
            let Some(declared) = schema
                .get("properties")
                .and_then(|p| p.get(&m.param))
                .and_then(|p| p.get("enum"))
                .and_then(|e| e.as_array())
            else {
                continue;
            };
            let declared: BTreeSet<String> = declared
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
            checked += 1;
            let stray: Vec<String> = quoted_values(&m.row)
                .into_iter()
                .filter(|v| !declared.contains(v))
                .collect();
            if !stray.is_empty() {
                problems.push(format!(
                    "{tool}.{} at {} — docs offer {stray:?}, the schema declares {declared:?}",
                    m.param, m.at
                ));
            }
        }
    }

    assert!(
        problems.is_empty(),
        "{} documented value(s) are outside the declared enum, so a client following the docs would \
         send a value the tool refuses:\n  {}",
        problems.len(),
        problems.join("\n  ")
    );
    assert!(
        checked >= 5,
        "only {checked} documented parameter(s) with a declared enum were compared — either the docs \
         tables stopped parsing or the enums stopped being declared"
    );
}
