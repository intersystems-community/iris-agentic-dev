//! Output-schema-only response shapes (076-interface-modernization, User Story 1).
//!
//! These types exist purely to be handed to `#[tool(output_schema = schema_for_output::<T>()
//! ...)]` — they document a tool's actual return shape for `list_tools` consumers, they are
//! never constructed at runtime. Tool bodies are untouched: they still build their response via
//! `ok_json(serde_json::json!({...}))`/`err_json(...)`, exactly as before. Declaring an output
//! schema is additive, read-only documentation of what those calls already produce; if a tool's
//! body and its declared schema ever drift, only `list_tools`'s advertised shape is stale, not
//! runtime behavior — there is no shared code path that could make this cause an actual response
//! to change.
//!
//! Every tool here follows this project's dominant error convention: on failure, `err_json(code,
//! msg)` returns exactly `{"success": false, "error_code": code, "error": msg}`. That shape is
//! shared as [`ToolError`] rather than redefined per tool. A tool whose success and error paths
//! are the *only* two shapes it ever returns gets a `#[serde(untagged)]` enum of `Ok(...) |
//! Err(ToolError)`, which schemars renders as a `oneOf` — matching reality more closely than
//! picking one branch and ignoring the other. A tool with no embedded-JSON error path at all
//! (its only failure mode is an `McpError` via `?`, which becomes a protocol-level `isError`
//! response outside this schema's scope entirely — see `iris_ws_exec`/`iris_ws_close`) declares
//! only its success shape.
//!
//! Not every tool is covered here — see spec 076 User Story 1 for the full list and the explicit
//! reasoning for which tools were deferred (genuinely heterogeneous/dynamic shapes that a single
//! schema would either misdescribe or have to render so permissively it stops being useful
//! documentation).

use schemars::JsonSchema;
use serde::Serialize;
use std::sync::Arc;

/// Wrap a `#[serde(untagged)]` `Ok(...) | Err(ToolError)` enum's schema for use as an MCP
/// `outputSchema`.
///
/// `rmcp::Tool::with_output_schema::<T>()` (and the `#[tool(output_schema = schema_for_output::<T>
/// ...)]` shorthand it's built on) *panics* unless the generated root schema has a literal
/// `"type": "object"` key — that's MCP's own requirement, not this project's. schemars renders a
/// `#[serde(untagged)]` enum as a bare `{"oneOf": [...]}` with no root `"type"` at all, so handing
/// one of those straight to `with_output_schema` fails every time, for every tool with a
/// success-or-error union shape (which is most of them — this project's error convention embeds
/// failures in an otherwise-"successful" MCP response rather than using `isError`).
///
/// `rmcp::handler::server::tool::schema_for_type::<T>()` is the same schema generator
/// `schema_for_output` itself calls, minus the root-type validation — so this takes exactly that
/// raw `{"oneOf": [...]}` and adds the one key MCP requires, then hands it to
/// `with_raw_output_schema` (which, deliberately, performs no validation of its own — it's the
/// escape hatch for exactly this case). The result is a real, spec-compliant schema: any given
/// response validates against the `Ok` shape or the `Err` shape, which is the actual truth for
/// every tool this is used on.
pub fn oneof_output_schema<T: JsonSchema + 'static>(
) -> Arc<serde_json::Map<String, serde_json::Value>> {
    let inner = rmcp::handler::server::tool::schema_for_type::<T>();
    let mut obj = (*inner).clone();
    obj.insert(
        "type".to_string(),
        serde_json::Value::String("object".to_string()),
    );
    Arc::new(obj)
}

/// This project's dominant embedded-JSON error shape, produced by the shared `err_json` helper.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ToolError {
    /// Always `false` on this path — errors are reported inside an otherwise-successful MCP
    /// response, not via the protocol-level `isError` flag. See `dispatch.rs`'s `is_failure`.
    pub success: bool,
    pub error_code: String,
    pub error: String,
}

// ── iris_servers ────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisServersResponse {
    pub servers: Vec<ServerEntry>,
    pub count: usize,
}

/// One registered server. Only `name` and `source` are always present — a pool entry whose
/// connection metadata couldn't be constructed omits the rest rather than nulling them.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ServerEntry {
    pub name: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// The URL every call to this entry uses, `web_prefix` included. Host and port alone do not
    /// identify an instance: two behind one gateway share both, and probing the pair reported a
    /// prefixed instance healthy on the strength of the gateway root answering (issue #129).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    /// URL path prefix the instance is served under, e.g. `"/hs20261"`. Absent when the instance is
    /// served at the web server's root, which is most of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub web_prefix: Option<String>,
    /// `null` on the default fast path. `probe: true` probes every entry and fills this in, along
    /// with `auth`, `latency_ms`, `error`, `iris_version` and `atelier_version` — those five are not
    /// modeled here yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reachable: Option<bool>,
}

// ── skill_list / skill_community_list / skill_forget ───────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillListResponse {
    /// Each entry's exact shape comes from `SkillMeta::to_json()` (bundled or synthesized skill
    /// metadata) — deliberately left as free-form JSON here rather than pinned to a struct this
    /// file would have to keep in lockstep with `bundled.rs`.
    pub skills: Vec<serde_json::Value>,
    pub count: usize,
    pub sources: serde_json::Value,
    pub note: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillCommunityListResponse {
    pub skills: Vec<CommunitySkillEntry>,
    pub kb_items: Vec<CommunityKbEntry>,
    pub skill_count: usize,
    pub kb_count: usize,
    pub hint: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CommunitySkillEntry {
    pub name: String,
    pub description: String,
    pub source: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CommunityKbEntry {
    pub title: String,
    pub source: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillForgetOk {
    pub success: bool,
    pub name: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum SkillForgetResponse {
    Ok(SkillForgetOk),
    Err(ToolError),
}

// ── agent_stats / agent_history / kb_recall ─────────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct AgentStatsResponse {
    pub status: String,
    pub skill_count: usize,
    pub session_calls: usize,
    pub learning_enabled: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AgentHistoryResponse {
    pub calls: Vec<AgentHistoryCall>,
    pub limit: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AgentHistoryCall {
    pub tool: String,
    pub success: bool,
    pub ago_secs: u64,
    pub duration_ms: u64,
    pub session_id: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct KbRecallResponse {
    pub query: String,
    pub results: Vec<KbRecallHit>,
    pub count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct KbRecallHit {
    pub title: String,
    pub snippet: String,
    pub source: String,
    pub score: f64,
}

// ── iris_symbols / iris_symbols_local ───────────────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSymbolsOk {
    pub source: String,
    /// Raw Atelier SQL query result rows — heterogeneous by design (whatever columns the
    /// underlying `%Dictionary` query projected), so left as free-form JSON.
    pub symbols: serde_json::Value,
    pub count: usize,
    pub query_hint: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisSymbolsResponse {
    Ok(IrisSymbolsOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSymbolsLocalOk {
    pub source: String,
    pub symbols: Vec<serde_json::Value>,
    pub count: usize,
    pub query_hint: String,
    pub parse_warnings: Vec<serde_json::Value>,
    /// The crawl stopped at a budget before it had seen everything.
    pub truncated: bool,
    /// `file_budget`, `depth_budget` or `time_budget`; present when `truncated`.
    pub truncated_reason: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisSymbolsLocalResponse {
    Ok(IrisSymbolsLocalOk),
    Err(ToolError),
}

// ── docs_introspect ──────────────────────────────────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct DocsIntrospectResponse {
    pub success: bool,
    pub class_name: String,
    /// `%Dictionary.CompiledMethod` rows, with `FormalSpec` re-parsed into a structured array —
    /// left as free-form JSON rather than duplicating the ArgSpec struct here.
    pub methods: Vec<serde_json::Value>,
    pub properties: serde_json::Value,
    /// Present only for BPL/DTL classes. Shape differs by kind (`bpl` vs `dtl` — see the tool
    /// description) enough that a single typed field would need its own tagged union; left
    /// dynamic rather than half-modeled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xdata_flow: Option<serde_json::Value>,
}

// ── debug_map_int_to_cls / debug_source_map ─────────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct DebugMapIntToClsOk {
    pub success: bool,
    pub mapping_available: bool,
    pub cls_name: Option<String>,
    pub cls_line: Option<i64>,
    pub method: Option<String>,
    pub routine: String,
    pub offset: i64,
    pub raw_error: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum DebugMapIntToClsResponse {
    Ok(DebugMapIntToClsOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DebugSourceMapOk {
    pub success: bool,
    pub cls_name: String,
    /// `{method_name: {int_name, int_line, lines}}` — keys are dynamic (one per method the class
    /// declares), so this stays a free-form object rather than a fixed struct. `lines[n-1]` is the
    /// `.INT` line for line `n` of the method body; `int_line` is `lines[0]`.
    pub source_map: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum DebugSourceMapResponse {
    Ok(DebugSourceMapOk),
    Err(ToolError),
}

// ── iris_ws_open / iris_ws_exec / iris_ws_close ─────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisWsOpenOk {
    pub session: String,
    pub server: String,
    pub namespace: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<ExecIdentityReport>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisWsOpenResponse {
    Ok(IrisWsOpenOk),
    Err(ToolError),
}

// ── debug_capture_packet / debug_get_error_logs ─────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct DebugCapturePacketOk {
    pub success: bool,
    /// `%SYSTEM.Error` query rows — free-form JSON rather than a fixed struct.
    pub errors: serde_json::Value,
    /// Present only on the community-edition fallback path (`%SYSTEM.Error` unavailable).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum DebugCapturePacketResponse {
    Ok(DebugCapturePacketOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DebugGetErrorLogsOk {
    pub success: bool,
    /// `%SYSTEM.Error` query rows (or `[]` on the community-edition fallback) — free-form JSON.
    pub logs: serde_json::Value,
    /// Absent only on the community-edition fallback path, which returns before progressive
    /// disclosure (`log_store::apply_truncation`) ever runs. Present (true or false) otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inline_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum DebugGetErrorLogsResponse {
    Ok(DebugGetErrorLogsOk),
    Err(ToolError),
}

// ── iris_add_server / iris_remove_server / iris_import_servers ─────────────

/// The `iad-native` server-config mutation tools (`iris_add_server`, `iris_remove_server`,
/// `iris_import_servers`) predate this project's `err_json`/`ToolError` convention and use their
/// own bespoke error shape instead: `{error_code, message}`, with an optional `source` field
/// (only `iris_remove_server`'s `REMOVE_NOT_ALLOWED` case sets it) — never a `success` key at
/// all on the error path, unlike `ToolError`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ServerMutationError {
    pub error_code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAddServerOk {
    pub added: bool,
    pub name: String,
    pub note: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stored_plaintext: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
    /// Where this call left the password: `keychain`, `file` (servers.json, owner-only) or `none`.
    pub credential_store: String,
    /// Present and `true` when an earlier password was dropped because the endpoint moved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password_cleared: Option<bool>,
    /// The restricted account the agent's code runs as on this server, when one was registered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_username: Option<String>,
    /// Where this call left the service account's password: `keychain`, `file` or `none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_credential_store: Option<String>,
    /// `true` when the call named a container: it is saved and not used until the operator
    /// names it for this server.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container_inert: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container_note: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisAddServerResponse {
    Ok(IrisAddServerOk),
    Err(ServerMutationError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisRemoveServerOk {
    pub removed: bool,
    pub name: String,
    pub note: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisRemoveServerResponse {
    Ok(IrisRemoveServerOk),
    Err(ServerMutationError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisImportServersOk {
    pub success: bool,
    pub imported: usize,
    pub skipped: usize,
    pub no_keychain: Vec<String>,
    pub note: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisImportServersResponse {
    Ok(IrisImportServersOk),
    Err(ServerMutationError),
}

// ── iris_test_server ─────────────────────────────────────────────────────────

/// Unlike almost every other tool in this file, `iris_test_server` never calls `err_json` — every
/// outcome (network error, non-2xx status, JSON parse failure, success) goes through `ok_json`
/// with `reachable` as the discriminant, so this is one flat shape with optional fields rather
/// than an `Ok | Err` union.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisTestServerResponse {
    pub name: String,
    pub reachable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub http_status: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latency_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atelier_version: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub iris_version: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parse_error: Option<String>,
}

// ── global_kill / iris_namespace_list / iris_database_list ─────────────────
// ── iris_namespace_create / iris_database_stats ─────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct GlobalKillOk {
    pub success: bool,
    pub killed: bool,
    pub global: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum GlobalKillResponse {
    Ok(GlobalKillOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisNamespaceListOk {
    pub success: bool,
    pub namespaces: Vec<String>,
    pub count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisNamespaceListResponse {
    Ok(IrisNamespaceListOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DatabaseEntry {
    pub directory: String,
    pub mounted: bool,
    pub size_mb: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub free_space_mb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_size_mb: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub free_pct: Option<i64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDatabaseListOk {
    pub success: bool,
    pub databases: Vec<DatabaseEntry>,
    pub count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisDatabaseListResponse {
    Ok(IrisDatabaseListOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisNamespaceCreateOk {
    pub success: bool,
    pub created: bool,
    pub name: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisNamespaceCreateResponse {
    Ok(IrisNamespaceCreateOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct DbStatEntry {
    pub directory: String,
    pub free_space_mb: f64,
    pub free_blocks: i64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDatabaseStatsOk {
    pub success: bool,
    pub stats: Vec<DbStatEntry>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisDatabaseStatsResponse {
    Ok(IrisDatabaseStatsOk),
    Err(ToolError),
}

// ── my_access / capability_matrix / hl7_schema_list / journal_search ───────

#[derive(Debug, Serialize, JsonSchema)]
pub struct MyAccessOk {
    pub success: bool,
    pub username: String,
    pub full_name: String,
    pub roles: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum MyAccessResponse {
    Ok(MyAccessOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CapabilityMatrixOk {
    pub success: bool,
    pub user: String,
    /// Absent when the queried user has no `Security.Users` row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub full_name: Option<String>,
    pub roles: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum CapabilityMatrixResponse {
    Ok(CapabilityMatrixOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Hl7SchemaListOk {
    pub success: bool,
    pub schemas: Vec<String>,
    pub count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Hl7SchemaListResponse {
    Ok(Hl7SchemaListOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct JournalEntry {
    pub timestamp: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub job_id: i64,
    pub global: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct JournalSearchOk {
    pub success: bool,
    pub entries: Vec<JournalEntry>,
    pub returned: u32,
    /// `true` when the walk stopped before the end of the journal file; `truncated_reason` says why.
    pub truncated: bool,
    /// `max_records`, `scan_cap` (200,000 records read) or `time_cap` (20 s); `null` when the
    /// walk reached the end of the journal or the end of the time range.
    pub truncated_reason: Option<String>,
    /// How many journal records the walk read.
    pub scanned: u64,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum JournalSearchResponse {
    Ok(JournalSearchOk),
    Err(ToolError),
}

// ── compare_document / compare_namespace / global_preview ──────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct CompareDocumentOk {
    pub success: bool,
    pub document: String,
    pub server_a: String,
    pub server_b: String,
    pub namespace: String,
    pub same: bool,
    pub diff: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum CompareDocumentResponse {
    Ok(CompareDocumentOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CompareNamespaceOk {
    pub success: bool,
    pub namespace: String,
    pub server_a: String,
    pub server_b: String,
    pub only_in_a: Vec<String>,
    pub only_in_b: Vec<String>,
    pub different: Vec<String>,
    pub same_count: usize,
    pub unchecked_count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum CompareNamespaceResponse {
    Ok(CompareNamespaceOk),
    Err(ToolError),
}

/// `global_preview` has no embedded-JSON error path at all — its one fallible step
/// (`execute_via_generator`) propagates via `?` as a protocol-level `McpError`, outside this
/// schema's scope (same pattern as `iris_ws_exec`/`iris_ws_close`). One flat success shape.
#[derive(Debug, Serialize, JsonSchema)]
pub struct GlobalPreviewResponse {
    pub success: bool,
    pub global: String,
    pub server: Option<String>,
    pub entries: Vec<GlobalPreviewEntry>,
    pub total_subscripts: u32,
    pub confirm_token: String,
    pub confirm_expires: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct GlobalPreviewEntry {
    pub key: String,
    pub value: String,
}

// ── query_audit_log / stream_inspect / iris_credential_list ────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct AuditLogEntry {
    /// Raw `%SYS.Audit` SQL columns — left as JSON values rather than String since the audit
    /// log's own columns can legitimately be null (e.g. no matching row for a filter).
    pub event: serde_json::Value,
    pub event_type: serde_json::Value,
    pub username: serde_json::Value,
    pub timestamp: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct QueryAuditLogOk {
    pub success: bool,
    pub entries: Vec<AuditLogEntry>,
    pub count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum QueryAuditLogResponse {
    Ok(QueryAuditLogOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct StreamInspectOk {
    pub success: bool,
    pub oid: String,
    /// The class the read went through, for example `%Stream.GlobalCharacter`. Not a claim about
    /// what the stream holds.
    pub class: String,
    /// The whole stream's size in characters.
    pub size: i64,
    /// Lines in `content`, which is at most `max_chars` characters.
    pub line_count: usize,
    pub content: String,
    /// `true` when `content` is a prefix and the stream is longer.
    pub truncated: bool,
    /// The cap this read used.
    pub max_chars: usize,
    /// `true` when the server's `dataPolicy` is `redact` and the HL7 v2 field mask ran on the
    /// content. It does not mean the content is de-identified: only the fields listed for the
    /// masked segments are replaced.
    pub redacted: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum StreamInspectResponse {
    Ok(StreamInspectOk),
    Err(ToolError),
    /// A stream the server's `dataPolicy` withholds (`DATA_POLICY_BLOCKED`, or
    /// `BODY_NOT_REDACTABLE` under `redact`): `{oid, class, size, line_count,
    /// content_withheld}` and no content. Free-form JSON, like the other policy refusals.
    Refused(serde_json::Value),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CredentialEntry {
    pub id: String,
    pub username: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisCredentialListOk {
    pub success: bool,
    pub credentials: Vec<CredentialEntry>,
    pub count: usize,
    pub truncated: bool,
    pub total_count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisCredentialListResponse {
    Ok(IrisCredentialListOk),
    Err(ToolError),
}

// ── hl7_schema_inspect / mermaid_class / mermaid_production ─────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct Hl7SegmentField {
    pub field: String,
    pub description: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Hl7SchemaInspectSegmentOk {
    pub success: bool,
    pub schema: String,
    pub segment: String,
    pub fields: Vec<Hl7SegmentField>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct Hl7SchemaInspectStructuresOk {
    pub success: bool,
    pub schema: String,
    pub structures: Vec<String>,
}

/// Two distinct success shapes, not one — segment-level lookup (`fields`) and message-structure
/// listing (`structures`) never appear together. schemars renders a 3-variant untagged enum as a
/// 3-way `oneOf`, same mechanism as the 2-variant `Ok | Err` case elsewhere in this file.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Hl7SchemaInspectResponse {
    Segment(Hl7SchemaInspectSegmentOk),
    Structures(Hl7SchemaInspectStructuresOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct MermaidClassOk {
    pub success: bool,
    pub class: String,
    pub depth: u32,
    /// A `classDiagram`-prefixed Mermaid string, not structured JSON — this is a diagram, not
    /// tabular data.
    pub diagram: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum MermaidClassResponse {
    Ok(MermaidClassOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct MermaidProductionOk {
    pub success: bool,
    pub production: String,
    pub item_count: usize,
    /// A `flowchart TD`-prefixed Mermaid string.
    pub diagram: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum MermaidProductionResponse {
    Ok(MermaidProductionOk),
    Err(ToolError),
}

// ── telemetry_query / telemetry_export_trace ────────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct TelemetryRecord {
    pub tool: String,
    pub success: bool,
    pub duration_ms: u64,
    pub timestamp: String,
    pub session_id: String,
    /// The original call's params — free-form JSON, shaped differently per tool.
    pub params: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TelemetryQueryOk {
    pub records: Vec<TelemetryRecord>,
    pub truncated: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum TelemetryQueryResponse {
    Ok(TelemetryQueryOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct TelemetryExportTraceOk {
    /// `{from, to, via, count, ts}` dispatch-trace records — left as free-form JSON rather than
    /// duplicating `trace_export::aggregate_trace`'s own record struct here.
    pub traces: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum TelemetryExportTraceResponse {
    Ok(TelemetryExportTraceOk),
    Err(ToolError),
}

// ── skill_propose / skill_optimize / skill_share / skill_community_install ─
//
// All four are stubs — every call returns err_json("NOT_IMPLEMENTED", ...) unconditionally, so
// `ToolError` alone (no Ok variant, no oneOf) is the complete, accurate shape. Declaring it now
// means a future real implementation that changes the response shape without updating this file
// gets caught by test_output_schema_shapes-style coverage, instead of silently drifting.

/// `iris_ws_exec`'s only embedded-JSON shape — its error path (stale/unknown session) returns
/// `Err(McpError)` via `?`, which becomes a protocol-level `isError` response outside this
/// schema's scope, not an `err_json` value. Same for `iris_ws_close`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisWsExecResponse {
    pub output: String,
    pub session: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<ExecIdentityReport>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisWsCloseResponse {
    pub closed: bool,
}

// ── resolve_dynamic_dispatch / find_subclass_implementations ───────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct ResolveDynamicDispatchOk {
    pub success: bool,
    pub method_name: String,
    /// Absent on the empty-candidates early-return path, which skips these two fields entirely
    /// rather than nulling them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub package_prefix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    /// `{class, origin, formal_spec, confidence}` objects — left as free-form JSON rather than
    /// duplicating the ObjectScript-generated shape here.
    pub candidates: Vec<serde_json::Value>,
    pub candidate_count: usize,
    pub confidence: f64,
    pub truncated: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum ResolveDynamicDispatchResponse {
    Ok(ResolveDynamicDispatchOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct FindSubclassImplementationsOk {
    pub success: bool,
    pub method_name: String,
    pub base_classes: Vec<String>,
    pub namespace: String,
    /// `{class, formal_spec, confidence}` objects — free-form JSON, same reasoning as
    /// `ResolveDynamicDispatchOk::candidates`.
    pub implementations: Vec<serde_json::Value>,
    pub implementation_count: usize,
    pub confidence: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum FindSubclassImplementationsResponse {
    Ok(FindSubclassImplementationsOk),
    Err(ToolError),
}

// ── skill_describe / skill_search ────────────────────────────────────────────

/// Distinct from `ToolError` — `skill_describe`'s one failure path (`NOT_FOUND`) adds `sources`
/// and `note` fields describing where it looked, per FR-004's "never a bare miss" requirement.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillNotFoundError {
    pub success: bool,
    pub error_code: String,
    pub error: String,
    pub sources: serde_json::Value,
    pub note: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillDescribeOk {
    pub success: bool,
    /// Bundled or synthesized skill metadata — free-form JSON, same reasoning as
    /// `SkillListResponse::skills`.
    pub skill: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum SkillDescribeResponse {
    Ok(SkillDescribeOk),
    Err(SkillNotFoundError),
}

/// `skill_search` has no error path at all — bundled and synthesized skills are both handled
/// gracefully with no IRIS connection, so there's nothing left to fail on. One flat shape.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillSearchResponse {
    pub query: String,
    pub results: Vec<serde_json::Value>,
    pub count: usize,
    pub sources: serde_json::Value,
    pub note: String,
}

// ── iris_get_log ─────────────────────────────────────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGetLogListOk {
    pub success: bool,
    /// Log-entry summaries (id, tool, timestamp, total count) — free-form JSON rather than
    /// duplicating `LogStore::list`'s own summary struct here.
    pub logs: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGetLogPaginatedOk {
    pub success: bool,
    pub log_id: String,
    pub total_count: usize,
    pub offset: usize,
    pub limit: Option<usize>,
    pub has_more: bool,
    pub result: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGetLogFullOk {
    pub success: bool,
    pub log_id: String,
    pub total_count: usize,
    pub result: serde_json::Value,
}

/// Three distinct success shapes, not one — the no-`id` listing path, the `id`+`limit` paginated
/// path, and the `id`-only full-result path never overlap in which fields they carry.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisGetLogResponse {
    List(IrisGetLogListOk),
    Paginated(IrisGetLogPaginatedOk),
    Full(IrisGetLogFullOk),
    Err(ToolError),
}

// ── agent_info / kb / kb_index ───────────────────────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct AgentInfoStatsOk {
    pub success: bool,
    pub skill_count: usize,
    pub session_calls: usize,
    pub learning_enabled: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct AgentInfoHistoryOk {
    pub success: bool,
    pub calls: Vec<serde_json::Value>,
}

/// `what=stats` and `what=history` never share fields — two distinct success shapes, driven by
/// the `what` param, same pattern as `hl7_schema_inspect` and `iris_get_log`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum AgentInfoResponse {
    Stats(AgentInfoStatsOk),
    History(AgentInfoHistoryOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct KbIndexOk {
    pub success: bool,
    pub indexed: usize,
    pub path: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct KbRecallActionOk {
    pub success: bool,
    pub query: String,
    /// `{file, excerpt}` objects built from raw ObjectScript-generated JSON — free-form.
    pub results: serde_json::Value,
}

/// The `kb` tool is action-multiplexed (`action=index` or `action=recall`); `kb_index` is a
/// separate, single-purpose tool that always calls the same underlying handler with
/// `action="index"` hardcoded, so it only ever produces the `Index` shape (plus `ToolError` for
/// the shared `LEARNING_DISABLED` gate) — see `KbIndexResponse` below.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum KbResponse {
    Index(KbIndexOk),
    Recall(KbRecallActionOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum KbIndexResponse {
    Ok(KbIndexOk),
    Err(ToolError),
}

// ── iris_credential_manage / iris_lookup_manage / iris_lookup_transfer ──────

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisCredentialManageOk {
    pub success: bool,
    pub action: String,
    pub id: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisCredentialManageResponse {
    Ok(IrisCredentialManageOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct LookupListTablesOk {
    pub success: bool,
    pub tables: Vec<String>,
    pub count: usize,
    pub truncated: bool,
    pub total_count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct LookupGetOk {
    pub success: bool,
    pub table: String,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct LookupSetOk {
    pub success: bool,
    pub table: String,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct LookupDeleteOk {
    pub success: bool,
    pub table: String,
    pub key: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct LookupListKeysOk {
    pub success: bool,
    pub table: String,
    pub keys: Vec<String>,
    pub count: usize,
}

/// Five distinct success shapes, one per `action` (`list_tables`/`get`/`set`/`delete`/
/// `list_keys`) — none share the same field set.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisLookupManageResponse {
    ListTables(LookupListTablesOk),
    Get(LookupGetOk),
    Set(LookupSetOk),
    Delete(LookupDeleteOk),
    ListKeys(LookupListKeysOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct LookupExportOk {
    pub success: bool,
    pub table: String,
    pub xml: String,
    pub entry_count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct LookupImportOk {
    pub success: bool,
    pub table: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisLookupTransferResponse {
    Export(LookupExportOk),
    Import(LookupImportOk),
    Err(ToolError),
}

// ── iris_list_containers / iris_select_container / iris_start_sandbox ──────

/// No embedded-JSON error path at all — this tool never fails, only reports what it found.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisListContainersResponse {
    pub status: String,
    /// Raw container descriptors from `iris-devtester`/`docker ps` — free-form JSON.
    pub containers: Vec<serde_json::Value>,
    pub workspace_basename: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    pub workspace_config: serde_json::Value,
    pub active_connection: serde_json::Value,
    pub mismatch: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mismatch_hint: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSelectContainerOk {
    pub status: String,
    pub switched: bool,
    pub container: String,
    pub port_superserver: u16,
    pub port_web: u16,
    pub namespace: String,
    pub version: Option<String>,
    pub write_tools_enabled: bool,
}

/// Distinct from `ToolError` — `iris_select_container`'s two failure shapes put the error CODE
/// directly in the `error` field itself (never `error_code`+`error`), and each carries different
/// extra context (`requested`/`available` vs `container`/`port_web`/`message`).
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSelectContainerNotFound {
    pub success: bool,
    pub error: String,
    pub requested: String,
    pub available: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSelectContainerUnreachable {
    pub success: bool,
    pub error: String,
    pub container: String,
    pub port_web: u16,
    pub message: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisSelectContainerResponse {
    Ok(IrisSelectContainerOk),
    NotFound(IrisSelectContainerNotFound),
    Unreachable(IrisSelectContainerUnreachable),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisStartSandboxIdempotentOk {
    pub name: String,
    /// Pulled straight from the container descriptor JSON — free-form, same reasoning as
    /// `IrisListContainersResponse::containers`.
    pub port_superserver: serde_json::Value,
    pub port_web: serde_json::Value,
    pub started: bool,
    pub idempotent: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisStartSandboxStartedOk {
    pub name: String,
    pub port_superserver: serde_json::Value,
    pub port_web: serde_json::Value,
    pub started: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisStartSandboxStartedNoPortsOk {
    pub name: String,
    pub started: bool,
    pub warning: String,
}

/// Three success shapes (idempotent-found / started-with-ports / started-but-not-yet-visible)
/// plus `ToolError` for the `idt` CLI failure paths.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisStartSandboxResponse {
    Idempotent(IrisStartSandboxIdempotentOk),
    Started(IrisStartSandboxStartedOk),
    StartedNoPorts(IrisStartSandboxStartedNoPortsOk),
    Err(ToolError),
}

// ── iris_generate_class / iris_generate_test ────────────────────────────────

/// Shared by both generate tools — an LLM response that failed `validate_cls_syntax` returns
/// this instead of `ToolError` (no `error` field; `raw_llm_output` instead).
#[derive(Debug, Serialize, JsonSchema)]
pub struct GenerateInvalidOutputError {
    pub success: bool,
    pub error_code: String,
    pub raw_llm_output: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGenerateClassOk {
    pub success: bool,
    pub class_name: String,
    pub class_text: String,
    pub compiled: bool,
    pub retried: bool,
    /// The compile errors IRIS returned for the last attempt; empty when it compiled. Absent on
    /// the no-IRIS-connection path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compile_errors: Option<Vec<String>>,
    /// Present only on the no-IRIS-connection path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// `LLM_UNAVAILABLE`/`LLM_TIMEOUT` propagate via `?` as protocol-level `McpError`, outside this
/// schema's scope — the only embedded-JSON failure is the invalid-output case.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisGenerateClassResponse {
    Ok(IrisGenerateClassOk),
    InvalidOutput(GenerateInvalidOutputError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGenerateTestOk {
    pub success: bool,
    pub class_name: String,
    pub test_class_name: String,
    pub test_text: String,
    pub introspected: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisGenerateTestResponse {
    Ok(IrisGenerateTestOk),
    InvalidOutput(GenerateInvalidOutputError),
}

// ── resolve_storage / iris_storage_map / iris_info / iris_table_info ──────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct ResolveStorageOk {
    pub success: bool,
    pub class: String,
    /// `{name, type, data_location, id_location, index_location}` objects — free-form JSON,
    /// values come straight from an SQL query row.
    pub storages: Vec<serde_json::Value>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum ResolveStorageResponse {
    Ok(ResolveStorageOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisStorageMapOk {
    pub success: bool,
    pub model_version: u32,
    pub action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    /// Additional action-specific fields (storage, mermaid, uses, etc.)
    #[serde(flatten)]
    pub rest: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisStorageMapResponse {
    Ok(IrisStorageMapOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisInfoOk {
    pub success: bool,
    pub what: String,
    pub namespace: String,
    /// Shape depends entirely on `what` (raw Atelier REST response body) — free-form JSON.
    pub result: serde_json::Value,
    /// Present only for `what=documents`, where the document list is flattened to a top-level
    /// key and progressive-disclosure truncation (`log_store::apply_truncation`) may apply.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub documents: Option<Vec<serde_json::Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub truncated: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inline_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_count: Option<usize>,
    /// Present only for `what=modified`: how many system databases were left out of `result`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_databases_omitted: Option<u64>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisInfoResponse {
    Ok(IrisInfoOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisTableInfoOk {
    pub success: bool,
    /// Two internal shapes depending on whether the table is class-projected or a plain DDL
    /// table (`type: "class_projection"` vs `"ddl_table"`, differing fields beyond that) — left
    /// as free-form JSON rather than a second nested union, to keep this batch's scope real.
    pub result: serde_json::Value,
}

/// Distinct from `ToolError` — no `error_code` field, just `error` plus `table`/`namespace`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisTableInfoNotFound {
    pub success: bool,
    pub error: String,
    pub table: String,
    pub namespace: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisTableInfoResponse {
    Ok(IrisTableInfoOk),
    NotFound(IrisTableInfoNotFound),
}

// ── iris_doc_search ───────────────────────────────────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocSearchOk {
    pub query: String,
    pub total_hits: u64,
    /// `{title, url, excerpt, breadcrumbs, version, product}` objects — free-form JSON.
    pub hits: Vec<serde_json::Value>,
}

/// Distinct from `ToolError` — no `success`/`error_code` fields at all, just `error` + `hits`
/// (always empty on this path).
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocSearchError {
    pub error: String,
    pub hits: Vec<serde_json::Value>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisDocSearchResponse {
    Ok(IrisDocSearchOk),
    Err(IrisDocSearchError),
}

// ── iris_message_body / iris_business_rule_info / iris_production_diff ─────

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisMessageBodyOk {
    pub success: bool,
    pub message_id: String,
    pub content_type: String,
    pub body: String,
    pub truncated: bool,
    pub actual_size: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_bytes_clamped: Option<bool>,
}

/// `iris_message_body`'s wrapper calls the shared cross-tool policy gate
/// (`crate::policy::gate::dispatch_gate_for`) *before* the impl function this file otherwise models
/// runs at all, and short-circuits with `ok_json(gate)` on a block — a real gap in this file's
/// first pass at this tool's schema, caught while modeling `iris_execute_method` (which calls
/// the same gate) in a later batch. The gate's blocked-response shape genuinely varies by which
/// of its four internal checks fired (env-template, bulk-PHI, global blocklist, PHI-name
/// pattern) — left as free-form JSON rather than a fourth nested union on top of this tool's own
/// two variants; see `PolicyGateBlocked`'s doc comment below for the shared reasoning.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisMessageBodyResponse {
    Ok(IrisMessageBodyOk),
    Err(ToolError),
    GateBlocked(serde_json::Value),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BusinessRuleListOk {
    pub success: bool,
    /// `{name, class_name, kind, rule_type, description, modified}` objects. `kind` is `class`
    /// (an Ens.Rule.Definition subclass, which the Rule Editor opens) or `legacy` (a row of the
    /// pre-2012 Ens.Rule.RuleSet table). Free-form JSON.
    pub rules: Vec<serde_json::Value>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct BusinessRuleGetOk {
    pub success: bool,
    pub name: String,
    /// `class` or `legacy`.
    pub kind: String,
    pub description: serde_json::Value,
    /// For a rule class, `{rule, condition}` per `when`. For a legacy rule set, placeholder `{}`
    /// entries, one per condition, only counted. Free-form JSON.
    pub conditions: Vec<serde_json::Value>,
    /// For a rule class, `{rule, action: {type, property, target, transform, value}}`. For a legacy
    /// rule set, placeholder `{}` entries. Free-form JSON.
    pub actions: Vec<serde_json::Value>,
    /// Rule class only: the RuleAssistClass (`Ens.Rule.GeneralBusinessRuleAssist`,
    /// `EnsLib.MsgRouter.RuleAssist`, ...), null when the class sets none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_type: Option<serde_json::Value>,
    /// Rule class only: the rule type's short name (`general`, `routing`, ...).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_kind: Option<serde_json::Value>,
    /// Rule class only: the context class the conditions are evaluated against.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<serde_json::Value>,
    /// Rule class only: `[{name, effective_begin, effective_end, rules: [{name, disabled, whens:
    /// [{condition, actions}], otherwise}], actions}]`, the tree the Rule Editor shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_sets: Option<Vec<serde_json::Value>>,
}

/// `action=list` and `action=get` never share fields — two distinct success shapes.
/// Same retroactive fix as `IrisMessageBodyResponse` above — this tool's wrapper also calls the
/// shared policy gate before its own logic runs.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisBusinessRuleInfoResponse {
    List(BusinessRuleListOk),
    Get(BusinessRuleGetOk),
    Err(ToolError),
    GateBlocked(serde_json::Value),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ProductionDiffChange {
    pub item_name: String,
    pub item_type: String,
    pub status: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisProductionDiffOk {
    pub success: bool,
    pub in_sync: bool,
    pub changes: Vec<ProductionDiffChange>,
}

/// Same retroactive fix as `IrisMessageBodyResponse` above.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisProductionDiffResponse {
    Ok(IrisProductionDiffOk),
    Err(ToolError),
    GateBlocked(serde_json::Value),
}

// ── iris_execute_method / iris_macro / iris_debug / iris_generate ──────────
// ── skill / skill_community ─────────────────────────────────────────────────

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisExecuteMethodOk {
    pub success: bool,
    pub return_value: String,
}

/// This tool's wrapper calls the shared cross-tool policy gate
/// (`crate::policy::gate::dispatch_gate_for`) before `handle_iris_execute_method` runs — the same
/// gate `iris_message_body`/`iris_business_rule_info`/`iris_production_diff` call, hence the
/// same `GateBlocked` treatment. At least 6 more tools in this codebase call this same gate
/// (`iris_compile`, `iris_execute`, `iris_query`, `iris_source_control`, `iris_global`) — a
/// future batch declaring their schemas must account for it too, not just their own impl
/// function's shape.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisExecuteMethodResponse {
    Ok(IrisExecuteMethodOk),
    Err(ToolError),
    GateBlocked(serde_json::Value),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisMacroListOk {
    pub success: bool,
    pub macros: Vec<String>,
    pub note: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisMacroActionOk {
    pub success: bool,
    pub name: String,
    pub action: String,
    pub namespace: String,
    /// Includes the macro was resolved in; empty for system macros.
    pub includes: Vec<String>,
    /// Include file that defines the macro, e.g. `EnsConstants.inc`.
    pub document: String,
    pub line: i64,
    /// action=definition: the `#define` text, one entry per line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub definition: Option<Vec<String>>,
    /// action=signature: parameter list, e.g. `(x)`; empty for a macro with none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
    /// action=expand: the expansion, one entry per line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expansion: Option<Vec<String>>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisMacroResponse {
    List(IrisMacroListOk),
    Action(IrisMacroActionOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDebugMapIntOk {
    pub success: bool,
    pub error_string: String,
    pub mapping_available: bool,
    /// The class, the method and the line of the method body, `null` when the routine has no
    /// source for the spot.
    pub class_name: Option<String>,
    pub method: Option<String>,
    pub line: Option<i64>,
    /// `Method+line^Class`, empty when there is no mapping.
    pub source_location: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDebugErrorLogsOk {
    pub success: bool,
    pub logs: Vec<serde_json::Value>,
    pub note: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDebugCaptureOk {
    pub success: bool,
    pub capture: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDebugSourceMapOk {
    pub success: bool,
    pub class: String,
    pub mapping: String,
}

/// Distinct from batch 1's `debug_map_int_to_cls`/`debug_source_map` tools — `iris_debug` is a
/// separate implementation in `info.rs`, not a thin dispatcher to those same handlers, so it
/// gets its own response types rather than reusing theirs. Its `DOCKER_REQUIRED` failure path
/// happens to already match `ToolError`'s exact shape (`success`, `error_code`, `error`), so no
/// bespoke error type is needed here, unlike `skill_forget`'s identical-looking case in batch 1.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisDebugResponse {
    MapInt(IrisDebugMapIntOk),
    ErrorLogs(IrisDebugErrorLogsOk),
    Capture(IrisDebugCaptureOk),
    SourceMap(IrisDebugSourceMapOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGenerateTestGenContext {
    /// `%Dictionary.CompiledMethod` query rows — free-form JSON.
    pub methods: serde_json::Value,
    pub suggested_class_name: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGenerateTestGenOk {
    pub success: bool,
    pub gen_type: String,
    pub target_class: String,
    pub namespace: String,
    pub prompt: String,
    pub context: IrisGenerateTestGenContext,
    pub instructions: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGenerateClassGenContext {
    pub existing_classes: Vec<String>,
    pub suggested_package: String,
    pub iris_version: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGenerateClassGenOk {
    pub success: bool,
    pub gen_type: String,
    pub namespace: String,
    pub prompt: String,
    pub context: IrisGenerateClassGenContext,
    pub instructions: String,
}

/// `iris_generate` (the context-provider tool — distinct from the LLM-backed
/// `iris_generate_class`/`iris_generate_test`) has no embedded-JSON error path at all; HTTP
/// failures propagate via `?`. Two success shapes, driven by `gen_type`.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisGenerateResponse {
    Test(IrisGenerateTestGenOk),
    Class(IrisGenerateClassGenOk),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillListActionOk {
    pub success: bool,
    /// `{name, description, usage_count}` objects built from raw `^SKILLS` global data —
    /// free-form JSON.
    pub skills: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillDescribeActionOk {
    pub success: bool,
    pub name: String,
    pub description: String,
    pub body: String,
    /// Parsed from a pipe-delimited `^SKILLS` global value — always a numeric string, never a
    /// JSON number, hence `String` here.
    pub usage_count: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillSearchActionOk {
    pub success: bool,
    pub query: String,
    /// `{name, description}` objects — free-form JSON.
    pub results: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillForgetActionOk {
    pub success: bool,
    pub name: String,
    pub action: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct ProposedSkill {
    pub name: String,
    pub description: String,
    pub body: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillProposeActionOk {
    pub success: bool,
    pub skill: ProposedSkill,
}

/// The `skill` tool (learning-agent skill registry management — distinct from the individual
/// `skill_list`/`skill_describe`/`skill_search`/`skill_forget` tools, which are separate
/// implementations reading `^SKILLS` directly rather than delegating to this one) is
/// action-multiplexed across five shapes, all sharing the same `ToolError` failure convention
/// (`LEARNING_DISABLED`/`NOT_FOUND`/`INSUFFICIENT_HISTORY`/`INVALID_PARAM`).
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum SkillResponse {
    List(SkillListActionOk),
    Describe(SkillDescribeActionOk),
    Search(SkillSearchActionOk),
    Forget(SkillForgetActionOk),
    Propose(SkillProposeActionOk),
    Err(ToolError),
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillCommunityListActionOk {
    pub success: bool,
    /// `{name, description}` objects — free-form JSON.
    pub skills: Vec<serde_json::Value>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct SkillCommunityInstallActionOk {
    pub success: bool,
    pub installed: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum SkillCommunityResponse {
    List(SkillCommunityListActionOk),
    Install(SkillCommunityInstallActionOk),
    Err(ToolError),
}

// ── iris_query ────────────────────────────────────────────────────────────────
//
// One of the five core execution tools (spec 076 US2's CLI delegation target) — deferred out
// of batches 1-6 because it's genuinely one of the largest, highest-variance tools in the
// codebase: four modes (default/select, explain, count, write), three independent gate
// mechanisms ahead of any of them (`dispatch_gate`, `crate::iris::server_manager::policy_gate`,
// `workspace_config::check_role_gate`), and per-mode bespoke error shapes beyond the shared
// `ToolError` convention. Modeled in full rather than left dynamic, since — unlike this file's
// other deferred tools — every branch was actually read this pass.

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisQuerySelectOk {
    pub success: bool,
    /// SQL result rows — free-form JSON, shape depends entirely on the query's own SELECT list.
    pub rows: Vec<serde_json::Value>,
    pub count: usize,
    pub namespace: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisQueryExplainOk {
    pub success: bool,
    pub plan_text: String,
    pub query_hash: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisQueryCountOk {
    pub success: bool,
    pub count: i64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisQueryWriteOk {
    pub success: bool,
    pub rows_affected: i64,
    /// Present only when `force: true` was passed (DML that would otherwise be blocked, run
    /// anyway because write tools are enabled).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub force_ignored: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<ExecIdentityReport>,
}

/// `mode="select"` (the default)'s `SQL_WRITE_BLOCKED` case — a destructive keyword was found
/// without `force: true`. Extends `ToolError`'s fields with `blocked_keyword`, and optionally
/// `force_ignored` (set when `force: true` was passed but write tools aren't enabled, so the
/// override itself was ignored) — too different from plain `ToolError` to reuse it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct SqlWriteBlockedError {
    pub success: bool,
    pub error_code: String,
    pub error: String,
    pub blocked_keyword: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub force_ignored: Option<bool>,
}

/// `mode="write"`'s DDL-keyword-detected case (distinct from the plain `err_json` DDL_NOT_ALLOWED
/// case for statement types `validate_dml_sql` doesn't recognize at all, which matches `ToolError`
/// exactly and needs no separate type).
#[derive(Debug, Serialize, JsonSchema)]
pub struct DdlNotAllowedError {
    pub success: bool,
    pub error_code: String,
    pub error: String,
    pub blocked_keyword: String,
}

/// `mode="write"`'s UPDATE/DELETE rows-affected pre-check limit.
#[derive(Debug, Serialize, JsonSchema)]
pub struct RowsLimitExceededError {
    pub success: bool,
    pub error_code: String,
    pub error: String,
    pub actual_count: i64,
    pub limit: u32,
}

/// The three independent gate mechanisms `iris_query` runs before any mode-specific logic
/// (`dispatch_gate`, `policy_gate` with its own `allowed_categories` field, `check_role_gate`)
/// each produce their own free-form blocked-response JSON — genuinely three different possible
/// shapes, not one. Left dynamic rather than three more nested variants; see `IrisMessageBodyResponse`'s
/// doc comment for the same reasoning applied to a single gate.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisQueryResponse {
    Select(IrisQuerySelectOk),
    Explain(IrisQueryExplainOk),
    Count(IrisQueryCountOk),
    Write(IrisQueryWriteOk),
    SqlWriteBlocked(SqlWriteBlockedError),
    DdlNotAllowed(DdlNotAllowedError),
    RowsLimitExceeded(RowsLimitExceededError),
    Err(ToolError),
    /// `IRIS_UNREACHABLE` on this tool's four HTTP-calling modes goes through
    /// `err_json_with_url`, not plain `err_json` — see `IrisUnreachableWithUrlError`'s doc
    /// comment. Found and added while modeling `iris_compile` (batch 8), which shares the same
    /// helper; this variant was missing from this type's first pass in batch 7. Doesn't change
    /// what actually validates (schemars only emits `additionalProperties: false` under
    /// `#[serde(deny_unknown_fields)]`, which nothing here uses, so the plain `Err(ToolError)`
    /// variant already accepted these responses' extra fields) — this only fixes the schema's
    /// own accuracy as documentation.
    UnreachableWithUrl(IrisUnreachableWithUrlError),
}

// ── iris_compile ──────────────────────────────────────────────────────────────
//
// The second of the five core execution tools (see `IrisQueryResponse`'s doc comment). Three
// sub-paths depending on connection capability and target shape: docker-exec (no Atelier REST
// available), local-file upload+compile, and the normal Atelier `/action/compile` path — each
// with its own success shape and, for the last one, its own progressive-disclosure truncation.

/// Shared by every mode of every core execution tool that reports an unreachable IRIS instance
/// via the `err_json_with_url` helper (`iris_compile`, `iris_query`, and likely `iris_execute`/
/// `iris_test`/`iris_doc` once those are modeled) — adds `attempted_url` and a fixed `hint`
/// string on top of `ToolError`'s three fields, so it doesn't fit `ToolError` exactly despite
/// looking like a minor variant of it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisUnreachableWithUrlError {
    pub success: bool,
    pub error_code: String,
    pub error: String,
    pub attempted_url: String,
    pub hint: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CompileErrorEntry {
    pub severity: String,
    pub code: String,
    pub line: u32,
    pub column: u32,
    pub text: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisCompileDockerExecOk {
    pub success: bool,
    pub target: String,
    pub namespace: String,
    pub method: String,
    pub output: String,
    /// `"off"` when the compile-time gate was switched off for the target server (R4a D9);
    /// absent when it was on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compile_time_gate: Option<String>,
    /// Where the switch came from, `<from> <file>`; present with `compile_time_gate`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compile_time_gate_source: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisCompileLocalPathOk {
    pub success: bool,
    pub target: String,
    pub uploaded_from: String,
    pub targets_compiled: usize,
    pub namespace: String,
    pub errors: Vec<CompileErrorEntry>,
    /// Always `[]` on this path today — the local-file upload branch never populates warnings,
    /// only errors — but modeled as a real array rather than a fixed empty one, since nothing
    /// stops a future change from populating it the way the main compile path already does.
    pub warnings: Vec<serde_json::Value>,
    pub console: Vec<String>,
    /// `"off"` when the compile-time gate was switched off for the target server (R4a D9);
    /// absent when it was on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compile_time_gate: Option<String>,
    /// Where the switch came from, `<from> <file>`; present with `compile_time_gate`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compile_time_gate_source: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisCompileOk {
    pub success: bool,
    pub target: String,
    pub targets_compiled: usize,
    pub namespace: String,
    pub errors: Vec<CompileErrorEntry>,
    pub warnings: Vec<CompileErrorEntry>,
    /// Raw Atelier compile console lines — free-form JSON (normally strings, but sourced
    /// directly from the HTTP response body rather than something this code constructs).
    pub console: Vec<serde_json::Value>,
    /// Present only for a successful, non-wildcard, single-target compile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_uri: Option<String>,
    /// Progressive disclosure (`log_store::apply_truncation`) — present whenever the
    /// errors+warnings count was checked against the threshold, which is every response on
    /// this path (unlike `debug_get_error_logs`'s community-edition fallback, there's no early
    /// return here that skips the check).
    pub truncated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inline_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_count: Option<usize>,
    /// `"off"` when the compile-time gate was switched off for the target server (R4a D9);
    /// absent when it was on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compile_time_gate: Option<String>,
    /// Where the switch came from, `<from> <file>`; present with `compile_time_gate`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compile_time_gate_source: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisCompileResponse {
    DockerExec(IrisCompileDockerExecOk),
    LocalPath(IrisCompileLocalPathOk),
    Ok(IrisCompileOk),
    Err(ToolError),
    UnreachableWithUrl(IrisUnreachableWithUrlError),
    GateBlocked(serde_json::Value),
}

// ── iris_test ─────────────────────────────────────────────────────────────────
//
// The third of the five core execution tools. No policy gate here — unlike `iris_query`/
// `iris_compile`, `iris_test` never calls `dispatch_gate`/`policy_gate`/`check_role_gate`, so
// there's no `GateBlocked` variant to add. Its complexity is elsewhere: parsing free-text
// `%UnitTest.Manager` RunTest stdout into structured pass/fail results, an optional coverage
// sub-run wrapping the whole thing, and a `NO_TESTS_FOUND` case IRIS itself doesn't distinguish
// from "zero test methods ran" at the protocol level — this code has to infer it.

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisTestCase {
    pub name: String,
    pub class_name: String,
    pub status: String,
    /// Always `null` today — stdout parsing recovers pass/fail and a failure message, but not
    /// per-method timing. Modeled as `Option<u64>`, not a fixed null, in case that changes.
    pub duration_ms: Option<u64>,
    pub failure_message: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisTestSuite {
    pub name: String,
    pub tests: usize,
    pub failures: u64,
    /// Always `0` — this code never distinguishes a suite-level error from a failure.
    pub errors: u64,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisTestOk {
    pub success: bool,
    pub total: u64,
    pub passed: u64,
    pub failed: u64,
    /// Always `0` at the top level too — see `IrisTestSuite::errors`.
    pub errors: u64,
    /// Always `0` — this tool never skips individual test methods.
    pub skipped: u64,
    pub duration_ms: Option<u64>,
    pub path: String,
    /// Full per-test-case detail (nested under each suite) is stored here, retrievable via
    /// `iris_get_log` — this response carries only the suite-level summary.
    pub log_id: String,
    pub pattern: String,
    pub namespace: String,
    pub test_suites: Vec<IrisTestSuite>,
    /// Present only when `coverage: true` was passed — the `mode=report` result from the
    /// coverage monitor `iris_test` itself started/stopped around the run. Tightened from
    /// `serde_json::Value` once `iris_coverage`'s own schema landed (batch 12) —
    /// `IrisCoverageReportResult` deliberately narrows to just the two shapes `mode=report`
    /// can actually produce, not the full 5-variant `IrisCoverageResponse` (which also
    /// covers check/run/start/stop, none reachable from here).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coverage: Option<IrisCoverageReportResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<Box<ExecIdentityReport>>,
}

/// Distinct from `ToolError` — adds a `namespace` field.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisTestNamespaceNotFoundError {
    pub success: bool,
    pub error_code: String,
    pub error: String,
    pub namespace: String,
}

/// The "pattern matched no test classes" case — IRIS creates a synthetic 1-failure suite at the
/// path-separator level rather than reporting this as a real error, so this code has to infer
/// it from an empty parsed-method list and report it as its own shape: `ToolError`'s three
/// fields plus a pattern-shape-aware `hint`, echoed `pattern`/`namespace`, and zeroed counts.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisTestNoTestsFoundError {
    pub success: bool,
    pub error_code: String,
    pub error: String,
    pub hint: String,
    pub pattern: String,
    pub namespace: String,
    pub total: u64,
    pub passed: u64,
    pub failed: u64,
    pub path: String,
    pub source: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisTestResponse {
    Ok(IrisTestOk),
    NamespaceNotFound(IrisTestNamespaceNotFoundError),
    NoTestsFound(IrisTestNoTestsFoundError),
    Err(ToolError),
}

// ── iris_execute ──────────────────────────────────────────────────────────────
//
// The fourth core execution tool. Same three gate mechanisms as `iris_query`/`iris_compile`.
// Two genuinely different success shapes depending on which path actually ran (`method:
// "http"` vs `method: "docker"`) — the HTTP path carries the service-account routing
// diagnostics (`auth_user`/`service_account_env`) and the `%ctx` session carrier
// (`session_state`); the docker fallback path carries neither, since it always runs as the
// primary connection's own identity and has no session support.

/// Who ran the agent's code (spec 141, R2): present on every tool that runs it. `user` is what IRIS
/// reported (`$USERNAME`, the terminal's `IAD-ID:` marker or the WebSocket probe) when `verified`,
/// else the user name iad sent.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ExecIdentityReport {
    pub user: String,
    /// `service_account_env`, `service_account_server`, `primary` or `os_user_opt_in`.
    pub source: String,
    /// `atelier`, `docker_exec_local`, `docker_exec_ssh` or `ws_terminal`.
    pub path: String,
    pub verified: bool,
    /// The pool name of the server it ran on; `default` for the default connection.
    pub server: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisExecuteHttpOk {
    pub success: bool,
    pub output: String,
    pub namespace: String,
    pub method: String,
    /// The identity this call actually authenticated as — always present, distinct from
    /// `error_code`'s absence-means-success convention, so callers can observe service-account
    /// routing on every HTTP-path call, not just failures.
    pub auth_user: String,
    /// Empty string when `IRIS_SERVICE_USERNAME` isn't configured, not omitted — this is a
    /// diagnostic field, not an optional one.
    pub service_account_env: String,
    /// Present only when the executed code's own output looked like an ObjectScript runtime
    /// error (`ERROR: `/`ERROR($ZERROR): ` prefix) — `success` is `false` in that case, but the
    /// code path is otherwise identical to a normal completion, hence no separate error type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    /// Present only when `use_session: true` was passed — the opaque Base64 `%ctx` carrier
    /// token to round-trip on the next call.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sql_translated: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translated_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation_warning: Option<Vec<String>>,
    /// Present only when the call asked for a `timeout` above the 600 s cap on a run over HTTP:
    /// the timeout that applied.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout_effective_s: Option<u64>,
    /// Who ran the code. `auth_user` and `service_account_env` repeat part of it and are removed
    /// in 1.8.0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<ExecIdentityReport>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisExecuteDockerOk {
    pub success: bool,
    pub output: String,
    pub namespace: String,
    pub method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sql_translated: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translated_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub translation_warning: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<ExecIdentityReport>,
}

/// The `%ctx` session carrier's own fatal-error path (bad token, restore failure, serialize
/// failure) — takes priority over normal output processing on the HTTP path, and carries the
/// same routing diagnostics `IrisExecuteHttpOk` does, on top of `ToolError`'s three fields.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisExecuteSessionError {
    pub success: bool,
    pub error_code: String,
    pub error: String,
    pub namespace: String,
    pub method: String,
    pub auth_user: String,
    pub service_account_env: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<ExecIdentityReport>,
}

/// The docker-fallback path's `DOCKER_REQUIRED` case — reported as `HTTP_EXECUTION_FAILED`
/// instead, since HTTP (not docker) is the primary path and its real failure is the actual
/// cause; carries the original HTTP error as `http_error` on top of `ToolError`'s three fields.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisExecuteHttpExecutionFailedError {
    pub success: bool,
    pub error_code: String,
    pub error: String,
    pub http_error: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisExecuteResponse {
    Http(IrisExecuteHttpOk),
    Docker(IrisExecuteDockerOk),
    SessionError(IrisExecuteSessionError),
    HttpExecutionFailed(IrisExecuteHttpExecutionFailedError),
    Err(ToolError),
    GateBlocked(serde_json::Value),
}

// ── iris_doc ───────────────────────────────────────────────────────────────────
//
// The fifth and last core execution tool, and the largest by mode count: get, put,
// delete, head, fragment, compiled, list, insert, delete_lines — plus a top-level
// elicitation-resume path handled before mode dispatch (so it works uniformly for
// put and the two surgical-edit modes). No gate calls at all (`grep` confirms — like
// `iris_test`, not like `iris_query`/`iris_compile`/`iris_execute`), so no `GateBlocked`
// variant.
//
// Every single-document read/write mode (get/put/delete/head/fragment/compiled) shares
// one required-name guard (`require_name`) whose JSON happens to already match
// `ToolError`'s three fields exactly, so MISSING_PARAMS across all of them reuses it
// rather than a bespoke type.
//
// The two batch paths (`names` non-empty on get/delete) are deliberately modeled with
// `serde_json::Value` entries rather than a nested per-item oneof: each entry is itself
// `{name, content}` on success or `{name, error}` on failure, decided per-document, and
// the outer response is unconditionally `success: true` even when every entry failed —
// the real status lives inside each entry. A oneof-of-oneof here would cost more schema
// complexity than it documents.

/// mode=get, single document.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocGetOk {
    pub success: bool,
    pub name: String,
    pub content: String,
    /// Atelier's per-document ETag/timestamp, empty string if the server didn't send one.
    pub timestamp: String,
}

/// mode=get with `names` set (batch fetch, concurrent). Always `success: true` at this
/// level — see the module-level note on why per-document outcomes live inside `documents`
/// instead of here.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocGetBatchOk {
    pub success: bool,
    /// Each entry is `{name, content}` (fetched) or `{name, error}` (failed) — see the
    /// module doc comment for why this stays `Value` rather than a nested oneof.
    pub documents: Vec<serde_json::Value>,
}

/// The SCM checkout confirmation dialog — returned by mode=put and, with the extra
/// edit-annotation fields populated, by mode=insert/mode=delete_lines when the target
/// document needs checkout before either can write. Resume by calling again with
/// `elicitation_id` + `elicitation_answer: "yes"|"no"`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocElicitationRequired {
    pub success: bool,
    pub elicitation_required: bool,
    pub elicitation_id: String,
    pub message: String,
    pub options: Vec<String>,
    /// Present only when this dialog was raised from mode=insert or mode=delete_lines
    /// (`annotate_edit` merges the pending edit's metadata onto the dialog response so a
    /// caller resuming it can still see what edit is about to happen).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inserted_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines_added: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_start: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_end: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines_removed: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
}

/// The shared "a write actually landed" shape — covers mode=put (with or without
/// `compile: true`), an elicitation-resume write, and a successful mode=insert/
/// mode=delete_lines edit, all via the same optional annotation fields. Keeping these
/// as one struct rather than four separate ones reflects what the code actually does:
/// `do_write`'s core success JSON gets progressively more fields merged onto it
/// (`annotate_edit`) depending on which caller invoked it, never fewer.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocWriteOk {
    /// `true` unless `compile: true` was passed and the compile itself failed — in that
    /// case the write landed but `success` reports the compile outcome, not plain "write
    /// happened", and `compile_errors` explains why.
    pub success: bool,
    pub name: String,
    pub open_uri: String,
    /// `"off"` when the compile-time gate was switched off for the target server (R4a D9);
    /// absent when it was on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compile_time_gate: Option<String>,
    /// Where the switch came from, `<from> <file>`; present with `compile_time_gate`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compile_time_gate_source: Option<String>,
    /// `true` if the class had an explicit Storage block that got stripped before writing
    /// (see `allow_storage_regeneration` on the request).
    pub storage_stripped: bool,
    /// Present only when `compile: true` was passed on the write.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compiled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compile_errors: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compile_console: Option<Vec<String>>,
    /// Present only when this write was reached via an elicitation resume
    /// (`elicitation_id`/`elicitation_answer: "yes"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resumed: Option<bool>,
    /// Present only when this write came from mode=insert or mode=delete_lines.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inserted_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines_added: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_start: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_end: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines_removed: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
    /// Post-write line count, re-fetched fresh so a chained surgical edit has authoritative
    /// numbers (IRIS renumbers .cls source on save). Present on a surgical-edit or resumed
    /// write when the re-fetch itself succeeded; absent if the write succeeded but the
    /// immediate re-fetch failed (rare — `finalize_edit` swallows that failure rather than
    /// turning a landed write into an error).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_lines: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}

/// mode=delete, single document.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocDeleteOk {
    pub success: bool,
    pub name: String,
}

/// mode=delete with `names` set (batch). Unlike batch-get, `success` here does reflect the
/// real outcome (`errors.is_empty()`) — partial failure is visible at the top level, not
/// just per-entry.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocDeleteBatchOk {
    pub success: bool,
    pub deleted: Vec<String>,
    /// Each entry is `{name, error}`.
    pub errors: Vec<serde_json::Value>,
}

/// mode=head.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocHeadOk {
    pub success: bool,
    pub name: String,
    pub exists: bool,
    /// The ETag header, empty string if absent — same convention as mode=get's `timestamp`.
    pub timestamp: String,
}

/// mode=fragment: a 1-based inclusive line-range read.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocFragmentOk {
    pub success: bool,
    pub name: String,
    pub lines: Vec<String>,
    /// The actual (post-clamp) start/end, which may differ from the request if it ran past
    /// end-of-file.
    pub start: i64,
    pub end: i64,
    /// `true` if `end` (or `start`) had to be clamped to fit the document.
    pub clamped: bool,
    pub total_lines: i64,
}

/// mode=compiled: the INT form of a compiled document.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocCompiledOk {
    pub success: bool,
    pub name: String,
    /// The derived IRIS routine name the INT form was read from (e.g. `MyApp.Patient.1`
    /// for a `.cls`).
    pub routine: String,
    /// Always `"INT"` — `OBJ` is accepted as a request value but not yet implemented.
    pub category: String,
    pub content: String,
    pub total_lines: i64,
}

/// mode=list: glob-matched docnames.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocListOk {
    pub success: bool,
    pub documents: Vec<IrisDocListEntry>,
    pub count: i64,
    /// `true` if the real match count exceeded `max_results` and the list was truncated.
    pub truncated: bool,
    pub namespace: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocListEntry {
    pub name: String,
    pub category: String,
    pub ts: String,
}

/// The `STALE_CONTENT` refusal from mode=insert (positional) or mode=delete_lines when the
/// live document no longer matches the caller's `expected` text at the targeted line(s).
/// Extends `ToolError`'s three fields with the exact divergence, so a caller can decide
/// whether to re-fetch-and-retry or investigate further, without re-fetching blind first.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocStaleContentError {
    pub success: bool,
    pub error_code: String,
    pub error: String,
    /// 1-based line number of the first divergence.
    pub line: i64,
    pub expected_line: String,
    pub actual_line: String,
}

/// A rare failure path: mode=insert/mode=delete_lines already fetched the document,
/// computed the diff, and called through to the actual write — which then failed
/// (`SCM_REJECTED`, an HTTP error, or a requested `compile: true` failing) after the edit
/// was already known. `annotate_edit` merges the edit metadata onto the failure the same
/// way it does onto a success, so these carry the same optional annotation fields as
/// `IrisDocWriteOk` on top of `ToolError`'s three.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisDocEditFailedError {
    pub success: bool,
    pub error_code: String,
    pub error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inserted_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines_added: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_start: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted_end: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lines_removed: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisDocResponse {
    Get(IrisDocGetOk),
    GetBatch(IrisDocGetBatchOk),
    ElicitationRequired(IrisDocElicitationRequired),
    WriteOk(IrisDocWriteOk),
    Delete(IrisDocDeleteOk),
    DeleteBatch(IrisDocDeleteBatchOk),
    Head(IrisDocHeadOk),
    Fragment(IrisDocFragmentOk),
    Compiled(IrisDocCompiledOk),
    List(IrisDocListOk),
    StaleContent(IrisDocStaleContentError),
    EditFailed(IrisDocEditFailedError),
    Err(ToolError),
}

// ── iris_coverage ────────────────────────────────────────────────────────────
//
// A fourth error-shape convention, distinct from `ToolError`: this tool's own local
// `err_json` helper uses `message`, not `error`, as the free-text field name
// (`{success, error_code, message}`). No gate calls. mode=check's success case is a fifth
// convention on top of that — it has no `success` field at all, using `ok: true` instead
// (mirrors `IrisDocSearchError`'s precedent of a tool inventing its own top-level marker).
//
// The ObjectScript-side output protocol is pipe-delimited text, not JSON, parsed by
// `parse_check_output`/`parse_coverage_output` — both have a JSON-passthrough branch
// (`trimmed.starts_with('{')`) explicitly for feeding test fixtures directly; real IRIS
// output is never JSON-shaped, so that branch is not modeled as a schema variant.
//
// mode=run and mode=check both merge extra fields onto their parsed result — including
// onto an *error* result, unconditionally, not just onto success — so `IrisCoverageError`
// carries all of those extras as optional rather than needing a per-mode error type.
// mode=report calls the exact same coverage-result parser as mode=run but skips the merge
// entirely, which is why `IrisCoverageRunOk`'s run-specific fields are optional: report's
// success case is the same shape with them simply absent.

/// mode=check success: `{ok: true, ...}`, not `{success: true, ...}` — this tool's own
/// invention, kept as-is rather than normalized, since this is documenting the real shape.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisCoverageCheckOk {
    pub ok: bool,
    /// Always `"ready"` when `ok` is true.
    pub bbsiz_state: String,
    pub testcoverage_available: bool,
    /// Present only when `testcoverage_available` is `false`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub testcoverage_hint: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisCoverageClassEntry {
    pub class: String,
    /// The first of the class's routines; `routines` lists them all.
    pub routine: String,
    /// Every routine the class compiled to (`Pkg.Cls.0`, `Pkg.Cls.1`, ...), counted together.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub routines: Option<Vec<String>>,
    pub hit: i64,
    pub total: i64,
    /// `null` when no lines were counted (0 of 0): that is not 0% coverage.
    pub pct: Option<f64>,
    /// Present when `pct` is `null`, saying why.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// mode=run and mode=report success (report's own success is this same shape with the
/// run-only fields absent — see the module note on why they're optional here).
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisCoverageRunOk {
    pub success: bool,
    /// `null` when no lines were counted at all.
    pub total_pct: Option<f64>,
    pub hits: i64,
    pub total: i64,
    pub classes: Vec<IrisCoverageClassEntry>,
    /// mode=run only, and only when `target_pct` was passed on the request. `null` when there is no
    /// figure to judge (0 of 0 lines) or the run threw (`partial`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meets_target: Option<bool>,
    /// mode=run only: a line of the run threw. The figures are what was collected before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partial: Option<bool>,
    /// The text of what threw, when `partial`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_pct: Option<f64>,
    /// mode=run only — always present there, absent on mode=report (no merge step).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub testcoverage_available: Option<bool>,
    /// mode=run only, and only when `cobertura_path` was requested but the TestCoverage
    /// IPM package isn't installed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cobertura_skipped: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisCoverageStartOk {
    pub success: bool,
    pub started: bool,
    pub routines: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisCoverageStopOk {
    pub success: bool,
    pub stopped: bool,
}

/// The one error shape shared by every mode (`MISSING_PARAM`, `NO_CLASSES`,
/// `INVALID_ACTION`, `SQL_ERROR`, `MONITOR_IN_USE`, `BBSIZ_NOT_CONFIGURED`,
/// `IRIS_EXECUTE_ERROR`, `PARSE_ERROR`, `IRIS_UNREACHABLE`) — note `message`, not `error`
/// (see the module note). The trailing fields are mode-specific merge extras, all optional
/// since which ones (if any) appear depends on which mode produced this error and whether
/// that mode's merge step ran at all.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisCoverageError {
    pub success: bool,
    pub error_code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// mode=check's `BBSIZ_NOT_CONFIGURED` only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<String>,
    /// mode=run only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meets_target: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cobertura_skipped: Option<String>,
    /// mode=check or mode=run, when their merge step ran (a raw transport failure that
    /// short-circuits before the merge has neither this nor `testcoverage_hint`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub testcoverage_available: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub testcoverage_hint: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisCoverageResponse {
    CheckOk(IrisCoverageCheckOk),
    RunOk(IrisCoverageRunOk),
    StartOk(IrisCoverageStartOk),
    StopOk(IrisCoverageStopOk),
    Err(IrisCoverageError),
}

/// The narrower shape of just `mode=report`'s two possible outcomes — used as the type of
/// `IrisTestOk::coverage`, which always calls `iris_coverage` with `mode: "report"`
/// internally. See that field's doc comment for why this exists instead of reusing the
/// full `IrisCoverageResponse` (whose other three variants can never appear there).
#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisCoverageReportResult {
    Ok(IrisCoverageRunOk),
    Err(IrisCoverageError),
}

// ── iris_global ─────────────────────────────────────────────────────────────
//
// Read/write/kill/list on raw IRIS globals. Fires `dispatch_gate` (PHI + system-blocklist
// checks) before any IRIS call, so has a `GateBlocked` variant. Same `message`-not-`error`
// convention as `iris_coverage`'s own local `err_json` — a distinct type from that tool's
// `IrisCoverageError` even though the field name matches, since neither tool's extra fields
// apply to the other.
//
// Each action's success shape is genuinely different, not variations on one struct: set/kill
// return only `{success: true}` (nothing else to report), get(subtree=false) returns a single
// value, get(subtree=true) returns a node list, and list returns a subscript list — so these
// stay as four separate structs rather than one with many `Option`s that would never actually
// vary together.

/// action=get, `subtree` not set (or `false`): a single node read.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGlobalGetOk {
    pub success: bool,
    pub defined: bool,
    /// `null` when `defined` is `false`.
    pub value: Option<String>,
    /// The elements when `value` is a non-empty `$List` (`null` for an element with no value);
    /// absent otherwise. `value` is the raw bytes either way (#254).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list: Option<Vec<Option<String>>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGlobalSubtreeNode {
    pub path: String,
    pub value: String,
    /// As in a single-node `get`: the elements when `value` is a non-empty `$List` (#254).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list: Option<Vec<Option<String>>>,
}

/// action=get with `subtree: true`: a descendant-node walk via `$Query`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGlobalSubtreeOk {
    pub success: bool,
    pub nodes: Vec<IrisGlobalSubtreeNode>,
    pub node_count: i64,
    /// `true` if the walk hit `max_nodes` (or its internal 5-second safety timeout — the two
    /// are not distinguished in the response; see the ObjectScript generator's own comment on
    /// why a time-truncated walk conservatively reports `false` unless the node cap was also
    /// hit).
    pub truncated: bool,
}

/// action=set or action=kill: nothing more to report than that the write landed.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGlobalWriteOk {
    pub success: bool,
}

/// action=list: subscript values one level below the given reference.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGlobalListOk {
    pub success: bool,
    pub subscripts: Vec<String>,
    pub truncated: bool,
}

/// The general error shape (`INVALID_PARAMS`, `IRIS_UNREACHABLE`, `IRIS_EXECUTE_ERROR`,
/// `INVALID_ACTION`) — `message`, not `error` (see the module note).
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGlobalError {
    pub success: bool,
    pub error_code: String,
    pub message: String,
}

/// `INVALID_SUBSCRIPT`: a requested subscript failed the allowlist regex. Extends the
/// general error shape with which subscript failed and the pattern it was checked against,
/// so a caller can tell a rejected-input error apart from an IRIS-side failure without
/// parsing `message`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisGlobalInvalidSubscriptError {
    pub success: bool,
    pub error_code: String,
    pub message: String,
    pub subscript: String,
    pub pattern: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisGlobalResponse {
    Get(IrisGlobalGetOk),
    Subtree(IrisGlobalSubtreeOk),
    Write(IrisGlobalWriteOk),
    List(IrisGlobalListOk),
    InvalidSubscript(IrisGlobalInvalidSubscriptError),
    Err(IrisGlobalError),
    GateBlocked(serde_json::Value),
}

// ── iris_source_control ──────────────────────────────────────────────────────
//
// SCM status/menu/checkout/execute via `%Studio.SourceControl.Interface`, plus a
// top-level elicitation-resume path (same pattern as `iris_doc`'s pre-dispatch resume).
// Fires all three gate mechanisms (`dispatch_gate`, `server_manager::policy_gate`,
// `check_role_gate` for checkout/execute) ahead of the real work — like the five core
// execution tools, not like `iris_test`/`iris_doc`/`iris_coverage`. Back on `ToolError`'s
// own `error` convention (not the `message` variant `iris_coverage`/`iris_global` use).
//
// action=execute has two distinct confirmation-dialog shapes depending on the SCM
// provider's `UserAction` response: a yes/no dialog (`options`) or a free-text prompt
// (`input_type: "text"`) — modeled as one struct with both fields optional rather than
// two, since they're the same `elicitation_required` envelope with a different follow-up
// mechanism, not two different outcomes.

/// action=status. `owner`/`checked_out_at` are `None` when not applicable — `checked_out_at`
/// specifically is populated only via the native-provider-notice fallback path (some SCM
/// providers short-circuit the structured probe with their own "checked out by user 'x'…
/// updated at …" message before the `SCMSTATUS` sentinel is ever written); the primary path
/// never has a timestamp to report.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSourceControlStatusOk {
    pub success: bool,
    pub controlled: bool,
    pub editable: bool,
    pub locked: bool,
    pub checked_out_by_me: bool,
    pub owner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked_out_at: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSourceControlMenuAction {
    pub id: String,
    pub label: String,
    /// Always `true` — disabled menu items are filtered out before this list is built.
    pub enabled: bool,
}

/// action=menu. Never fails outright — a transport error or empty response degrades to
/// an empty `actions` list rather than an error result.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSourceControlMenuOk {
    pub success: bool,
    pub document: String,
    pub actions: Vec<IrisSourceControlMenuAction>,
}

/// action=checkout, completed without needing a confirmation dialog (`UserAction` returned
/// action code 0, and the follow-up `AfterUserAction` commit succeeded).
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSourceControlCheckoutOk {
    pub success: bool,
    pub document: String,
    /// Always `true` — a checkout that didn't land is an error result, not `editable: false`.
    pub editable: bool,
}

/// A completed action with no further confirmation needed — shared by action=execute's
/// action-code-0 case and by the elicitation-resume path once the confirmed action commits.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSourceControlActionOk {
    pub success: bool,
    pub document: String,
    pub action_id: String,
}

/// The confirmation dialog raised by action=checkout or action=execute when the SCM
/// provider's `UserAction` requires user input before proceeding. Resume by calling again
/// with `elicitation_id` + `answer`.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSourceControlElicitationRequired {
    pub success: bool,
    pub elicitation_required: bool,
    pub elicitation_id: String,
    pub message: String,
    /// Present for a yes/no confirmation dialog (`UserAction` code 1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
    /// Present for a free-text prompt (`UserAction` code 7) — always `"text"` — instead of
    /// `options`, never both.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_type: Option<String>,
}

/// action=status's specific `SCM_UNAVAILABLE`: no `SCMSTATUS` sentinel was found and the
/// native-provider-notice fallback didn't match either. Extends `ToolError` with the raw
/// (truncated) IRIS output, so the actual cause — a `<PROTECT>`, an auth banner, an empty
/// body — is diagnosable instead of flattened into an opaque message.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSourceControlStatusUnavailableError {
    pub success: bool,
    pub error_code: String,
    pub error: String,
    pub raw_output: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisSourceControlResponse {
    Status(IrisSourceControlStatusOk),
    Menu(IrisSourceControlMenuOk),
    Checkout(IrisSourceControlCheckoutOk),
    Action(IrisSourceControlActionOk),
    ElicitationRequired(IrisSourceControlElicitationRequired),
    StatusUnavailable(IrisSourceControlStatusUnavailableError),
    Err(ToolError),
    GateBlocked(serde_json::Value),
}

// ── iris_containers ──────────────────────────────────────────────────────────
//
// A pure dispatcher (Merged toolset only, like `iris_global`/`iris_source_control`'s
// neighbors above) — `action: list|select|start` calls straight through to
// `iris_list_containers`/`iris_select_container`/`iris_start_sandbox` respectively and
// returns exactly what they return, so this response type is just those three tools' own
// already-declared shapes, composed, plus this dispatcher's own `INVALID_ACTION` for
// anything else. No new struct needed — reusing the real shapes here is more accurate than
// re-describing them.

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisContainersResponse {
    List(IrisListContainersResponse),
    Select(IrisSelectContainerResponse),
    Start(IrisStartSandboxResponse),
    Err(ToolError),
}

// ── iris_interop_query ───────────────────────────────────────────────────────
//
// A `what: logs|queues|messages` dispatcher over three simple SQL-backed lookups
// (`Ens_Util.Log`, `Ens.Queue_Enumerate()`, `Ens.MessageHeader`) — all three success shapes
// carry their row data as raw `serde_json::Value` (the SQL query result's `result.content`
// array, passed through verbatim), the same "genuinely dynamic" carve-out used for other
// tools' raw query-result fields, since modeling arbitrary SQL row shapes precisely isn't
// possible. All three sub-actions share one error convention (plain `ToolError`), including
// the "no connection" case — `iris_arc()` returning `None` maps to `IRIS_UNREACHABLE` here,
// not a distinct shape.

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisInteropLogsOk {
    pub success: bool,
    pub logs: serde_json::Value,
    pub count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisInteropQueuesOk {
    pub success: bool,
    pub queues: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisInteropMessagesOk {
    pub success: bool,
    pub messages: serde_json::Value,
    pub count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisInteropQueryResponse {
    Logs(IrisInteropLogsOk),
    Queues(IrisInteropQueuesOk),
    Messages(IrisInteropMessagesOk),
    Err(ToolError),
}

// ── iris_production_item ─────────────────────────────────────────────────────
//
// An `action: enable|disable|get_settings|set_settings` dispatcher against a single
// production config item. Three genuinely different success shapes, one per action group
// (enable/disable share one, get_settings and set_settings each have their own) — all
// errors funnel through the shared `err_json`/`ToolError` convention (`ITEM_NOT_FOUND`,
// `NO_PRODUCTION`, `UPDATE_FAILED`, `INTEROP_ERROR`, `IRIS_UNREACHABLE`, `INVALID_PARAMS`,
// `INVALID_ACTION`).

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisProductionItemEnableOk {
    pub success: bool,
    pub item: String,
    pub enabled: bool,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisProductionItemSettingsOk {
    pub success: bool,
    pub item: String,
    pub settings: std::collections::HashMap<String, String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisProductionItemSetSettingsOk {
    pub success: bool,
    pub item: String,
    /// Always `"Settings updated and production updated"`.
    pub message: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisProductionItemResponse {
    EnableDisable(IrisProductionItemEnableOk),
    GetSettings(IrisProductionItemSettingsOk),
    SetSettings(IrisProductionItemSetSettingsOk),
    Err(ToolError),
}

// ── iris_production ──────────────────────────────────────────────────────────
//
// An `action: status|start|stop|update|check|recover|get_autostart|set_autostart`
// dispatcher over the whole production lifecycle. Several actions turn out to share one
// success shape exactly rather than needing their own struct: start/stop/recover all
// report only `{success, state}` (just a different state string — `"Running"` or
// `"Stopped"`), and get_autostart/set_autostart both report
// `{success, namespace, autostart_enabled, production}`. All errors funnel through
// `ToolError` (`NO_PRODUCTION`, `INTEROP_ERROR`, `IRIS_UNREACHABLE`, `INVALID_ACTION`).

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisProductionStatusOk {
    pub success: bool,
    pub production: String,
    pub state: String,
    pub state_code: i64,
}

/// Shared by action=start, action=stop, and action=recover — each reports only which
/// state the production landed in, nothing else.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisProductionStateOk {
    pub success: bool,
    /// `"Running"` (start/recover) or `"Stopped"` (stop).
    pub state: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisProductionUpdateOk {
    pub success: bool,
    /// Always `"Production updated"`.
    pub message: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisProductionNeedsUpdateOk {
    pub success: bool,
    pub needs_update: bool,
}

/// Shared by action=get_autostart and action=set_autostart — same fields either way,
/// reflecting the resulting state after either reading or changing it.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisProductionAutostartOk {
    pub success: bool,
    pub namespace: String,
    pub autostart_enabled: bool,
    /// `null` when `autostart_enabled` is `false`.
    pub production: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisProductionResponse {
    Status(IrisProductionStatusOk),
    State(IrisProductionStateOk),
    Update(IrisProductionUpdateOk),
    NeedsUpdate(IrisProductionNeedsUpdateOk),
    Autostart(IrisProductionAutostartOk),
    Err(ToolError),
}

// ── iris_admin ────────────────────────────────────────────────────────────────
//
// The largest dispatcher of all 90 tools: 13 read/write actions in `admin.rs`
// (namespace/database/user/role/webapp management, %SYS-scoped) plus 5 read-only
// observability actions in `observability.rs` (view_locks/view_processes/journal_search/
// namespace_mappings/database_status). No gate calls at all — write actions are permitted
// or refused entirely by the `IRIS_ADMIN_TOOLS` env var (`ADMIN_WRITE_DISABLED` via
// `ToolError`), not the shared `dispatch_gate`/`policy_gate`/`check_role_gate` machinery
// the interop dispatchers use.
//
// Several list-shaped actions pass SQL row values straight through with no Rust-side type
// coercion at all (`r["Name"]`, `r["Enabled"]`, …) — those per-entry fields stay
// `serde_json::Value`, the same convention as `iris_interop_query`'s raw rows. Actions whose
// Rust code does parse/coerce a value (booleans from `!= "0"`, floats via `.parse()`) get a
// real typed field instead.
//
// Three of the seven write actions collapse pairwise into one shared success shape each,
// since create/update/delete only differ in which single identifying field they report:
// create_user/update_user/delete_user all report `{success, action, username}`;
// create_namespace/delete_namespace report `{success, action, name}`; create_webapp/
// delete_webapp report `{success, action, path}`.

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminNamespaceEntry {
    pub name: serde_json::Value,
    pub code_database: serde_json::Value,
    pub data_database: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminListNamespacesOk {
    pub success: bool,
    pub namespaces: Vec<IrisAdminNamespaceEntry>,
    pub count: usize,
}

/// action=list_databases' entry shape — distinct from action=database_status's own
/// `IrisAdminDatabaseStatusEntry` below (same dispatcher, two different underlying IRIS
/// queries, two different sets of columns).
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminDatabaseEntry {
    pub directory: String,
    pub mounted: bool,
    pub size_mb: f64,
    pub max_size_mb: f64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminListDatabasesOk {
    pub success: bool,
    pub databases: Vec<IrisAdminDatabaseEntry>,
    pub count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminUserEntry {
    pub name: serde_json::Value,
    pub full_name: serde_json::Value,
    pub enabled: serde_json::Value,
    pub roles: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminListUsersOk {
    pub success: bool,
    pub users: Vec<IrisAdminUserEntry>,
    pub count: usize,
    /// `true` if the real user count exceeded the 100-row cap.
    pub truncated: bool,
    pub total_count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminRoleEntry {
    pub name: serde_json::Value,
    pub description: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminListRolesOk {
    pub success: bool,
    pub roles: Vec<IrisAdminRoleEntry>,
    pub count: usize,
    pub truncated: bool,
    pub total_count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminWebappEntry {
    pub path: serde_json::Value,
    pub namespace: serde_json::Value,
    pub dispatch_class: serde_json::Value,
    pub enabled: serde_json::Value,
    /// `"REST"` or `"CSP"` — computed in Rust (from the `Type` column when numeric, else
    /// inferred from whether `dispatch_class` is set), unlike the sibling fields above.
    #[serde(rename = "type")]
    pub type_: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminListWebappsOk {
    pub success: bool,
    pub webapps: Vec<IrisAdminWebappEntry>,
    pub count: usize,
    pub truncated: bool,
    pub total_count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminListUserRolesOk {
    pub success: bool,
    pub username: String,
    pub roles: Vec<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminGetWebappOk {
    pub success: bool,
    pub path: String,
    pub namespace: String,
    pub dispatch_class: String,
    pub enabled: bool,
    #[serde(rename = "type")]
    pub type_: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminCheckPermissionOk {
    pub success: bool,
    pub resource: String,
    pub permission: String,
    pub granted: bool,
    /// The currently connected user (`IRIS_USERNAME`), not the resource owner.
    pub user: String,
}

/// Shared by action=create_user, action=update_user, and action=delete_user.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminUserActionOk {
    pub success: bool,
    /// `"create_user"`, `"update_user"`, or `"delete_user"`.
    pub action: String,
    pub username: String,
}

/// Shared by action=create_namespace and action=delete_namespace.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminNamespaceActionOk {
    pub success: bool,
    /// `"create_namespace"` or `"delete_namespace"`.
    pub action: String,
    pub name: String,
}

/// Shared by action=create_webapp and action=delete_webapp.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminWebappActionOk {
    pub success: bool,
    /// `"create_webapp"` or `"delete_webapp"`.
    pub action: String,
    pub path: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminLockEntry {
    pub resource: String,
    pub owner_pid: String,
    pub lock_type: String,
    pub lock_mode: String,
    pub owner_username: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminViewLocksOk {
    pub success: bool,
    pub locks: Vec<IrisAdminLockEntry>,
    pub count: usize,
}

/// action=view_processes' per-process fields are raw SQL column values with no Rust-side
/// coercion — except when `dataPolicy=redact` replaces `username`/`client_node_name`/
/// `client_ip` with the literal string `"[REDACTED]"` in place of whatever the column held,
/// so those three fields can be either a raw SQL value or that literal depending on the
/// request's `dataPolicy`. All five stay `serde_json::Value` to cover both.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminProcessEntry {
    pub pid: serde_json::Value,
    pub username: serde_json::Value,
    pub namespace: serde_json::Value,
    pub state: serde_json::Value,
    pub client_node_name: serde_json::Value,
    pub client_ip: serde_json::Value,
    pub routine: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminViewProcessesOk {
    pub success: bool,
    pub processes: Vec<IrisAdminProcessEntry>,
    pub count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminJournalRecordEntry {
    pub global_ref: String,
    pub transaction_id: String,
    pub operation: String,
    pub timestamp: String,
    pub value: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminJournalSearchOk {
    pub success: bool,
    pub records: Vec<IrisAdminJournalRecordEntry>,
    pub count: usize,
    /// `true` when the walk stopped before the end of the journal file; `truncated_reason` says why.
    pub truncated: bool,
    /// `max_records` (more records match than were returned, capped at 1000), `scan_cap`
    /// (200,000 records read) or `time_cap` (20 s); `null` when the walk reached the end of the
    /// journal or the end of the time range.
    pub truncated_reason: Option<String>,
    /// How many journal records the walk read.
    pub scanned: u64,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminNamespaceMappingEntry {
    pub name: serde_json::Value,
    pub database: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminNamespaceMappings {
    pub globals: Vec<IrisAdminNamespaceMappingEntry>,
    pub packages: Vec<IrisAdminNamespaceMappingEntry>,
    pub routines: Vec<IrisAdminNamespaceMappingEntry>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminNamespaceMappingsOk {
    pub success: bool,
    pub namespace: String,
    pub mappings: IrisAdminNamespaceMappings,
}

/// action=database_status' entry shape — distinct from action=list_databases'
/// `IrisAdminDatabaseEntry` above (see that struct's doc comment).
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminDatabaseStatusEntry {
    pub name: String,
    pub directory: String,
    pub mounted: bool,
    pub status: String,
    pub free_space_mb: f64,
    pub read_only: bool,
    /// The mirror set name, or `"none"` if not mirrored.
    pub mirror_state: String,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisAdminDatabaseStatusOk {
    pub success: bool,
    pub databases: Vec<IrisAdminDatabaseStatusEntry>,
    pub count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisAdminResponse {
    ListNamespaces(IrisAdminListNamespacesOk),
    ListDatabases(IrisAdminListDatabasesOk),
    ListUsers(IrisAdminListUsersOk),
    ListRoles(IrisAdminListRolesOk),
    ListWebapps(IrisAdminListWebappsOk),
    ListUserRoles(IrisAdminListUserRolesOk),
    GetWebapp(IrisAdminGetWebappOk),
    CheckPermission(IrisAdminCheckPermissionOk),
    UserAction(IrisAdminUserActionOk),
    NamespaceAction(IrisAdminNamespaceActionOk),
    WebappAction(IrisAdminWebappActionOk),
    ViewLocks(IrisAdminViewLocksOk),
    ViewProcesses(IrisAdminViewProcessesOk),
    JournalSearch(IrisAdminJournalSearchOk),
    NamespaceMappings(IrisAdminNamespaceMappingsOk),
    DatabaseStatus(IrisAdminDatabaseStatusOk),
    Err(ToolError),
}

// ── extract_message_map_routing ─────────────────────────────────────────────
//
// Deferred in batch 4 pending closer reading — the third response path (BPL/DTL) turned
// out to be two, not one: a compiled class is checked for BPL/DTL superclass first
// (`detect_bpl_dtl_routing`), and only falls through to the MessageMap XData path when
// that check finds neither (or itself fails to resolve — a query/export/parse failure
// there is not an error condition, it just means "not BPL/DTL, try MessageMap" and control
// continues rather than returning early).
//
// The MessageMap and BPL paths' route entries are structurally identical
// (`{message_type, method, confidence}`) despite being built in two different places (raw
// JSON assembled inside the generated ObjectScript for MessageMap; a `serde_json::json!` in
// Rust for BPL) — one shared `ExtractMessageMapRoute` struct for both, rather than two
// coincidentally-identical ones.

#[derive(Debug, Serialize, JsonSchema)]
pub struct ExtractMessageMapRoute {
    pub message_type: String,
    pub method: String,
    /// `0.9` for a MessageMap route (declarative, exact), `0.8` for a BPL-derived route
    /// (inferred from `Call` steps — inherently softer evidence).
    pub confidence: f64,
}

/// The class is a MessageMap router (an XData block, not BPL/DTL).
#[derive(Debug, Serialize, JsonSchema)]
pub struct ExtractMessageMapOk {
    pub success: bool,
    pub class_name: String,
    pub namespace: String,
    /// Always `true` here — the `false` case (an XData block with no message map at all)
    /// is reported as `NOT_FOUND` instead of a success with this flag false, so it never
    /// actually appears in a real response.
    pub has_message_map: bool,
    pub routes: Vec<ExtractMessageMapRoute>,
    pub route_count: usize,
}

/// The class extends `Ens.BusinessProcessBPL` — routes are derived from `Call` steps.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ExtractMessageMapBplOk {
    pub success: bool,
    pub class_name: String,
    pub namespace: String,
    /// Always `"bpl"`.
    pub kind: String,
    pub routes: Vec<ExtractMessageMapRoute>,
    pub route_count: usize,
    /// Present only when the BPL flow used `$classmethod`-style dynamic dispatch anywhere —
    /// a signal that the derived `routes` may be incomplete (dispatch targets resolved at
    /// runtime aren't visible to this static `Call`-step scan).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The class extends `Ens.DataTransformDTL` — DTLs have no message routing of their own,
/// only a fixed source/target class pair, so `routes` is always empty here.
#[derive(Debug, Serialize, JsonSchema)]
pub struct ExtractMessageMapDtlOk {
    pub success: bool,
    pub class_name: String,
    pub namespace: String,
    /// Always `"dtl"`.
    pub kind: String,
    pub source_class: String,
    pub target_class: String,
    /// Always empty.
    pub routes: Vec<ExtractMessageMapRoute>,
    /// Always `0`.
    pub route_count: usize,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum ExtractMessageMapRoutingResponse {
    MessageMap(ExtractMessageMapOk),
    Bpl(ExtractMessageMapBplOk),
    Dtl(ExtractMessageMapDtlOk),
    Err(ToolError),
}

// ── iris_search ──────────────────────────────────────────────────────────────
//
// Full-text search via Atelier REST v2, with a sync-first / async-poll-fallback path
// (many IRIS servers answer `/action/search` synchronously even for slow wildcard
// searches; others defer via a `workId` to poll). No gate calls. `INVALID_PARAMS` (a bad
// `category` or `limit`) is a plain `ToolError`; the other two JSON error
// shapes — `SCOPE_REQUIRED` (no `documents` scope given — a namespace-wide
// grep would time out server-side) and `SEARCH_TIMEOUT` (the 5-minute poll deadline
// elapsed) — both extending `ToolError` with the same `query` field, so one shared struct
// covers both rather than `ToolError` itself. A genuine HTTP/network failure on the async
// POST fallback surfaces as a real `McpError` (`rmcp::ErrorData::internal_error`), not a
// JSON body — same as other tools' `?`-propagated transport failures, and for the same
// reason not part of this output schema (the schema describes `CallToolResult` content,
// not a protocol-level error response).
//
// Per-result fields (`document`/`line`/`member`/`content`) are raw passthroughs of
// whatever Atelier returned for that match — no Rust-side type coercion — so they stay
// `serde_json::Value`.

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSearchResultEntry {
    pub document: serde_json::Value,
    pub line: serde_json::Value,
    pub member: serde_json::Value,
    pub content: serde_json::Value,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSearchOk {
    pub success: bool,
    pub query: String,
    pub results: Vec<IrisSearchResultEntry>,
    /// Total match count (matches, not documents — one document with 5 matches counts as 5).
    pub total_found: usize,
    /// `true` if `results` exceeded the inline threshold (default 30, `IRIS_INLINE_SEARCH`)
    /// and got truncated — retrieve the rest via `iris_get_log` using `log_id`.
    pub truncated: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log_id: Option<String>,
    /// Present only when `truncated` is `true` — how many of `total_count` are inline.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inline_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_count: Option<usize>,
    /// The most matches Atelier was asked for (`max`), 200 unless the call set `limit`.
    pub limit: u32,
    /// `true` when Atelier stopped at `limit`, so there may be more matches than `results`.
    pub limit_reached: bool,
    /// Present only when `limit_reached` is `true`: what to do about it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

/// `SCOPE_REQUIRED` or `SEARCH_TIMEOUT` — both extend `ToolError` with the original `query`,
/// so a caller retrying after either failure doesn't have to thread it through separately.
#[derive(Debug, Serialize, JsonSchema)]
pub struct IrisSearchScopedError {
    pub success: bool,
    pub error_code: String,
    pub error: String,
    pub query: String,
}

#[derive(Debug, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum IrisSearchResponse {
    Ok(IrisSearchOk),
    ScopedErr(IrisSearchScopedError),
    /// `INVALID_PARAMS`: a `category` or `limit` out of range, refused before any search.
    Err(ToolError),
}

// ── check_config ──────────────────────────────────────────────────────────────
//
// The 90th and last tool. Deliberately saved for last across this spec's batches — it was
// this suite's own "known tool without a schema yet" negative-control example (batches 10
// through this one), picked because it genuinely never fails (no IRIS call at all — reads
// only in-process state) yet is the single most heterogeneous response in the whole tool
// surface: a handful of always-present base fields, two conditionally-appended top-level
// fields, and a `server_manager` section whose own shape depends on whether Server Manager
// settings exist at all.
//
// No error path exists — the tool's own description states it plainly ("Always succeeds
// — never returns IRIS_UNREACHABLE"), confirmed by reading the full body: there is no
// `err_json` call anywhere in `check_config`. So this is a single-shape response type, using
// `schema_for_output` directly rather than `oneof_output_schema`, the same as any other
// single-shape tool.

/// Mirrors `ConnectionSource` (defined in `mod.rs`, without a `JsonSchema` derive) —
/// duplicated here rather than adding the derive to the real type, consistent with this
/// module's "output-schema-only, never constructed at runtime" design.
#[derive(Debug, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CheckConfigConnectionSource {
    ConfigFile,
    EnvVars,
    IrisSelectContainer,
    AutoDiscovered,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckConfigCapabilities {
    pub private_web_server: bool,
    pub atelier_rest: bool,
    /// `"atelier"` or `"docker_exec"`.
    pub compile_path: String,
    /// Present only when Atelier REST is available and a non-default web path prefix was
    /// detected.
    pub webgateway_url: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckConfigServerManagerPolicy {
    pub allow: Option<Vec<String>>,
    /// `"dev"`, `"test"`, or `"live"`.
    pub mcp_template: Option<String>,
    /// `"block"`, `"allow"`, or `"redact"`.
    pub data_policy: Option<String>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckConfigServerManagerServer {
    pub name: String,
    pub host: String,
    pub port: u16,
    /// `true` if this is the currently active connection.
    pub active: bool,
    /// `"resolved"`, `"not_configured"`, or `"error"`.
    pub credential_status: String,
    pub policy: Option<CheckConfigServerManagerPolicy>,
}

/// The `server_manager` section — always present on the response, but `servers` only when
/// InterSystems Server Manager settings actually exist (`available: true`). Modeled as one
/// struct with an optional field rather than a 2-variant enum, since `available` and
/// `servers` always appear or vanish together — the same "appears/disappears as a unit"
/// reasoning behind this module's other optional-field groupings.
#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckConfigServerManager {
    pub available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub servers: Option<Vec<CheckConfigServerManagerServer>>,
}

#[derive(Debug, Serialize, JsonSchema)]
pub struct CheckConfigOk {
    pub connected: bool,
    pub connection_source: CheckConfigConnectionSource,
    /// Empty string when `connected` is `false`.
    pub host: String,
    /// `52773` (the IRIS default) even when disconnected — this is not evidence of a real
    /// connection on that port.
    pub port: u64,
    /// Empty string when `connected` is `false`.
    pub namespace: String,
    /// Present only for a Docker-discovered connection.
    pub container: Option<String>,
    /// The file the connection came from. Set only for a file that names a `host` or a `container`.
    pub config_file: Option<String>,
    /// A configuration file that was read and names neither, so it chose no connection.
    pub config_file_named_no_target: Option<String>,
    /// Says why that file is not `config_file`, and what chose the connection instead.
    pub config_file_warning: Option<String>,
    /// Set when a workspace file named a host other than this machine or `IRIS_HOST`'s server, so
    /// the environment's `IRIS_USERNAME`/`IRIS_PASSWORD` were not sent to it. Says what to do.
    pub credentials_withheld: Option<String>,
    /// ISO 8601, e.g. `"2026-08-17T12:00:00Z"`.
    pub config_loaded_at: Option<String>,
    pub iris_version: Option<String>,
    /// Which build of this server is answering. Written into the response body since v1.0.0 and
    /// advertised first in the tool's own description, but absent from this struct until 085 —
    /// the declared contract omitted the field it told you to read.
    pub server_version: String,
    /// The effective write gate. Read from the same `GateResolution` enforcement reads, so this
    /// field and an actual write attempt cannot disagree.
    pub write_tools_enabled: bool,
    /// What decided `write_tools_enabled` (085 FR-004). An operator who sees a value they did not
    /// declare gets the reason from one field instead of from a bug report.
    pub write_tools_source: crate::tools::write_gate::GateSource,
    /// The effective destructive tier. Accepted as a config key since v1.0.0 and never reported
    /// until 085.
    pub destructive_tools_enabled: bool,
    /// What decided `destructive_tools_enabled`. `inferred_default` means nothing declared it —
    /// the tier is off until asked for, and is never inferred from `SystemMode` or the namespace.
    pub destructive_tools_source: crate::tools::write_gate::GateSource,
    /// Where the server watches for `.iris-agentic-dev.toml` hot-reload — write a config
    /// file to this exact path to switch connections mid-session without a restart.
    pub config_watch_path: Option<String>,
    /// Whether TLS certificate validation is on for the default connection's requests (#127).
    /// `false` means its certificates are not checked at all, which nothing else in the output
    /// would tell you: a bad cert produces no complaint anywhere. Each pool member's setting and
    /// where it came from are under `tls`.
    pub tls_verify: bool,
    /// `{default: {tls_verify, source}, servers: {<name>: {tls_verify, source}}}`. `source` is
    /// `default` (nothing turned checks off), `launch_env`, `config_file`, `servers_json` or
    /// `server_manager`. Spec 141, FR-022.
    pub tls: serde_json::Value,
    /// `{skipped: [{port, reason}]}`: listeners the last localhost scan did not send credentials
    /// to because they showed no sign of being IRIS (spec 141, FR-024).
    pub discovery: serde_json::Value,
    /// `"strict"` when the scratch-class tools are refused and unlisted (`read_only = "strict"`
    /// in any file, or `IAD_READ_ONLY=strict`), else `"off"`.
    pub read_only: String,
    /// The file or launch setting that asked for strict; `null` when it is off.
    pub read_only_from: Option<String>,
    /// `"local"` (the default) or `"iris"`: telemetry always goes to the local JSONL file, and
    /// `iris` adds the `^IRISDEV("telemetry")` global where the call's server allows it. Operator
    /// opt-in only: `telemetry_sink = "iris"` in the operator file or `IAD_TELEMETRY_SINK=iris`.
    pub telemetry_sink: String,
    /// `{checkin, disconnect}`: whether the operator turned on `IRIS_SCM_ALLOW_CHECKIN` (CheckIn)
    /// and `IRIS_SCM_ALLOW_DISCONNECT` (Disconnect and Reconnect). Each is its own switch
    /// (spec 141 T198).
    pub scm_opt_ins: serde_json::Value,
    pub objectscript_workspace: Option<String>,
    pub capabilities: CheckConfigCapabilities,
    /// The tools no category gate judges: the explicit exemption list. Every other tool has a
    /// category, and a tool with none is judged as `execute` and `admin` by the environment
    /// template and `allow`.
    pub ungated_tools: Vec<String>,
    /// Present only when the last config-file parse attempt failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_parse_error: Option<String>,
    /// Present only when connected via fallback discovery (no explicit config file or env
    /// vars) — a hint that the agent may be attached to the wrong IRIS instance.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fallback_warning: Option<String>,
    pub server_manager: CheckConfigServerManager,
    /// Which files were read (spec 141): the operator file, and the workspace-layer file with its
    /// trust state. Shape: `contracts/check-config.schema.json`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_sources: Option<serde_json::Value>,
    /// Which skills directory replaced the embedded skills, and whether a working-directory one was
    /// left unread (spec 141 FR-027): `{override_dir, override_kind, local_skills, ignored_dir}`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skills: Option<serde_json::Value>,
    /// One entry per server: every policy part with its value, where it came from and the ids of
    /// the set-aside items that touched it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effective_policy: Option<serde_json::Value>,
    /// `{enabled, from, file, set_aside}` for the default server's compile-time gate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compile_time_gate: Option<serde_json::Value>,
    /// Settings iad read and did not act on, each with a stable id, the reason and what lifts it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set_aside: Option<Vec<serde_json::Value>>,
    /// Values iad corrected or did not understand, and files that did not parse.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub config_errors: Option<Vec<String>>,
    /// Who the agent's code runs as, per path and per server (spec 141, R2): `service_account`,
    /// `os_user_opt_in` (with the workspace-file settings iad ignored), `paths`, `servers` and the
    /// `tools` covered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<serde_json::Value>,
    /// The local audit log: its `path`, and whether it keeps payload text (`payloads`: `sizes` or
    /// `full`). Only the operator can choose `full` (spec 141, FR-028).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audit: Option<serde_json::Value>,
}
