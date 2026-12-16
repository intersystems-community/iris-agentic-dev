//! iris_doc — document CRUD via Atelier REST v8.
//! Handles get/put/delete/head with ETag conflict retry and optional SCM hooks.

use schemars::JsonSchema;
use serde::Deserialize;

/// Internal dispatch enum for iris_doc. NOTE: this is deliberately NOT used as the
/// `mode` field type. schemars renders an enum field as a `$ref` into `$defs`, and
/// several MCP tool-use layers (incl. Anthropic's) do not resolve `$ref` in tool
/// input schemas — the model then cannot construct `mode` and the entire tool call
/// arrives with empty arguments. To keep the schema flat (no `$defs`/`$ref`), `mode`
/// is a plain `String` on the params struct and parsed here.
#[derive(Debug, PartialEq, Eq)]
pub enum DocMode {
    Get,
    Put,
    Delete,
    Head,
    Fragment,
    Compiled,
    List,
    Insert,
    DeleteLines,
}

impl DocMode {
    /// Parse the string `mode` argument. Case-insensitive. Returns None for unknown.
    fn parse(s: &str) -> Option<DocMode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "get" => Some(DocMode::Get),
            "put" => Some(DocMode::Put),
            "delete" => Some(DocMode::Delete),
            "head" => Some(DocMode::Head),
            "fragment" => Some(DocMode::Fragment),
            "compiled" => Some(DocMode::Compiled),
            "list" => Some(DocMode::List),
            "insert" => Some(DocMode::Insert),
            "delete_lines" => Some(DocMode::DeleteLines),
            _ => None,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IrisDocParams {
    /// Confirms the call on a `subject` server, where a write is refused until it is set. No
    /// effect on other servers.
    #[serde(default)]
    pub confirm: bool,
    /// Operation, one of: get, put, delete, head, fragment, compiled, list, insert,
    /// delete_lines. Defaults to "get". get=fetch source, put=write whole doc,
    /// delete=remove, head=check existence, fragment=read a line range, compiled=read
    /// INT form, list=glob docnames, insert=splice `content` before 1-based `line`
    /// (omit `line` to append at EOF), delete_lines=remove inclusive `start`..`end`
    /// (requires `expected`).
    #[schemars(extend("enum" = [
        "get",
        "put",
        "delete",
        "head",
        "fragment",
        "compiled",
        "list",
        "insert",
        "delete_lines",
    ]))]
    #[serde(default = "default_mode", alias = "action")]
    pub mode: String,
    /// Document name e.g. 'MyApp.Patient.cls'
    #[serde(alias = "document")]
    pub name: Option<String>,
    /// Multiple document names for batch get/delete
    #[serde(default)]
    pub names: Vec<String>,
    /// Source content (required for mode=put)
    pub content: Option<String>,
    /// IRIS namespace. Defaults to the connection namespace (IRIS_NAMESPACE).
    #[serde(default)]
    pub namespace: Option<String>,
    /// Elicitation resume ID (from a prior elicitation_required response)
    pub elicitation_id: Option<String>,
    /// User's answer to the elicitation question ("yes" or "no")
    #[schemars(extend("enum" = ["yes", "no"]))]
    pub elicitation_answer: Option<String>,
    /// If true and mode=put, compile the document after writing (default false).
    /// Saves a round-trip vs calling iris_doc(put) then iris_compile separately.
    #[serde(default)]
    pub compile: bool,
    // mode=fragment / mode=delete_lines params
    /// Fragment/delete start line, 1-based inclusive (required for mode=fragment and mode=delete_lines)
    #[serde(default, deserialize_with = "de_opt_i64_lenient")]
    pub start: Option<i64>,
    /// Fragment/delete end line, 1-based inclusive (required for mode=fragment and mode=delete_lines)
    #[serde(default, deserialize_with = "de_opt_i64_lenient")]
    pub end: Option<i64>,
    /// Insertion point for mode=insert: `content` is spliced *before* this 1-based line.
    /// Use 1 to prepend, or total_lines+1 (or omit) to append at end of file.
    #[serde(default, deserialize_with = "de_opt_i64_lenient")]
    pub line: Option<i64>,
    /// Stale-edit guard. The text you expect to currently occupy the targeted lines
    /// (for delete_lines: the `start`..`end` block; for insert: the single line currently
    /// at `line`). If it does not match the live document, the edit is refused with
    /// STALE_CONTENT instead of silently editing the wrong lines. Compared line-by-line
    /// after trimming trailing whitespace.
    ///
    /// REQUIRED for mode=delete_lines and for a positional insert (when `line` is set).
    /// Only omit it for an append (mode=insert with no `line`), which is non-destructive.
    pub expected: Option<String>,
    // mode=compiled params
    /// Compiled form type. Only "INT" (the default) is implemented; "OBJ" is rejected with
    /// INVALID_PARAMS, so the enum offers the one value that works.
    #[schemars(extend("enum" = ["INT"]))]
    pub compiled_type: Option<String>,
    // mode=list params
    /// Glob pattern for mode=list (required, e.g. "User.*" or "MyApp.*.cls")
    pub pattern: Option<String>,
    /// Document category filter: "CLS", "MAC", "INT", "INC", or "ALL" (default "ALL")
    #[schemars(extend("enum" = ["CLS", "MAC", "INT", "INC", "ALL"]))]
    pub category: Option<String>,
    /// Max results for mode=list (default 200, max 1000)
    #[serde(default, deserialize_with = "de_opt_i64_lenient")]
    pub max_results: Option<i64>,
    /// mode=list: include iad's own `IrisDevTmp.*` scratch classes (hidden by default unless the
    /// pattern starts with `IrisDevTmp`)
    #[serde(default)]
    pub include_scratch: Option<bool>,
    /// Confirms it's safe to drop this class's existing Storage definition
    /// entirely (letting IRIS regenerate it from scratch on next compile).
    /// Only ever set this after the user has explicitly confirmed the reset
    /// is intentional for this session — never infer it. Required whenever
    /// `content` omits a Storage block the server-side document currently
    /// has; the write is otherwise refused with
    /// STORAGE_RESET_REQUIRES_CONFIRMATION.
    #[serde(default)]
    pub allow_storage_regeneration: bool,
    /// Route this call to a named registered IRIS instance. If omitted, uses the default connection.
    #[serde(default)]
    pub server: Option<String>,
}

/// Deserialize an optional i64 leniently: accept a JSON number, an integer-valued
/// float, or a string containing an int ("214"). LLMs frequently serialize numeric
/// tool-call args as strings; without this, serde rejects the whole call at the
/// JSON-RPC layer (-32602), which drives the calling model into a retry-then-
/// drop-args loop. null / empty string → None. A non-numeric string stays an error.
fn de_opt_i64_lenient<'de, D>(de: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum IntOrStr {
        Int(i64),
        Float(f64),
        Str(String),
        Null,
    }
    match Option::<IntOrStr>::deserialize(de)? {
        None | Some(IntOrStr::Null) => Ok(None),
        Some(IntOrStr::Int(i)) => Ok(Some(i)),
        Some(IntOrStr::Float(f)) => Ok(Some(f as i64)),
        Some(IntOrStr::Str(s)) => {
            let t = s.trim();
            if t.is_empty() {
                return Ok(None);
            }
            t.parse::<i64>()
                .map(Some)
                .map_err(|_| D::Error::custom(format!("expected an integer, got string {s:?}")))
        }
    }
}

fn default_mode() -> String {
    "get".to_string()
}
use crate::iris::connection::IrisConnection;

fn ok_json(v: serde_json::Value) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    Ok(rmcp::model::CallToolResult::structured(v))
}
fn err_json(code: &str, msg: &str) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    crate::tools::err_result(
        serde_json::json!({"success": false, "error_code": code, "error": msg}),
    )
}

/// Return the trimmed document name, or a MISSING_PARAMS result if absent/blank.
/// Single-document read modes (get/head/fragment/compiled) and delete would otherwise
/// issue a request to `/doc/` with an empty name and surface the cryptic IRIS
/// `ERROR #16006: Document '' name is invalid` — which reads as a server error and
/// pushes the calling model into a retry loop. Fail fast and clearly instead.
fn require_name(p: &IrisDocParams, mode: &str) -> Result<String, rmcp::model::CallToolResult> {
    match p.name.as_deref().map(str::trim) {
        Some(n) if !n.is_empty() => Ok(n.to_string()),
        _ => Err(rmcp::model::CallToolResult::structured_error(
            serde_json::json!({
                "success": false,
                "error_code": "MISSING_PARAMS",
                "error": format!(
                    "name (document) is required for mode={mode} and was empty — no request \
                     was sent. If a previous call lost its arguments, resend with `name` set."
                ),
            }),
        )),
    }
}
/// The error code of a non-2xx HTTP status from IRIS.
/// IRIS_UNREACHABLE is reserved for transport errors (reqwest send() failures).
pub fn http_status_code(status: reqwest::StatusCode) -> &'static str {
    match status.as_u16() {
        400 => "BAD_REQUEST",
        401 | 403 => "AUTH_ERROR",
        409 => "CONFLICT",
        423 => "LOCKED",
        404 => "NOT_FOUND",
        s if s >= 500 => "SERVER_ERROR",
        _ => "HTTP_ERROR",
    }
}

/// Map a non-2xx HTTP status to an accurate error code ([`http_status_code`]).
fn http_err_json(
    status: reqwest::StatusCode,
    body_hint: &str,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    let code = http_status_code(status);
    let msg = if body_hint.is_empty() {
        format!("HTTP {status}")
    } else {
        format!("HTTP {status}: {body_hint}")
    };
    err_json(code, &msg)
}

#[allow(clippy::too_many_arguments)]
pub async fn handle_iris_doc(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: IrisDocParams,
    elicitation_store: &crate::elicitation::ElicitationStore,
    checkout_cache: &crate::elicitation::CheckoutCache,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    // Elicitation resume — user answered a prior SCM-checkout dialog. Handled
    // here, before mode dispatch, so it works for EVERY write path (put and
    // the surgical insert/delete_lines modes alike).
    if let (Some(eid), Some(answer)) = (&p.elicitation_id, &p.elicitation_answer) {
        if let Some(pending) = elicitation_store.lookup(eid) {
            elicitation_store.clear(eid);
            if answer.to_lowercase() != "yes" {
                return crate::tools::err_result(serde_json::json!({
                    "success": false,
                    "error_code": "WRITE_ABORTED",
                    "error": "User declined checkout",
                }));
            }

            let resume_content = pending.content.as_deref().unwrap_or("");

            // Finalize the checkout the user just approved. The pre-write
            // check only ran UserAction (which *offers* the dialog); the
            // checkout is not actually committed until AfterUserAction is
            // called. Because do_write is a separate HTTP job, the in-memory
            // %SourceControl session from the pre-write check is already gone —
            // so without this the write hits ERROR #5865 "not checked out of
            // source control". AfterUserAction persists the checkout server-side.
            let after_code =
                crate::tools::scm::after_user_action_code("%CheckOut", &pending.document, "yes");
            // The write goes ahead only when the finalizer says it finished. A call that failed, an
            // empty reply and an unreadable one are all "unknown", and unknown is not a checkout.
            match iris
                .execute_via_generator(&after_code, &pending.namespace, client)
                .await
            {
                Ok(out) => {
                    if let Err((code, detail)) = crate::tools::scm::after_action_outcome(&out) {
                        return err_json(code, &detail);
                    }
                }
                Err(e) => {
                    return err_json(
                        "SCM_UNAVAILABLE",
                        &format!(
                            "could not finish the checkout of {} ({e}), so the write was refused \
                             rather than attempted without one",
                            pending.document
                        ),
                    )
                }
            }
            // Checkout is now committed server-side — cache it so the chained
            // edits that typically follow (insert/delete_lines) skip the
            // redundant pre-write probe.
            checkout_cache.mark(&pending.namespace, &pending.document);

            // SCM has cleared for this resume — check_storage_reset gets its
            // turn now, since the original call returned before ever
            // reaching it.
            let stale_report = match check_storage_reset(
                iris,
                client,
                &pending.document,
                resume_content,
                &pending.namespace,
                p.allow_storage_regeneration,
            )
            .await
            {
                StorageResetCheck::Stop(result) => return result,
                StorageResetCheck::Proceed(report) => report,
            };

            let result = do_write(
                iris,
                client,
                &pending.document,
                resume_content,
                &pending.namespace,
                p.compile,
            )
            .await?;
            // Re-attach the authoritative post-write content + line count so a caller
            // resuming a surgical edit after the SCM dialog still gets fresh line numbers
            // to chain from — otherwise it would edit against stale numbers (the exact
            // failure that can silently corrupt a file across a checkout round-trip).
            let mut extra = serde_json::json!({ "resumed": true });
            if let Some(report) = stale_report {
                if let (Some(extra_map), serde_json::Value::Object(report_map)) =
                    (extra.as_object_mut(), report)
                {
                    extra_map.extend(report_map);
                }
            }
            return Ok(finalize_edit(
                iris,
                client,
                &pending.document,
                &pending.namespace,
                result,
                extra,
            )
            .await);
        }
        return err_json(
            "ELICITATION_EXPIRED",
            "Elicitation session expired or not found",
        );
    }

    let mode = match DocMode::parse(&p.mode) {
        Some(m) => m,
        None => {
            return err_json(
                "INVALID_PARAMS",
                &format!(
                    "unknown mode {:?}. Valid: get, put, delete, head, fragment, compiled, \
                     list, insert, delete_lines.",
                    p.mode
                ),
            )
        }
    };
    // Resolve the effective namespace ONCE against the connection this call uses
    // (pool member or default); sub-handlers receive the resolved value (issue #96).
    let ns = crate::tools::resolve_namespace(p.namespace.as_deref(), &iris.namespace).to_string();
    match mode {
        DocMode::Get => handle_get(iris, client, p, &ns).await,
        DocMode::Put => handle_put(iris, client, p, &ns, elicitation_store, checkout_cache).await,
        DocMode::Delete => handle_delete(iris, client, p, &ns).await,
        DocMode::Head => handle_head(iris, client, p, &ns).await,
        DocMode::Fragment => handle_fragment(iris, client, p, &ns).await,
        DocMode::Compiled => handle_compiled(iris, client, p, &ns).await,
        DocMode::List => handle_list(iris, client, p, &ns).await,
        DocMode::Insert => {
            handle_insert(iris, client, p, &ns, elicitation_store, checkout_cache).await
        }
        DocMode::DeleteLines => {
            handle_delete_lines(iris, client, p, &ns, elicitation_store, checkout_cache).await
        }
    }
}

async fn handle_get(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: IrisDocParams,
    ns: &str,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    // Batch get — Bug 19: fetch concurrently instead of sequentially.
    if !p.names.is_empty() {
        // Build a fresh client for batch gets with a shorter timeout so concurrent
        // requests fail fast and the handler returns within the MCP response deadline.
        // Checked the way this connection's own setting says, as the single gets are (#127).
        let batch_client = iris
            .client(crate::iris::http::ClientKind::Batch)
            .unwrap_or_else(|_| client.clone());
        let mut set = tokio::task::JoinSet::new();
        for name in &p.names {
            let url = iris.versioned_ns_url(ns, &format!("/doc/{}", urlencoding::encode(name)));
            let username = iris.username.clone();
            let password = iris.password.clone();
            let name = name.clone();
            let c = batch_client.clone();
            set.spawn(async move {
                let result = c
                    .get(&url)
                    .basic_auth(&username, Some(&password))
                    .send()
                    .await;
                (name, result)
            });
        }
        // Collect results, preserving insertion order via a map then re-order.
        let mut map: std::collections::HashMap<String, serde_json::Value> =
            std::collections::HashMap::new();
        while let Some(res) = set.join_next().await {
            if let Ok((name, fetch_result)) = res {
                let entry = match fetch_result {
                    Ok(resp) if resp.status().is_success() => {
                        let body: serde_json::Value =
                            crate::iris::http::json_or_default(resp).await;
                        let content = doc_content_to_string(&body);
                        serde_json::json!({"name": name, "content": content})
                    }
                    Ok(resp) => {
                        serde_json::json!({"name": name, "error": format!("HTTP {}", resp.status())})
                    }
                    Err(e) => serde_json::json!({"name": name, "error": e.to_string()}),
                };
                map.insert(name, entry);
            }
        }
        let results: Vec<_> = p.names.iter().filter_map(|n| map.remove(n)).collect();
        return ok_json(serde_json::json!({"success": true, "documents": results}));
    }

    let name = match require_name(&p, "get") {
        Ok(n) => n,
        Err(r) => return Ok(r),
    };
    let url = iris.versioned_ns_url(ns, &format!("/doc/{}", urlencoding::encode(&name)));
    let resp = client
        .get(&url)
        .basic_auth(&iris.username, Some(&iris.password))
        .send()
        .await
        .map_err(|e| rmcp::ErrorData::internal_error(format!("HTTP error: {e}"), None))?;

    let status = resp.status();
    if status.as_u16() == 404 {
        return err_json("NOT_FOUND", &format!("Document not found: {name}"));
    }
    if !status.is_success() {
        let body_hint = crate::iris::http::text_or_default(resp).await;
        return http_err_json(status, body_hint.trim());
    }

    let body: serde_json::Value = crate::iris::http::json_or_default(resp).await;
    let content = doc_content_to_string(&body);
    let ts = body["result"]["content"][0]["ts"]
        .as_str()
        .unwrap_or("")
        .to_string();
    ok_json(serde_json::json!({"success": true, "name": name, "content": content, "timestamp": ts}))
}

#[allow(clippy::too_many_arguments)]
async fn handle_put(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: IrisDocParams,
    ns: &str,
    elicitation_store: &crate::elicitation::ElicitationStore,
    checkout_cache: &crate::elicitation::CheckoutCache,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    let name = p.name.as_deref().unwrap_or("");

    // Elicitation resume is handled centrally in handle_iris_doc before dispatch.

    // Inject ROUTINE header for .mac/.inc if missing
    let raw_content = p.content.as_deref().unwrap_or("");
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    let routine_name = name.rsplit_once('.').map(|(n, _)| n).unwrap_or(name);
    let needs_header = !raw_content
        .trim_start()
        .to_uppercase()
        .starts_with("ROUTINE ");
    let content_owned: String;
    let content: &str = match ext.as_str() {
        "mac" if needs_header => {
            content_owned = format!("ROUTINE {}\n{}", routine_name, raw_content);
            &content_owned
        }
        "inc" if needs_header => {
            content_owned = format!("ROUTINE {} [Type=INC]\n{}", routine_name, raw_content);
            &content_owned
        }
        _ => raw_content,
    };

    write_with_scm(
        iris,
        client,
        name,
        content,
        ns,
        p.compile,
        p.allow_storage_regeneration,
        elicitation_store,
        checkout_cache,
    )
    .await
}

/// Store `content` as the document `name` and compile it: `iris_doc` put with `compile` set, for a
/// caller that holds the text itself (`iris_generate_class`). The compile-time gate, the stored
/// include check, the source-control probe, the storage guardrail and the superclass check all run
/// as they do for the tool, and a refusal comes back as the same error result.
pub(crate) async fn put_and_compile(
    iris: &IrisConnection,
    client: &reqwest::Client,
    name: &str,
    content: &str,
    ns: &str,
    elicitation_store: &crate::elicitation::ElicitationStore,
    checkout_cache: &crate::elicitation::CheckoutCache,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    write_with_scm(
        iris,
        client,
        name,
        content,
        ns,
        true,
        false,
        elicitation_store,
        checkout_cache,
    )
    .await
}

/// Run the SCM pre-write check, then write. Shared by mode=put and the surgical
/// edit modes (insert/delete_lines) so they all honour source-control checkout and
/// the elicitation dialog identically. `content` is the full document body to write.
// Args are all distinct scalars/handles threaded straight through from the tool entry point;
// bundling them into a struct would add indirection without clarifying anything.
#[allow(clippy::too_many_arguments)]
async fn write_with_scm(
    iris: &IrisConnection,
    client: &reqwest::Client,
    name: &str,
    content: &str,
    ns: &str,
    compile: bool,
    allow_storage_regeneration: bool,
    elicitation_store: &crate::elicitation::ElicitationStore,
    checkout_cache: &crate::elicitation::CheckoutCache,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    // The source-control probe and the storage check are requests to the server. Text the
    // compile-time gate refuses is not worth one: refuse it here, before either. `do_write` runs
    // the scan again on the same content, so every path that skips this still meets it.
    if let (_, Some(refusal)) = compile_time_gate(name, content)? {
        return crate::tools::err_result(refusal);
    }

    // SCM takes precedence over the storage guardrail: every path below
    // resolves checkout first, and only once it's settled do we run
    // check_storage_reset just before do_write.

    // Fast path: if we already checked this doc out earlier this session (cache hit), skip the
    // pre-write SCM probe entirely — it is one IRIS round-trip that returns the same "proceed"
    // answer every time on a chained surgical edit. A stale entry self-heals: the write below
    // still goes through IRIS, and if it is rejected we invalidate so the retry re-probes.
    if checkout_cache.is_checked_out(ns, name) {
        let stale_report =
            match check_storage_reset(iris, client, name, content, ns, allow_storage_regeneration)
                .await
            {
                StorageResetCheck::Stop(result) => return result,
                StorageResetCheck::Proceed(report) => report,
            };
        let result = do_write(iris, client, name, content, ns, compile).await?;
        let result = match stale_report {
            Some(report) => annotate_edit(result, report),
            None => result,
        };
        if !write_result_succeeded(&result) {
            // Cache was stale (checkout lost out-of-band) — drop it so the next call re-probes.
            checkout_cache.invalidate(ns, name);
        }
        return Ok(result);
    }

    // SCM pre-write check — uses SourceControlCreate for a proper session (HTTP-compatible).
    // %GetImplementationObject does not exist on any IRIS version; use Interface API instead.
    //
    // First inspect the MenuItems: if %UndoCheckout is offered, WE already hold the checkout,
    // so we must NOT re-run the %CheckOut probe. Re-invoking %CheckOut on a doc we already hold
    // returns action=1 ("needs confirmation dialog"), which made every chained surgical edit
    // (insert/delete_lines on an already-checked-out doc) re-elicit "requires checkout" forever.
    // In that case emit a PROCEED sentinel and write directly.
    let scm_check = scm_checkout_probe_code(name);
    // Whether the probe told us the doc is already writable by us (PROCEED / already checked out).
    // Only such a "we hold it" outcome is safe to cache — NOT NO_SCM (no source control at all),
    // where there is no checkout to remember.
    let mut we_hold_checkout = false;
    // A probe that did not run is not the same answer as "this instance has no source control", and
    // the difference decides whether the checkout gate applies. Both the `Err` arm and an empty or
    // `ERROR(...)` output used to fall through to `do_write` — a fail-open, so an unreachable or
    // device-clobbered probe wrote to a document the operator may not hold. Refuse instead: only an
    // explicit `NO_SCM` from IRIS means there is no source control to satisfy.
    let probe = match iris.execute_via_generator(&scm_check, ns, client).await {
        Ok(v) => v,
        Err(e) => {
            return err_json(
                "SCM_PROBE_FAILED",
                &format!(
                    "could not determine source-control state for {name} in {ns}, so the write was \
                     refused rather than attempted without a checkout: {e}"
                ),
            )
        }
    };
    {
        let out = probe.trim().to_string();
        if crate::iris::connection::is_generator_error(&out) {
            return err_json(
                "SCM_PROBE_FAILED",
                &format!(
                    "source-control probe for {name} in {ns} failed on the IRIS side, so the write \
                     was refused rather than attempted without a checkout: {out}"
                ),
            );
        }
        if out.is_empty() {
            return err_json(
                "SCM_PROBE_FAILED",
                &format!(
                    "source-control probe for {name} in {ns} returned no output. That is not the \
                     same as 'no source control' — refusing the write rather than bypassing the \
                     checkout. Retry, or check the IRIS console log."
                ),
            );
        }
        // The probe answers in a record: no source control, a checkout this session already holds,
        // or a `UserAction` answer. Anything else is a refusal, never a go-ahead.
        match probe_outcome(&out) {
            Err((code, detail)) => return err_json(code, &detail),
            Ok(ProbeAnswer::NoSourceControl) => {}
            Ok(ProbeAnswer::WeHoldIt) => we_hold_checkout = true,
            Ok(ProbeAnswer::Action(ans)) => {
                use crate::tools::scm::{action_gate, needs_input_refusal, ActionGate};
                match action_gate(&ans, name) {
                    ActionGate::Proceed => {}
                    ActionGate::Dialog(msg) => {
                        let eid = elicitation_store.insert(
                            name,
                            crate::elicitation::ElicitationAction::Put,
                            Some(content.to_string()),
                            None,
                            ns.to_string(),
                        );
                        return ok_json(serde_json::json!({
                            "success": false,
                            "elicitation_required": true,
                            "elicitation_id": eid,
                            "message": if msg.is_empty() { format!("{} requires checkout. Check out and write?", name) } else { msg },
                            "options": ["yes", "no"],
                        }));
                    }
                    ActionGate::Prompt(msg) => {
                        let (code, detail) = needs_input_refusal(name, &msg);
                        return err_json(code, &detail);
                    }
                    ActionGate::Refuse(code, detail) => return err_json(code, &detail),
                }
            }
        }
    }

    // SCM has cleared (no SCM, already held, or the probe said proceed) —
    // check_storage_reset gets its turn now.
    let stale_report = match check_storage_reset(
        iris,
        client,
        name,
        content,
        ns,
        allow_storage_regeneration,
    )
    .await
    {
        StorageResetCheck::Stop(result) => return result,
        StorageResetCheck::Proceed(report) => report,
    };

    let result = do_write(iris, client, name, content, ns, compile).await?;
    let result = match stale_report {
        Some(report) => annotate_edit(result, report),
        None => result,
    };
    // Remember the checkout only when the probe confirmed we hold it AND the write landed, so
    // the next chained edit skips the probe. Never cache when there is no SCM (nothing to hold).
    if we_hold_checkout && write_result_succeeded(&result) {
        checkout_cache.mark(ns, name);
    }
    Ok(result)
}

/// Fetch a document's current text, or `None` if it doesn't exist / the
/// request fails — used both by the storage guardrail (before-state, and
/// resolving an orphan offer) and available for any other simple "get the
/// current content" need.
pub(crate) async fn fetch_doc_content(
    iris: &IrisConnection,
    client: &reqwest::Client,
    name: &str,
    namespace: &str,
) -> Option<String> {
    let url = iris.versioned_ns_url(namespace, &format!("/doc/{}", urlencoding::encode(name)));
    let resp = client
        .get(&url)
        .basic_auth(&iris.username, Some(&iris.password))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let body: serde_json::Value = crate::iris::http::json_or_default(resp).await;
    Some(doc_content_to_string(&body))
}

/// Server-side storage state fetched once before a write. Empty/`Unsupported`
/// if the document doesn't exist yet or isn't a `.cls`.
struct StorageBeforeState {
    had_storage: bool,
    properties: Vec<String>,
    storage_kind: crate::tools::storage_guard::StorageKind,
}

async fn fetch_storage_before_state(
    iris: &IrisConnection,
    client: &reqwest::Client,
    name: &str,
    namespace: &str,
) -> StorageBeforeState {
    let unsupported = || StorageBeforeState {
        had_storage: false,
        properties: Vec::new(),
        storage_kind: crate::tools::storage_guard::StorageKind::Unsupported,
    };
    if !name.to_ascii_lowercase().ends_with(".cls") {
        return unsupported();
    }
    match fetch_doc_content(iris, client, name, namespace).await {
        Some(content) => StorageBeforeState {
            had_storage: crate::tools::storage_guard::has_storage_block(&content),
            properties: crate::tools::storage_guard::declared_properties(&content),
            storage_kind: crate::tools::storage_guard::storage_kind(&content),
        },
        None => unsupported(),
    }
}

/// Outcome of `check_storage_reset`: either the write may proceed (carrying
/// a stale-data report to attach to the eventual response, if a reset was
/// just permitted), or it must stop here and return the given result
/// immediately (a refusal, or an IRIS-side error encountered while checking).
enum StorageResetCheck {
    Proceed(Option<serde_json::Value>),
    Stop(Result<rmcp::model::CallToolResult, rmcp::ErrorData>),
}

/// Would this write drop an existing `Storage` block entirely (present
/// server-side, missing from `content`)? Refused by default; only allowed with
/// `allow_storage_regeneration: true`, which the caller must only ever set
/// after the user has explicitly confirmed the reset is intentional for this
/// session. When allowed, the pre-reset property list and storage kind are
/// returned as a "stale data" report — see `iris_doc`'s tool description — so
/// the caller can decide how to clean up (e.g. `%KillExtent`, only available on
/// `%Persistent` classes, or a project's own reset approach).
///
/// Called only once SCM has already cleared the write — SCM checkout takes
/// precedence over this check, never the other way around.
async fn check_storage_reset(
    iris: &IrisConnection,
    client: &reqwest::Client,
    name: &str,
    content: &str,
    ns: &str,
    allow_storage_regeneration: bool,
) -> StorageResetCheck {
    let before = fetch_storage_before_state(iris, client, name, ns).await;
    if !before.had_storage || crate::tools::storage_guard::has_storage_block(content) {
        return StorageResetCheck::Proceed(None);
    }
    if !allow_storage_regeneration {
        return StorageResetCheck::Stop(err_json(
            "STORAGE_RESET_REQUIRES_CONFIRMATION",
            &format!(
                "{name} currently has a Storage definition; the content being written \
                 has none, which would reset it to IRIS's regenerated default on next \
                 compile — existing rows' data can be silently misaligned once ordinals \
                 are reassigned from scratch with no memory of the prior mapping. Only \
                 proceed if the user has explicitly confirmed this reset is intentional \
                 for this session, then resubmit with allow_storage_regeneration: true."
            ),
        ));
    }
    let kill_extent_available =
        before.storage_kind == crate::tools::storage_guard::StorageKind::Persistent;
    StorageResetCheck::Proceed(Some(serde_json::json!({
        "storage_reset": true,
        "stale_properties": before.properties,
        "kill_extent_available": kill_extent_available,
        "message": format!(
            "Storage on {name} was reset to IRIS's regenerated default, as confirmed. \
             Properties that existed before the reset: {}. If existing rows had real \
             data, clean it up via {} — the reset alone does not do this.",
            if before.properties.is_empty() {
                "(none)".to_string()
            } else {
                before.properties.join(", ")
            },
            if kill_extent_available {
                "%KillExtent"
            } else {
                "your project's own data-reset approach (this storage type has no %KillExtent)"
            }
        ),
    })))
}

/// Inspect a `do_write` result and report whether the write succeeded (JSON `success:true`).
fn write_result_succeeded(result: &rmcp::model::CallToolResult) -> bool {
    result
        .content
        .first()
        .and_then(|c| c.as_text())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t.text).ok())
        .map(|v| v["success"] == serde_json::Value::Bool(true))
        .unwrap_or(false)
}

/// The compile-time gate on `content` as the document `name`: the gate's switch for the target
/// server, and the refusal when the switch is on and the text holds code that runs while it
/// compiles. Pure, so a caller can run it before it sends anything.
///
/// The storage-globals gate rides along: a class may not lay its storage over a code-storage or
/// blocklisted global. It is a fixed rule, so it runs with the compile-time switch off too.
fn compile_time_gate(
    name: &str,
    content: &str,
) -> Result<(crate::tools::target::CompileGate, Option<serde_json::Value>), rmcp::ErrorData> {
    let gate = crate::tools::target::compile_gate()?;
    let refusal = if gate.on {
        crate::policy::code_edit_gate::check_compile_time_code_mode(content, name)
    } else {
        None
    };
    let refusal = match refusal {
        Some(r) => Some(r),
        None => crate::tools::target::storage_globals_refusal(name, content)?,
    };
    Ok((gate, refusal))
}

#[allow(clippy::too_many_arguments)]
async fn do_write(
    iris: &IrisConnection,
    client: &reqwest::Client,
    name: &str,
    content: &str,
    namespace: &str,
    compile_after: bool,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    // Guard against an empty document name. A blank name PUTs to `/doc/` and IRIS
    // rejects it with a cryptic `ERROR #16006: Document '' name is invalid` (cat OTH).
    // This surfaces when a caller's tool-call serialization drops the arguments — turn
    // it into an actionable error instead of a raw HTTP 400.
    if name.trim().is_empty() {
        return err_json(
            "MISSING_PARAMS",
            "name (document) is required and was empty — the write was not attempted. \
             If a previous call lost its arguments, resend with name/content set explicitly.",
        );
    }
    // Compile-time code execution gate: generators, preprocessor directives, braced parameters,
    // projections; `.cls` (UDL or class XML), `.mac` and `.inc`. Fires on the FULL assembled
    // content, so multi-call assembly tricks are moot. A refusal is an error result. The switch is
    // the target server's (R4a D9); a put that ran with it off says so.
    let (gate, refusal) = compile_time_gate(name, content)?;
    if let Some(err) = refusal {
        return crate::tools::err_result(err);
    }

    // The compile runs what the stored `.inc` files it includes say to run, so those are read and
    // scanned before the upload, like a local file given to `iris_compile`. Without `compile`
    // nothing runs, and the includes are the compile's to check when it comes.
    if compile_after && gate.on {
        if let Some(err) = super::stored_check::check_http(
            iris,
            client,
            namespace,
            vec![super::stored_check::Seed::Content {
                doc: name.to_string(),
                content: content.to_string(),
            }],
        )
        .await
        {
            return crate::tools::err_result(err);
        }
    }

    // A class with an SQL storage map gets the map's safeguards (spec 172 FR-031): validated,
    // gated and compiled in a scratch copy before the PUT, read back after it, and put back if
    // its compile fails. Default storage keeps the path below unchanged (FR-032).
    // Judged as IRIS will store it: the lines, whatever their endings, in IRIS's own form.
    let stored_form =
        match super::storage_map::write::as_iris_stores(iris, client, namespace, content).await {
            Ok(text) => text,
            Err(answer) => return crate::tools::err_result(answer),
        };
    let map_guard = if name.to_ascii_lowercase().ends_with(".cls")
        && super::storage_map::write::content_has_sql_map(&stored_form)
    {
        match super::storage_map::write::doc_precheck(
            iris,
            client,
            name,
            &stored_form,
            namespace,
            compile_after,
        )
        .await
        {
            Ok(guard) => Some(guard),
            Err(answer) => return crate::tools::err_result(answer),
        }
    } else {
        None
    };

    // Write content verbatim, exactly as supplied — matching the Atelier REST
    // contract, and never stripping/second-guessing Storage (see `tools::storage_guard`).
    let lines: Vec<&str> = content.lines().collect();

    // I-4: use ?ignoreConflict=1 — IRIS accepts the write unconditionally, never returns 409.
    let url = iris.versioned_ns_url(
        namespace,
        &format!("/doc/{}?ignoreConflict=1", urlencoding::encode(name)),
    );

    let resp = client
        .put(&url)
        .basic_auth(&iris.username, Some(&iris.password))
        .json(&serde_json::json!({"enc": false, "content": lines}))
        .send()
        .await
        .map_err(|e| rmcp::ErrorData::internal_error(format!("HTTP error: {e}"), None))?;

    let put_status = resp.status();
    if !put_status.is_success() {
        let body_hint = crate::iris::http::text_or_default(resp).await;
        return http_err_json(put_status, body_hint.trim());
    }
    // Check body for Atelier-level errors (200 OK with status.errors or result.status).
    // IRIS 2026.2 can return HTTP 200 with empty status.errors and error text in result.status.
    let put_body: serde_json::Value = crate::iris::http::json_or_default(resp).await;
    if let Some(err_msg) = crate::iris::connection::check_atelier_put_errors(&put_body) {
        return err_json("UPLOAD_FAILED", &err_msg);
    }

    // What the read-back saw: the version this put wrote, the only one a restore may replace.
    let mut written = String::new();
    if let Some(guard) = &map_guard {
        match guard.read_back(iris, client, name, namespace).await {
            Ok(text) => written = text,
            Err(mut answer) => {
                // The PUT changed the class even though the read-back refused it: audited
                // (FR-030c), with whether the previous text went back.
                let class = name.strip_suffix(".cls").unwrap_or(name);
                let mut record = guard.write_record(class, &stored_form);
                record["outcome"] = answer["error_code"].clone();
                record["restored"] = answer["restored"].clone();
                answer["storage_map_write"] = record;
                return crate::tools::err_result(answer);
            }
        }
    }

    // Write open hint for VS Code auto-open
    crate::tools::write_open_hint(namespace, name);

    let open_uri = format!("isfs://{}/{}", namespace, name);

    if compile_after {
        // The put stored the class, so its `Extends` is readable in the dictionary now. A
        // superclass IRIS would compile with it is refused (FR-015a); the document stays written
        // and nothing is compiled.
        if gate.on {
            if let super::stored_check::Outcome::Refused(mut err) =
                super::superclass_check::check_http(
                    iris,
                    client,
                    namespace,
                    std::slice::from_ref(&name.to_string()),
                )
                .await
            {
                err["written"] = serde_json::Value::Bool(true);
                return crate::tools::err_result(err);
            }
        }
        let compile_url = iris.versioned_ns_url(namespace, "/action/compile?flags=cuk");
        let compile_resp = client
            .post(&compile_url)
            .basic_auth(&iris.username, Some(&iris.password))
            .json(&serde_json::json!([name]))
            .send()
            .await;

        let (compile_ok, compile_errors, compile_console) = match compile_resp {
            Err(e) => (false, vec![e.to_string()], vec![]),
            Ok(r) => {
                // Non-2xx (e.g. HTTP 400 on concurrent compile conflict) means compile did not run.
                let compile_status = r.status();
                if !compile_status.is_success() {
                    let hint = crate::iris::http::text_or_default(r).await;
                    let msg = format!(
                        "Compile request failed: HTTP {} {}",
                        compile_status,
                        hint.trim()
                    );
                    return err_json("COMPILE_FAILED", &msg);
                }
                let body: serde_json::Value = crate::iris::http::json_or_default(r).await;
                let console: Vec<String> = body["console"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();
                let mut errs: Vec<String> = vec![];
                if let Some(se) = body["status"]["errors"].as_array() {
                    for e in se {
                        if let Some(msg) = e["error"].as_str() {
                            errs.push(msg.to_string());
                        }
                    }
                }
                for line in &console {
                    if line.trim().starts_with("ERROR ") {
                        let msg = line.trim().to_string();
                        if errs.iter().all(|e| !e.contains(line.trim())) {
                            errs.push(msg);
                        }
                    }
                }
                (errs.is_empty(), errs, console)
            }
        };

        // Atelier parity: the compiler can rewrite content beyond what was submitted
        // (e.g. auto-mapping a new property into Storage) — re-fetch so the caller can
        // sync a local copy without a separate get, the same way an IDE would.
        let content = if compile_ok {
            fetch_doc_content(iris, client, name, namespace).await
        } else {
            None
        };

        let mut resp = serde_json::json!({
            "success": compile_ok,
            "name": name,
            "open_uri": open_uri,
            "compiled": compile_ok,
            "compile_errors": compile_errors,
            "compile_console": compile_console,
            "content": content,
        });
        if let Some(guard) = &map_guard {
            let class = name.strip_suffix(".cls").unwrap_or(name);
            let mut record = guard.write_record(class, &written);
            record["compiled"] = serde_json::Value::Bool(compile_ok);
            if compile_ok {
                guard.warn_if_changed(&mut resp);
            } else {
                // FR-031 with FR-017: IRIS's errors with a plain explanation, as a map edit gives.
                resp["explanations"] =
                    serde_json::json!(super::storage_map::explain::explanations(&compile_errors));
                let restored = guard.restore(iris, client, name, namespace, &written).await;
                record["restored"] = serde_json::Value::Bool(restored.is_ok());
                resp["storage_map"] = match restored {
                    Ok(()) => serde_json::json!({"restored": true}),
                    Err(e) => serde_json::json!({"restored": false, "restore_error": e}),
                };
            }
            resp["storage_map_write"] = record;
        }
        if compile_ok {
            super::add_source_hint(&mut resp, content.as_deref());
        } else {
            super::add_compile_hint(
                &mut resp,
                &[compile_errors.as_slice(), compile_console.as_slice()].concat(),
            );
        }
        gate.note_if_off(&mut resp);
        return ok_json(resp);
    }

    let mut resp = serde_json::json!({"success": true, "name": name, "open_uri": open_uri});
    if let Some(guard) = &map_guard {
        guard.warn_if_changed(&mut resp);
        let class = name.strip_suffix(".cls").unwrap_or(name);
        let mut record = guard.write_record(class, &written);
        record["compiled"] = serde_json::Value::Bool(false);
        resp["storage_map_write"] = record;
    }
    gate.note_if_off(&mut resp);
    ok_json(resp)
}

async fn handle_delete(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: IrisDocParams,
    ns: &str,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    // Batch delete
    if !p.names.is_empty() {
        let mut deleted = vec![];
        let mut errors = vec![];
        for name in &p.names {
            let url = iris.versioned_ns_url(ns, &format!("/doc/{}", urlencoding::encode(name)));
            match client
                .delete(&url)
                .basic_auth(&iris.username, Some(&iris.password))
                .send()
                .await
            {
                Ok(r) => {
                    // A 200 can carry a refusal (a locked document, or source control refusing in
                    // `OnBeforeDelete`), so the reply body decides, not the status.
                    let status = r.status();
                    let text = crate::iris::http::text_or_default(r).await;
                    match crate::iris::connection::delete_outcome(status, &text) {
                        crate::iris::connection::DeleteOutcome::Gone => deleted.push(name.clone()),
                        other => {
                            errors.push(serde_json::json!({"name": name, "error": other.why()}))
                        }
                    }
                }
                Err(e) => errors.push(serde_json::json!({"name": name, "error": e.to_string()})),
            }
        }
        return ok_json(
            serde_json::json!({"success": errors.is_empty(), "deleted": deleted, "errors": errors}),
        );
    }

    let name = match require_name(&p, "delete") {
        Ok(n) => n,
        Err(r) => return Ok(r),
    };
    let url = iris.versioned_ns_url(ns, &format!("/doc/{}", urlencoding::encode(&name)));
    let resp = client
        .delete(&url)
        .basic_auth(&iris.username, Some(&iris.password))
        .send()
        .await
        .map_err(|e| rmcp::ErrorData::internal_error(format!("HTTP error: {e}"), None))?;

    let del_status = resp.status();
    if del_status.as_u16() == 404 {
        return err_json("NOT_FOUND", &format!("Document not found: {name}"));
    }
    if !del_status.is_success() {
        let body_hint = crate::iris::http::text_or_default(resp).await;
        return http_err_json(del_status, body_hint.trim());
    }
    // Atelier answers 200 for a delete it refused: a locked document puts the reason in
    // `status.errors`, a source-control `OnBeforeDelete` refusal in `result.status`. Reporting
    // success for either is a false positive any caller would trust.
    let del_text = crate::iris::http::text_or_default(resp).await;
    if let crate::iris::connection::DeleteOutcome::Refused(msg) =
        crate::iris::connection::delete_outcome(del_status, &del_text)
    {
        return err_json("DELETE_FAILED", &msg);
    }
    ok_json(serde_json::json!({"success": true, "name": name}))
}

async fn handle_head(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: IrisDocParams,
    ns: &str,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    let name = match require_name(&p, "head") {
        Ok(n) => n,
        Err(r) => return Ok(r),
    };
    let url = iris.versioned_ns_url(ns, &format!("/doc/{}", urlencoding::encode(&name)));
    let resp = client
        .head(&url)
        .basic_auth(&iris.username, Some(&iris.password))
        .send()
        .await
        .map_err(|e| rmcp::ErrorData::internal_error(format!("HTTP error: {e}"), None))?;

    let exists = resp.status().is_success();
    let ts = resp
        .headers()
        .get("ETag")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    ok_json(serde_json::json!({"success": true, "name": name, "exists": exists, "timestamp": ts}))
}

// ── Phase 2: Foundational helpers ────────────────────────────────────────────

/// Clamp max_results to [1, 1000].
pub fn clamp_max_results(v: i64) -> i64 {
    v.clamp(1, 1000)
}

/// Validate a glob pattern for mode=list.
/// Rejects empty string, bare "*", "**", or patterns starting with "*" (no prefix).
pub fn validate_list_pattern(pattern: &str) -> Result<(), serde_json::Value> {
    if pattern.is_empty() || pattern == "*" || pattern == "**" || pattern.starts_with('*') {
        return Err(serde_json::json!({
            "success": false,
            "error_code": "MISSING_PARAMS",
            "error": "pattern must have a non-wildcard prefix (e.g. 'User.*', 'MyApp.*.cls')"
        }));
    }
    Ok(())
}

/// Slice a line array by 1-based start/end range.
/// Returns (sliced_lines, actual_start, actual_end, was_clamped).
pub fn slice_lines(lines: &[String], start: i64, end: i64) -> (Vec<String>, i64, i64, bool) {
    let len = lines.len() as i64;
    if len == 0 || start > len {
        return (vec![], start, start, true);
    }
    let actual_start = start.max(1);
    let actual_end_raw = end;
    let actual_end = actual_end_raw.min(len);
    let clamped = actual_end < actual_end_raw;
    let s = (actual_start - 1) as usize;
    let e = actual_end as usize;
    (lines[s..e].to_vec(), actual_start, actual_end, clamped)
}

/// Splice `block` into `lines` *before* 1-based `at` (content-insert semantics).
/// `at` is clamped to [1, len+1]; `at = len+1` (or beyond) appends. Returns the
/// new line vector plus the actual (clamped) insertion point.
pub fn apply_insert(lines: &[String], at: i64, block: &[String]) -> (Vec<String>, i64) {
    let len = lines.len() as i64;
    let actual_at = at.clamp(1, len + 1);
    let idx = (actual_at - 1) as usize;
    let mut out = Vec::with_capacity(lines.len() + block.len());
    out.extend_from_slice(&lines[..idx]);
    out.extend_from_slice(block);
    out.extend_from_slice(&lines[idx..]);
    (out, actual_at)
}

/// Remove the 1-based inclusive line range [start, end] from `lines`.
/// Returns (new_lines, removed_count, actual_start, actual_end).
/// Out-of-range bounds are clamped; a start past EOF removes nothing.
pub fn apply_delete_lines(lines: &[String], start: i64, end: i64) -> (Vec<String>, i64, i64, i64) {
    let len = lines.len() as i64;
    if len == 0 || start > len {
        return (lines.to_vec(), 0, start.max(1), start.max(1));
    }
    let actual_start = start.max(1);
    let actual_end = end.min(len);
    if actual_end < actual_start {
        return (lines.to_vec(), 0, actual_start, actual_end);
    }
    let s = (actual_start - 1) as usize;
    let e = actual_end as usize;
    let mut out = Vec::with_capacity(lines.len());
    out.extend_from_slice(&lines[..s]);
    out.extend_from_slice(&lines[e..]);
    let removed = actual_end - actual_start + 1;
    (out, removed, actual_start, actual_end)
}

/// Number of unchanged context lines shown around a change in the rendered diff.
const DIFF_CONTEXT: usize = 3;

/// Build a git-style unified diff for a single contiguous edit, ready to drop into a
/// ```diff fenced block. `before`/`after` are the full line vectors; the changed region is
/// `before[del_start..del_start+del_len]` replaced by `add` (0-based `del_start`). Because
/// surgical edits (insert/delete_lines) only ever touch one contiguous span, we can emit an
/// exact hunk without running a diff algorithm — the caller already knows what changed.
///
/// Returns the diff body (no ```diff fence — the display layer adds that): a single
/// `@@ -l,s +l,s @@` hunk header, then ` ` context / `-` removed / `+` added lines.
///
/// Context lines (leading and trailing) are identical on both sides of the change, so they
/// are taken from `before`; only `before`, the removed span, and `add` are needed.
fn unified_diff(before: &[String], del_start: usize, del_len: usize, add: &[String]) -> String {
    let ctx_start = del_start.saturating_sub(DIFF_CONTEXT);
    // Leading context precedes the change on both sides identically.
    let lead = &before[ctx_start..del_start];
    // Trailing context follows the change; take it from `before` after the removed span.
    let after_change = del_start + del_len;
    let trail_end = (after_change + DIFF_CONTEXT).min(before.len());
    let trail = &before[after_change..trail_end];

    // 1-based hunk line numbers and spans (old side / new side).
    let old_start = ctx_start + 1;
    let old_count = lead.len() + del_len + trail.len();
    let new_start = old_start; // context before the change is identical, so same first line
    let new_count = lead.len() + add.len() + trail.len();

    let mut out = String::new();
    out.push_str(&format!(
        "@@ -{},{} +{},{} @@\n",
        old_start, old_count, new_start, new_count
    ));
    for l in lead {
        out.push_str(&format!(" {l}\n"));
    }
    for l in &before[del_start..after_change] {
        out.push_str(&format!("-{l}\n"));
    }
    for l in add {
        out.push_str(&format!("+{l}\n"));
    }
    for l in trail {
        out.push_str(&format!(" {l}\n"));
    }
    // Drop the trailing newline so the fenced block has no blank last line.
    if out.ends_with('\n') {
        out.pop();
    }
    out
}

/// Compare `expected` (multi-line) against `actual` lines, ignoring trailing
/// whitespace on each line and a single trailing blank line on either side.
/// Returns None if they match, or Some((line_offset, expected_line, actual_line))
/// for the first divergence — a 0-based offset into the compared block.
pub fn diff_expected(expected: &str, actual: &[String]) -> Option<(usize, String, String)> {
    let exp: Vec<&str> = expected.lines().collect();
    // Trim one trailing empty line that often sneaks in from JSON string literals.
    let exp_len = if exp.last() == Some(&"") {
        exp.len() - 1
    } else {
        exp.len()
    };
    for i in 0..exp_len.max(actual.len()) {
        let e = exp.get(i).map(|s| s.trim_end()).unwrap_or("");
        let a = actual.get(i).map(|s| s.trim_end()).unwrap_or("");
        if e != a {
            return Some((i, e.to_string(), a.to_string()));
        }
    }
    None
}

/// Build a STALE_CONTENT error result describing the first divergence.
fn stale_content_err(
    diff: (usize, String, String),
    block_start: i64,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    let (off, expected, actual) = diff;
    let line_no = block_start + off as i64;
    crate::tools::err_result(serde_json::json!({
        "success": false,
        "error_code": "STALE_CONTENT",
        "error": format!(
            "Line {line_no} does not match `expected` — the document changed since you \
             last read it. Re-fetch with mode=get or mode=fragment and retry with current \
             line numbers."
        ),
        "line": line_no,
        "expected_line": expected,
        "actual_line": actual,
    }))
}

/// Fetch a document's source as a line vector. Returns Ok(None) on 404.
pub(crate) async fn fetch_doc_lines(
    iris: &IrisConnection,
    client: &reqwest::Client,
    name: &str,
    namespace: &str,
) -> Result<Option<Vec<String>>, rmcp::model::CallToolResult> {
    let url = iris.versioned_ns_url(namespace, &format!("/doc/{}", urlencoding::encode(name)));
    let resp = match client
        .get(&url)
        .basic_auth(&iris.username, Some(&iris.password))
        .send()
        .await
    {
        Ok(r) => r,
        Err(e) => return Err(err_json("IRIS_UNREACHABLE", &format!("HTTP error: {e}")).unwrap()),
    };
    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(None);
    }
    if !status.is_success() {
        let body_hint = crate::iris::http::text_or_default(resp).await;
        return Err(http_err_json(status, body_hint.trim()).unwrap());
    }
    let body: serde_json::Value = crate::iris::http::json_or_default(resp).await;
    let lines: Vec<String> = body["result"]["content"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    Ok(Some(lines))
}

// ── Surgical edits: mode=insert / mode=delete_lines ──────────────────────────

#[allow(clippy::too_many_arguments)]
async fn handle_insert(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: IrisDocParams,
    ns: &str,
    elicitation_store: &crate::elicitation::ElicitationStore,
    checkout_cache: &crate::elicitation::CheckoutCache,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    let name = p.name.as_deref().unwrap_or("");
    if name.is_empty() {
        return err_json("MISSING_PARAMS", "name is required for mode=insert");
    }
    let block_src = match p.content.as_deref() {
        Some(c) => c,
        None => return err_json("MISSING_PARAMS", "content is required for mode=insert"),
    };

    // A positional insert (explicit `line`) requires `expected` — the line it lands
    // before — so we never splice into a document that shifted under us. Appending
    // (no `line`) is non-destructive and needs no anchor.
    if p.line.is_some() && p.expected.is_none() {
        return err_json(
            "MISSING_PARAMS",
            "expected is required for a positional insert (when `line` is set): pass the line \
             currently at that position. Omit `line` to append at end of file.",
        );
    }

    let existing = match fetch_doc_lines(iris, client, name, ns).await {
        Ok(Some(lines)) => lines,
        Ok(None) => return err_json("NOT_FOUND", &format!("Document not found: {name}")),
        Err(resp) => return Ok(resp),
    };

    // Default insertion point: append at end of file.
    let at = p.line.unwrap_or(existing.len() as i64 + 1);
    if at < 1 {
        return err_json("INVALID_PARAMS", "line must be >= 1");
    }

    // Stale-edit guard: the line currently at `at` must match `expected`.
    if let Some(exp) = p.expected.as_deref() {
        let target = existing
            .get((at - 1) as usize)
            .cloned()
            .into_iter()
            .collect::<Vec<_>>();
        if let Some(diff) = diff_expected(exp, &target) {
            return stale_content_err(diff, at);
        }
    }

    let block: Vec<String> = block_src.lines().map(|s| s.to_string()).collect();
    let (new_lines, actual_at) = apply_insert(&existing, at, &block);
    let new_content = new_lines.join("\n");
    // Build the diff before the write, while we still hold before/after in memory (no extra
    // IRIS round-trip). An insert removes nothing at (actual_at - 1) and adds `block` there.
    let diff = unified_diff(&existing, (actual_at - 1) as usize, 0, &block);

    let result = write_with_scm(
        iris,
        client,
        name,
        &new_content,
        ns,
        p.compile,
        p.allow_storage_regeneration,
        elicitation_store,
        checkout_cache,
    )
    .await?;
    Ok(finalize_edit(
        iris,
        client,
        name,
        ns,
        result,
        serde_json::json!({
            "edit": "insert",
            "inserted_at": actual_at,
            "lines_added": block.len(),
            "diff": diff,
        }),
    )
    .await)
}

async fn handle_delete_lines(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: IrisDocParams,
    ns: &str,
    elicitation_store: &crate::elicitation::ElicitationStore,
    checkout_cache: &crate::elicitation::CheckoutCache,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    let name = p.name.as_deref().unwrap_or("");
    if name.is_empty() {
        return err_json("MISSING_PARAMS", "name is required for mode=delete_lines");
    }
    let start = match p.start {
        Some(v) => v,
        None => return err_json("MISSING_PARAMS", "start is required for mode=delete_lines"),
    };
    let end = match p.end {
        Some(v) => v,
        None => return err_json("MISSING_PARAMS", "end is required for mode=delete_lines"),
    };
    if start < 1 {
        return err_json("INVALID_PARAMS", "start must be >= 1");
    }
    if end < start {
        return err_json(
            "INVALID_PARAMS",
            &format!("start ({start}) must be <= end ({end})"),
        );
    }
    // Deleting lines is destructive — `expected` (the block being removed) is
    // mandatory so a stale line range can't silently delete the wrong code.
    let expected = match p.expected.as_deref() {
        Some(e) => e,
        None => {
            return err_json(
                "MISSING_PARAMS",
                "expected is required for mode=delete_lines: pass the exact text currently \
                 occupying lines start..end (re-fetch with mode=get/fragment if unsure).",
            )
        }
    };

    let existing = match fetch_doc_lines(iris, client, name, ns).await {
        Ok(Some(lines)) => lines,
        Ok(None) => return err_json("NOT_FOUND", &format!("Document not found: {name}")),
        Err(resp) => return Ok(resp),
    };

    if start > existing.len() as i64 {
        return err_json(
            "INVALID_PARAMS",
            &format!(
                "range {start}-{end} is outside the document (has {} lines)",
                existing.len()
            ),
        );
    }

    // Stale-edit guard: the block at start..end must match `expected` before we cut it.
    let target = slice_lines(&existing, start, end).0;
    if let Some(diff) = diff_expected(expected, &target) {
        return stale_content_err(diff, start);
    }

    let (new_lines, removed, actual_start, actual_end) = apply_delete_lines(&existing, start, end);
    if removed == 0 {
        return err_json(
            "INVALID_PARAMS",
            &format!(
                "range {start}-{end} is outside the document (has {} lines)",
                existing.len()
            ),
        );
    }
    let new_content = new_lines.join("\n");
    // Build the diff before the write, while we still hold before/after in memory (no extra
    // IRIS round-trip). delete_lines removes [actual_start, actual_end] and adds nothing.
    let diff = unified_diff(
        &existing,
        (actual_start - 1) as usize,
        removed as usize,
        &[],
    );

    let result = write_with_scm(
        iris,
        client,
        name,
        &new_content,
        ns,
        p.compile,
        p.allow_storage_regeneration,
        elicitation_store,
        checkout_cache,
    )
    .await?;
    Ok(finalize_edit(
        iris,
        client,
        name,
        ns,
        result,
        serde_json::json!({
            "edit": "delete_lines",
            "deleted_start": actual_start,
            "deleted_end": actual_end,
            "lines_removed": removed,
            "diff": diff,
        }),
    )
    .await)
}

/// Finalize a surgical edit: merge edit metadata, then re-fetch the stored document
/// so the response carries the *authoritative* post-write content and line count.
/// This is what lets a caller chain edits without a separate get — critical for .cls,
/// where IRIS renumbers lines on save (UDL normalization). If the write itself failed
/// (success:false, e.g. elicitation), we return it untouched without re-fetching.
async fn finalize_edit(
    iris: &IrisConnection,
    client: &reqwest::Client,
    name: &str,
    namespace: &str,
    result: rmcp::model::CallToolResult,
    extra: serde_json::Value,
) -> rmcp::model::CallToolResult {
    // Only re-fetch on a successful write.
    let succeeded = result
        .content
        .first()
        .and_then(|c| c.as_text())
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t.text).ok())
        .map(|v| v["success"] == serde_json::Value::Bool(true))
        .unwrap_or(false);

    let mut extra = extra;
    if succeeded {
        if let Ok(Some(lines)) = fetch_doc_lines(iris, client, name, namespace).await {
            if let Some(obj) = extra.as_object_mut() {
                obj.insert("total_lines".to_string(), serde_json::json!(lines.len()));
                obj.insert("content".to_string(), serde_json::json!(lines.join("\n")));
            }
        }
    }
    annotate_edit(result, extra)
}

/// Merge extra edit-metadata fields into an existing ok_json CallToolResult.
/// Falls back to returning the original result untouched if anything is unexpected.
fn annotate_edit(
    result: rmcp::model::CallToolResult,
    extra: serde_json::Value,
) -> rmcp::model::CallToolResult {
    let text = match result.content.first().and_then(|c| c.as_text()) {
        Some(t) => t.text.clone(),
        None => return result,
    };
    let mut v: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => return result,
    };
    if let (Some(obj), Some(extra_obj)) = (v.as_object_mut(), extra.as_object()) {
        for (k, val) in extra_obj {
            obj.insert(k.clone(), val.clone());
        }
    }
    rmcp::model::CallToolResult::structured(v)
}

// ── Phase 3: mode=fragment ────────────────────────────────────────────────────

async fn handle_fragment(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: IrisDocParams,
    ns: &str,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    let name = match require_name(&p, "fragment") {
        Ok(n) => n,
        Err(r) => return Ok(r),
    };
    let start = match p.start {
        Some(v) => v.max(1),
        None => return err_json("MISSING_PARAMS", "start is required for mode=fragment"),
    };
    let end = match p.end {
        Some(v) => v,
        None => return err_json("MISSING_PARAMS", "end is required for mode=fragment"),
    };
    if end < start {
        return err_json(
            "INVALID_PARAMS",
            &format!("start ({start}) must be <= end ({end})"),
        );
    }

    let url = iris.versioned_ns_url(ns, &format!("/doc/{}", urlencoding::encode(&name)));
    let resp = client
        .get(&url)
        .basic_auth(&iris.username, Some(&iris.password))
        .send()
        .await
        .map_err(|e| rmcp::ErrorData::internal_error(format!("HTTP error: {e}"), None))?;

    let status = resp.status();
    if status.as_u16() == 404 {
        return err_json("NOT_FOUND", &format!("Document not found: {name}"));
    }
    if !status.is_success() {
        let body_hint = crate::iris::http::text_or_default(resp).await;
        return http_err_json(status, body_hint.trim());
    }

    let body: serde_json::Value = crate::iris::http::json_or_default(resp).await;
    let all_lines: Vec<String> = body["result"]["content"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let total_lines = all_lines.len() as i64;
    let (sliced, actual_start, actual_end, clamped) = slice_lines(&all_lines, start, end);
    ok_json(serde_json::json!({
        "success": true,
        "name": name,
        "lines": sliced,
        "start": actual_start,
        "end": actual_end,
        "clamped": clamped,
        "total_lines": total_lines,
    }))
}

// ── Phase 4: mode=compiled ────────────────────────────────────────────────────

/// Derive the IRIS routine name from a document name.
/// .cls → strip extension, append ".1"
/// .mac → strip extension
/// .int → use as-is (strip extension)
/// .inc → None (no INT form)
fn derive_routine_name(name: &str) -> Option<String> {
    let lower = name.to_lowercase();
    if lower.ends_with(".inc") {
        return None; // include files have no INT form
    }
    if lower.ends_with(".cls") {
        let base = &name[..name.len() - 4];
        return Some(format!("{base}.1"));
    }
    if lower.ends_with(".mac") {
        return Some(name[..name.len() - 4].to_string());
    }
    if lower.ends_with(".int") {
        return Some(name[..name.len() - 4].to_string());
    }
    // Unknown extension — try stripping it
    if let Some(dot) = name.rfind('.') {
        Some(name[..dot].to_string())
    } else {
        Some(name.to_string())
    }
}

async fn handle_compiled(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: IrisDocParams,
    ns: &str,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    let name = match require_name(&p, "compiled") {
        Ok(n) => n,
        Err(r) => return Ok(r),
    };
    let lower = name.to_lowercase();

    // .INC files have no INT form
    if lower.ends_with(".inc") {
        return err_json(
            "NOT_COMPILED",
            "Include files (.INC) do not compile to INT form",
        );
    }

    // Validate compiled_type
    if let Some(ref ct) = p.compiled_type {
        if ct.to_uppercase() != "INT" {
            // OBJ is not yet implemented; any other value is invalid
            return err_json(
                "INVALID_PARAMS",
                &format!("compiled_type '{ct}' not supported; only 'INT' is supported in v1"),
            );
        }
    }

    if let Err(e) = crate::objectscript::validate_routine_name(&name) {
        return crate::tools::err_result(e);
    }
    let routine = match derive_routine_name(&name) {
        Some(r) => r,
        None => {
            return err_json(
                "NOT_COMPILED",
                "Cannot determine routine name for this document type",
            )
        }
    };

    let routine_e = crate::objectscript::os_str_expr(&format!("{routine}.INT"));
    let code = format!(
        " Set rtn = ##class(%Library.Routine).%OpenId({routine_e})\n If rtn = \"\" {{ Write \"NOT_COMPILED\",$C(10)  Quit }}\n Do rtn.Rewind()\n While 'rtn.AtEnd {{ Write rtn.ReadLine(),$C(10) }}\n Write \"DONE\",$C(10)"
    );

    let output = match iris.execute_via_generator(&code, ns, client).await {
        Ok(s) => s,
        Err(e) => return err_json("IRIS_EXECUTE_ERROR", &e.to_string()),
    };

    let first_line = output.lines().next().unwrap_or("").trim();
    if first_line == "NOT_COMPILED" {
        return err_json(
            "NOT_COMPILED",
            &format!("No compiled INT form found for '{name}'"),
        );
    }

    // Collect lines until DONE sentinel
    let mut content_lines: Vec<&str> = Vec::new();
    for line in output.lines() {
        if line.trim() == "DONE" {
            break;
        }
        content_lines.push(line);
    }
    let content = content_lines.join("\n");
    let total_lines = content_lines.len() as i64;

    ok_json(serde_json::json!({
        "success": true,
        "name": name,
        "routine": routine,
        "category": "INT",
        "content": content,
        "total_lines": total_lines,
    }))
}

// ── Phase 5: mode=list ────────────────────────────────────────────────────────

/// Convert a glob pattern to a regex string.
/// * → .*, ? → ., dots escaped.
fn glob_to_regex(pattern: &str) -> String {
    let mut re = String::from("(?i)^");
    for ch in pattern.chars() {
        match ch {
            '*' => re.push_str(".*"),
            '?' => re.push('.'),
            '.' => re.push_str("\\."),
            c => re.push(c),
        }
    }
    re.push('$');
    re
}

/// The Atelier `/docnames/` route for a document type. Routines live under `RTN/`: the bare
/// `/docnames/MAC`, `/INT` and `/INC` answer HTTP 400. `ALL` is `*`.
pub fn docnames_route(doc_type: &str) -> String {
    match doc_type.to_uppercase().as_str() {
        "ALL" => "*".to_string(),
        t @ ("MAC" | "INT" | "INC") => format!("RTN/{t}"),
        t => t.to_string(),
    }
}

/// The routes `iris_doc mode=list` reads for a category; `ALL` is the four it can list.
pub fn list_routes(category: &str) -> Vec<String> {
    match category.to_uppercase().as_str() {
        "ALL" => ["CLS", "MAC", "INT", "INC"]
            .iter()
            .map(|c| docnames_route(c))
            .collect(),
        c => vec![docnames_route(c)],
    }
}

/// iad's own scratch package: executor and telemetry classes, plus test fixtures.
pub fn is_scratch_doc(name: &str) -> bool {
    name.starts_with("IrisDevTmp.")
}

/// Whether `iris_doc mode=list` drops scratch documents: yes unless asked for, and a pattern that
/// names the package asks for it.
pub fn list_hides_scratch(pattern: &str, include_scratch: Option<bool>) -> bool {
    match include_scratch {
        Some(include) => !include,
        None => !pattern.starts_with("IrisDevTmp"),
    }
}

/// The category to show for a document. Atelier reports every routine as `RTN`, which does
/// not match the MAC/INT/INC a caller filtered by, so routines report their type instead.
pub fn doc_category(name: &str, cat: &str) -> String {
    if cat.eq_ignore_ascii_case("RTN") {
        if let Some((_, ext)) = name.rsplit_once('.') {
            return ext.to_uppercase();
        }
    }
    cat.to_string()
}

/// Joins per-route results. A failed route becomes a warning naming it, so one route's error
/// no longer throws away what the others returned.
pub fn merge_docnames(
    results: Vec<(&str, Result<Vec<serde_json::Value>, String>)>,
) -> (Vec<serde_json::Value>, Vec<String>) {
    let mut docs = Vec::new();
    let mut warnings = Vec::new();
    for (label, result) in results {
        match result {
            Ok(d) => docs.extend(d),
            Err(e) => warnings.push(format!("{label} documents not listed: {e}")),
        }
    }
    (docs, warnings)
}

async fn fetch_docnames_for_cat(
    iris: &IrisConnection,
    client: &reqwest::Client,
    namespace: &str,
    cat: &str,
) -> Result<Vec<serde_json::Value>, String> {
    let url = iris.versioned_ns_url(namespace, &format!("/docnames/{cat}"));
    let resp = client
        .get(&url)
        .basic_auth(&iris.username, Some(&iris.password))
        .send()
        .await
        .map_err(|e| format!("HTTP error: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let body: serde_json::Value = crate::iris::http::json_or_default(resp).await;
    let docs = body["result"]["content"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    Ok(docs)
}

async fn handle_list(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: IrisDocParams,
    ns: &str,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    let pattern = match p.pattern.as_deref() {
        Some(pat) => pat,
        None => return err_json("MISSING_PARAMS", "pattern is required for mode=list"),
    };

    if let Err(e) = validate_list_pattern(pattern) {
        return crate::tools::err_result(e);
    }

    let category = p.category.as_deref().unwrap_or("ALL").to_uppercase();
    let allowed = ["CLS", "MAC", "INT", "INC", "ALL"];
    if !allowed.contains(&category.as_str()) {
        return err_json(
            "INVALID_PARAMS",
            &format!("category '{category}' not valid; use CLS, MAC, INT, INC, or ALL"),
        );
    }

    let max_results = clamp_max_results(p.max_results.unwrap_or(200));

    let cats = list_routes(&category);
    let hide_scratch = list_hides_scratch(pattern, p.include_scratch);

    let re_str = glob_to_regex(pattern);
    let re = match regex::Regex::new(&re_str) {
        Ok(r) => r,
        Err(e) => {
            return err_json(
                "INVALID_PARAMS",
                &format!("invalid pattern '{pattern}': {e}"),
            )
        }
    };

    let mut results = Vec::with_capacity(cats.len());
    for cat in &cats {
        results.push((
            cat.as_str(),
            fetch_docnames_for_cat(iris, client, ns, cat).await,
        ));
    }
    let (all_docs, warnings) = merge_docnames(results);
    if warnings.len() == cats.len() {
        return err_json("SERVER_ERROR", &warnings.join("; "));
    }

    // Filter by pattern
    let mut matched: Vec<serde_json::Value> = all_docs
        .into_iter()
        .filter(|doc| {
            doc["name"]
                .as_str()
                .map(|n| re.is_match(n) && !(hide_scratch && is_scratch_doc(n)))
                .unwrap_or(false)
        })
        .map(|doc| {
            serde_json::json!({
                "name": doc["name"],
                "category": doc_category(
                    doc["name"].as_str().unwrap_or(""),
                    doc["cat"].as_str().unwrap_or(""),
                ),
                "ts": doc["ts"],
            })
        })
        .collect();

    let total = matched.len();
    let truncated = total > max_results as usize;
    matched.truncate(max_results as usize);
    let count = matched.len() as i64;

    let mut out = serde_json::json!({
        "success": true,
        "documents": matched,
        "count": count,
        "truncated": truncated,
        "namespace": ns,
    });
    if !warnings.is_empty() {
        out["warnings"] = serde_json::json!(warnings);
    }
    ok_json(out)
}

// ── 053: iris_execute_method handler ─────────────────────────────────────────

pub async fn handle_iris_execute_method(
    iris: &IrisConnection,
    client: &reqwest::Client,
    p: &crate::tools::IrisExecuteMethodParams,
) -> Result<rmcp::model::CallToolResult, rmcp::ErrorData> {
    let class = &p.class;
    let method = &p.method;

    // Injection guard: reject class/method containing { } or ;
    for ch in ['{', '}', ';'] {
        if class.contains(ch) || method.contains(ch) {
            return err_json(
                "INVALID_PARAMS",
                "class and method names must not contain '{', '}', or ';'",
            );
        }
    }

    // The denylist above caught three characters; `X).Delete("Y") Set z=##class(X` has none of
    // them and named a second call. Both are spliced bare, so both must be names (137).
    if let Err(e) = crate::objectscript::validate_class_name(class) {
        return crate::tools::err_result(e);
    }
    if let Err(e) = crate::objectscript::validate_method_name(method) {
        return crate::tools::err_result(e);
    }

    // Arguments are values: os_str_expr also keeps a newline from ending the line of code.
    let args_csv: String = p
        .args
        .iter()
        .map(|a| crate::objectscript::os_str_expr(a))
        .collect::<Vec<_>>()
        .join(",");

    let call_expr = if args_csv.is_empty() {
        format!("##class({class}).{method}()")
    } else {
        format!("##class({class}).{method}({args_csv})")
    };

    let code = execute_method_code(&call_expr);

    let namespace = crate::tools::resolve_namespace(p.namespace.as_deref(), &iris.namespace);
    let output = match iris.execute_via_generator(&code, namespace, client).await {
        Ok(s) => s,
        Err(e) => {
            let msg = e.to_string();
            return err_json("IRIS_EXECUTE_ERROR", &msg);
        }
    };

    // Check for generator-level errors (Catch block writes "ERROR: ...")
    let trimmed = output.trim();
    if let Some(stripped) = crate::iris::connection::generator_error_message(trimmed) {
        let mut v = serde_json::json!({
            "success": false,
            "error_code": "IRIS_EXECUTE_ERROR",
            "error": stripped.trim(),
        });
        if let Some(h) = crate::tools::error_hints::execute_method_hint(class, method, stripped) {
            h.apply(&mut v);
        }
        return super::err_result(v);
    }

    match method_output(&output) {
        Ok(return_value) => {
            let mut v = serde_json::json!({
                "success": true,
                "return_value": return_value,
            });
            if let Some(h) =
                crate::tools::error_hints::execute_method_hint(class, method, &return_value)
            {
                h.apply(&mut v);
            }
            ok_json(v)
        }
        Err(text) => err_json(
            "METHOD_RETURNED_ERROR",
            &format!("{class}.{method} returned an error %Status: {text}"),
        ),
    }
}

const STATUS_ERROR_MARKER: &str = "IAD_STATUS_ERROR:";

/// The generator code for one `iris_execute_method` call (132 B2).
///
/// An error %Status is `"0 "` followed by a `$List`; written as it is, it reached the agent as
/// raw bytes. The code writes its `GetErrorText` behind a marker instead. No braces: the docker
/// exec path runs this in a terminal a line at a time.
pub fn execute_method_code(call_expr: &str) -> String {
    format!(
        " Set result = {call_expr}\n \
         Set tIsErr = ($Extract(result,1,2)=\"0 \")&&$ListValid($Extract(result,3,*))\n \
         // splice-ok: a constant of this module
         Write:tIsErr \"{STATUS_ERROR_MARKER}\",$System.Status.GetErrorText(result),$C(10)\n \
         Write:'tIsErr result,$C(10)"
    )
}

/// The return value, or the decoded text of a returned error %Status (132 B2).
pub fn method_output(output: &str) -> Result<String, String> {
    match output.strip_prefix(STATUS_ERROR_MARKER) {
        Some(text) => Err(text.trim().to_string()),
        // First line only — the method may write side-effects on subsequent lines
        None => Ok(output.lines().next().unwrap_or("").to_string()),
    }
}

/// Strip `Storage Name { ... }` blocks from ObjectScript class content.
/// Returns (content_without_storage, storage_was_present).
/// IRIS 2025.1 UDL parser fails on explicit Storage XML blocks (#5559);
/// omitting them lets IRIS auto-generate correct storage on first compile.
pub fn strip_storage_blocks(content: &str) -> (String, bool) {
    let mut result = Vec::new();
    let mut in_storage = false;
    let mut brace_depth: i32 = 0;
    let mut found = false;

    for line in content.lines() {
        let trimmed = line.trim();

        if !in_storage {
            // Detect start of Storage block: "Storage Name" or "Storage Name {"
            let is_storage_start = {
                let mut parts = trimmed.split_whitespace();
                parts.next() == Some("Storage") && parts.next().is_some()
            };
            if is_storage_start {
                in_storage = true;
                found = true;
                // Count any opening braces on this line
                let opens = line.chars().filter(|&c| c == '{').count() as i32;
                let closes = line.chars().filter(|&c| c == '}').count() as i32;
                brace_depth += opens - closes;
                // Only exit immediately if this line contained a { and it balanced
                // (single-line storage like "Storage Default {}"). If brace_depth==0
                // because no { appeared yet, the { is on the next line — stay in_storage.
                if opens > 0 && brace_depth <= 0 {
                    in_storage = false;
                    brace_depth = 0;
                }
                continue; // skip this line
            }
            result.push(line);
        } else {
            // Inside storage block — track brace depth
            brace_depth += line.chars().filter(|&c| c == '{').count() as i32;
            brace_depth -= line.chars().filter(|&c| c == '}').count() as i32;
            if brace_depth <= 0 {
                in_storage = false;
                brace_depth = 0;
                // Don't add this closing-brace line to result
            }
            // Skip all lines inside storage block
        }
    }

    if found {
        // Remove trailing blank lines that were before the storage block
        while result
            .last()
            .map(|l: &&str| l.trim().is_empty())
            .unwrap_or(false)
        {
            result.pop();
        }
        (result.join("\n") + "\n", true)
    } else {
        (content.to_string(), false)
    }
}

pub(crate) fn doc_content_to_string(body: &serde_json::Value) -> String {
    // Atelier GET /doc/<name> returns result.content as a flat array of line strings.
    body["result"]["content"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str())
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

/// The pre-write probe. It writes one record (see `scm::SCM_RECORD`): kind `none` when there is no
/// source control, `hold` when this session already holds the checkout, otherwise the `action`
/// record of `UserAction(%CheckOut)`.
///
/// `SourceControlCreate` gets `$USERNAME` and an empty password (FR-020), so the connection
/// account's password is not in the class source this snippet is stored as.
#[doc(hidden)]
pub fn scm_checkout_probe_code(name: &str) -> String {
    let n_lit = crate::objectscript::os_lit_inner(name);
    let create = crate::tools::scm::SCM_CREATE_CALL;
    let none = probe_record_literal("none");
    let hold = probe_record_literal("hold");
    let unavailable = probe_record_literal("unavailable");
    let action = crate::tools::scm::user_action_record_code("%CheckOut", &n_lit);
    let write = crate::tools::scm::WRITE_RECORD;
    format!(
        "set scmClass=##class(%Studio.SourceControl.Interface).SourceControlClassGet() if scmClass=\"\" {{ write {none} }} else {{ {create} set obj=$get(%SourceControl) if '$IsObject(obj) {{ write {unavailable} }} else {{ set hasUndoCheckout=0 try {{ set rset=##class(%ResultSet).%New(\"%Studio.SourceControl.Interface:MenuItems\") set sc=rset.Execute(\"%SourceMenu\",\"{n_lit}\",\"\") while rset.Next() {{ if rset.GetData(2)&&(rset.GetData(1)=\"%UndoCheckout\") {{ set hasUndoCheckout=1 }} }} }} catch {{}} if hasUndoCheckout {{ write {hold} }} else {{ {action}{write} }} }} }}"
    )
}

/// An ObjectScript string literal holding a one-field record of `kind`.
fn probe_record_literal(kind: &str) -> String {
    format!(
        "\"{}{{\"\"kind\"\":\"\"{kind}\"\"}}\"",
        crate::tools::scm::SCM_RECORD
    )
}

/// What the pre-write probe found.
#[derive(Debug)]
pub enum ProbeAnswer {
    /// No source-control class is set for the namespace, so there is no checkout to satisfy.
    NoSourceControl,
    /// The menu offers `%UndoCheckout`: this session already holds the checkout.
    WeHoldIt,
    /// `UserAction` for `%CheckOut` answered with a documented code.
    Action(crate::tools::scm::ActionAnswer),
}

/// Read the probe's output. `Err` carries the refusal for a reply that is none of the three
/// answers: the old bare `NO_SCM` and `PROCEED|` words and a `code|message` line are not read, and
/// nothing unreadable becomes "proceed".
pub fn probe_outcome(out: &str) -> Result<ProbeAnswer, crate::tools::scm::Refusal> {
    let rec = crate::tools::scm::record_or_refusal(out)?;
    match rec.kind.as_str() {
        "none" => Ok(ProbeAnswer::NoSourceControl),
        "hold" => Ok(ProbeAnswer::WeHoldIt),
        // A class is set but `SourceControlCreate` made no object: not the same as no class.
        "unavailable" => Err((
            "SCM_UNAVAILABLE",
            "A source-control class is set for this namespace but its session could not be \
             started, so the write was refused rather than made without a checkout."
                .to_string(),
        )),
        _ => crate::tools::scm::answer_from_record(&rec).map(ProbeAnswer::Action),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_doc_content_to_string_flat_array() {
        let body = serde_json::json!({
            "result": {
                "content": ["Class Foo", "{", "}", ""]
            }
        });
        let s = doc_content_to_string(&body);
        assert!(s.contains("Class Foo"));
        assert!(s.contains("{"));
    }

    #[test]
    fn test_doc_content_to_string_empty_array() {
        let body = serde_json::json!({"result": {"content": []}});
        let s = doc_content_to_string(&body);
        assert_eq!(s, "");
    }

    #[test]
    fn test_doc_content_to_string_missing_result() {
        let body = serde_json::json!({});
        let s = doc_content_to_string(&body);
        assert_eq!(s, "");
    }

    #[test]
    fn test_strip_storage_blocks_single_line_storage() {
        // Storage on one line (unusual but possible)
        let cls = "Class Foo {\nStorage Default {}\n}";
        let (stripped, flag) = strip_storage_blocks(cls);
        assert!(flag, "should detect storage");
        assert!(!stripped.contains("Storage Default"), "should strip");
    }

    #[test]
    fn test_strip_storage_blocks_preserves_class_wrapper() {
        // Storage block with opening brace on same line as Storage keyword
        let cls = "Class Foo {\nProperty X As %String;\nStorage Default {\n<Type>T</Type>\n}\n}";
        let (stripped, _) = strip_storage_blocks(cls);
        assert!(stripped.contains("Class Foo"), "class wrapper preserved");
        assert!(stripped.contains("Property X"), "property preserved");
        assert!(
            stripped.trim_end().ends_with('}'),
            "closing brace preserved"
        );
    }

    #[test]
    fn test_strip_storage_blocks_inline_brace_strips_content() {
        let cls =
            "Class Foo {\nStorage Default {\n<Data>\n<Value>{ nested }</Value>\n</Data>\n}\n}";
        let (stripped, flag) = strip_storage_blocks(cls);
        assert!(flag);
        assert!(!stripped.contains("Storage Default"));
        assert!(!stripped.contains("nested"));
    }

    // ── IrisDocParams serde ───────────────────────────────────────────────────
    #[test]
    fn test_iris_doc_params_defaults() {
        let p: IrisDocParams = serde_json::from_str(r#"{}"#).unwrap();
        assert_eq!(p.namespace, None);
        assert_eq!(
            crate::tools::resolve_namespace(p.namespace.as_deref(), "APP"),
            "APP"
        );
        assert!(p.name.is_none());
        assert!(p.names.is_empty());
        assert!(p.content.is_none());
        assert!(!p.compile);
    }

    #[test]
    fn test_iris_doc_params_get_mode_default() {
        let p: IrisDocParams = serde_json::from_str(r#"{"name": "Foo.cls"}"#).unwrap();
        assert!(DocMode::parse(&p.mode) == Some(DocMode::Get));
    }

    #[test]
    fn test_iris_doc_params_put_mode() {
        let p: IrisDocParams = serde_json::from_str(
            r#"{"mode": "put", "name": "Foo.cls", "content": "Class Foo {}"}"#,
        )
        .unwrap();
        assert!(DocMode::parse(&p.mode) == Some(DocMode::Put));
        assert_eq!(p.content.as_deref(), Some("Class Foo {}"));
    }

    #[test]
    fn test_iris_doc_params_mode_alias_action() {
        let p: IrisDocParams =
            serde_json::from_str(r#"{"action": "delete", "name": "Foo.cls"}"#).unwrap();
        assert!(DocMode::parse(&p.mode) == Some(DocMode::Delete));
    }

    #[test]
    fn test_iris_doc_params_with_compile() {
        let p: IrisDocParams =
            serde_json::from_str(r#"{"mode": "put", "name": "Foo.cls", "compile": true}"#).unwrap();
        assert!(p.compile);
    }

    #[test]
    fn test_iris_doc_params_batch_names() {
        let p: IrisDocParams =
            serde_json::from_str(r#"{"names": ["Foo.cls", "Bar.cls"]}"#).unwrap();
        assert_eq!(p.names.len(), 2);
    }

    // ── http_err_json ─────────────────────────────────────────────────────────
    #[test]
    fn test_http_err_json_404_returns_not_found() {
        let result = http_err_json(reqwest::StatusCode::NOT_FOUND, "").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        assert!(text.contains("NOT_FOUND"), "{text}");
    }

    #[test]
    fn test_http_err_json_401_returns_auth_error() {
        let result = http_err_json(reqwest::StatusCode::UNAUTHORIZED, "").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        assert!(text.contains("AUTH_ERROR"), "{text}");
    }

    #[test]
    fn test_http_err_json_500_returns_server_error() {
        let result = http_err_json(reqwest::StatusCode::INTERNAL_SERVER_ERROR, "boom").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        assert!(text.contains("SERVER_ERROR"), "{text}");
        assert!(text.contains("boom"), "{text}");
    }

    #[test]
    fn test_http_err_json_409_returns_conflict() {
        let result = http_err_json(reqwest::StatusCode::CONFLICT, "locked").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        assert!(text.contains("CONFLICT"), "{text}");
    }

    #[test]
    fn test_iris_doc_params_head_mode() {
        let p: IrisDocParams =
            serde_json::from_str(r#"{"mode": "head", "name": "Foo.cls"}"#).unwrap();
        assert!(DocMode::parse(&p.mode) == Some(DocMode::Head));
    }

    #[test]
    fn test_iris_doc_params_delete_mode() {
        let p: IrisDocParams =
            serde_json::from_str(r#"{"mode": "delete", "name": "Foo.cls"}"#).unwrap();
        assert!(DocMode::parse(&p.mode) == Some(DocMode::Delete));
    }

    #[test]
    fn test_iris_doc_params_document_alias_for_name() {
        // "document" is an alias for "name"
        let p: IrisDocParams =
            serde_json::from_str(r#"{"document": "MyApp.Patient.cls"}"#).unwrap();
        assert_eq!(p.name.as_deref(), Some("MyApp.Patient.cls"));
    }

    #[test]
    fn test_iris_doc_params_namespace_override() {
        let p: IrisDocParams =
            serde_json::from_str(r#"{"name": "Foo.cls", "namespace": "MYNS"}"#).unwrap();
        assert_eq!(p.namespace.as_deref(), Some("MYNS"));
        assert_eq!(
            crate::tools::resolve_namespace(p.namespace.as_deref(), "APP"),
            "MYNS"
        );
    }

    #[test]
    fn test_iris_doc_params_elicitation_fields() {
        let p: IrisDocParams = serde_json::from_str(
            r#"{"mode": "put", "elicitation_id": "abc123", "elicitation_answer": "yes"}"#,
        )
        .unwrap();
        assert_eq!(p.elicitation_id.as_deref(), Some("abc123"));
        assert_eq!(p.elicitation_answer.as_deref(), Some("yes"));
    }

    #[test]
    fn test_iris_doc_params_elicitation_fields_absent_by_default() {
        let p: IrisDocParams = serde_json::from_str(r#"{}"#).unwrap();
        assert!(p.elicitation_id.is_none());
        assert!(p.elicitation_answer.is_none());
    }

    #[test]
    fn test_http_err_json_400_returns_bad_request() {
        let result = http_err_json(reqwest::StatusCode::BAD_REQUEST, "").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["error_code"], "BAD_REQUEST");
        assert_eq!(v["success"], false);
    }

    #[test]
    fn test_http_err_json_403_returns_auth_error() {
        let result = http_err_json(reqwest::StatusCode::FORBIDDEN, "forbidden").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["error_code"], "AUTH_ERROR");
        assert!(v["error"].as_str().unwrap().contains("forbidden"));
    }

    #[test]
    fn test_http_err_json_423_returns_locked() {
        let result =
            http_err_json(reqwest::StatusCode::from_u16(423).unwrap(), "file locked").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["error_code"], "LOCKED");
    }

    #[test]
    fn test_http_err_json_unknown_status_returns_http_error() {
        // 418 I'm a teapot — not explicitly mapped
        let result = http_err_json(reqwest::StatusCode::from_u16(418).unwrap(), "teapot").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["error_code"], "HTTP_ERROR");
    }

    #[test]
    fn test_http_err_json_empty_hint_omits_colon() {
        let result = http_err_json(reqwest::StatusCode::NOT_FOUND, "").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        // When no body hint, message should be "HTTP 404 Not Found" without a colon suffix
        assert!(!v["error"].as_str().unwrap().contains(": "));
    }

    #[test]
    fn test_http_err_json_with_hint_includes_colon() {
        let result = http_err_json(reqwest::StatusCode::NOT_FOUND, "gone away").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert!(v["error"].as_str().unwrap().contains(": gone away"));
    }

    #[test]
    fn test_strip_storage_blocks_no_storage_returns_unchanged() {
        let cls = "Class Foo {\nProperty X As %String;\n}";
        let (stripped, flag) = strip_storage_blocks(cls);
        assert!(!flag, "no storage block should be flagged false");
        assert_eq!(stripped, cls);
    }

    #[test]
    fn test_strip_storage_blocks_multiple_storage_blocks() {
        let cls = "Class Foo {\nStorage A {\n<one/>\n}\nStorage B {\n<two/>\n}\n}";
        let (stripped, flag) = strip_storage_blocks(cls);
        assert!(flag);
        assert!(!stripped.contains("Storage A"));
        assert!(!stripped.contains("Storage B"));
        assert!(stripped.contains("Class Foo"));
    }

    #[test]
    fn test_doc_content_to_string_skips_non_string_elements() {
        // Non-string array elements should be skipped (filter_map with as_str)
        let body = serde_json::json!({
            "result": {
                "content": ["line one", 42, null, "line two"]
            }
        });
        let s = doc_content_to_string(&body);
        assert!(s.contains("line one"));
        assert!(s.contains("line two"));
        // 42 and null have no string representation — they are filtered out
        assert!(!s.contains("42"));
    }

    #[test]
    fn test_strip_storage_blocks_trailing_blank_lines_removed() {
        // Lines 520-526: trailing blank lines before the Storage block are removed.
        let cls =
            "Class Foo {\nProperty X As %String;\n\n\nStorage Default {\n<Type>T</Type>\n}\n}";
        let (stripped, flag) = strip_storage_blocks(cls);
        assert!(flag, "should detect storage");
        assert!(!stripped.contains("Storage Default"));
        // The blank lines before Storage should be trimmed
        assert!(
            !stripped.ends_with("\n\n"),
            "should not end with multiple blank lines: {:?}",
            stripped
        );
    }

    #[test]
    fn test_strip_storage_blocks_two_named_blocks() {
        // Edge case: class with two named Storage blocks (both should be stripped)
        let cls = "Class Foo {\nProperty X As %String;\nStorage Default {\n<Data/>\n}\nStorage Old {\n<Data/>\n}\n}";
        let (stripped, flag) = strip_storage_blocks(cls);
        assert!(flag);
        assert!(!stripped.contains("Storage Default"));
        assert!(!stripped.contains("Storage Old"));
        assert!(stripped.contains("Property X"));
    }

    // ── derive_routine_name pure function tests ───────────────────────────────

    #[test]
    fn test_derive_routine_name_cls() {
        // .cls files should map to .1 routine name
        let result = derive_routine_name("MyApp.Foo.cls");
        assert_eq!(result, Some("MyApp.Foo.1".to_string()));
    }

    #[test]
    fn test_derive_routine_name_cls_uppercase() {
        // Uppercase .CLS should also work
        let result = derive_routine_name("MyApp.Foo.CLS");
        assert_eq!(result, Some("MyApp.Foo.1".to_string()));
    }

    #[test]
    fn test_derive_routine_name_cls_mixed_case() {
        let result = derive_routine_name("MyApp.Foo.Cls");
        assert_eq!(result, Some("MyApp.Foo.1".to_string()));
    }

    #[test]
    fn test_derive_routine_name_mac() {
        // .mac files should strip extension
        let result = derive_routine_name("MyRoutine.mac");
        assert_eq!(result, Some("MyRoutine".to_string()));
    }

    #[test]
    fn test_derive_routine_name_mac_uppercase() {
        let result = derive_routine_name("MyRoutine.MAC");
        assert_eq!(result, Some("MyRoutine".to_string()));
    }

    #[test]
    fn test_derive_routine_name_int() {
        // .int files should strip extension
        let result = derive_routine_name("MyRoutine.int");
        assert_eq!(result, Some("MyRoutine".to_string()));
    }

    #[test]
    fn test_derive_routine_name_int_uppercase() {
        let result = derive_routine_name("MyRoutine.INT");
        assert_eq!(result, Some("MyRoutine".to_string()));
    }

    #[test]
    fn test_derive_routine_name_inc_returns_none() {
        // .inc files have no INT form — return None
        let result = derive_routine_name("MyMacros.inc");
        assert_eq!(result, None);
    }

    #[test]
    fn test_derive_routine_name_inc_uppercase_returns_none() {
        let result = derive_routine_name("MyMacros.INC");
        assert_eq!(result, None);
    }

    #[test]
    fn test_derive_routine_name_unknown_ext_strips_ext() {
        // Unknown extension should strip it
        let result = derive_routine_name("MyFile.xyz");
        assert_eq!(result, Some("MyFile".to_string()));
    }

    #[test]
    fn test_derive_routine_name_no_extension() {
        // No extension — return as-is
        let result = derive_routine_name("MyRoutine");
        assert_eq!(result, Some("MyRoutine".to_string()));
    }

    #[test]
    fn test_derive_routine_name_complex_namespace() {
        // Complex multi-level namespace
        let result = derive_routine_name("App.Module.Sub.Class.cls");
        assert_eq!(result, Some("App.Module.Sub.Class.1".to_string()));
    }

    // ── glob_to_regex pure function tests ──────────────────────────────────────

    #[test]
    fn test_glob_to_regex_basic_wildcard() {
        let re_str = glob_to_regex("User.*");
        // Should convert * to .* and escape literal dots
        assert!(re_str.contains("User\\..*"));
        assert!(re_str.starts_with("(?i)^"));
        assert!(re_str.ends_with("$"));
    }

    #[test]
    fn test_glob_to_regex_question_mark() {
        let re_str = glob_to_regex("My?.cls");
        // ? should map to . (any single char)
        assert!(re_str.contains("My."));
        let re = regex::Regex::new(&re_str).unwrap();
        assert!(re.is_match("Myf.cls"));
        assert!(re.is_match("MYF.CLS")); // case-insensitive
    }

    #[test]
    fn test_glob_to_regex_case_insensitive() {
        let re_str = glob_to_regex("User.*");
        let re = regex::Regex::new(&re_str).unwrap();
        // Regex should be case-insensitive (?i prefix)
        assert!(re.is_match("USER.Foo"));
        assert!(re.is_match("user.bar"));
        assert!(re.is_match("User.Test"));
    }

    #[test]
    fn test_glob_to_regex_exact_match() {
        let re_str = glob_to_regex("Exact.Name.cls");
        // No wildcards — exact match with escaping
        assert!(re_str.contains("Exact\\.Name\\.cls"));
        let re = regex::Regex::new(&re_str).unwrap();
        assert!(re.is_match("Exact.Name.cls"));
        assert!(!re.is_match("Exact.Name.clsx"));
    }

    #[test]
    fn test_glob_to_regex_multiple_wildcards() {
        let re_str = glob_to_regex("App.*.Sub.*");
        let re = regex::Regex::new(&re_str).unwrap();
        assert!(re.is_match("App.Module.Sub.Class.cls"));
        assert!(re.is_match("App.X.Sub.Y"));
    }

    #[test]
    fn test_glob_to_regex_all_wildcards() {
        let re_str = glob_to_regex("*.*");
        let re = regex::Regex::new(&re_str).unwrap();
        assert!(re.is_match("Anything.AtAll"));
        assert!(re.is_match("X.Y"));
    }

    #[test]
    fn test_glob_to_regex_dot_escaping() {
        let re_str = glob_to_regex("File.mac");
        // Literal dots must be escaped in regex
        let re = regex::Regex::new(&re_str).unwrap();
        assert!(re.is_match("File.mac"));
        assert!(!re.is_match("FilXmac")); // dot is not a wildcard
    }

    #[test]
    fn test_glob_to_regex_empty_string() {
        let re_str = glob_to_regex("");
        // Empty pattern should produce (?i)^$ regex
        assert_eq!(re_str, "(?i)^$");
    }

    // ── Additional slice_lines edge case tests ─────────────────────────────────

    #[test]
    fn test_slice_lines_single_line_request() {
        let lines = vec!["only".to_string()];
        let (sliced, start, end, clamped) = slice_lines(&lines, 1, 1);
        assert_eq!(sliced.len(), 1);
        assert_eq!(sliced[0], "only");
        assert_eq!(start, 1);
        assert_eq!(end, 1);
        assert!(!clamped);
    }

    #[test]
    fn test_slice_lines_empty_array() {
        let lines: Vec<String> = vec![];
        let (sliced, _, _, clamped) = slice_lines(&lines, 1, 10);
        assert!(sliced.is_empty());
        assert!(clamped);
    }

    #[test]
    fn test_slice_lines_negative_start_clamped() {
        let lines: Vec<String> = (1..=5).map(|i| format!("line{i}")).collect();
        let (sliced, start, _, _) = slice_lines(&lines, -10, 3);
        // Negative start should be clamped to 1
        assert_eq!(start, 1);
        assert_eq!(sliced.len(), 3);
    }

    #[test]
    fn test_slice_lines_zero_start_clamped() {
        let lines: Vec<String> = (1..=5).map(|i| format!("line{i}")).collect();
        let (sliced, start, _, _) = slice_lines(&lines, 0, 3);
        // Zero start should be clamped to 1
        assert_eq!(start, 1);
        assert_eq!(sliced.len(), 3);
    }

    #[test]
    fn test_slice_lines_exact_boundaries() {
        let lines: Vec<String> = (1..=10).map(|i| format!("line{i}")).collect();
        let (sliced, start, end, clamped) = slice_lines(&lines, 5, 10);
        assert_eq!(sliced.len(), 6); // lines 5-10 inclusive = 6 lines
        assert_eq!(start, 5);
        assert_eq!(end, 10);
        assert!(!clamped);
        assert_eq!(sliced[0], "line5");
        assert_eq!(sliced[5], "line10");
    }

    #[test]
    fn test_slice_lines_middle_range() {
        let lines: Vec<String> = (1..=20).map(|i| format!("line{i}")).collect();
        let (sliced, _, _, _) = slice_lines(&lines, 5, 10);
        assert_eq!(sliced.len(), 6);
        assert_eq!(sliced[0], "line5");
    }

    // ── Additional strip_storage_blocks edge cases ─────────────────────────────

    #[test]
    fn test_strip_storage_blocks_nested_braces() {
        // Storage block with nested braces
        let cls =
            "Class Foo {\nStorage Default {\n<Data>{\n  <Item>{value}</Item>\n}\n</Data>\n}\n}";
        let (stripped, flag) = strip_storage_blocks(cls);
        assert!(flag);
        assert!(!stripped.contains("Storage Default"));
        assert!(stripped.contains("Class Foo"));
    }

    #[test]
    fn test_strip_storage_blocks_empty_class() {
        let cls = "Class Foo {\n}";
        let (stripped, flag) = strip_storage_blocks(cls);
        assert!(!flag);
        assert_eq!(stripped, cls);
    }

    #[test]
    fn test_strip_storage_blocks_only_storage() {
        // Class with only Storage block
        let cls = "Class Foo {\nStorage Default {\n<Type>T</Type>\n}\n}";
        let (stripped, flag) = strip_storage_blocks(cls);
        assert!(flag);
        assert!(stripped.contains("Class Foo"));
        assert!(!stripped.contains("Storage"));
    }

    #[test]
    fn test_strip_storage_blocks_storage_with_different_name() {
        let cls = "Class Foo {\nStorage MyCustom {\n<Data/>\n}\n}";
        let (stripped, flag) = strip_storage_blocks(cls);
        assert!(flag);
        assert!(!stripped.contains("Storage MyCustom"));
        assert!(stripped.contains("Class Foo"));
    }

    #[test]
    fn test_strip_storage_blocks_storage_at_end() {
        let cls = "Class Foo {\nProperty X As %String;\nStorage Default {\n<Type>T</Type>\n}\n}";
        let (stripped, flag) = strip_storage_blocks(cls);
        assert!(flag);
        assert!(stripped.contains("Property X"));
        assert!(!stripped.contains("Storage Default"));
    }

    #[test]
    fn test_strip_storage_blocks_storage_multiple_lines_no_brace_on_first() {
        // Storage block where opening brace is on next line
        let cls = "Class Foo {\nStorage Default\n{\n<Type>T</Type>\n}\n}";
        let (stripped, flag) = strip_storage_blocks(cls);
        assert!(flag);
        assert!(!stripped.contains("Storage Default"));
        assert!(stripped.contains("Class Foo"));
    }

    // ── Additional doc_content_to_string edge cases ────────────────────────────

    #[test]
    fn test_doc_content_to_string_mixed_types() {
        let body = serde_json::json!({
            "result": {
                "content": ["line1", 123, "line2", null, "line3"]
            }
        });
        let s = doc_content_to_string(&body);
        assert!(s.contains("line1"));
        assert!(s.contains("line2"));
        assert!(s.contains("line3"));
        // Non-string values are filtered out
        let line_count = s.lines().count();
        assert_eq!(line_count, 3);
    }

    #[test]
    fn test_doc_content_to_string_all_non_strings() {
        let body = serde_json::json!({
            "result": {
                "content": [123, null, true]
            }
        });
        let s = doc_content_to_string(&body);
        assert_eq!(s, "");
    }

    #[test]
    fn test_doc_content_to_string_single_line() {
        let body = serde_json::json!({
            "result": {
                "content": ["single line"]
            }
        });
        let s = doc_content_to_string(&body);
        assert_eq!(s, "single line");
    }

    #[test]
    fn test_doc_content_to_string_with_empty_strings() {
        let body = serde_json::json!({
            "result": {
                "content": ["line1", "", "line2"]
            }
        });
        let s = doc_content_to_string(&body);
        assert!(s.contains("line1"));
        assert!(s.contains("line2"));
        let parts: Vec<&str> = s.split('\n').collect();
        assert_eq!(parts.len(), 3); // line1, empty string, line2
    }

    #[test]
    fn test_doc_content_to_string_special_chars() {
        let body = serde_json::json!({
            "result": {
                "content": ["Class Foo {", "  Property X;", "}"]
            }
        });
        let s = doc_content_to_string(&body);
        assert!(s.contains("Class Foo {"));
        assert!(s.contains("Property X"));
        assert!(s.contains("}"));
    }

    // ── ok_json and err_json helper tests ──────────────────────────────────────

    #[test]
    fn test_ok_json_creates_success_response() {
        let val = serde_json::json!({"data": "test"});
        let result = ok_json(val).unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["data"], "test");
    }

    #[test]
    fn test_err_json_creates_error_response() {
        let result = err_json("TEST_ERROR", "Test message").unwrap();
        assert_eq!(result.is_error, Some(true));
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["success"], false);
        assert_eq!(v["error_code"], "TEST_ERROR");
        assert_eq!(v["error"], "Test message");
    }

    #[test]
    fn test_err_json_empty_message() {
        let result = err_json("CODE", "").unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["error"], "");
    }

    // ── require_name (empty-name guard for read/delete modes) ──────────────────
    fn require_name_err_text(json: &str, mode: &str) -> Option<String> {
        let p: IrisDocParams = serde_json::from_str(json).unwrap();
        match require_name(&p, mode) {
            Ok(_) => None,
            Err(r) => Some(r.content[0].as_text().unwrap().text.clone()),
        }
    }

    #[test]
    fn test_require_name_missing_is_error() {
        let text = require_name_err_text(r#"{"mode":"get"}"#, "get").expect("should err");
        assert!(text.contains("MISSING_PARAMS"), "{text}");
    }

    #[test]
    fn test_require_name_blank_is_error() {
        let text =
            require_name_err_text(r#"{"mode":"head","name":"   "}"#, "head").expect("should err");
        assert!(text.contains("MISSING_PARAMS"), "{text}");
        assert!(text.contains("head"), "message names the mode: {text}");
    }

    #[test]
    fn test_require_name_present_trims_and_returns() {
        let p: IrisDocParams =
            serde_json::from_str(r#"{"mode":"get","name":"  Foo.cls  "}"#).unwrap();
        assert_eq!(require_name(&p, "get").unwrap(), "Foo.cls");
    }

    // ── apply_insert ──────────────────────────────────────────────────────────
    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn test_apply_insert_middle() {
        let lines = v(&["a", "b", "c"]);
        let (out, at) = apply_insert(&lines, 2, &v(&["X", "Y"]));
        assert_eq!(out, v(&["a", "X", "Y", "b", "c"]));
        assert_eq!(at, 2);
    }

    #[test]
    fn test_apply_insert_prepend() {
        let lines = v(&["a", "b"]);
        let (out, at) = apply_insert(&lines, 1, &v(&["X"]));
        assert_eq!(out, v(&["X", "a", "b"]));
        assert_eq!(at, 1);
    }

    #[test]
    fn test_apply_insert_append_at_len_plus_1() {
        let lines = v(&["a", "b"]);
        let (out, at) = apply_insert(&lines, 3, &v(&["X"]));
        assert_eq!(out, v(&["a", "b", "X"]));
        assert_eq!(at, 3);
    }

    #[test]
    fn test_apply_insert_beyond_eof_clamps_to_append() {
        let lines = v(&["a", "b"]);
        let (out, at) = apply_insert(&lines, 999, &v(&["X"]));
        assert_eq!(out, v(&["a", "b", "X"]));
        assert_eq!(at, 3);
    }

    #[test]
    fn test_apply_insert_into_empty_doc() {
        let lines: Vec<String> = vec![];
        let (out, at) = apply_insert(&lines, 1, &v(&["X"]));
        assert_eq!(out, v(&["X"]));
        assert_eq!(at, 1);
    }

    // ── apply_delete_lines ────────────────────────────────────────────────────
    #[test]
    fn test_apply_delete_lines_middle() {
        let lines = v(&["a", "b", "c", "d"]);
        let (out, removed, s, e) = apply_delete_lines(&lines, 2, 3);
        assert_eq!(out, v(&["a", "d"]));
        assert_eq!(removed, 2);
        assert_eq!((s, e), (2, 3));
    }

    #[test]
    fn test_apply_delete_lines_single() {
        let lines = v(&["a", "b", "c"]);
        let (out, removed, _, _) = apply_delete_lines(&lines, 2, 2);
        assert_eq!(out, v(&["a", "c"]));
        assert_eq!(removed, 1);
    }

    #[test]
    fn test_apply_delete_lines_end_clamped() {
        let lines = v(&["a", "b", "c"]);
        let (out, removed, s, e) = apply_delete_lines(&lines, 2, 999);
        assert_eq!(out, v(&["a"]));
        assert_eq!(removed, 2);
        assert_eq!((s, e), (2, 3));
    }

    #[test]
    fn test_apply_delete_lines_start_past_eof_removes_nothing() {
        let lines = v(&["a", "b"]);
        let (out, removed, _, _) = apply_delete_lines(&lines, 5, 9);
        assert_eq!(out, lines);
        assert_eq!(removed, 0);
    }

    #[test]
    fn test_apply_delete_lines_all() {
        let lines = v(&["a", "b", "c"]);
        let (out, removed, _, _) = apply_delete_lines(&lines, 1, 3);
        assert!(out.is_empty());
        assert_eq!(removed, 3);
    }

    // ── unified_diff (rendered markdown diff) ─────────────────────────────────
    #[test]
    fn test_unified_diff_insert_middle_has_context_and_plus_lines() {
        // Insert "X" before line 3 (0-based index 2) of a-b-c-d-e.
        let before = v(&["a", "b", "c", "d", "e"]);
        let add = v(&["X"]);
        let diff = unified_diff(&before, 2, 0, &add);
        // Hunk header: 3 context before + 0 removed + 2 trailing = old span 5 from line 1;
        // new span = 3 context + 1 added + 2 trailing... but leading context is capped at
        // del_start (2 lines here: a,b). So old=4 (a,b + c,d trailing? no): verify structurally.
        assert!(
            diff.starts_with("@@ -1,"),
            "hunk header starts at line 1: {diff}"
        );
        assert!(diff.contains("+X"), "added line is prefixed with +: {diff}");
        // The inserted line is the only + line; everything else is context (space-prefixed).
        assert_eq!(
            diff.matches("\n+").count() + diff.starts_with('+') as usize,
            1
        );
        // No removed lines on a pure insert.
        assert!(
            !diff.contains("\n-"),
            "insert must have no removed lines: {diff}"
        );
    }

    #[test]
    fn test_unified_diff_delete_has_minus_lines_and_no_plus() {
        // Delete lines 2..3 (b,c) from a-b-c-d-e → 0-based del_start=1, del_len=2.
        let before = v(&["a", "b", "c", "d", "e"]);
        let diff = unified_diff(&before, 1, 2, &[]);
        assert!(diff.contains("-b"), "removed line b: {diff}");
        assert!(diff.contains("-c"), "removed line c: {diff}");
        assert!(
            !diff.contains("\n+"),
            "delete must have no added lines: {diff}"
        );
        // Context line a precedes the change.
        assert!(diff.contains(" a"), "leading context present: {diff}");
    }

    #[test]
    fn test_unified_diff_context_capped_at_document_bounds() {
        // Change at the very start → no leading context available; header still starts at 1.
        let before = v(&["a", "b", "c"]);
        let diff = unified_diff(&before, 0, 1, &[]);
        assert!(diff.starts_with("@@ -1,"), "header from line 1: {diff}");
        assert!(diff.contains("-a"), "first line removed: {diff}");
        // Trailing context (b,c) shown as space-prefixed, no panic on out-of-range.
        assert!(
            diff.contains(" b") && diff.contains(" c"),
            "trailing context: {diff}"
        );
    }

    #[test]
    fn test_unified_diff_replace_shows_minus_then_plus() {
        // Replace line 2 (b) with Y: del_start=1, del_len=1, add=[Y].
        let before = v(&["a", "b", "c"]);
        let diff = unified_diff(&before, 1, 1, &v(&["Y"]));
        let minus = diff.find("-b").expect("removed b");
        let plus = diff.find("+Y").expect("added Y");
        assert!(minus < plus, "removed line comes before added line: {diff}");
    }

    #[test]
    fn test_unified_diff_no_trailing_newline() {
        let before = v(&["a", "b", "c"]);
        let diff = unified_diff(&before, 1, 0, &v(&["X"]));
        assert!(
            !diff.ends_with('\n'),
            "diff must not end with a newline: {diff:?}"
        );
    }

    // ── diff_expected (stale-edit guard) ──────────────────────────────────────
    #[test]
    fn test_diff_expected_match() {
        let actual = v(&["  Set x = 1", "  Quit x"]);
        assert_eq!(diff_expected("  Set x = 1\n  Quit x", &actual), None);
    }

    #[test]
    fn test_diff_expected_ignores_trailing_whitespace() {
        let actual = v(&["  Set x = 1   ", "  Quit x"]);
        assert_eq!(diff_expected("  Set x = 1\n  Quit x", &actual), None);
    }

    #[test]
    fn test_diff_expected_ignores_trailing_blank_line() {
        let actual = v(&["a", "b"]);
        // Expected has a trailing newline (common from JSON string literals).
        assert_eq!(diff_expected("a\nb\n", &actual), None);
    }

    #[test]
    fn test_diff_expected_reports_first_divergence() {
        let actual = v(&["a", "X", "c"]);
        let d = diff_expected("a\nb\nc", &actual);
        assert_eq!(d, Some((1, "b".to_string(), "X".to_string())));
    }

    #[test]
    fn test_diff_expected_detects_length_mismatch() {
        let actual = v(&["a"]);
        // Expected two lines, actual has one → divergence at offset 1.
        let d = diff_expected("a\nb", &actual);
        assert_eq!(d, Some((1, "b".to_string(), "".to_string())));
    }

    // ── mode parsing ──────────────────────────────────────────────────────────
    #[test]
    fn test_iris_doc_params_insert_mode() {
        let p: IrisDocParams = serde_json::from_str(
            r#"{"mode": "insert", "name": "Foo.cls", "line": 10, "content": "  // hi"}"#,
        )
        .unwrap();
        assert!(DocMode::parse(&p.mode) == Some(DocMode::Insert));
        assert_eq!(p.line, Some(10));
    }

    #[test]
    fn test_iris_doc_params_delete_lines_mode() {
        let p: IrisDocParams = serde_json::from_str(
            r#"{"mode": "delete_lines", "name": "Foo.cls", "start": 5, "end": 8}"#,
        )
        .unwrap();
        assert!(DocMode::parse(&p.mode) == Some(DocMode::DeleteLines));
        assert_eq!(p.start, Some(5));
        assert_eq!(p.end, Some(8));
    }

    // ── strip_storage_blocks: brace-on-next-line (issue #80) ─────────────────
    #[test]
    fn test_strip_storage_blocks_brace_on_next_line() {
        // Reproduces the exact class from issue #80: "Storage Default" on its own line,
        // opening "{" on the following line. Prior to the fix, brace_depth was 0 after
        // the "Storage Default" line, triggering immediate in_storage=false and leaving
        // the XML body and closing "}" in the output.
        let cls = r#"Class App.Data.ZZStorageProbe Extends %Persistent
{
Property Nome As %String(MAXLEN = 80);

Storage Default
{
<Data name="ZZStorageProbeDefaultData">
<Value name="1"><Value>%%CLASSNAME</Value></Value>
<Value name="2"><Value>Nome</Value></Value>
</Data>
<DataLocation>^ZZProbeCustomD</DataLocation>
<DefaultData>ZZStorageProbeDefaultData</DefaultData>
<IdLocation>^ZZProbeCustomD</IdLocation>
<IndexLocation>^ZZProbeCustomI</IndexLocation>
<StreamLocation>^ZZProbeCustomS</StreamLocation>
<Type>%Storage.Persistent</Type>
}
}"#;
        let (stripped, flag) = strip_storage_blocks(cls);
        assert!(flag, "should detect storage");
        assert!(
            !stripped.contains("Storage Default"),
            "Storage header must be stripped"
        );
        assert!(
            !stripped.contains("<Data name="),
            "Storage XML body must be stripped"
        );
        assert!(
            !stripped.contains("<Type>%Storage.Persistent</Type>"),
            "Storage XML must be stripped"
        );
        assert!(
            stripped.contains("Property Nome"),
            "Property must be preserved"
        );
        assert!(
            stripped.contains("Class App.Data.ZZStorageProbe"),
            "Class header must be preserved"
        );
        // Must be valid UDL — exactly one closing brace for the class
        let opens = stripped.chars().filter(|&c| c == '{').count();
        let closes = stripped.chars().filter(|&c| c == '}').count();
        assert_eq!(
            opens, closes,
            "braces must be balanced after strip: {stripped:?}"
        );
    }

    // ── stale_content_err ─────────────────────────────────────────────────────

    #[test]
    fn stale_content_err_produces_stale_content_error_code() {
        let result = stale_content_err(
            (2, "expected_line".to_string(), "actual_line".to_string()),
            10,
        )
        .unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["success"], false);
        assert_eq!(v["error_code"], "STALE_CONTENT");
        assert_eq!(v["line"], 12); // block_start(10) + offset(2)
        assert_eq!(v["expected_line"], "expected_line");
        assert_eq!(v["actual_line"], "actual_line");
        assert!(
            v["error"].as_str().unwrap().contains("changed"),
            "error message should mention document changed"
        );
    }

    #[test]
    fn stale_content_err_at_offset_zero() {
        let result = stale_content_err((0, "exp".to_string(), "act".to_string()), 5).unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["line"], 5); // 5 + 0
    }

    // ── diff_expected edge cases ───────────────────────────────────────────────

    #[test]
    fn diff_expected_trailing_empty_line_ignored() {
        // A trailing empty line in expected should be ignored per the trim logic
        let expected = "line1\nline2\n";
        let actual = vec!["line1".to_string(), "line2".to_string()];
        assert_eq!(diff_expected(expected, &actual), None);
    }

    #[test]
    fn diff_expected_detects_mismatch_at_first_diff() {
        let expected = "line1\nWRONG\nline3";
        let actual = vec![
            "line1".to_string(),
            "CORRECT".to_string(),
            "line3".to_string(),
        ];
        let result = diff_expected(expected, &actual);
        assert!(result.is_some());
        let (off, exp_str, act_str) = result.unwrap();
        assert_eq!(off, 1);
        assert_eq!(exp_str, "WRONG");
        assert_eq!(act_str, "CORRECT");
    }

    #[test]
    fn diff_expected_actual_shorter_than_expected() {
        let expected = "line1\nline2\nline3";
        let actual = vec!["line1".to_string()];
        let result = diff_expected(expected, &actual);
        assert!(result.is_some(), "should detect that line2 is missing");
        let (off, _, _) = result.unwrap();
        assert_eq!(off, 1);
    }

    // ── handle_insert validation (early returns before IRIS call) ─────────────

    fn make_iris() -> (IrisConnection, reqwest::Client) {
        use crate::iris::connection::DiscoverySource;
        let conn = IrisConnection::new(
            "http://localhost:52780",
            "USER",
            "_SYSTEM",
            "SYS",
            DiscoverySource::EnvVar,
        );
        (conn, reqwest::Client::new())
    }

    #[tokio::test]
    async fn handle_insert_missing_name_returns_missing_params() {
        let (iris, client) = make_iris();
        let p: IrisDocParams = serde_json::from_str(r#"{"mode":"insert","content":"x"}"#).unwrap();
        let es = crate::elicitation::ElicitationStore::new();
        let cc = crate::elicitation::CheckoutCache::new();
        let result = handle_insert(&iris, &client, p, "USER", &es, &cc)
            .await
            .unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["error_code"], "MISSING_PARAMS");
    }

    #[tokio::test]
    async fn handle_insert_missing_content_returns_missing_params() {
        let (iris, client) = make_iris();
        let p: IrisDocParams =
            serde_json::from_str(r#"{"mode":"insert","name":"Foo.cls"}"#).unwrap();
        let es = crate::elicitation::ElicitationStore::new();
        let cc = crate::elicitation::CheckoutCache::new();
        let result = handle_insert(&iris, &client, p, "USER", &es, &cc)
            .await
            .unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["error_code"], "MISSING_PARAMS");
    }

    #[tokio::test]
    async fn handle_insert_line_without_expected_returns_missing_params() {
        let (iris, client) = make_iris();
        let p: IrisDocParams =
            serde_json::from_str(r#"{"mode":"insert","name":"Foo.cls","content":"x","line":5}"#)
                .unwrap();
        let es = crate::elicitation::ElicitationStore::new();
        let cc = crate::elicitation::CheckoutCache::new();
        let result = handle_insert(&iris, &client, p, "USER", &es, &cc)
            .await
            .unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            v["error_code"], "MISSING_PARAMS",
            "line without expected: {v}"
        );
    }

    // ── handle_delete_lines validation (early returns before IRIS call) ────────

    #[tokio::test]
    async fn handle_delete_lines_missing_name_returns_missing_params() {
        let (iris, client) = make_iris();
        let p: IrisDocParams =
            serde_json::from_str(r#"{"mode":"delete_lines","start":1,"end":2,"expected":"x"}"#)
                .unwrap();
        let es = crate::elicitation::ElicitationStore::new();
        let cc = crate::elicitation::CheckoutCache::new();
        let result = handle_delete_lines(&iris, &client, p, "USER", &es, &cc)
            .await
            .unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["error_code"], "MISSING_PARAMS");
    }

    #[tokio::test]
    async fn handle_delete_lines_missing_start_returns_missing_params() {
        let (iris, client) = make_iris();
        let p: IrisDocParams = serde_json::from_str(
            r#"{"mode":"delete_lines","name":"Foo.cls","end":2,"expected":"x"}"#,
        )
        .unwrap();
        let es = crate::elicitation::ElicitationStore::new();
        let cc = crate::elicitation::CheckoutCache::new();
        let result = handle_delete_lines(&iris, &client, p, "USER", &es, &cc)
            .await
            .unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["error_code"], "MISSING_PARAMS");
    }

    #[tokio::test]
    async fn handle_delete_lines_missing_end_returns_missing_params() {
        let (iris, client) = make_iris();
        let p: IrisDocParams = serde_json::from_str(
            r#"{"mode":"delete_lines","name":"Foo.cls","start":1,"expected":"x"}"#,
        )
        .unwrap();
        let es = crate::elicitation::ElicitationStore::new();
        let cc = crate::elicitation::CheckoutCache::new();
        let result = handle_delete_lines(&iris, &client, p, "USER", &es, &cc)
            .await
            .unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["error_code"], "MISSING_PARAMS");
    }

    #[tokio::test]
    async fn handle_delete_lines_start_less_than_1_returns_invalid_params() {
        let (iris, client) = make_iris();
        let p: IrisDocParams = serde_json::from_str(
            r#"{"mode":"delete_lines","name":"Foo.cls","start":0,"end":2,"expected":"x"}"#,
        )
        .unwrap();
        let es = crate::elicitation::ElicitationStore::new();
        let cc = crate::elicitation::CheckoutCache::new();
        let result = handle_delete_lines(&iris, &client, p, "USER", &es, &cc)
            .await
            .unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            v["error_code"], "INVALID_PARAMS",
            "start=0 should be invalid: {v}"
        );
    }

    #[tokio::test]
    async fn handle_delete_lines_end_less_than_start_returns_invalid_params() {
        let (iris, client) = make_iris();
        let p: IrisDocParams = serde_json::from_str(
            r#"{"mode":"delete_lines","name":"Foo.cls","start":5,"end":3,"expected":"x"}"#,
        )
        .unwrap();
        let es = crate::elicitation::ElicitationStore::new();
        let cc = crate::elicitation::CheckoutCache::new();
        let result = handle_delete_lines(&iris, &client, p, "USER", &es, &cc)
            .await
            .unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            v["error_code"], "INVALID_PARAMS",
            "end < start should be invalid: {v}"
        );
    }

    #[tokio::test]
    async fn handle_delete_lines_missing_expected_returns_missing_params() {
        let (iris, client) = make_iris();
        let p: IrisDocParams =
            serde_json::from_str(r#"{"mode":"delete_lines","name":"Foo.cls","start":1,"end":2}"#)
                .unwrap();
        let es = crate::elicitation::ElicitationStore::new();
        let cc = crate::elicitation::CheckoutCache::new();
        let result = handle_delete_lines(&iris, &client, p, "USER", &es, &cc)
            .await
            .unwrap();
        let text = result.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["error_code"], "MISSING_PARAMS", "no expected: {v}");
    }

    // ── annotate_edit ─────────────────────────────────────────────────────────
    #[test]
    fn test_annotate_edit_merges_fields() {
        let base = ok_json(serde_json::json!({"success": true, "name": "Foo.cls"})).unwrap();
        let merged = annotate_edit(
            base,
            serde_json::json!({"edit": "insert", "lines_added": 2}),
        );
        let text = merged.content[0].as_text().unwrap().text.clone();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["success"], true);
        assert_eq!(v["name"], "Foo.cls");
        assert_eq!(v["edit"], "insert");
        assert_eq!(v["lines_added"], 2);
    }
}
