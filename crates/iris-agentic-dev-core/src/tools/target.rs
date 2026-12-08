//! The one place a call's target server is resolved and every gate runs on it (spec 141, R1).
//!
//! Until 1.7.0 each handler picked its own connection and ran whichever gates it carried against
//! the default connection's policy, whatever `server` said. [`IrisTools::dispatch_gated`] resolves
//! the target once, builds a [`ResolvedCall`] holding that server's connection, effective policy,
//! role, write gates and identity, runs every gate on it, and hands the handler the result through
//! a task-local whose accessors fail closed.
//!
//! Two tails share the pipeline. The MCP server's tail is the tool router; the CLI's and the
//! tests' is [`IrisTools::call_gated`], a match on the tool name. The CLI cannot build the
//! `RequestContext` the router needs, so the router and the name match are two tails of one
//! function, not two copies of the gates.

use crate::elicitation::Origin;
use crate::iris::config_sources::{ConfigSnapshot, SetAsideItem};
use crate::iris::connection::{DiscoverySource, IrisConnection, SystemMode};
use crate::iris::workspace_config::{
    check_role_gate, ConnectionPolicy, ConnectionRole, McpTemplate, ToolCategory,
};
use crate::policy::effective::{implied_template, EffectivePolicy};
use crate::tools::exec::{
    self, decide_identity, needs_service_account, os_user_opt_in, ExecRoute, IdentityDecision,
    IdentityInputs, IdentitySource, IdentityTarget, OptInSource, RouteTarget,
};
use crate::tools::write_gate::{
    self, classify, effective_category, member_needs_mode, operator_env_gates, tool_class,
    GateResolution, MemberDeclaration, TargetKind, TargetSource, WriteClass,
};
use crate::tools::{err_result, resolve_namespace, IrisTools};
use rmcp::model::CallToolResult;
use rmcp::ErrorData as McpError;
use serde_json::{json, Map, Value};
use std::future::Future;
use std::sync::Arc;

/// The error code of an accessor read outside a pipeline scope.
pub const ERR_TARGET_NOT_RESOLVED: &str = "TARGET_NOT_RESOLVED";

/// An elicitation id answered through a tool other than the one that opened it.
pub const ERR_ELICITATION_NOT_FOUND: &str = "ELICITATION_NOT_FOUND";

/// An elicitation id answered with a `server` other than the one that opened it.
pub const ERR_ELICITATION_SERVER_MISMATCH: &str = "ELICITATION_SERVER_MISMATCH";

/// Who runs the call on the target (R1 D9; R2 owns the execution paths).
#[derive(Clone)]
pub enum ExecIdentity {
    /// The connection's own account.
    Primary,
    /// The restricted service account, with its own HTTP client and cookie jar.
    Service {
        conn: Arc<IrisConnection>,
        client: Arc<reqwest::Client>,
        user: String,
        source: IdentitySource,
    },
    /// A service account is configured and unusable for this target; the call must be refused.
    Refused { code: &'static str, reason: String },
}

/// One server a call acts on, with everything the gates judge it by.
#[derive(Clone)]
pub struct ResolvedServer {
    /// The pool name; for the default connection the Server Manager name, else `default`.
    pub key: String,
    pub is_default: bool,
    /// `None` when the server is not connected. The gates still answer (085 FR-012).
    pub conn: Option<Arc<IrisConnection>>,
    /// The namespace this call acts in: the argument, else the connection's.
    pub namespace: String,
    /// The policy the gates read; never absent. An undeclared template is resolved from the
    /// server's system mode.
    pub policy: ConnectionPolicy,
    /// The same policy with where each part came from, for refusals and `check_config`.
    pub effective: EffectivePolicy,
    pub set_aside: Vec<SetAsideItem>,
    pub role: ConnectionRole,
    /// The `[instance.*]` key, for messages.
    pub instance: String,
    pub gates: GateResolution,
    pub identity: ExecIdentity,
    /// Where the docker leg of this target runs (R2 section 2).
    pub route: ExecRoute,
    /// The operator allowed running as the container's OS user when the login guard cannot work.
    pub os_user_opt_in: Option<OptInSource>,
    /// A `[policy.<key>]` section exists or the template is not `dev`: the server is audited.
    pub audited: bool,
}

/// What the pipeline resolved for one call.
#[derive(Clone)]
pub struct ResolvedCall {
    pub tool: String,
    /// The classification, or the pending entry's on an elicitation resume.
    pub class: WriteClass,
    pub categories: Vec<ToolCategory>,
    pub kind: TargetKind,
    /// Why the call's server leg is not run, for a tool that falls back to what it holds without
    /// it ([`write_gate::falls_back_to_bundled`]): the policy refused it or the configuration does
    /// not parse. `{error_code, kind, lift, server, message}`.
    pub server_leg_skipped: Option<Value>,
    pub primary: ResolvedServer,
    /// The second server of `compare_*`.
    pub others: Vec<ResolvedServer>,
    pub config: Arc<ConfigSnapshot>,
}

impl ResolvedServer {
    /// The server's data policy as the tools that scrub or refuse bulk data read it.
    pub fn data_policy_name(&self) -> &'static str {
        use crate::iris::workspace_config::DataPolicy;
        match self.policy.data_policy {
            Some(DataPolicy::Allow) => "allow",
            Some(DataPolicy::Redact) => "redact",
            _ => "block",
        }
    }
}

/// The stricter of a server's data policy and the one the caller named. A caller can narrow what
/// the server allows and never widen it; a missing or unknown value is `block`.
pub fn narrow_data_policy(server: &'static str, caller: Option<&str>) -> &'static str {
    fn rank(p: &str) -> u8 {
        match p {
            "allow" => 0,
            "redact" => 1,
            _ => 2,
        }
    }
    let caller = caller.unwrap_or("block");
    if rank(caller) > rank(server) {
        match rank(caller) {
            1 => "redact",
            _ => "block",
        }
    } else {
        server
    }
}

impl ResolvedCall {
    /// Every server the call acts on, the primary first.
    pub fn servers(&self) -> impl Iterator<Item = &ResolvedServer> {
        std::iter::once(&self.primary).chain(self.others.iter())
    }
}

tokio::task_local! {
    /// The call in progress. Set by `dispatch_gated` around the tail.
    pub(crate) static CALL_TARGET: Arc<ResolvedCall>;
}

/// The tool of the call in progress and the file or launch setting that made it strict read-only,
/// or `None` when it is not strict or no call is in progress.
pub(crate) fn call_read_only_source() -> Option<(String, String)> {
    CALL_TARGET
        .try_with(|t| {
            t.config
                .read_only_source()
                .map(|from| (t.tool.clone(), from))
        })
        .ok()
        .flatten()
}

/// The tool, server and class of the call in progress, for an elicitation entry it opens.
pub fn current_origin() -> Option<Origin> {
    CALL_TARGET
        .try_with(|t| Origin {
            tool: t.tool.clone(),
            target_key: if t.primary.is_default {
                None
            } else {
                Some(t.primary.key.clone())
            },
            class: t.class,
        })
        .ok()
}

/// The compile-time gate's switch for the target server (R4a D9) and where its value came from.
#[derive(Debug, Clone)]
pub struct CompileGate {
    /// `true` is the default: documents are scanned for code that runs while they compile.
    pub on: bool,
    /// `<from> <file>`, as a put or compile response reports it.
    pub source: String,
}

impl CompileGate {
    fn of(server: &ResolvedServer) -> Self {
        let part = &server.effective.compile_gate;
        let source = match &part.file {
            Some(f) => format!("{} {}", part.from.as_str(), f.to_string_lossy()),
            None => part.from.as_str().to_string(),
        };
        Self {
            on: part.value,
            source,
        }
    }

    /// Say in `response` that this call ran with the gate off (spec edge case 5). An on gate adds
    /// nothing.
    pub fn note_if_off(&self, response: &mut Value) {
        if self.on {
            return;
        }
        response["compile_time_gate"] = json!("off");
        response["compile_time_gate_source"] = json!(self.source);
    }
}

/// The compile-time gate switch of the call in progress. Fails closed outside a pipeline scope.
pub fn compile_gate() -> Result<CompileGate, McpError> {
    CALL_TARGET
        .try_with(|t| CompileGate::of(&t.primary))
        .map_err(|_| not_resolved())
}

/// The storage-globals gate on a class document about to be written, judged against the target's
/// blocklist. A fixed rule for code-storage globals, so it runs whatever the compile-time gate's
/// switch says. Fails closed outside a pipeline scope.
pub fn storage_globals_refusal(doc: &str, content: &str) -> Result<Option<Value>, McpError> {
    CALL_TARGET
        .try_with(|t| {
            crate::policy::storage_globals_gate::check_storage_globals(
                content,
                doc,
                &t.primary.effective.global_blocklist.value,
                &t.primary.key,
            )
        })
        .map_err(|_| not_resolved())
}

/// The error a handler sees when it reads its target outside a pipeline scope.
fn not_resolved() -> McpError {
    McpError::internal_error(
        format!(
            "{ERR_TARGET_NOT_RESOLVED}: no call is in progress. A handler read its target outside \
             the pipeline, or from a spawned task that does not carry the scope."
        ),
        None,
    )
}

/// A [`McpError`] seen from [`IrisTools::call_gated`], which reports errors as text.
pub(crate) struct GatedError(pub String);

impl From<McpError> for GatedError {
    fn from(e: McpError) -> Self {
        GatedError(format!("{e:?}"))
    }
}

/// Why resolution stopped before any gate ran.
enum Early {
    /// A refusal, sent to the caller as an error result.
    Refused(CallToolResult),
    /// A protocol-level error, sent as is (an unknown server).
    Error(McpError),
}

impl From<McpError> for Early {
    fn from(e: McpError) -> Self {
        Early::Error(e)
    }
}

fn input_refusal(code: &str, message: String) -> Early {
    match err_result(json!({ "success": false, "error_code": code, "error": message })) {
        Ok(r) => Early::Refused(r),
        Err(e) => Early::Error(e),
    }
}

/// The body of the `READ_ONLY_STRICT` refusal. `from` names the file or launch setting that asked
/// for strict read-only.
/// The refusal a one-shot command gets under `read_only = "strict"`, or `None` when strict is off.
///
/// The CLI commands that compile a scratch class (`capability-matrix`, `benchmark`) do not go
/// through the MCP server's pipeline, so they ask the same configuration the pipeline would: the
/// operator file, the project file and `IAD_READ_ONLY`, read the way `for_cli` reads them. The body
/// is the one the MCP server returns for a scratch-class tool, with its `refusal` object.
pub fn cli_strict_refusal(tool: &str) -> Option<Value> {
    let inputs = crate::iris::config_sources::LoadInputs::from_process(None, None);
    let snapshot = crate::iris::config_sources::ConfigSnapshot::load(&inputs);
    let from = snapshot.read_only_source()?;
    Some(crate::policy::refusal::classify_refusal(
        read_only_strict_body(tool, &from),
        "default",
        &[],
    ))
}

/// A gate's answer as a JSON body.
fn result_body(result: &CallToolResult) -> Value {
    result
        .structured_content
        .clone()
        .or_else(|| {
            result
                .content
                .iter()
                .find_map(|c| c.as_text())
                .and_then(|t| serde_json::from_str(&t.text).ok())
        })
        .unwrap_or_else(|| json!({}))
}

/// The part of a refusal (or a configuration error) a caller needs to know why a call's server
/// leg was not run: the code, the kind and what lifts it when the refusal carries them.
fn skipped_leg(body: &Value) -> Value {
    json!({
        "error_code": body["error_code"],
        "kind": body["refusal"]["kind"],
        "lift": body["refusal"]["lift"],
        "server": body["refusal"]["server"],
        "message": body["message"].as_str().or_else(|| body["error"].as_str()),
    })
}

fn read_only_strict_body(tool: &str, from: &str) -> Value {
    json!({
        "success": false,
        "error_code": write_gate::ERR_READ_ONLY_STRICT,
        "error": format!(
            "{tool} runs through a scratch class that iad compiles on the server, and read-only \
             mode is strict ({from}), so it is off. Tools that compile nothing still work."
        ),
        "tool": tool,
        "read_only_from": from,
    })
}

/// Why a bundled-skill reader's server leg was skipped under strict read-only. It compiles nothing:
/// it would read `^SKILLS` through the container's terminal.
fn strict_reader_body(tool: &str, from: &str) -> Value {
    json!({
        "success": false,
        "error_code": write_gate::ERR_READ_ONLY_STRICT,
        "error": format!(
            "{tool} would read the server's ^SKILLS through the container's terminal, and \
             read-only mode is strict ({from}), so iad runs nothing on the server and only the \
             bundled skills were searched."
        ),
        "tool": tool,
        "read_only_from": from,
    })
}

/// Two URLs name one instance when scheme, host, port and prefix agree; `localhost`, `127.0.0.1`
/// and `::1` are one host.
pub fn same_instance(a: &str, b: &str) -> bool {
    fn norm(u: &str) -> Option<String> {
        let url = reqwest::Url::parse(u.trim()).ok()?;
        let host = match url.host_str()? {
            "localhost" | "127.0.0.1" | "[::1]" | "::1" => "localhost".to_string(),
            h => h.to_ascii_lowercase(),
        };
        Some(format!(
            "{}://{}:{}{}",
            url.scheme(),
            host,
            url.port_or_known_default().unwrap_or(0),
            url.path().trim_end_matches('/')
        ))
    }
    match (norm(a), norm(b)) {
        (Some(x), Some(y)) => x == y,
        _ => a.trim_end_matches('/') == b.trim_end_matches('/'),
    }
}

/// The connection a call that names a pool member runs against. For a real member (not `_env`, not
/// a name for the default's address) it is marked so that [`IrisConnection::default_container`]
/// reads only the member's own container.
pub fn as_named_member(conn: Arc<IrisConnection>, member: bool) -> Arc<IrisConnection> {
    if !member {
        return conn;
    }
    let mut owned = (*conn).clone();
    owned.member.named_member = true;
    Arc::new(owned)
}

/// A server entry at the default connection's address, as a call runs it: the default connection
/// with the entry's login and namespace, and nothing else of the entry's.
///
/// An alias is the default instance under another name, so it takes the default's account
/// ([`decide_identity`]) and runs in the default's container only. An entry's own `container` was
/// approved for its own account (`approved_container`), and an agent can re-save the entry at the
/// default's address, so honouring it here would run code in that container as an account nobody
/// approved for it. The service account's credentials go to the default's endpoint, never to an
/// address the entry chose (`same_instance` counts every loopback spelling and port as one).
pub fn as_alias_of_default(
    conn: Arc<IrisConnection>,
    default: &IrisConnection,
) -> Arc<IrisConnection> {
    // Built from the default, not patched one field at a time: every field that decides where and
    // as whom code runs (endpoint, TLS, SSH host and strictness, container, the withheld-credentials
    // note, the expected user) is the default's. Only the entry's login and namespace stay its own,
    // and IRIS checks that login on every call.
    let mut owned = default.clone();
    owned.username = conn.username.clone();
    owned.password = conn.password.clone();
    owned.namespace = conn.namespace.clone();
    Arc::new(owned)
}

/// The role and `[instance.*]` key of a connection (R1 D5).
///
/// In operate mode the connection is matched against the declared instances by container name or
/// host, then by namespace; `(Workbench, "")` when nothing matches, there is no fleet, or the mode
/// is not `operate`. The role is the effective one: a workspace file that has not been trusted
/// cannot make a subject server a workbench. `namespace` is the one the call acts in, which is
/// not always the connection's own.
pub fn resolve_role(
    snap: &ConfigSnapshot,
    conn: Option<&IrisConnection>,
    namespace: &str,
) -> (ConnectionRole, String) {
    let fleet = &snap.fleet;
    if snap.operator_file.is_none() && snap.workspace_layer.is_none() {
        return (ConnectionRole::Workbench, String::new());
    }
    if fleet.mode.as_deref() != Some("operate") {
        return (ConnectionRole::Workbench, String::new());
    }
    let Some(iris) = conn else {
        return (ConnectionRole::Workbench, String::new());
    };

    // Active container name from DiscoverySource or IRIS_CONTAINER env var fallback.
    let active_container = match &iris.source {
        DiscoverySource::Docker { container_name } => Some(container_name.clone()),
        _ => iris.default_container(),
    };
    let active_ns = namespace.to_uppercase();

    // Two-pass match to handle shared-gateway fleets (#114):
    //   Pass 1: host (or container) AND namespace — most specific.
    //   Pass 2: host (or container) only, ignoring namespace — fallback for
    //           instances that omit namespace in their config.
    // This prevents a subject-role entry on the same host from shadowing a workbench-role entry
    // that also declares the active namespace.
    // Two-pass match over one group of instances, in a fixed order (by name): the instances are a
    // hash map, so the first match used to change from one process to the next.
    let classify = |group: &[(&String, &crate::iris::workspace_config::InstanceConfig)]| {
        for pass in 0..2u8 {
            for (name, inst) in group {
                let host_matches = if let Some(ref ic) = inst.container {
                    active_container.as_deref() == Some(ic.as_str())
                } else {
                    inst.host
                        .as_deref()
                        .map(|h| iris.base_url.contains(&format!("://{h}:")))
                        .unwrap_or(false)
                };
                if !host_matches {
                    continue;
                }
                let ns_matches = inst
                    .namespace
                    .as_deref()
                    .map(|ns| ns.to_uppercase() == active_ns)
                    .unwrap_or(false);
                if pass == 1 || ns_matches {
                    return Some((inst.role, (*name).clone()));
                }
            }
        }
        None
    };
    let mut operator: Vec<_> = fleet
        .instance
        .iter()
        .filter(|(n, _)| fleet.operator_instances.contains(*n))
        .collect();
    let mut project: Vec<_> = fleet
        .instance
        .iter()
        .filter(|(n, _)| !fleet.operator_instances.contains(*n))
        .collect();
    operator.sort_by_key(|(n, _)| (*n).clone());
    project.sort_by_key(|(n, _)| (*n).clone());

    // A project instance block has the default role, `workbench`, so one at the operator's host
    // with a namespace used to outrank the operator's own `subject` entry (which has none) and open
    // the role gate, with nothing set aside, because it names no role. Trust does not change that:
    // it records `role` only where the file writes one, so a trusted file could add such a block
    // without its trust lapsing (round 7). An instance the operator declared decides; the
    // project's can only tighten it (`subject`). Where the operator names nothing for this
    // server, the project's own classification stands.
    let found = match (classify(&operator), classify(&project)) {
        (Some(o), Some(p)) if p.0 == ConnectionRole::Subject && o.0 != ConnectionRole::Subject => {
            Some(p)
        }
        (Some(o), _) => Some(o),
        (None, p) => p,
    };
    found.unwrap_or((ConnectionRole::Workbench, String::new()))
}

/// The write gates of a pool member that is the default connection under another name.
///
/// It is the same instance, so the operator's launch settings and the default's own resolution
/// apply to it; the member can only close them further, with `[policy.<name>] writeTools = false`
/// or `destructiveTools = false`.
fn alias_gates(default: GateResolution, decl: &MemberDeclaration) -> GateResolution {
    let mut g = default;
    if g.write_source == write_gate::GateSource::ReadOnlyStrict {
        return g;
    }
    if decl.write_tools == Some(false) {
        g.write_enabled = false;
        g.write_source = write_gate::GateSource::PolicyDeclaration;
    }
    if decl.destructive_tools == Some(false) {
        g.destructive_enabled = false;
        g.destructive_source = write_gate::GateSource::PolicyDeclaration;
    }
    g.destructive_enabled = g.destructive_enabled && g.write_enabled;
    g
}

fn non_blank_env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

/// `IAD_EXEC_AS_OS_USER`, the operator's environment opt-in to run as the container's OS user.
fn exec_as_os_user_env() -> Option<String> {
    non_blank_env("IAD_EXEC_AS_OS_USER")
}

/// What a refused identity says. The code is the one the caller sees; the text names how to lift it.
fn refusal_reason(code: &str, server: &str, withheld: Option<&str>) -> String {
    match code {
        exec::ERR_SERVICE_ACCOUNT_UNCONFIGURED => format!(
            "IRIS_SERVICE_USERNAME is set, and server `{server}` has no service account of its \
             own, so this tool will not run as that server's primary user."
        ),
        exec::ERR_SERVICE_ACCOUNT_WITHHELD => format!(
            "This tool runs as the service account, and {}",
            withheld.unwrap_or("the service account's credentials were withheld")
        ),
        other => other.to_string(),
    }
}

/// The tools that change where later calls go, or start a container, and so meet `allow` and the
/// environment template although they act on no server's data. They are the `Admin` tools that are
/// local to the process: the read-only local tools (skills, the knowledge base, `iris_servers`)
/// stay open under a narrow `allow`.
const CONNECTION_TOOLS: &[&str] = &[
    "iris_select_container",
    "iris_start_sandbox",
    "iris_containers",
    "iris_add_server",
    "iris_remove_server",
    "iris_import_servers",
    "iris_reload_pool",
];

fn is_connection_tool(tool: &str) -> bool {
    CONNECTION_TOOLS.contains(&tool)
}

/// Categories the environment template can block. A server whose template nothing declared needs
/// its system mode read before a call in one of them can be judged.
fn template_matters(categories: &[ToolCategory]) -> bool {
    categories.iter().any(|c| {
        matches!(
            c,
            ToolCategory::Execute | ToolCategory::Compile | ToolCategory::SourceControl
        )
    })
}

/// The keys of an argument map that are safe to put in an audit entry: names and places, never
/// code, content or passwords.
fn audit_params(args: &Map<String, Value>, namespace: &str) -> Value {
    let mut out = Map::new();
    out.insert("namespace".to_string(), json!(namespace));
    for key in [
        "mode",
        "action",
        "target",
        "name",
        "document",
        "global",
        "global_name",
        "globalName",
        "class",
        "method",
        "pattern",
    ] {
        if let Some(Value::String(s)) = args.get(key) {
            out.insert(key.to_string(), json!(s));
        }
    }
    Value::Object(out)
}

impl IrisTools {
    /// The resolved call. Fails closed outside a pipeline scope.
    ///
    /// A handler that spawns a task must pass what it needs in; the scope does not follow a
    /// `tokio::spawn`. A handler that calls another IRIS tool must go through the pipeline again.
    pub fn target(&self) -> Result<Arc<ResolvedCall>, McpError> {
        CALL_TARGET.try_with(Arc::clone).map_err(|_| not_resolved())
    }

    /// Why this call's server leg is skipped (R2b), or `None` when it runs. Outside a pipeline
    /// scope the leg is not skipped by anything this knows of, and `None` is the answer.
    pub fn server_leg_skipped(&self) -> Option<Value> {
        self.target()
            .ok()
            .and_then(|t| t.server_leg_skipped.clone())
    }

    /// The primary target's connection, or `IRIS_UNREACHABLE`.
    pub fn target_conn(&self) -> Result<Arc<IrisConnection>, McpError> {
        let t = self.target()?;
        t.primary
            .conn
            .clone()
            .ok_or_else(crate::tools::iris_unreachable)
    }

    /// The primary target's connection when it has one. For the tools that answer without IRIS
    /// (or that report its absence), where [`Self::target_conn`] would refuse.
    pub fn target_conn_opt(&self) -> Result<Option<Arc<IrisConnection>>, McpError> {
        Ok(self.target()?.primary.conn.clone())
    }

    /// The connection and HTTP client to run privileged code with: the primary target's own, or its
    /// service account's with a client of its own, or the refusal.
    pub fn target_exec(&self) -> Result<(Arc<IrisConnection>, Arc<reqwest::Client>), McpError> {
        let t = self.target()?;
        match &t.primary.identity {
            ExecIdentity::Refused { reason, .. } => {
                Err(McpError::invalid_request(reason.clone(), None))
            }
            ExecIdentity::Service { conn, client, .. } => Ok((conn.clone(), client.clone())),
            ExecIdentity::Primary => {
                let conn = t
                    .primary
                    .conn
                    .clone()
                    .ok_or_else(crate::tools::iris_unreachable)?;
                let client = self.conn_client(&conn)?;
                Ok((conn, client))
            }
        }
    }

    /// The connection of the pool member `name` names, for a tool whose `name` may also be an ad-hoc
    /// host (`iris_test_server`): a name the pool does not hold is `SERVER_NOT_FOUND`, never the
    /// default connection the pipeline falls back to for it.
    pub fn target_pool_member(&self, name: &str) -> Result<Arc<IrisConnection>, McpError> {
        if self.target()?.kind == TargetKind::Local {
            return Err(crate::iris::connection_pool::server_not_found(name));
        }
        self.target_conn()
    }

    /// The two connections of a `compare_*` call: `server_a` and `server_b`, both resolved and
    /// gated by the pipeline.
    pub fn target_pair(&self) -> Result<(Arc<IrisConnection>, Arc<IrisConnection>), McpError> {
        let t = self.target()?;
        let conn = |s: &ResolvedServer| s.conn.clone().ok_or_else(crate::tools::iris_unreachable);
        let b = t.others.first().ok_or_else(not_resolved)?;
        Ok((conn(&t.primary)?, conn(b)?))
    }

    /// Everything [`exec::ExecContext::run`] needs, from the call's resolved target: who runs the
    /// code, over which connection and client, and where the docker leg is. A refused identity, a
    /// server that is not connected and a read outside a pipeline scope are errors in the shape the
    /// handlers return.
    pub fn exec_context(&self) -> Result<exec::ExecContext, exec::ExecError> {
        let t = self
            .target()
            .map_err(|e| exec::ExecError::new(ERR_TARGET_NOT_RESOLVED, e.message.to_string()))?;
        let s = &t.primary;
        let conn = s.conn.clone().ok_or_else(|| {
            exec::ExecError::new("IRIS_UNREACHABLE", format!("{} is not connected.", s.key))
        })?;
        let (conn, client, expected, source) = match &s.identity {
            ExecIdentity::Refused { code, reason } => {
                return Err(exec::ExecError::new(code, reason.clone()));
            }
            ExecIdentity::Service {
                conn,
                client,
                user,
                source,
            } => (conn.clone(), client.clone(), Some(user.clone()), *source),
            ExecIdentity::Primary => {
                let client = self
                    .conn_client(&conn)
                    .map_err(|e| exec::ExecError::new("CLIENT_FAILED", e.message.to_string()))?;
                (conn, client, None, IdentitySource::Primary)
            }
        };
        Ok(exec::ExecContext {
            ssh_strict: conn.member.ssh_strict,
            conn,
            client,
            expected,
            source,
            server: s.key.clone(),
            route: s.route.clone(),
            opt_in: s.os_user_opt_in,
            named_server: !s.is_default,
            env_container_set: crate::iris::connection::container_from_env().is_some(),
        })
    }

    /// `check_config`'s `identity` object (R2 section 4): the service account, the OS-user opt-in,
    /// the user each path would run as and each server's. `http_login` is the answer of
    /// [`Self::service_login_probe`].
    pub fn identity_report_json(
        &self,
        snap: &ConfigSnapshot,
        default: Option<Arc<IrisConnection>>,
        http_login: Option<String>,
    ) -> Value {
        let env_account = non_blank_env("IRIS_SERVICE_USERNAME");
        let default_route = default
            .as_deref()
            .map(|c| exec::route_for_connection(c, RouteTarget::DefaultOrEnv))
            .unwrap_or(ExecRoute::Http);
        let pool = self.pool_ref();
        let members: Vec<exec::MemberIdentity> = pool
            .names()
            .into_iter()
            .filter_map(|name| {
                let mut c = pool.peek(Some(name)).ok()?;
                let target = if name == "_env" {
                    IdentityTarget::EnvMember
                } else if let Some(d) = default
                    .as_deref()
                    .filter(|d| same_instance(&d.base_url, &c.base_url))
                {
                    c = as_alias_of_default(c, d);
                    IdentityTarget::AliasOfDefault
                } else {
                    IdentityTarget::Member
                };
                let decision = match decide_identity(&IdentityInputs {
                    env_account: env_account.as_deref(),
                    withheld: c
                        .credentials_withheld
                        .as_deref()
                        .is_some_and(|n| n.contains("IRIS_SERVICE_USERNAME")),
                    target,
                    own_account: c.member.service_username.as_deref(),
                }) {
                    IdentityDecision::Primary => {
                        json!({"user": c.username, "source": IdentitySource::Primary.as_str()})
                    }
                    IdentityDecision::Service { user, source } => {
                        json!({"user": user, "source": source.as_str()})
                    }
                    IdentityDecision::Refused { code } => json!({"refused": code}),
                };
                let route_target = if matches!(target, IdentityTarget::Member) {
                    RouteTarget::Member
                } else {
                    RouteTarget::DefaultOrEnv
                };
                Some(exec::MemberIdentity {
                    name: name.to_string(),
                    decision,
                    route: exec::route_for_connection(&c, route_target),
                })
            })
            .collect();
        let mut block = exec::identity_block(
            snap,
            env_account.as_deref(),
            exec_as_os_user_env().as_deref(),
            &default_route,
            &members,
        );
        if let Some(login) = http_login {
            if block["paths"]["http"].is_object() {
                block["paths"]["http"]["login"] = json!(login);
            }
        }
        block
    }

    /// One `GET /api/atelier/` with the service account's credentials, through a client with no
    /// cookie jar and no redirects: does the account log in to the Atelier API? It sends no code
    /// and writes nothing. `None` when no service account is set or the default route has no HTTP
    /// leg.
    pub async fn service_login_probe(&self) -> Option<String> {
        let user = non_blank_env("IRIS_SERVICE_USERNAME")?;
        let conn = self.connection.lock().unwrap().iris.clone()?;
        if conn.credentials_withheld.is_some() {
            return Some("withheld".to_string());
        }
        if matches!(
            exec::route_for_connection(&conn, RouteTarget::DefaultOrEnv),
            ExecRoute::DockerOnly { .. } | ExecRoute::DockerOnlyNoContainer
        ) {
            return None;
        }
        let password = std::env::var("IRIS_SERVICE_PASSWORD").unwrap_or_default();
        let client = conn.client(crate::iris::http::ClientKind::OwnProbe).ok()?;
        let reply = client
            .get(conn.atelier_url("/"))
            .basic_auth(&user, Some(&password))
            .send()
            .await;
        Some(match reply {
            Ok(r) if r.status().is_success() => "ok".to_string(),
            Ok(r) => format!(
                "denied (HTTP {}): the account cannot log in to /api/atelier. It needs \
                 %Development:USE (where IRIS splits it, as 2026.3 does, %Development_IDE:USE), the \
                 application's resource, and password authentication on the application",
                r.status().as_u16()
            ),
            Err(_) => "unreachable".to_string(),
        })
    }

    /// The namespace to act in: the argument when given, else the target's.
    pub fn target_ns(&self, requested: Option<&str>) -> Result<String, McpError> {
        let t = self.target()?;
        Ok(resolve_namespace(requested, &t.primary.namespace).to_string())
    }

    /// The tool, with `args`, through every gate and then `tail` (R1 D1, D8).
    ///
    /// `tail` receives the normalized arguments and runs inside the scope [`Self::target`] reads.
    pub(crate) async fn dispatch_gated<R, E, F, Fut>(
        &self,
        name: &str,
        args: Option<Map<String, Value>>,
        tail: F,
    ) -> Result<R, E>
    where
        R: From<CallToolResult>,
        E: From<McpError>,
        F: FnOnce(Option<Map<String, Value>>) -> Fut,
        Fut: Future<Output = Result<R, E>>,
    {
        // Reload before resolving the gate, not after. A gate resolved ahead of dispatch would
        // answer from the previous load and let one more write through after the operator turned
        // writes off. FR-002 has to hold on the very next call, in both directions.
        self.check_reload().await;
        // A reader that can answer from what it holds goes on with its server leg skipped.
        let mut skipped: Option<Value> = None;
        if let Some(invalid) = self.config_invalid(name) {
            if write_gate::falls_back_to_bundled(name) {
                let refused = invalid?;
                skipped = Some(skipped_leg(&result_body(&refused)));
            } else {
                self.record_refused(name);
                return invalid.map(Into::into).map_err(Into::into);
            }
        }
        let mut args = args;
        if let Some(a) = args.as_mut() {
            write_gate::normalize_dispatch_args(a);
        }
        let empty = Map::new();
        let arg_map = args.as_ref().unwrap_or(&empty);

        let mut resolved = match self.resolve_call(name, arg_map).await {
            Ok(r) => r,
            Err(Early::Refused(result)) => {
                self.record_refused(name);
                return Ok(result.into());
            }
            Err(Early::Error(e)) => return Err(e.into()),
        };

        // The write/destructive gate comes first: it is the security answer, and it outranks the
        // usability ones below. A caller with writes disabled who also misspells a key on
        // `global_kill` is told the gate refused, not that they made a typo.
        for server in resolved.servers() {
            match write_gate::gate_for_class(name, resolved.class, &server.gates) {
                Some(Ok(refusal)) => {
                    self.record_refused(name);
                    return Ok(self.classify_on(server, refusal).into());
                }
                // A gate that refused and then failed while saying so has still refused.
                Some(Err(e)) => {
                    self.record_refused(name);
                    return Err(e.into());
                }
                None => {}
            }
        }

        // Strict read-only (R5 C15): a tool that can compile a scratch class on the server is
        // refused, whatever its write class. It comes after the write gate so a caller with writes
        // off hears about that first, and before the usability checks below.
        //
        // The three readers that can answer from the bundled skills would otherwise read `^SKILLS`
        // through the container's terminal, which is code iad runs on the server too. Strict skips
        // that leg the way a refused policy gate does, and the answer says why (S17).
        let mut audited_blocked = false;
        if let Some(from) = resolved.config.read_only_source() {
            if write_gate::is_scratch_call(name, Some(arg_map)) {
                self.record_call(name, false);
                return self
                    .refusal_on(&resolved.primary, read_only_strict_body(name, &from))
                    .map(Into::into)
                    .map_err(Into::into);
            }
            if write_gate::falls_back_to_bundled(name) && skipped.is_none() {
                let refused =
                    self.refusal_on(&resolved.primary, strict_reader_body(name, &from))?;
                skipped = Some(skipped_leg(&result_body(&refused)));
                self.audit_call(
                    name,
                    &resolved.primary,
                    arg_map,
                    "blocked",
                    Some("read_only"),
                );
                audited_blocked = true;
            }
        }

        // Unknown-parameter check (113 FR-015/FR-016): ahead of the handler, so a rejected call
        // never enters it and nothing half-applies. One site for every tool, off the advertised
        // schema.
        if let Some(accepted) = self.accepted_params.get(name) {
            let unknown = crate::tools::param_check::unknown_keys(Some(arg_map), &accepted.names);
            if !unknown.is_empty() {
                self.record_refused(name);
                return err_result(json!({
                    "success": false,
                    "error_code": crate::tools::param_check::ERR_UNKNOWN_PARAMETER,
                    "error": crate::tools::param_check::unknown_parameter_message(
                        name, &unknown, &accepted.names,
                    ),
                }))
                .map(Into::into)
                .map_err(Into::into);
            }
        }

        // Namespace check (137). Every tool that takes a namespace splices it into generated code
        // (`New $NAMESPACE Set $NAMESPACE="…"`, `zn`, a URL), and `resolve_namespace` accepts any
        // non-empty string.
        for (key, value) in arg_map {
            if key != "namespace" && !key.ends_with("_namespace") {
                continue;
            }
            let Some(ns) = value.as_str().filter(|s| !s.is_empty()) else {
                continue;
            };
            if let Err(e) = crate::objectscript::validate_namespace(ns) {
                self.record_refused(name);
                return err_result(e).map(Into::into).map_err(Into::into);
            }
        }

        // The policy gates, in R1 D8's order, on every IRIS server the call acts on. They read the
        // whole argument map, not a handler's subset of it.
        if resolved.kind == TargetKind::Iris {
            let full = Value::Object(arg_map.clone());
            // With the configuration unreadable and the server leg already skipped, nothing here
            // asks the server anything, so no server's policy has anything to judge.
            let judge = skipped.is_none();
            for server in resolved.servers().filter(|_| judge) {
                if let Some(refusal) = self.policy_refusal_on(server, &resolved, &full) {
                    self.audit_call(name, server, arg_map, "blocked", Some("policy"));
                    // A reader that falls back to what it holds is not refused: its server leg
                    // is, and it says so. It is one call, so its one audit line is the refusal.
                    if write_gate::falls_back_to_bundled(name) {
                        audited_blocked = true;
                        match refusal {
                            Ok(r) => skipped = Some(skipped_leg(&result_body(&r))),
                            Err(e) => {
                                self.record_refused(name);
                                return Err(e.into());
                            }
                        }
                        break;
                    }
                    self.record_refused(name);
                    return refusal.map(Into::into).map_err(Into::into);
                }
            }
        } else if is_connection_tool(name) {
            // A tool that changes where later calls go or starts a container acts on no server's
            // data, so the data gates do not apply. `allow` and the environment template do: the
            // default server's policy judges it, because the call names no other server and what
            // it changes is what that server's calls will reach.
            let server = &resolved.primary;
            if let Some(refusal) = self.connection_tool_refusal(server, &resolved) {
                self.audit_call(name, server, arg_map, "blocked", Some("policy"));
                self.record_refused(name);
                return refusal.map(Into::into).map_err(Into::into);
            }
        }
        if !audited_blocked {
            self.audit_call(name, &resolved.primary, arg_map, "allowed", None);
        }
        resolved.server_leg_skipped = skipped;

        // T019: warn once when the connection is docker_only so operators know that HTTP headers
        // (including User-Agent) cannot be set on this transport.
        if resolved.primary.conn.as_ref().is_some_and(|i| {
            i.base_url == "http://127.0.0.1:1" || i.base_url.starts_with("http://127.0.0.1:1/")
        }) && !self
            .docker_only_attr_warned
            .swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            tracing::warn!(
                "attribution unavailable: docker_only connection uses docker exec rather than \
                 HTTP, so no User-Agent header is sent to IRIS. To make agent traffic \
                 identifiable, use an HTTP connection."
            );
        }

        // An IRIS answer over the size cap is recorded by whichever reader met it, and most readers
        // fall back to an empty value. The call's answer is then untrustworthy, so a successful one
        // becomes `RESPONSE_TOO_LARGE` (spec 141 T221).
        let oversize = Arc::new(std::sync::Mutex::new(None));
        let out = crate::iris::http::OVERSIZE
            .scope(
                oversize.clone(),
                CALL_TARGET.scope(Arc::new(resolved), tail(args)),
            )
            .await;
        let too_large = oversize.lock().ok().and_then(|mut c| c.take());
        match (out, too_large) {
            (Ok(_), Some(e)) => {
                self.record_refused(name);
                err_result(json!({
                    "success": false,
                    "error_code": "RESPONSE_TOO_LARGE",
                    "error": e.to_string(),
                    "limit_bytes": e.limit,
                }))
                .map(Into::into)
                .map_err(Into::into)
            }
            (out, _) => out,
        }
    }

    /// Run `tool` by name through the pipeline. The CLI and the tests use this; the MCP server's
    /// tail is the router.
    pub async fn call_gated(&self, tool: &str, params: Value) -> Result<CallToolResult, String> {
        if self.strict_toolset && !self.accepted_params.contains_key(tool) {
            return Err(format!("unknown tool: {tool}"));
        }
        let args = match params {
            Value::Object(m) => Some(m),
            Value::Null => None,
            other => {
                return Err(format!(
                    "bad params for {tool}: expected an object, got {other}"
                ))
            }
        };
        self.dispatch_gated(tool, args, |args| async move {
            let params = args.map(Value::Object).unwrap_or_else(|| json!({}));
            let (answer, scratch_left) = crate::iris::connection::collecting_scratch_left(
                self.dispatch_by_name(tool, params),
            )
            .await;
            answer
                .map(|result| super::with_warnings(result, scratch_left))
                .map_err(GatedError)
        })
        .await
        .map_err(|e: GatedError| e.0)
    }

    // ── refusals ────────────────────────────────────────────────────────────────────────────

    /// A gate's refusal result for `server`, with the `refusal` object the contract describes.
    fn classify_on(&self, server: &ResolvedServer, result: CallToolResult) -> CallToolResult {
        let Some(body) = result.structured_content.clone() else {
            return result;
        };
        self.refusal_on(server, body).unwrap_or(result)
    }

    /// A gate's body as an error result judged on `server`: the body names the server, and gains
    /// `refusal {kind, server, lift, set_aside}`.
    pub(crate) fn refusal_on(
        &self,
        server: &ResolvedServer,
        gate: Value,
    ) -> Result<CallToolResult, McpError> {
        #[cfg(feature = "testing")]
        if crate::testing::refusal_build_fails() {
            return Err(McpError::internal_error(
                "the call was refused, and the refusal could not be built",
                None,
            ));
        }
        let body = match gate {
            Value::Object(mut o) => {
                o.entry("server_name").or_insert(json!(server.key));
                Value::Object(o)
            }
            other => other,
        };
        let refused =
            crate::policy::refusal::classify_refusal(body, &server.key, &server.set_aside);
        // The recipe goes to the operator's stderr, not into the result the agent reads.
        if let Some(remedy) = crate::policy::refusal::refusal_remedy(
            &refused,
            self.snapshot().operator_path.as_deref(),
            &server.set_aside,
        ) {
            crate::policy::refusal::announce_remedy(&remedy);
        }
        err_result(refused)
    }

    /// The policy gates of one server, as a refusal result: environment template, bulk PHI, system
    /// blocklist, PHI names, `allow`, then the role gate.
    ///
    /// `Some(Err(_))` is a refusal whose body could not be built. The call does not run: a gate
    /// that decided to refuse and then failed while saying so has still refused.
    fn policy_refusal_on(
        &self,
        server: &ResolvedServer,
        call: &ResolvedCall,
        args: &Value,
    ) -> Option<Result<CallToolResult, McpError>> {
        let refuse = |gate: Value| Some(self.refusal_on(server, gate));
        // The template judges a skill or knowledge-base tool as `execute` too; `allow` judges the
        // category it has.
        let template_cats = write_gate::template_categories(&call.tool, &call.categories);
        if let Err(gate) = crate::policy::gate::dispatch_gate_for(
            &call.tool,
            &server.key,
            &server.policy,
            &template_cats,
            args,
        ) {
            return refuse(gate);
        }
        if let Some(gate) = crate::iris::server_manager::policy_gate_for(
            &call.tool,
            &server.key,
            &server.policy,
            &call.categories,
        ) {
            return refuse(gate);
        }
        self.role_refusal(server, call, args).and_then(refuse)
    }

    /// The environment template and `allow` for a connection tool, on the default server. The
    /// template judges the tool as `Execute` as well as `Admin`: it starts a container or points
    /// later calls at another server, so `live` and `test` refuse it.
    fn connection_tool_refusal(
        &self,
        server: &ResolvedServer,
        call: &ResolvedCall,
    ) -> Option<Result<CallToolResult, McpError>> {
        let refuse = |gate: Value| Some(self.refusal_on(server, gate));
        let mut judged = call.categories.clone();
        if !judged.contains(&ToolCategory::Execute) {
            judged.push(ToolCategory::Execute);
        }
        let template = server
            .policy
            .mcp_template
            .clone()
            .unwrap_or(crate::iris::workspace_config::McpTemplate::Dev);
        if let Some(gate) =
            crate::policy::env_gate::check_env_gate_for(&call.tool, &template, &server.key, &judged)
        {
            return refuse(gate);
        }
        crate::iris::server_manager::policy_gate_for(
            &call.tool,
            &server.key,
            &server.policy,
            &call.categories,
        )
        .and_then(refuse)
    }

    /// The role gate (R1 D5): a write or destructive call on a subject server needs `confirm`; a
    /// source-control write is refused outright; a read-mode `iris_query` that is not a `SELECT`
    /// or `WITH` (a `CALL`) needs `confirm` too.
    fn role_refusal(
        &self,
        server: &ResolvedServer,
        call: &ResolvedCall,
        args: &Value,
    ) -> Option<Value> {
        if server.role != ConnectionRole::Subject {
            return None;
        }
        let confirm = args.get("confirm").and_then(|v| v.as_bool()) == Some(true);
        let writes = call.class != WriteClass::ReadOnly;
        match call.tool.as_str() {
            "iris_source_control" if writes => check_role_gate(
                &server.role,
                "iris_source_control:commit",
                confirm,
                &server.instance,
                true,
            ),
            "iris_query" => {
                // The first statement word, read through `sql_lex` like every other SQL check: a
                // comment before it is not the word, and a `(` or `;` before it is not a read.
                let tokens =
                    crate::sql_lex::lex(args.get("query").and_then(|v| v.as_str()).unwrap_or(""));
                let read_statement = crate::sql_lex::code(&tokens)
                    .next()
                    .is_none_or(|t| t.is_word("SELECT") || t.is_word("WITH"));
                if writes || !read_statement {
                    check_role_gate(
                        &server.role,
                        "iris_query:INSERT",
                        confirm,
                        &server.instance,
                        false,
                    )
                } else {
                    None
                }
            }
            tool if writes => check_role_gate(&server.role, tool, confirm, &server.instance, false),
            _ => None,
        }
    }

    /// One audit entry per decision, against the server the call acts on. The `%SYS.Audit`
    /// emission goes to that server's connection, not the default's (R1 D8.9).
    fn audit_call(
        &self,
        tool: &str,
        server: &ResolvedServer,
        args: &Map<String, Value>,
        status: &str,
        gate: Option<&str>,
    ) {
        let policy = server.audited.then_some(&server.policy);
        self.write_audit_entry_on(
            tool,
            &server.key,
            server.conn.clone(),
            policy,
            status,
            gate,
            None,
            audit_params(args, &server.namespace),
        );
    }

    // ── resolution ──────────────────────────────────────────────────────────────────────────

    /// Find the servers a call acts on and judge each by its own policy, role and gates (R1 D3).
    async fn resolve_call(
        &self,
        tool: &str,
        args: &Map<String, Value>,
    ) -> Result<ResolvedCall, Early> {
        let snap = self.snapshot();
        let row = tool_class(tool);
        let (source, mut kind) = row
            .map(|r| (r.target, r.kind))
            .unwrap_or((TargetSource::Arg("server"), TargetKind::Iris));
        let mut class = classify(tool, Some(args)).unwrap_or(WriteClass::Write);
        let text = |k: &str| {
            args.get(k)
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
        };

        // A server argument that is present and blank is a mistake, not the default connection: a
        // caller that meant to name a server and sent nothing would be judged by the default's
        // policy and acted on its connection.
        let server_args: &[&str] = match source {
            TargetSource::Arg(a) | TargetSource::ArgOrPending(a) => &[a][..],
            TargetSource::Args(list) => list,
            _ => &[],
        };
        for a in server_args {
            if args
                .get(*a)
                .and_then(Value::as_str)
                .is_some_and(|v| v.trim().is_empty())
            {
                return Err(input_refusal(
                    "INVALID_PARAMS",
                    format!(
                        "`{a}` is empty. Name a registered server (iris_servers lists them), or \
                         leave `{a}` out to use the default connection."
                    ),
                ));
            }
        }

        // `None` is the default connection.
        let mut keys: Vec<Option<String>> = Vec::new();
        let mut ns_arg: Option<String> = text("namespace").map(str::to_string);
        match source {
            TargetSource::Arg(a) => keys.push(text(a).map(str::to_string)),
            TargetSource::Args(list) => {
                for a in list {
                    keys.push(text(a).map(str::to_string));
                }
            }
            TargetSource::Name(n) => match text(n) {
                // Only a call that names a server loads the pool (and may open the keychain).
                Some(name) if self.pool_ref().names().contains(&name) => {
                    keys.push(Some(name.to_string()))
                }
                _ => {
                    // An ad-hoc host, not a pool member: there is no server policy to judge.
                    keys.push(None);
                    kind = TargetKind::Local;
                }
            },
            TargetSource::Session => {
                let token = text("session");
                if let Some((_, ns, _)) =
                    token.and_then(crate::iris::ws_session::WsSessionPool::parse_token)
                {
                    ns_arg = Some(ns);
                }
                keys.push(token.and_then(|t| self.ws_pool.target_of(t)).flatten());
            }
            TargetSource::Default => keys.push(None),
            TargetSource::ArgOrPending(a) => {
                let named = text(a).map(str::to_string);
                let pending =
                    text("elicitation_id").and_then(|id| self.elicitation_store.lookup(id));
                match pending {
                    Some(p) => {
                        if p.origin.tool != tool {
                            return Err(input_refusal(
                                ERR_ELICITATION_NOT_FOUND,
                                "Elicitation session expired or not found".to_string(),
                            ));
                        }
                        if named != p.origin.target_key {
                            return Err(input_refusal(
                                ERR_ELICITATION_SERVER_MISMATCH,
                                format!(
                                    "This elicitation was opened on {}. Answer it with {}.",
                                    p.origin
                                        .target_key
                                        .as_deref()
                                        .unwrap_or("the default server"),
                                    match &p.origin.target_key {
                                        Some(k) => format!("server = \"{k}\""),
                                        None => "no `server` argument".to_string(),
                                    }
                                ),
                            ));
                        }
                        class = p.origin.class;
                        keys.push(p.origin.target_key);
                    }
                    None => keys.push(named),
                }
            }
        }

        let categories = effective_category(tool, Some(args), class);
        let wants_service = needs_service_account(tool, &Value::Object(args.clone()));
        let mut servers = Vec::new();
        for key in &keys {
            let server = match key {
                None => self.resolve_default(&snap, ns_arg.as_deref(), wants_service),
                Some(name) => {
                    self.resolve_member(
                        &snap,
                        name,
                        ns_arg.as_deref(),
                        class,
                        &categories,
                        wants_service,
                    )
                    .await?
                }
            };
            servers.push(server);
        }
        let mut it = servers.into_iter();
        let primary = it.next().expect("a call has a primary server");
        Ok(ResolvedCall {
            tool: tool.to_string(),
            class,
            categories,
            kind,
            server_leg_skipped: None,
            primary,
            others: it.collect(),
            config: snap,
        })
    }

    /// The default connection, judged on the namespace the call acts in.
    fn resolve_default(
        &self,
        snap: &Arc<ConfigSnapshot>,
        ns_arg: Option<&str>,
        wants_service: bool,
    ) -> ResolvedServer {
        let (conn, state_gates, declared) = {
            let c = self.connection.lock().unwrap();
            (c.iris.clone(), c.gates, c.declared)
        };
        let conn_ns = conn
            .as_ref()
            .map(|c| c.namespace.clone())
            .unwrap_or_else(|| "USER".to_string());
        let namespace = resolve_namespace(ns_arg, &conn_ns).to_string();
        let mode = conn.as_ref().map(|c| c.system_mode).unwrap_or_default();

        // A Server Manager connection is judged by its own name; every other source by `default`.
        let key = match conn.as_ref().map(|c| &c.source) {
            Some(DiscoverySource::ServerManager { server_name }) => server_name.clone(),
            _ => "default".to_string(),
        };
        let implied = implied_template(mode, true, &namespace).0;
        let effective = snap.effective_policy_for(&key, Some(implied.clone()));
        let set_aside = snap.set_aside_for(&key, &effective);
        let mut policy = effective.to_connection_policy();
        if policy.mcp_template.is_none() {
            policy.mcp_template = Some(implied);
        }
        let audited =
            snap.has_policy_section(&key) || policy.mcp_template != Some(McpTemplate::Dev);

        let (role, instance) = resolve_role(snap, conn.as_deref(), &namespace);

        // The connection's gates were resolved against its own namespace. When the system mode
        // could not decide, the namespace the call acts in does (R1 5.1).
        let gates =
            if matches!(mode, SystemMode::Unknown | SystemMode::Unset) && namespace != conn_ns {
                write_gate::resolve_declared(operator_env_gates(), declared, mode, &namespace)
            } else {
                state_gates
            };

        let (identity, route, os_user_opt_in) = match &conn {
            None => (ExecIdentity::Primary, ExecRoute::Http, None),
            Some(c) => (
                self.identity_for(c, &key, IdentityTarget::Default, wants_service),
                exec::route_for_connection(c, RouteTarget::DefaultOrEnv),
                os_user_opt_in(snap, &key, exec_as_os_user_env().as_deref()),
            ),
        };
        ResolvedServer {
            key,
            is_default: true,
            conn,
            namespace,
            policy,
            effective,
            set_aside,
            role,
            instance,
            gates,
            identity,
            route,
            os_user_opt_in,
            audited,
        }
    }

    /// The identity `conn` runs the agent's code as (R2 section 3), for a call that runs it.
    ///
    /// The service account's connection is `conn` with its credentials, and its HTTP client has a
    /// cookie jar of its own: IRIS reads the session cookie before the `Authorization` header, so
    /// a jar shared with the primary would run the code as the primary.
    fn identity_for(
        &self,
        conn: &Arc<IrisConnection>,
        key: &str,
        target: IdentityTarget,
        wants_service: bool,
    ) -> ExecIdentity {
        if !wants_service {
            return ExecIdentity::Primary;
        }
        let env_account = non_blank_env("IRIS_SERVICE_USERNAME");
        let withheld_note = conn
            .credentials_withheld
            .as_deref()
            .filter(|n| n.contains("IRIS_SERVICE_USERNAME"));
        let decision = decide_identity(&IdentityInputs {
            env_account: env_account.as_deref(),
            withheld: withheld_note.is_some(),
            target,
            own_account: conn.member.service_username.as_deref(),
        });
        let (user, source) = match decision {
            IdentityDecision::Primary => return ExecIdentity::Primary,
            IdentityDecision::Refused { code } => {
                return ExecIdentity::Refused {
                    code,
                    reason: refusal_reason(code, key, withheld_note),
                };
            }
            IdentityDecision::Service { user, source } => (user, source),
        };
        if let Err(e) = exec::validate_service_username(&user) {
            return ExecIdentity::Refused {
                code: exec::ERR_SERVICE_ACCOUNT_INVALID,
                reason: e,
            };
        }
        let password = match source {
            IdentitySource::ServiceAccountEnv => {
                std::env::var("IRIS_SERVICE_PASSWORD").unwrap_or_default()
            }
            _ => conn.member.service_password.clone().unwrap_or_default(),
        };
        let client = match self.identity_client(&conn.base_url, &user, &password, &conn.tls) {
            Ok(c) => c,
            Err(e) => {
                return ExecIdentity::Refused {
                    code: "SERVICE_ACCOUNT_CLIENT_FAILED",
                    reason: format!("could not build the service account's HTTP client: {e}"),
                }
            }
        };
        let mut svc = (**conn).clone();
        svc.username = user.clone();
        svc.password = password;
        svc.member.expect_user = Some(user.clone());
        ExecIdentity::Service {
            conn: Arc::new(svc),
            client,
            user,
            source,
        }
    }

    /// The HTTP client of one service account with one password on one server, built once. Its
    /// cookie jar is that credential's own and is registered for logout: a second entry naming the
    /// same service account with a wrong password must not ride the first one's CSP session.
    fn identity_client(
        &self,
        base_url: &str,
        user: &str,
        password: &str,
        tls: &crate::iris::http::TlsSetting,
    ) -> anyhow::Result<Arc<reqwest::Client>> {
        let key = format!(
            "{}|{}|{}",
            base_url.trim_end_matches('/'),
            user.to_ascii_lowercase(),
            crate::iris::csp_session::password_fingerprint(password)
        );
        let mut clients = self.identity_clients.lock().unwrap();
        if let Some(c) = clients.get(&key) {
            return Ok(c.clone());
        }
        let client = Arc::new(IrisConnection::http_client_for_identity(&key, tls)?);
        clients.insert(key, client.clone());
        Ok(client)
    }

    /// A pool member. Its policy is its own `[policy.<name>]` (the strict default when absent), its
    /// write gates are its own (R1 D6), and its role is its `[instance.<name>]`'s.
    async fn resolve_member(
        &self,
        snap: &Arc<ConfigSnapshot>,
        name: &str,
        ns_arg: Option<&str>,
        class: WriteClass,
        categories: &[ToolCategory],
        wants_service: bool,
    ) -> Result<ResolvedServer, Early> {
        let pool = self.pool_ref();
        let conn = pool.get(Some(name))?;
        let namespace = resolve_namespace(ns_arg, &conn.namespace).to_string();
        // The default connection under another name: its system mode is already known, and it is
        // held to the stricter of the two policies and gates below.
        let default_conn = self.connection.lock().unwrap().iris.clone();
        let alias_of_default = default_conn
            .as_ref()
            .filter(|d| same_instance(&d.base_url, &conn.base_url))
            .cloned();

        let declared = snap.effective_policy(name);
        let decl = MemberDeclaration {
            top_level: snap.declared_gates(),
            write_tools: declared.write_tools.value,
            destructive_tools: declared.destructive_tools.value,
        };
        // The member is asked for its system mode only when the answer decides something: its write
        // gate (a write nobody declared), or its template (a call the template can block, with no
        // template declared). Reads never probe.
        let needs_gate_mode =
            class != WriteClass::ReadOnly && member_needs_mode(operator_env_gates(), &decl);
        let needs_template_mode =
            declared.mcp_template.value.is_none() && template_matters(categories);
        let mode = if let Some(d) = &alias_of_default {
            d.system_mode
        } else if needs_gate_mode || needs_template_mode {
            pool.system_mode(name).await
        } else {
            pool.cached_system_mode(name).unwrap_or_default()
        };

        let implied = implied_template(mode, false, &namespace).0;
        let effective =
            snap.effective_policy_for(name, (mode != SystemMode::Unknown).then(|| implied.clone()));
        let set_aside = snap.set_aside_for(name, &effective);
        let mut policy = effective.to_connection_policy();
        if policy.mcp_template.is_none() {
            policy.mcp_template = Some(implied);
        }
        let mut gates = write_gate::resolve_member(operator_env_gates(), &decl, mode, &namespace);

        let (mut role, instance) = if snap.fleet.mode.as_deref() == Some("operate")
            && snap.fleet.instance.contains_key(name)
        {
            // The name's own role, unless the address belongs to a subject server: an instance
            // with no `role` (so `workbench`) declared at a subject's address would otherwise
            // open the role gate for that server by name (round 7).
            let by_address = resolve_role(snap, Some(&conn), &namespace).0;
            let role = if by_address == ConnectionRole::Subject {
                ConnectionRole::Subject
            } else {
                effective.role.value
            };
            (role, name.to_string())
        } else {
            resolve_role(snap, Some(&conn), &namespace)
        };

        // `_env`, or a Server Manager profile with the default's address, is held to the stricter
        // of the two, or `server = "_env"` would be a way around `[policy.default]` and the
        // default's write gate.
        if alias_of_default.is_some() {
            let default = self.resolve_default(snap, ns_arg, false);
            policy = policy.stricter(&default.policy);
            gates = alias_gates(default.gates, &decl);
            if default.role == ConnectionRole::Subject {
                role = ConnectionRole::Subject;
            }
        }
        let audited =
            snap.has_policy_section(name) || policy.mcp_template != Some(McpTemplate::Dev);

        let id_target = if name == "_env" {
            IdentityTarget::EnvMember
        } else if alias_of_default.is_some() {
            IdentityTarget::AliasOfDefault
        } else {
            IdentityTarget::Member
        };
        let conn = match &alias_of_default {
            Some(d) => as_alias_of_default(conn, d),
            None => as_named_member(conn, matches!(id_target, IdentityTarget::Member)),
        };
        let identity = self.identity_for(&conn, name, id_target, wants_service);
        let route = exec::route_for_connection(
            &conn,
            if matches!(id_target, IdentityTarget::Member) {
                RouteTarget::Member
            } else {
                RouteTarget::DefaultOrEnv
            },
        );
        let opt_in = os_user_opt_in(snap, name, exec_as_os_user_env().as_deref());

        Ok(ResolvedServer {
            key: name.to_string(),
            is_default: false,
            conn: Some(conn),
            namespace,
            policy,
            effective,
            set_aside,
            role,
            instance,
            gates,
            identity,
            route,
            os_user_opt_in: opt_in,
            audited,
        })
    }
}
