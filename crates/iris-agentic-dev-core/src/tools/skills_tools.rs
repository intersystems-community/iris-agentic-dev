//! skill, skill_community, kb, agent_info tools via docker exec + ^SKILLS global.

use crate::iris::connection::{is_generator_error, IrisConnection};
use crate::tools::ToolCallEntry;
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::VecDeque;

fn ok_json(v: serde_json::Value) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    Ok(rmcp::model::CallToolResult::structured(v))
}
fn err_json(code: &str, msg: &str) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    crate::tools::err_result(
        serde_json::json!({"success": false, "error_code": code, "error": msg}),
    )
}

fn learning_enabled() -> bool {
    std::env::var("OBJECTSCRIPT_LEARNING")
        .map(|v| v != "false")
        .unwrap_or(true)
}

pub fn skills_namespace() -> String {
    std::env::var("OBJECTSCRIPT_SKILLMCP_NAMESPACE").unwrap_or_else(|_| "USER".to_string())
}

/// ObjectScript for a docker terminal that writes every `^SKILLS` entry as a JSON array of
/// `{name, description, body}`. The loop is on one line with no braces, because terminal input has
/// no block syntax. Used only when Atelier SQL cannot answer (a server with no web server).
pub fn synthesized_skills_terminal_code() -> &'static str {
    "Set arr=##class(%DynamicArray).%New(),key=\"\" For  Set key=$Order(^SKILLS(key)) Quit:key=\"\"  Set val=$Get(^SKILLS(key)),obj=##class(%DynamicObject).%New() Do obj.%Set(\"name\",key),obj.%Set(\"description\",$Piece(val,\"|\",1)),obj.%Set(\"body\",$Piece(val,\"|\",2)),arr.%Push(obj)\nWrite arr.%ToJSON()"
}

/// Whether a failed Atelier read of `^SKILLS` means Atelier is not there to ask, so the docker
/// terminal may read it instead: the request got no answer, or the server has no Atelier query
/// endpoint (404). An answer that refused the read (credentials, privileges, an SQL error) is not:
/// the terminal can run as another account, and must not read around a refusal.
pub fn atelier_absent(e: &anyhow::Error) -> bool {
    e.downcast_ref::<reqwest::Error>().is_some() || e.to_string().starts_with("query HTTP 404")
}

/// The JSON array [`synthesized_skills_terminal_code`] writes, out of the terminal's whole output.
/// The terminal can print a banner first (IRIS 2025.3 in CI printed a license expiry warning), so
/// the array is the first line that starts with `[`. `None` when no line parses as an array.
pub fn skill_entries_from_terminal_output(output: &str) -> Option<Vec<serde_json::Value>> {
    output
        .lines()
        .map(str::trim)
        .filter(|line| line.starts_with('['))
        .find_map(|line| serde_json::from_str::<Vec<serde_json::Value>>(line).ok())
}

/// The synthesized skills in the rows `%Library.Global_Get(<ns>, '^SKILLS')` returns over Atelier
/// SQL: one `{name, description, body}` per first-level node, the value split on `|` the way the
/// skill writer stores it. `Name` is the node's reference as IRIS prints it (`^SKILLS("a""b")`);
/// the top node, deeper nodes, other globals and rows without a name are left out.
pub fn skill_entries_from_global_rows(rows: &[serde_json::Value]) -> Vec<serde_json::Value> {
    rows.iter()
        .filter_map(|row| {
            let reference = row["Name"].as_str()?;
            let inner = reference.strip_prefix("^SKILLS(")?.strip_suffix(')')?;
            let name = single_subscript(inner)?;
            let value = row["Value"].as_str().unwrap_or("");
            let mut pieces = value.split('|');
            Some(serde_json::json!({
                "name": name,
                "description": pieces.next().unwrap_or(""),
                "body": pieces.next().unwrap_or(""),
            }))
        })
        .collect()
}

/// One subscript as IRIS prints it: a quoted string with `""` for `"`, or a bare number. `None`
/// for anything else, including two subscripts.
fn single_subscript(text: &str) -> Option<String> {
    if let Some(quoted) = text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        let mut out = String::new();
        let mut chars = quoted.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '"' {
                // Inside the quotes a lone `"` would end the string, so it must be doubled.
                if chars.next() != Some('"') {
                    return None;
                }
            }
            out.push(c);
        }
        return Some(out);
    }
    let numeric = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_digit() || c == '-' || c == '.' || c == 'E');
    numeric.then(|| text.to_string())
}

/// True only when a docker-exec run of `Kill ^SKILLS(...) Write "OK"` confirmed the delete.
///
/// `IrisConnection::execute` talks to the IRIS terminal, and the terminal reports a failure by
/// echoing the offending line back with the error underneath — the process still exits 0, so the
/// call returns `Ok`. `skill_forget` only checked `is_ok()` and told the caller the skill was gone
/// while it was still in `^SKILLS`. The echoed line itself contains `WRITE "OK"`, so a
/// `contains("OK")` check would pass on exactly the failures this is meant to catch: the marker has
/// to be a line of its own.
pub fn forget_confirmed(output: &str) -> bool {
    output.lines().any(|line| line.trim() == "OK")
}

/// Run ObjectScript and refuse output that is actually a failure report.
///
/// `execute_via_generator` reports IRIS-side failure *in* the output string, not as an `Err` — the
/// HTTP call and the compile both succeeded, so there is nothing for `Result` to carry. Every one of
/// the call sites below then treated the failure text as a skill body, a search result, or a
/// successful delete. Checking here rather than at each caller is the only version of this that
/// stays correct as call sites are added.
///
/// See [`is_generator_error`] for the four shapes and why hand-rolling the check does not work.
async fn xecute(
    iris: &IrisConnection,
    client: &reqwest::Client,
    code: &str,
    namespace: &str,
) -> anyhow::Result<String> {
    let out = iris.execute_via_generator(code, namespace, client).await?;
    if is_generator_error(&out) {
        anyhow::bail!("{}", out.trim());
    }
    Ok(out)
}

/// The ObjectScript that lists `^SKILLS` as a JSON array of `{name, description, usage_count}`.
///
/// The array is built with `%DynamicArray` and `%DynamicObject`, so a name or description with a
/// quote, a backslash or a line break is escaped by IRIS and not by this file. The earlier version
/// concatenated the JSON by hand and wrote `\"` for a quote. ObjectScript has one escape, a doubled
/// quote, so that class did not compile and every call on an HTTP connection failed.
pub fn skill_list_code() -> String {
    "Set arr=##class(%DynamicArray).%New() Set key=\"\" \
     For { Set key=$Order(^SKILLS(key)) Quit:key=\"\"  Set data=$Get(^SKILLS(key)) \
     Set o=##class(%DynamicObject).%New() Do o.%Set(\"name\",key,\"string\") \
     Do o.%Set(\"description\",$Piece(data,\"|\",1),\"string\") \
     Do o.%Set(\"usage_count\",+$Piece(data,\"|\",3),\"number\") Do arr.%Push(o) } \
     Write arr.%ToJSON()"
        .to_string()
}

/// The ObjectScript that searches `^SKILLS` for `query` (already lower-cased) in a skill's name or
/// stored text, as a JSON array of `{name, description}`. The needle is spliced as an expression.
pub fn skill_search_code(query: &str) -> String {
    format!(
        "Set arr=##class(%DynamicArray).%New() Set key=\"\" \
         For {{ Set key=$Order(^SKILLS(key)) Quit:key=\"\"  Set data=$Get(^SKILLS(key)) \
         If $Find($ZConvert(key_data,\"L\"),{needle})>0 {{ \
         Set o=##class(%DynamicObject).%New() Do o.%Set(\"name\",key,\"string\") \
         Do o.%Set(\"description\",$Piece(data,\"|\",1),\"string\") Do arr.%Push(o) }} }} \
         Write arr.%ToJSON()",
        needle = crate::objectscript::os_str_expr(query)
    )
}

/// The ObjectScript that recalls up to `top_k` chunks of `^KBCHUNKS` whose text holds `query`
/// (already lower-cased), as a JSON array of `{file, excerpt}` with the first 200 characters.
/// ObjectScript evaluates an expression strictly left to right, so each side of the exit test is
/// parenthesized; `key="" || count>=n` is `((key="")||count)>=n`, which does not stop at the end.
pub fn kb_recall_code(query: &str, top_k: usize) -> String {
    format!(
        "Set arr=##class(%DynamicArray).%New() Set key=\"\" Set count=0 \
         For {{ Set key=$Order(^KBCHUNKS(key)) Quit:((key=\"\")||(count>={top_k}))  \
         Set data=$Get(^KBCHUNKS(key)) \
         If $Find($ZConvert(data,\"L\"),{needle})>0 {{ \
         Set o=##class(%DynamicObject).%New() Do o.%Set(\"file\",key,\"string\") \
         Do o.%Set(\"excerpt\",$Extract(data,1,200),\"string\") Do arr.%Push(o) \
         Set count=count+1 }} }} Write arr.%ToJSON()",
        needle = crate::objectscript::os_str_expr(query),
        top_k = top_k,
    )
}

/// The JSON array an IRIS reader wrote. Output that is not one is an error, not an empty list:
/// "you have no skills" is what a caller reads when the truth is that the answer was lost.
fn json_array(raw: &str) -> Result<serde_json::Value, String> {
    match serde_json::from_str::<serde_json::Value>(raw.trim()) {
        Ok(v) if v.is_array() => Ok(v),
        _ => Err(format!(
            "IRIS did not answer with a JSON array: {}",
            raw.chars().take(200).collect::<String>()
        )),
    }
}

// ── skill ─────────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SkillParams {
    /// Action: list, describe, search, forget, propose
    #[schemars(extend("enum" = ["list", "describe", "search", "forget", "propose"]))]
    pub action: String,
    pub name: Option<String>,
    pub query: Option<String>,
}

pub async fn handle_skill(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: SkillParams,
    history: &std::sync::Mutex<VecDeque<ToolCallEntry>>,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    if !learning_enabled() {
        return err_json(
            "LEARNING_DISABLED",
            "Set OBJECTSCRIPT_LEARNING=true to enable skills",
        );
    }

    let ns = skills_namespace();

    match p.action.as_str() {
        "list" => {
            // A failure here used to become an empty string, which `from_str` then turned into an
            // empty array reported as `"success": true` — "you have no skills" is what an operator
            // saw when the truth was "IRIS refused the call".
            let raw = match xecute(iris, client, &skill_list_code(), &ns).await {
                Ok(v) => v,
                Err(e) => return err_json("IRIS_EXECUTE_ERROR", &e.to_string()),
            };
            match json_array(&raw) {
                Ok(skills) => ok_json(serde_json::json!({"success": true, "skills": skills})),
                Err(e) => err_json("IRIS_EXECUTE_ERROR", &e),
            }
        }
        "describe" => {
            let name = p.name.as_deref().unwrap_or("");
            let code = format!(
                "set data=$get(^SKILLS(\"{}\")) write data",
                crate::objectscript::os_lit_inner(name)
            );
            let raw = match xecute(iris, client, &code, &ns).await {
                Ok(v) => v,
                Err(e) => return err_json("IRIS_EXECUTE_ERROR", &e.to_string()),
            };
            if raw.is_empty() {
                return err_json("NOT_FOUND", &format!("Skill '{}' not found", name));
            }
            let parts: Vec<&str> = raw.splitn(4, '|').collect();
            ok_json(serde_json::json!({
                "success": true,
                "name": name,
                "description": parts.first().unwrap_or(&""),
                "body": parts.get(1).unwrap_or(&""),
                "usage_count": parts.get(2).unwrap_or(&"0"),
                "created_at": parts.get(3).unwrap_or(&""),
            }))
        }
        "search" => {
            let query = p.query.as_deref().unwrap_or("").to_lowercase();
            let raw = match xecute(iris, client, &skill_search_code(&query), &ns).await {
                Ok(v) => v,
                Err(e) => return err_json("IRIS_EXECUTE_ERROR", &e.to_string()),
            };
            match json_array(&raw) {
                Ok(results) => ok_json(
                    serde_json::json!({"success": true, "query": query, "results": results}),
                ),
                Err(e) => err_json("IRIS_EXECUTE_ERROR", &e),
            }
        }
        "forget" => {
            let name = p.name.as_deref().unwrap_or("");
            let code = format!(
                "kill ^SKILLS(\"{}\") write \"ok\"",
                crate::objectscript::os_lit_inner(name)
            );
            // `forget` reported `"action": "forgotten"` whether or not the kill ran. A delete that
            // silently did nothing is the one outcome a caller must never be told is a success.
            if let Err(e) = xecute(iris, client, &code, &ns).await {
                return err_json("IRIS_EXECUTE_ERROR", &e.to_string());
            }
            ok_json(serde_json::json!({"success": true, "name": name, "action": "forgotten"}))
        }
        "propose" => {
            let calls: Vec<String> = {
                let h = history.lock().unwrap();
                if h.len() < 5 {
                    return err_json(
                        "INSUFFICIENT_HISTORY",
                        &format!(
                            "Need at least 5 tool calls to propose a skill, have {}",
                            h.len()
                        ),
                    );
                }
                h.iter().rev().take(20).map(|c| c.tool.clone()).collect()
            };
            // Synthesize skill name from most frequent tool
            let mut freq = std::collections::HashMap::new();
            for t in &calls {
                *freq.entry(t.as_str()).or_insert(0u32) += 1;
            }
            let top = freq
                .iter()
                .max_by_key(|e| e.1)
                .map(|e| *e.0)
                .unwrap_or("workflow");
            let skill_name = format!("auto-{}-{}", top, chrono::Utc::now().timestamp() % 10000);
            let description = format!(
                "Auto-synthesized from recent tool calls: {}",
                calls.join(", ")
            );
            let body = format!(
                "Recent workflow: {}",
                calls
                    .iter()
                    .take(5)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" → ")
            );
            let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
            let code = format!(
                "set ^SKILLS(\"{}\")=\"{}|{}|0|{}\" write \"ok\"",
                crate::objectscript::os_lit_inner(&skill_name),
                crate::objectscript::os_lit_inner(&description),
                crate::objectscript::os_lit_inner(&body),
                now,
            );
            // `forget` reported `"action": "forgotten"` whether or not the kill ran. A delete that
            // silently did nothing is the one outcome a caller must never be told is a success.
            if let Err(e) = xecute(iris, client, &code, &ns).await {
                return err_json("IRIS_EXECUTE_ERROR", &e.to_string());
            }
            ok_json(serde_json::json!({
                "success": true,
                "skill": {"name": skill_name, "description": description, "body": body}
            }))
        }
        other => err_json(
            "INVALID_PARAM",
            &format!(
                "Unknown action='{}'. Use: list, describe, search, forget, propose",
                other
            ),
        ),
    }
}

// ── skill_community ───────────────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SkillCommunityParams {
    /// Action: list or install
    #[schemars(extend("enum" = ["list", "install"]))]
    pub action: String,
    pub package: Option<String>,
}

pub async fn handle_skill_community(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: SkillCommunityParams,
    registry: &crate::skills::SkillRegistry,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    if !learning_enabled() {
        return err_json(
            "LEARNING_DISABLED",
            "Set OBJECTSCRIPT_LEARNING=true to enable community skills",
        );
    }

    match p.action.as_str() {
        "list" => {
            let items: Vec<serde_json::Value> = registry
                .list_skills()
                .iter()
                .map(|s| serde_json::json!({"name": s.name, "description": s.description}))
                .collect();
            ok_json(serde_json::json!({"success": true, "skills": items}))
        }
        "install" => {
            let pkg = p.package.as_deref().unwrap_or("");
            if pkg.is_empty() {
                return err_json("INVALID_PARAM", "package name required for action=install");
            }
            let skill_opt = registry
                .list_skills()
                .iter()
                .find(|s| s.name == pkg)
                .map(|s| (s.name.clone(), s.description.clone(), s.content.clone()));
            match skill_opt {
                Some((sname, sdesc, scontent)) => {
                    let ns = skills_namespace();
                    let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
                    let code = format!(
                        "set ^SKILLS(\"{}\")=\"{}|{}|0|{}\" write \"ok\"",
                        crate::objectscript::os_lit_inner(&sname),
                        crate::objectscript::os_lit_inner(&sdesc),
                        crate::objectscript::os_lit_inner(&scontent),
                        now,
                    );
                    // An install that never landed must not report `installed`.
                    if let Err(e) = xecute(iris, client, &code, &ns).await {
                        return err_json("IRIS_EXECUTE_ERROR", &e.to_string());
                    }
                    ok_json(serde_json::json!({"success": true, "installed": sname}))
                }
                None => err_json("NOT_FOUND", &format!("Community skill '{}' not found", pkg)),
            }
        }
        other => err_json(
            "INVALID_PARAM",
            &format!("Unknown action='{}'. Use: list, install", other),
        ),
    }
}

// ── kb ────────────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct KbParams {
    /// Action: index or recall
    #[schemars(extend("enum" = ["index", "recall"]))]
    pub action: String,
    /// File path for index, query for recall
    pub path: Option<String>,
    pub query: Option<String>,
    #[serde(default = "default_top_k")]
    pub top_k: usize,
}

fn default_top_k() -> usize {
    5
}

/// Where `kb index` reads: a directory already confined to the project, and the project directory
/// the files in it are confined to as well (a link in the directory can point out of it).
pub struct KbIndexScope {
    pub dir: std::path::PathBuf,
    pub root: std::path::PathBuf,
}

/// The most files one `kb index` reads. A directory of notes is dozens; a directory holding
/// thousands is not what the tool is for, and the reply says it stopped.
pub const KB_INDEX_MAX_FILES: usize = 1000;

pub async fn handle_kb(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: KbParams,
    index_scope: impl FnOnce(
        Option<&str>,
    ) -> Result<
        KbIndexScope,
        Result<rmcp::model::CallToolResult, rmcp::ErrorData>,
    >,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    if !learning_enabled() {
        return err_json(
            "LEARNING_DISABLED",
            "Set OBJECTSCRIPT_LEARNING=true to enable KB",
        );
    }

    let ns = skills_namespace();

    match p.action.as_str() {
        "index" => {
            let scope = match index_scope(p.path.as_deref()) {
                Ok(s) => s,
                Err(refused) => return refused,
            };
            let mut indexed = 0usize;
            let mut skipped_outside = 0usize;
            let mut truncated = false;
            if let Ok(entries) = std::fs::read_dir(&scope.dir) {
                let mut files: Vec<std::path::PathBuf> =
                    entries.flatten().map(|e| e.path()).collect();
                files.sort();
                for fp in files {
                    if !fp
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e == "md" || e == "txt")
                        .unwrap_or(false)
                    {
                        continue;
                    }
                    // A link that leaves the project is not followed.
                    let Some(real) = super::host_fs::within(&scope.root, &fp) else {
                        skipped_outside += 1;
                        continue;
                    };
                    if indexed >= KB_INDEX_MAX_FILES {
                        truncated = true;
                        break;
                    }
                    if let Ok(content) = std::fs::read_to_string(&real) {
                        let fname = fp.file_name().and_then(|n| n.to_str()).unwrap_or("");
                        let fname = crate::objectscript::os_lit_inner(fname);
                        let chunk: String = content.chars().take(2000).collect();
                        let chunk_escaped = crate::objectscript::os_lit_inner(&chunk);
                        let code =
                            format!("set ^KBCHUNKS(\"{fname}\")=\"{chunk_escaped}\" write \"ok\"");
                        // Stop rather than keep counting: a partial index reported as a whole
                        // one sends the caller to `kb recall` expecting hits that are not there.
                        if let Err(e) = xecute(iris, client, &code, &ns).await {
                            return err_json(
                                "IRIS_EXECUTE_ERROR",
                                &format!("indexing failed after {indexed} chunk(s): {e}"),
                            );
                        }
                        indexed += 1;
                    }
                }
            }
            let mut body = serde_json::json!({
                "success": true,
                "indexed": indexed,
                "path": scope.dir.to_string_lossy(),
                "skipped_outside": skipped_outside,
                "truncated": truncated,
            });
            if truncated {
                body["truncated_reason"] = serde_json::json!("file_budget");
            }
            ok_json(body)
        }
        "recall" => {
            let query = p.query.as_deref().unwrap_or("").to_lowercase();
            let raw = match xecute(iris, client, &kb_recall_code(&query, p.top_k), &ns).await {
                Ok(v) => v,
                Err(e) => return err_json("IRIS_EXECUTE_ERROR", &e.to_string()),
            };
            match json_array(&raw) {
                Ok(results) => ok_json(
                    serde_json::json!({"success": true, "query": query, "results": results}),
                ),
                Err(e) => err_json("IRIS_EXECUTE_ERROR", &e),
            }
        }
        other => err_json(
            "INVALID_PARAM",
            &format!("Unknown action='{}'. Use: index, recall", other),
        ),
    }
}

// ── agent_info ────────────────────────────────────────────────────────────────

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AgentInfoParams {
    /// What to return: stats or history
    #[schemars(extend("enum" = ["stats", "history"]))]
    pub what: String,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_limit() -> usize {
    20
}

pub async fn handle_agent_info(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: AgentInfoParams,
    history: &std::sync::Mutex<VecDeque<ToolCallEntry>>,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    match p.what.as_str() {
        "stats" => {
            let ns = skills_namespace();
            let code = "set count=0 set key=\"\" for { set key=$order(^SKILLS(key)) quit:key=\"\"  set count=count+1 } write count";
            // Reporting `skill_count: 0` for a failed count is indistinguishable from a real zero.
            let skill_count: usize = match xecute(iris, client, code, &ns).await {
                Ok(v) => v.trim().parse().unwrap_or(0),
                Err(e) => return err_json("IRIS_EXECUTE_ERROR", &e.to_string()),
            };
            let session_calls = history.lock().map(|h| h.len()).unwrap_or(0);
            ok_json(serde_json::json!({
                "success": true,
                "skill_count": skill_count,
                "session_calls": session_calls,
                "learning_enabled": learning_enabled(),
            }))
        }
        "history" => {
            let limit = p.limit;
            let calls: Vec<serde_json::Value> = history
                .lock()
                .map(|h| {
                    h.iter()
                        .rev()
                        .take(limit)
                        .map(|c| {
                            serde_json::json!({
                                "tool": c.tool,
                                "success": c.success,
                                "ago_secs": crate::telemetry::ago_secs(&c.timestamp),
                            })
                        })
                        .collect()
                })
                .unwrap_or_default();
            ok_json(serde_json::json!({"success": true, "calls": calls}))
        }
        other => err_json(
            "INVALID_PARAM",
            &format!("Unknown what='{}'. Use: stats, history", other),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ObjectScript has one escape, a doubled quote. A backslash before a quote ends the literal
    /// and leaves a syntax error, which is what these three builders produced from v0.5.0 until
    /// R2c. The live tests (`test_skills_store_171_live`) run them; this keeps the shape out.
    #[test]
    fn the_store_readers_never_backslash_a_quote() {
        let hostile = "a \"quote\" and a \\ and {braces}\n";
        for code in [
            skill_list_code(),
            skill_search_code(hostile),
            kb_recall_code(hostile, 5),
        ] {
            assert!(!code.contains("\\\""), "backslash-quote in: {code}");
            assert!(
                !code.contains('\n'),
                "a line break splits the statement: {code}"
            );
        }
    }

    #[test]
    fn a_needle_with_a_quote_is_spliced_as_a_doubled_quote_expression() {
        let code = skill_search_code("say \"hi\"");
        assert!(code.contains("\"say \"\"hi\"\"\""), "{code}");
    }

    #[test]
    fn the_recall_loop_parenthesizes_its_exit_test() {
        // `key="" || count>=n` reads as `((key="")||count)>=n` because ObjectScript has no
        // operator precedence, so the loop ran on past the last key into `^KBCHUNKS("")`.
        let code = kb_recall_code("x", 3);
        assert!(code.contains("Quit:((key=\"\")||(count>=3))"), "{code}");
    }

    #[test]
    fn json_array_refuses_output_that_is_not_an_array() {
        assert!(json_array("[]").is_ok());
        assert!(json_array(" [{\"a\":1}]\n").is_ok());
        assert!(json_array("").is_err());
        assert!(json_array("ERROR: <SYNTAX>").is_err());
        assert!(json_array("{\"a\":1}").is_err());
    }

    /// `OBJECTSCRIPT_LEARNING` and `OBJECTSCRIPT_SKILLMCP_NAMESPACE` are process-global, and
    /// `cargo test` runs this module's tests on parallel threads. Without serialization, one
    /// test's `set_var` is visible to another mid-assertion — the file passed only under
    /// `--test-threads=1`. One lock covers both vars: they are read by different functions but
    /// mutated by tests in this same module, so a single guard is simpler and strictly safe.
    /// Poison is recovered so a panicking test does not cascade.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn test_skill_params_action_required() {
        let p: SkillParams = serde_json::from_str(r#"{"action": "list"}"#).unwrap();
        assert_eq!(p.action, "list");
        assert!(p.name.is_none());
        assert!(p.query.is_none());
    }

    #[test]
    fn test_skill_params_with_name() {
        let p: SkillParams =
            serde_json::from_str(r#"{"action": "describe", "name": "iris-compile"}"#).unwrap();
        assert_eq!(p.action, "describe");
        assert_eq!(p.name.as_deref(), Some("iris-compile"));
    }

    #[test]
    fn test_skill_params_with_query() {
        let p: SkillParams =
            serde_json::from_str(r#"{"action": "search", "query": "compile class"}"#).unwrap();
        assert_eq!(p.query.as_deref(), Some("compile class"));
    }

    #[test]
    fn test_skill_params_missing_action_fails() {
        let r: Result<SkillParams, _> = serde_json::from_str(r#"{"name": "foo"}"#);
        assert!(r.is_err());
    }

    #[test]
    fn test_skill_community_params_action_required() {
        let p: SkillCommunityParams = serde_json::from_str(r#"{"action": "list"}"#).unwrap();
        assert_eq!(p.action, "list");
        assert!(p.package.is_none());
    }

    #[test]
    fn test_skill_community_params_with_package() {
        let p: SkillCommunityParams =
            serde_json::from_str(r#"{"action": "install", "package": "iris-rag"}"#).unwrap();
        assert_eq!(p.package.as_deref(), Some("iris-rag"));
    }

    #[test]
    fn test_kb_params_defaults() {
        let p: KbParams =
            serde_json::from_str(r#"{"action": "recall", "query": "hello"}"#).unwrap();
        assert_eq!(p.top_k, 5);
        assert!(p.path.is_none());
    }

    #[test]
    fn test_kb_params_custom_top_k() {
        let p: KbParams =
            serde_json::from_str(r#"{"action": "recall", "query": "q", "top_k": 10}"#).unwrap();
        assert_eq!(p.top_k, 10);
    }

    #[test]
    fn test_agent_info_params_defaults() {
        let p: AgentInfoParams = serde_json::from_str(r#"{"what": "stats"}"#).unwrap();
        assert_eq!(p.what, "stats");
        assert_eq!(p.limit, 20);
    }

    #[test]
    fn test_agent_info_params_custom_limit() {
        let p: AgentInfoParams =
            serde_json::from_str(r#"{"what": "history", "limit": 50}"#).unwrap();
        assert_eq!(p.limit, 50);
    }

    // ── additional serde tests ────────────────────────────────────────────────

    #[test]
    fn test_skill_params_all_fields() {
        let p: SkillParams =
            serde_json::from_str(r#"{"action": "search", "name": "my-skill", "query": "compile"}"#)
                .unwrap();
        assert_eq!(p.action, "search");
        assert_eq!(p.name.as_deref(), Some("my-skill"));
        assert_eq!(p.query.as_deref(), Some("compile"));
    }

    #[test]
    fn test_skill_params_forget_action() {
        let p: SkillParams =
            serde_json::from_str(r#"{"action": "forget", "name": "old-skill"}"#).unwrap();
        assert_eq!(p.action, "forget");
        assert_eq!(p.name.as_deref(), Some("old-skill"));
        assert!(p.query.is_none());
    }

    #[test]
    fn test_skill_params_propose_action() {
        let p: SkillParams = serde_json::from_str(r#"{"action": "propose"}"#).unwrap();
        assert_eq!(p.action, "propose");
        assert!(p.name.is_none());
        assert!(p.query.is_none());
    }

    #[test]
    fn test_skill_params_name_null_explicit() {
        let p: SkillParams = serde_json::from_str(r#"{"action": "list", "name": null}"#).unwrap();
        assert!(p.name.is_none());
    }

    #[test]
    fn test_skill_community_params_missing_action_fails() {
        let r: Result<SkillCommunityParams, _> = serde_json::from_str(r#"{"package": "foo"}"#);
        assert!(r.is_err());
    }

    #[test]
    fn test_skill_community_params_package_null_explicit() {
        let p: SkillCommunityParams =
            serde_json::from_str(r#"{"action": "list", "package": null}"#).unwrap();
        assert_eq!(p.action, "list");
        assert!(p.package.is_none());
    }

    #[test]
    fn test_kb_params_index_with_path() {
        let p: KbParams =
            serde_json::from_str(r#"{"action": "index", "path": "/workspace/docs"}"#).unwrap();
        assert_eq!(p.action, "index");
        assert_eq!(p.path.as_deref(), Some("/workspace/docs"));
        assert!(p.query.is_none());
        assert_eq!(p.top_k, 5);
    }

    #[test]
    fn test_kb_params_missing_action_fails() {
        let r: Result<KbParams, _> = serde_json::from_str(r#"{"query": "hello"}"#);
        assert!(r.is_err());
    }

    #[test]
    fn test_kb_params_top_k_zero() {
        let p: KbParams =
            serde_json::from_str(r#"{"action": "recall", "query": "test", "top_k": 0}"#).unwrap();
        assert_eq!(p.top_k, 0);
    }

    #[test]
    fn test_kb_params_query_null_explicit() {
        let p: KbParams = serde_json::from_str(r#"{"action": "recall", "query": null}"#).unwrap();
        assert!(p.query.is_none());
        assert_eq!(p.top_k, 5);
    }

    #[test]
    fn test_agent_info_params_missing_what_fails() {
        let r: Result<AgentInfoParams, _> = serde_json::from_str(r#"{"limit": 10}"#);
        assert!(r.is_err());
    }

    #[test]
    fn test_agent_info_params_limit_one() {
        let p: AgentInfoParams =
            serde_json::from_str(r#"{"what": "history", "limit": 1}"#).unwrap();
        assert_eq!(p.limit, 1);
    }

    #[test]
    fn test_skills_namespace_default() {
        // When env var is absent the function returns "USER".
        // We cannot unset the env reliably across threads, so we only test
        // that the return value is a non-empty String.
        let ns = skills_namespace();
        assert!(!ns.is_empty());
    }

    #[test]
    fn test_default_top_k_value() {
        assert_eq!(default_top_k(), 5);
    }

    #[test]
    fn test_default_limit_value() {
        assert_eq!(default_limit(), 20);
    }

    // ── Additional pure helper tests for line coverage ─────────────────────────

    #[test]
    fn test_ok_json_basic_value() {
        let v = serde_json::json!({"success": true, "data": "test"});
        let result = ok_json(v).unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        assert!(text.contains("success"));
        assert!(text.contains("test"));
    }

    #[test]
    fn test_ok_json_empty_object() {
        let v = serde_json::json!({});
        let result = ok_json(v).unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        assert_eq!(text, "{}");
    }

    #[test]
    fn test_ok_json_array() {
        let v = serde_json::json!([1, 2, 3]);
        let result = ok_json(v).unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert!(parsed.is_array());
    }

    #[test]
    fn test_ok_json_nested() {
        let v = serde_json::json!({
            "success": true,
            "nested": {
                "deep": {
                    "value": 42
                }
            }
        });
        let result = ok_json(v).unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed["nested"]["deep"]["value"], 42);
    }

    #[test]
    fn test_err_json_basic() {
        let result = err_json("TEST_CODE", "Test message").unwrap();
        assert_eq!(result.is_error, Some(true));
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["success"], false);
        assert_eq!(v["error_code"], "TEST_CODE");
        assert_eq!(v["error"], "Test message");
    }

    #[test]
    fn test_err_json_empty_code() {
        let result = err_json("", "message").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["success"], false);
    }

    #[test]
    fn test_err_json_empty_message() {
        let result = err_json("CODE", "").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["success"], false);
        assert_eq!(v["error"], "");
    }

    #[test]
    fn test_err_json_special_chars() {
        let result = err_json("ERR", "Message with \"quotes\" and 'apostrophes'").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert!(v["error"].as_str().unwrap().contains("quotes"));
    }

    #[test]
    fn test_learning_enabled_default_true() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::remove_var("OBJECTSCRIPT_LEARNING");
        assert!(learning_enabled());
    }

    #[test]
    fn test_learning_enabled_when_true() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("OBJECTSCRIPT_LEARNING", "true");
        assert!(learning_enabled());
        std::env::remove_var("OBJECTSCRIPT_LEARNING");
    }

    #[test]
    fn test_learning_enabled_when_false() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("OBJECTSCRIPT_LEARNING", "false");
        assert!(!learning_enabled());
        std::env::remove_var("OBJECTSCRIPT_LEARNING");
    }

    #[test]
    fn test_learning_enabled_various_true_values() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let true_values = vec!["1", "yes", "anything-not-false"];
        for val in true_values {
            std::env::set_var("OBJECTSCRIPT_LEARNING", val);
            assert!(learning_enabled(), "Value '{}' should enable learning", val);
        }
        std::env::remove_var("OBJECTSCRIPT_LEARNING");
    }

    #[test]
    fn test_learning_enabled_only_false_disables() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("OBJECTSCRIPT_LEARNING", "false");
        assert!(!learning_enabled());
        std::env::set_var("OBJECTSCRIPT_LEARNING", "False");
        assert!(learning_enabled(), "Only lowercase 'false' should disable");
        std::env::remove_var("OBJECTSCRIPT_LEARNING");
    }

    #[test]
    fn test_skills_namespace_custom() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("OBJECTSCRIPT_SKILLMCP_NAMESPACE", "CUSTOM");
        let ns = skills_namespace();
        assert_eq!(ns, "CUSTOM");
        std::env::remove_var("OBJECTSCRIPT_SKILLMCP_NAMESPACE");
    }

    #[test]
    fn test_skills_namespace_empty_string() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("OBJECTSCRIPT_SKILLMCP_NAMESPACE", "");
        let ns = skills_namespace();
        assert_eq!(ns, "");
        std::env::remove_var("OBJECTSCRIPT_SKILLMCP_NAMESPACE");
    }

    #[test]
    fn test_skills_namespace_special_chars() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("OBJECTSCRIPT_SKILLMCP_NAMESPACE", "SKILLS-TEST_1");
        let ns = skills_namespace();
        assert_eq!(ns, "SKILLS-TEST_1");
        std::env::remove_var("OBJECTSCRIPT_SKILLMCP_NAMESPACE");
    }

    #[test]
    fn test_kb_params_top_k_boundary_zero() {
        let p: KbParams =
            serde_json::from_str(r#"{"action": "recall", "query": "q", "top_k": 0}"#).unwrap();
        assert_eq!(p.top_k, 0);
    }

    #[test]
    fn test_kb_params_top_k_large() {
        let p: KbParams =
            serde_json::from_str(r#"{"action": "recall", "query": "q", "top_k": 1000}"#).unwrap();
        assert_eq!(p.top_k, 1000);
    }

    #[test]
    fn test_kb_params_all_fields() {
        let p: KbParams = serde_json::from_str(
            r#"{"action": "index", "path": "/docs", "query": "test", "top_k": 15}"#,
        )
        .unwrap();
        assert_eq!(p.action, "index");
        assert_eq!(p.path.as_deref(), Some("/docs"));
        assert_eq!(p.query.as_deref(), Some("test"));
        assert_eq!(p.top_k, 15);
    }

    #[test]
    fn test_agent_info_params_limit_zero() {
        let p: AgentInfoParams =
            serde_json::from_str(r#"{"what": "history", "limit": 0}"#).unwrap();
        assert_eq!(p.limit, 0);
    }

    #[test]
    fn test_agent_info_params_limit_very_large() {
        let p: AgentInfoParams =
            serde_json::from_str(r#"{"what": "history", "limit": 999999}"#).unwrap();
        assert_eq!(p.limit, 999999);
    }

    #[test]
    fn test_agent_info_params_both_stats_and_history() {
        let stats = AgentInfoParams {
            what: "stats".to_string(),
            limit: 10,
        };
        let history = AgentInfoParams {
            what: "history".to_string(),
            limit: 50,
        };
        assert_ne!(stats.what, history.what);
        assert_eq!(stats.what, "stats");
        assert_eq!(history.what, "history");
    }

    #[test]
    fn test_skill_community_params_missing_action_error() {
        let r: Result<SkillCommunityParams, _> = serde_json::from_str(r#"{"package": "test"}"#);
        assert!(r.is_err());
    }

    #[test]
    fn test_skill_params_empty_action() {
        let p: SkillParams = serde_json::from_str(r#"{"action": ""}"#).unwrap();
        assert_eq!(p.action, "");
    }

    #[test]
    fn test_kb_params_empty_query() {
        let p: KbParams = serde_json::from_str(r#"{"action": "recall", "query": ""}"#).unwrap();
        assert_eq!(p.query.as_deref(), Some(""));
    }

    #[test]
    fn test_skill_params_null_query() {
        let p: SkillParams =
            serde_json::from_str(r#"{"action": "search", "query": null}"#).unwrap();
        assert!(p.query.is_none());
    }

    #[test]
    fn test_ok_json_null_value() {
        let v = serde_json::json!(null);
        let result = ok_json(v).unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        assert_eq!(text, "null");
    }

    #[test]
    fn test_ok_json_string_value() {
        let v = serde_json::json!("simple string");
        let result = ok_json(v).unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        assert!(text.contains("simple string"));
    }

    #[test]
    fn test_err_json_multiline_message() {
        let result = err_json("MULTILINE", "Line 1\nLine 2\nLine 3").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["error_code"], "MULTILINE");
    }

    #[test]
    fn test_default_top_k_boundary() {
        let val = default_top_k();
        assert!(val > 0);
        assert!(val <= 100);
    }

    #[test]
    fn test_default_limit_boundary() {
        let val = default_limit();
        assert!(val > 0);
        assert!(val <= 100);
    }

    #[test]
    fn test_skills_namespace_reset_cycle() {
        let _g = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("OBJECTSCRIPT_SKILLMCP_NAMESPACE", "TEMP");
        assert_eq!(skills_namespace(), "TEMP");
        std::env::remove_var("OBJECTSCRIPT_SKILLMCP_NAMESPACE");
        assert_eq!(skills_namespace(), "USER");
    }
}
