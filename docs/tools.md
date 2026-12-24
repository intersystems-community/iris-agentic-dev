# Tools

Most tools work over the Atelier REST API and connect to any IRIS instance — no Docker
required unless noted. Tools marked ✦ require `IRIS_CONTAINER`. Tools marked 🔒 are
write-gated: the gate table classes them as anything other than read-only, so they run when the
target server's write tier is on, which by default it is not on a Live instance, on a pool member
whose system mode iad could not read, or under `read_only = "strict"` (see
[Write protection](#write-protection)). A tool with a read mode (`iris_doc`, `iris_query`,
`iris_source_control`, `iris_coverage`) is gated only for its writing modes, and a tool with
per-action classes (`iris_global`, `iris_admin`) is gated for the actions its section names; the
section says which. Tools marked ☠ are destructive-gated — they require
`destructive_tools_enabled = true` in addition to the write tier.

`namespace` defaults to the target server's own namespace on every tool that takes one: `USER`
unless the server's configuration or `IRIS_NAMESPACE` says otherwise. The parameter tables below
show `"USER"` for that default, and omit `namespace` unless there is something non-obvious to say
about it.

---

## Quick reference

| Tool                                                                                                                                             | Section                   |
| ------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------- |
| [`iris_servers`](#iris_servers)                                                                                                                  | Server Management         |
| [`iris_add_server`](#iris_add_server) 🔒                                                                                                         | Server Management         |
| [`iris_remove_server`](#iris_remove_server-) 🔒 ☠                                                                                                | Server Management         |
| [`iris_reload_pool`](#iris_reload_pool) 🔒                                                                                                       | Server Management         |
| [`iris_test_server`](#iris_test_server)                                                                                                          | Server Management         |
| [`iris_import_servers`](#iris_import_servers) 🔒                                                                                                 | Server Management         |
| [`iris_doc`](#iris_doc) 🔒                                                                                                                       | Code                      |
| [`iris_compile`](#iris_compile) 🔒                                                                                                               | Code                      |
| [`iris_execute`](#iris_execute) 🔒                                                                                                               | Code                      |
| [`iris_execute_method`](#iris_execute_method) 🔒                                                                                                 | Code                      |
| [`iris_query`](#iris_query) 🔒                                                                                                                   | Code                      |
| [`iris_test`](#iris_test) 🔒                                                                                                                     | Code                      |
| [`iris_coverage`](#iris_coverage) 🔒                                                                                                             | Code                      |
| [`iris_global`](#iris_global-) 🔒                                                                                                                | Code                      |
| [`iris_source_control`](#iris_source_control-) 🔒                                                                                                | Code                      |
| [`iris_symbols`](#iris_symbols)                                                                                                                  | Search and introspection  |
| [`iris_doc_search`](#iris_doc_search)                                                                                                            | Search and introspection  |
| [`iris_symbols_local`](#iris_symbols_local)                                                                                                      | Search and introspection  |
| [`docs_introspect`](#docs_introspect)                                                                                                            | Search and introspection  |
| [`iris_search`](#iris_search)                                                                                                                    | Search and introspection  |
| [`iris_info`](#iris_info)                                                                                                                        | Search and introspection  |
| [`iris_macro`](#iris_macro)                                                                                                                      | Search and introspection  |
| [`iris_table_info`](#iris_table_info)                                                                                                            | Search and introspection  |
| [`resolve_dynamic_dispatch`](#resolve_dynamic_dispatch)                                                                                          | Search and introspection  |
| [`extract_message_map_routing`](#extract_message_map_routing)                                                                                    | Search and introspection  |
| [`find_subclass_implementations`](#find_subclass_implementations)                                                                                | Search and introspection  |
| [`iris_debug`](#iris_debug)                                                                                                                      | Debugging                 |
| [`iris_get_log`](#iris_get_log)                                                                                                                  | Debugging                 |
| [`check_config`](#check_config)                                                                                                                  | Debugging                 |
| [`iris_generate`](#iris_generate) 🔒                                                                                                             | Generation                |
| [`iris_generate_class`](#iris_generate_class) 🔒                                                                                                 | Generation                |
| [`iris_generate_test`](#iris_generate_test) 🔒                                                                                                   | Generation                |
| [`iris_production`](#iris_production-) 🔒                                                                                                        | Interoperability          |
| [`iris_interop_query`](#iris_interop_query-)                                                                                                     | Interoperability          |
| [`iris_production_item`](#iris_production_item-) 🔒                                                                                              | Interoperability          |
| [`iris_production_diff`](#iris_production_diff)                                                                                                  | Interoperability          |
| [`iris_message_body`](#iris_message_body)                                                                                                        | Interoperability          |
| [`iris_business_rule_info`](#iris_business_rule_info)                                                                                            | Interoperability          |
| [`iris_credential_list`](#iris_credential_list)                                                                                                  | Interoperability          |
| [`iris_credential_manage`](#iris_credential_manage--) 🔒 ☠                                                                                       | Interoperability          |
| [`iris_lookup_manage`](#iris_lookup_manage-) 🔒 ☠                                                                                                | Interoperability          |
| [`iris_lookup_transfer`](#iris_lookup_transfer) 🔒 ☠                                                                                             | Interoperability          |
| [`iris_ws_open`](#iris_ws_open)                                                                                                                  | WebSocket sessions        |
| [`iris_ws_exec`](#iris_ws_exec) 🔒                                                                                                               | WebSocket sessions        |
| [`iris_ws_close`](#iris_ws_close)                                                                                                                | WebSocket sessions        |
| [`global_preview`](#global_preview)                                                                                                              | Administration            |
| [`global_kill`](#global_kill--) 🔒 ☠                                                                                                             | Administration            |
| [`iris_namespace_list`](#iris_namespace_list)                                                                                                    | Administration            |
| [`iris_namespace_create`](#iris_namespace_create--) 🔒 ☠                                                                                         | Administration            |
| [`iris_database_list`](#iris_database_list)                                                                                                      | Administration            |
| [`iris_mirror_status`](#iris_mirror_status)                                                                                                      | Administration            |
| [`iris_system_performance`](#iris_system_performance) 🔒                                                                                         | Administration            |
| [`iris_storage_map`](#iris_storage_map) 🔒 ☠                                                                                                     | Administration            |
| [`iris_database_stats`](#iris_database_stats)                                                                                                    | Administration            |
| [`journal_search`](#journal_search)                                                                                                              | Administration            |
| [`query_audit_log`](#query_audit_log)                                                                                                            | Administration            |
| [`stream_inspect`](#stream_inspect)                                                                                                              | Administration            |
| [`my_access`](#my_access)                                                                                                                        | Administration            |
| [`capability_matrix`](#capability_matrix)                                                                                                        | Administration            |
| [`hl7_schema_list`](#hl7_schema_list)                                                                                                            | Administration            |
| [`hl7_schema_inspect`](#hl7_schema_inspect)                                                                                                      | Administration            |
| [`mermaid_class`](#mermaid_class)                                                                                                                | Administration            |
| [`mermaid_production`](#mermaid_production)                                                                                                      | Administration            |
| [`resolve_storage`](#resolve_storage)                                                                                                            | Administration            |
| [`compare_document`](#compare_document)                                                                                                          | Administration            |
| [`compare_namespace`](#compare_namespace)                                                                                                        | Administration            |
| [`iris_admin`](#iris_admin-) 🔒 ☠                                                                                                                | Administration            |
| [`iris_containers`](#iris_containers-) ✦ 🔒                                                                                                      | Administration            |
| [`skill`](#skill) 🔒 ☠                                                                                                                           | Skills and knowledge base |
| [`skill_list` / `skill_search` / `skill_describe` / `skill_forget`](#skill_list-skill_search-skill_describe-skill_forget) (`skill_forget`: 🔒 ☠) | Skills and knowledge base |
| [`skill_community`](#skill_community) 🔒 / `skill_community_list`                                                                                | Skills and knowledge base |
| [`kb` / `kb_index` / `kb_recall`](#kb--kb_index--kb_recall) (`kb`, `kb_index`: 🔒)                                                               | Skills and knowledge base |
| [`agent_history` / `agent_stats`](#agent_history--agent_stats)                                                                                   | Skills and knowledge base |
| [`telemetry_query`](#telemetry_query)                                                                                                            | Skills and knowledge base |
| [`telemetry_export_trace`](#telemetry_export_trace)                                                                                              | Skills and knowledge base |

---

## Parameters are declared, and the set is closed

Every tool advertises its parameters in its `inputSchema`: names, JSON types, and — where
the handler branches on a fixed set of values — an `enum`. 28 parameters across 24 tools
carry one, `iris_admin.action` (25 values) being the largest. The parameter tables in this
file describe the same contract in prose; the schema is what a client can read without
parsing English.

Every declared `enum` is the set the handler branches on, checked against the source rather
than against these tables — a test extracts the string literals each dispatcher matches on
and compares them with the schema. Two parameters have no branch literal behind them and
say so in the test with a reason: `iris_add_server.scheme`, which is interpolated into a
URL, and `iris_admin.type`, which filters the webapp list case-insensitively against a name
derived from IRIS. Declaring an enum changes nothing at runtime: a value outside the set
still reaches the handler and still comes back with the handler's own message naming the
values it accepts.

Every tool also sets `additionalProperties: false`. A parameter the tool does not declare
is rejected with `UNKNOWN_PARAMETER` and the error lists the names it does accept. Through
1.3.2, 31 tools advertised an open object with no properties at all, so a misspelled or
invented parameter was dropped in silence — `stream_inspect` was documented with a
character cap that no code read, and a caller asking for 10,000 characters got the whole
stream and no warning. The cap is real now (`max_chars`, spec 141): a handler reads it, the
schema declares it, and a test in each place fails if one of the three goes.

The rule has two exceptions: `acknowledge_phi` and `data_policy` are read as `acknowledgePhi` and
`dataPolicy`, so either spelling is accepted although the schema lists only the camelCase one.

Six tools take no parameters at all and declare an empty property set: `agent_stats`,
`check_config`, `iris_import_servers`, `iris_reload_pool`, `skill_community_list`,
`skill_list`.

---

## Parameters every gated tool takes

Two parameters appear on most tools and are described here once instead of in every table.

| Parameter | Type   | Notes                                                                                                                                                                                                                                                                                                                                                                                  |
| --------- | ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `server`  | string | Run the call on a named registered server instead of the default. Every limit on the call (gates, policy, role, service account, namespace) is judged against that server, and a name that is not in the pool is refused before any gate runs. An empty or whitespace-only `server` is `INVALID_PARAMS`; leave the parameter out to use the default. Use `iris_servers` to list names. |
| `confirm` | bool   | Acknowledges a write on a `subject` server (`SUBJECT_CONFIRM_REQUIRED`) or a destructive call that asks for confirmation. It does nothing on other servers. `iris_execute` and `iris_ws_exec` also accept the older spelling `confirmed`.                                                                                                                                              |

`confirm` is an acknowledgement: it lifts a check meant to catch the agent's mistakes, not one
meant to hold against the agent. See [Refusals](#refusals). `force` is not an acknowledgement; a
forced call is judged by what it actually runs.

---

## Tool catalog size

This server exposes 80 to 84 tools depending on toolset (`IRIS_TOOLSET=baseline|nostub|merged`),
with full schemas and descriptions: 94 KB to 107 KB of JSON, roughly 26K to 30K tokens, if a
client loads the whole catalog on every connection. Two independent ways to avoid paying that
cost, and you don't have to pick just one:

- **Client-side, zero server changes needed**: Anthropic's [Tool Search
  Tool](https://docs.claude.com/en/docs/agents-and-tools/tool-use/tool-search-tool)
  (`tool_search_tool_bm25_20251119`/`_regex_20251119`) lets a model discover tools on demand
  instead of front-loading the full catalog. It already works against this server's MCP surface
  unmodified — enabling it on the client is the whole change.
- **Server-side**: `list_tools` supports real cursor-based pagination. A plain, unconfigured
  `tools/list` call still returns the entire effective toolset in one response (the default page
  size is set above every toolset's real tool count, so nothing changes for existing clients).
  Set `IRIS_LIST_TOOLS_PAGE_SIZE` to a smaller value to page the catalog across multiple
  `tools/list` calls instead — each response includes a `nextCursor` when more tools remain;
  omit `cursor` on the first call and pass back whatever `nextCursor` you last received to get
  the next page, until a response with no `nextCursor` signals the end.

The counts above are for the default configuration. Strict read-only mode,
`enabled_tools`/`disabled_tools` and `--no-skills` remove tools from `tools/list`.

---

## Discovery from a shell

`tool --list` prints one line per tool — name and a one-sentence summary. `tool <name>
--schema` prints one tool's full description and `inputSchema`. Both read the same router
`tools/list` reads, so the schema you get from the CLI is byte-identical to the schema an MCP
client receives, and a test compares all 81 for every build.

Neither path connects to IRIS. Discovery works with no container running, no credentials, and
a closed port:

```bash
iris-agentic-dev tool --list                      # 81 names + summaries
iris-agentic-dev tool --list --json               # same, as {"toolset": "merged", "count": 81, "tools": [...]}
iris-agentic-dev tool iris_query --schema         # one tool's contract
iris-agentic-dev tool iris_query --schema --json  # same, as one JSON document
```

`--json` works on both paths. `--list` with a tool name is an error rather than a silent
preference for one or the other.

Why it exists — measured against this tree:

| Reading the surface via              | Bytes   |
| ------------------------------------ | ------- |
| MCP `tools/list` (81 tools, compact) | 106,658 |
| `tool --list`                        | 7,648   |
| `tool <name> --schema`, smallest     | 231     |
| `tool <name> --schema`, median       | 1,357   |
| `tool <name> --schema`, largest      | 10,134  |

An agent with only a shell reads the whole surface for 7.6 KB and then pays for the one or two
schemas it actually needs, instead of 107 KB up front. A wrong name is refused with the nearest
accepted name, the same suggestion `UNKNOWN_PARAMETER` uses for misspelled parameters.

`IRIS_TOOLSET` applies to `--list`, so the CLI lists the tier the server would serve.

---

## Server Management

Tools for registering, testing, and managing IRIS server connections. Most other tools
accept an optional `server` parameter that routes to a named instance — see `iris_servers`
to list what's registered. The tools below act on iad's own configuration and take none;
`iris_test_server` names its target with `name`.

`iris_add_server`, `iris_import_servers` and `iris_reload_pool` are write-gated and
`iris_remove_server` is destructive-gated, all judged on the default server
(`WRITE_TOOLS_DISABLED` when its write tier is off). Each is an `admin` call for `allow` lists and
is refused when the default server's `mcpTemplate` is `live` or `test`.

### `iris_servers`

List all registered IRIS instances from all configuration sources (iad-native config, VS
Code Server Manager settings, workspace fleet config, environment variables). Shows name,
host, port, namespace, username, source, and reachability status. An entry whose password is
stored in `servers.json` also carries `has_plaintext_credential: true`.

Every entry carries `base_url`, the URL iad actually calls. Entries served under a web path
prefix also carry `web_prefix` (the key is absent when there is no prefix). Two instances
behind the same gateway share a host and port, so `base_url` is the field that tells them
apart.

| Parameter | Type | Default | Notes                               |
| --------- | ---- | ------- | ----------------------------------- |
| `probe`   | bool | `false` | Probe every server for reachability |

Default (`probe` omitted or `false`): fast path — `reachable` is `null` per entry, no HTTP
requests made.

Pass `probe: true` to fan out a parallel Atelier REST probe to every server in the pool
(5-second timeout each). Each entry then includes `reachable`, `auth`, `latency_ms`,
`iris_version`, `atelier_version`, and `error`. The probe requests each entry's own
`base_url`; through 1.4.1 it rebuilt a URL from host and port, so a prefixed instance was
reported healthy on the strength of the gateway root answering. A probe signs in with the
credential it was given on a session of its own and ends that session afterwards, so it never
reports `auth: true` for a wrong password because another call has the account's session open.

### `iris_add_server`

Register a new IRIS instance. Writes the server's details to
`~/.config/iris-agentic-dev/servers.json` (`%APPDATA%\iris-agentic-dev\servers.json` on Windows) and stores the password in the OS keychain, under
iad's own service (`iris-agentic-dev`). The entry in `servers.json` holds no password when the
keychain took it. The keychain account includes the server's address, so a password saved for
one address cannot be found for another. iad never writes to or deletes from the Server Manager's
keychain service.

| Parameter          | Type   | Default  | Notes                                                                                                                                    |
| ------------------ | ------ | -------- | ---------------------------------------------------------------------------------------------------------------------------------------- |
| `name`             | string | —        | **Required.** Referenced by the `server` param of other tools. A name that is a Server Manager profile is refused with `NAME_CONFLICT`   |
| `host`             | string | —        | **Required.** Hostname or IP                                                                                                             |
| `port`             | number | —        | **Required.** Web port                                                                                                                   |
| `namespace`        | string | —        | **Required.** Default namespace for calls to this server                                                                                 |
| `username`         | string | —        | **Required.** IRIS username                                                                                                              |
| `password`         | string | —        | **Required** (may be empty). Goes to the keychain; on a host with no keychain, to `servers.json` (owner-only), tied to the address       |
| `description`      | string | none     | Free text                                                                                                                                |
| `scheme`           | string | `"http"` | `"http"` or `"https"`; anything else is `INVALID_PARAMS`                                                                                 |
| `web_prefix`       | string | none     | Path prefix the web server is served under, e.g. `/hs20261`                                                                              |
| `container`        | string | none     | The Docker container of this server: the only one a `docker exec` fallback may use for it                                                |
| `service_username` | string | none     | The restricted account the agent's code runs as on this server; see [Service account](connecting.md#service-account-for-the-agents-code) |
| `service_password` | string | none     | The service account's password, stored the way `password` is                                                                             |

The response says where the password went: `credential_store` is `keychain`, `file` or `none`,
and `stored_plaintext: true` with a warning marks the headless fallback. When a service account is
given, the response also carries `service_username` and `service_credential_store`. An unusable
`service_username` is refused with `SERVICE_ACCOUNT_INVALID`, and a file that cannot be written
with `SAVE_FAILED`. Registering a name again
at a different address drops the password the old address had (`password_cleared: true`), so a
moved entry never sends it to a new host; a re-registration at the same address keeps the stored
password. See [Adding servers](connecting.md#adding-servers-via-iris_add_server).

Pass `web_prefix` when the instance sits behind a shared web gateway and Atelier answers at
`/<prefix>/api/atelier/` rather than at `/api/atelier/`. HealthShare and multi-instance
gateway deployments work this way. It takes a path only — a value carrying a scheme or a
host is refused with `INVALID_PARAMS`, since concatenating it onto the base URL would
produce a nonsense address that fails much later as a connection error. Leading and
trailing slashes are optional: `hs20261`, `/hs20261`, `hs20261/`, and `/hs20261/` all
resolve to the same URL. Multi-segment prefixes (`/gw/hs20261`) work.

`webServer.pathPrefix` is accepted as an alias when reading `servers.json` by hand, so a
block copied out of VS Code settings loads without renaming the key.

After adding a server, call `iris_reload_pool` for the new connection to appear in the
running pool. No restart is needed.

### `iris_remove_server` ☠

Remove a server from the iad-native config and iad's own keychain items for it, the service
account's included (never the Server Manager's). Requires `destructive_tools_enabled = true`.
Cannot remove servers sourced from VS Code settings, the environment or a fleet file
(`REMOVE_NOT_ALLOWED`) — edit those sources directly. A name that is not in `servers.json` is
`SERVER_NOT_FOUND`. If the removed server was the `default`, `default` is cleared.

| Parameter | Type   | Default | Notes                                      |
| --------- | ------ | ------- | ------------------------------------------ |
| `name`    | string | —       | **Required.** Name of the server to remove |

### `iris_reload_pool`

Hot-reload the connection pool without restarting iad. Rebuilds it from the iad-native servers
list (`servers.json`), the Server Manager profiles and the fleet iad already holds, then
atomically replaces the in-memory pool. It does not re-read the operator or workspace file; iad
does that before each call when a file changed, and a loosening edit to the operator file still
waits for a restart.
Returns `{success, servers_loaded, servers, note}`. Parse errors preserve the existing pool
and return `{success: false, error_code: "TOML_PARSE_ERROR", ...}`.

This is a write: it makes every server declared since startup routable, so it needs the write
gate open on the default server (`WRITE_TOOLS_DISABLED` otherwise) and is refused under
`read_only = "strict"`. It is an `admin` call for `allow` lists.

**Background reload**: iad also reloads the operator and workspace files, checking their mtime
before every tool call. If a file no longer parses mid-session, the last good configuration
stays in force and `check_config` reports the error as `config_parse_error`.

### `iris_test_server`

Probe an IRIS server for reachability. Returns `reachable`, `auth`, `iris_version`,
`atelier_version`, and `latency_ms`. A named server also answers `nopws` and `web_available`. A
non-2xx answer adds `http_status`, and a transport failure adds `error`. On a NoPWS or
docker_only target no HTTP call is made: the answer is `reachable: false, nopws: true` with
`nopws_detected` and a `suggestion`. Errors: `SERVER_NOT_FOUND` (`name` not in the pool),
`MISSING_PARAMS` (neither `name` nor `host`), `INVALID_PARAMS` (a `host` that carries a scheme,
port, path or whitespace).

| Parameter  | Type   | Default   | Notes                                                    |
| ---------- | ------ | --------- | -------------------------------------------------------- |
| `name`     | string | —         | A registered server; if `host` is also sent, `host` wins |
| `host`     | string | —         | Ad-hoc probe of a server not in the pool                 |
| `web_port` | number | `52773`   | Ad-hoc probe only                                        |
| `username` | string | `_SYSTEM` | Ad-hoc probe only                                        |
| `password` | string | `""`      | Ad-hoc probe only                                        |

Two modes:

- **Named server** (`name`): looks up the server in the connection pool and probes the URL
  that server actually uses, web path prefix included.
- **Ad-hoc** (`host`, optional `web_port`, `username`, `password`): probes a server that is
  not in the pool. Useful for discovery before calling `iris_add_server`. Default port is
  52773; default credentials are `_SYSTEM`/`""`. Returns `reachable: true, auth: false` when
  the server responds with HTTP 401 (reachable but credentials wrong). This mode has no
  prefix parameter and probes the root; register the server first to probe a prefixed path.

### `iris_import_servers`

One-time import of IRIS server definitions from VS Code or Cursor settings into the
iad-native config. It copies no password: each entry is marked `credential = "server-manager"`,
its password stays in the Server Manager's keychain item, and iad reads that item only while the
entry's address equals the profile's. Reports servers imported, skipped (already present), and
those with no keychain entry (`no_keychain`). A profile's `webServer.pathPrefix` is carried
across as `web_prefix`. Server Manager profiles carry no namespace, so imported entries use
`USER`; call `iris_add_server` to change it. The response is
`{success, imported, skipped, no_keychain, note}`, and a file that cannot be written is
`SAVE_FAILED`.

---

## Code

### `iris_doc`

Read, write, delete, insert lines, or list IRIS documents.

| Parameter                    | Type     | Default  | Notes                                                                                                                                                                |
| ---------------------------- | -------- | -------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `mode` (alias: `action`)     | string   | `"get"`  | See modes below                                                                                                                                                      |
| `name` (alias: `document`)   | string   | —        | Document name, e.g. `"MyApp.MyClass.cls"`                                                                                                                            |
| `names`                      | string[] | `[]`     | Batch get/delete                                                                                                                                                     |
| `content`                    | string   | —        | Document content for `put`/`insert`                                                                                                                                  |
| `compile`                    | bool     | `false`  | Compile after `put`                                                                                                                                                  |
| `start`                      | int      | —        | Start line for `get` (fragment) or `delete_lines`                                                                                                                    |
| `end`                        | int      | —        | End line for `get` (fragment) or `delete_lines`                                                                                                                      |
| `line`                       | int      | —        | Insert-before line for `insert`                                                                                                                                      |
| `expected`                   | string   | —        | Required for `delete_lines` and for `insert` with `line`: the current text at the targeted lines; a mismatch fails with `STALE_CONTENT`. Optional only for an append |
| `pattern`                    | string   | —        | Glob filter for `list`, e.g. `"MyApp.*.cls"`                                                                                                                         |
| `category`                   | string   | —        | `"CLS"` \| `"MAC"` \| `"INT"` \| `"INC"` \| `"ALL"`                                                                                                                  |
| `max_results`                | int      | `200`    | Max 1000; for `list`                                                                                                                                                 |
| `compiled_type`              | string   | `"INT"`  | `"INT"` is the only value; for `compiled` mode. OBJ returns `INVALID_PARAMS`                                                                                         |
| `allow_storage_regeneration` | bool     | `false`  | Confirms a `put` that drops a class's existing Storage block                                                                                                         |
| `elicitation_id`             | string   | —        | SCM checkout dialog resume ID                                                                                                                                        |
| `elicitation_answer`         | string   | —        | SCM checkout dialog answer                                                                                                                                           |
| `include_scratch`            | bool     | `false`  | `list`: include iad's own `IrisDevTmp.*` scratch classes (hidden unless the pattern starts with `IrisDevTmp`)                                                        |
| `confirm`                    | bool     | `false`  | Acknowledges a write on a `subject` server                                                                                                                           |
| `server`                     | string   | —        | Named server; omit for default                                                                                                                                       |
| `namespace`                  | string   | `"USER"` |                                                                                                                                                                      |

**Modes:**

| Mode           | What it does                                                                                                                 |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `get`          | Read document content                                                                                                        |
| `put`          | Write document content (SCM-gated; Storage is written as given)                                                              |
| `delete`       | Delete document                                                                                                              |
| `head`         | Return metadata only (size, timestamp) without content                                                                       |
| `fragment`     | Read lines `start`–`end`                                                                                                     |
| `compiled`     | Read the compiled INT routine (`OBJ` is not implemented)                                                                     |
| `list`         | List documents matching `pattern`/`category`. A category IRIS fails to list is named in `warnings`; the rest still come back |
| `insert`       | Insert `content` before `line` (`expected` required when `line` is set)                                                      |
| `delete_lines` | Delete lines `start`–`end` (`expected` required)                                                                             |

`put`, `delete`, `insert` and `delete_lines` are writes and need the write gate open on the target
server; every other mode is a read. Under `read_only = "strict"`, `mode=compiled` is refused with
`READ_ONLY_STRICT`, because it compiles a scratch class; the other modes still work.

**Examples:**

```text
# Read a class
iris_doc(mode="get", name="MyApp.MyClass.cls")

# Write and compile
iris_doc(mode="put", name="MyApp.MyClass.cls", content="...", compile=true)

# Patch line 42 — fail if content changed since last read
iris_doc(mode="insert", name="MyApp.MyClass.cls", line=42,
         content="  Set x = 1\n", expected="  // placeholder\n")

# List all classes in a package
iris_doc(mode="list", pattern="MyApp.*.cls")
```

**Storage block guard.** `iris_doc` writes a Storage block exactly as given; IRIS 2025.3 and
2026.2 both accept one in a PUT and keep it through the compile. What it refuses, with
`STORAGE_RESET_REQUIRES_CONFIRMATION`, is a `put` whose content has no Storage block for a class
that has one on the server: compiling that makes IRIS regenerate the storage from scratch, which
can misalign existing rows of a `%Persistent` class. Pass `allow_storage_regeneration: true` only
when the reset is intended; the response then lists the properties the old storage held. Use
`mode=insert` or `mode=delete_lines` when the edit does not touch the Storage block.

**Compile-time gate.** A `put` of a `.cls`, `.mac` or `.inc` document is read for constructs IRIS
runs while the document compiles (preprocessor directives, braced class parameters, projections,
class XML). A match is refused with `COMPILE_TIME_EXEC_BLOCKED`, as an error result, before
anything is written; with `compile=true`, the stored `.inc` files the document includes are
read and checked too, and a class whose out-of-date superclass IRIS would compile with it is
refused with `COMPILE_SUPERCLASS_STALE` after the write (see `iris_compile`). The switch is the
target server's; see
[Compile-time gate](connecting.md#compile-time-gate).

**SCM checkout.** On source-controlled instances, `iris_doc` runs the SCM pre-write
check before writing. If checkout is required, the tool returns an elicitation dialog
rather than writing. Resume it with `elicitation_id` + `elicitation_answer`.

---

### `iris_compile`

Compile a class, routine, or wildcard pattern.

| Parameter        | Type   | Default  | Notes                                                                                                             |
| ---------------- | ------ | -------- | ----------------------------------------------------------------------------------------------------------------- |
| `target`         | string | —        | **Required.** Class name, routine, glob like `"MyApp.*.cls"`, or a local source file inside the project directory |
| `flags`          | string | `"cuk"`  | Compile flags                                                                                                     |
| `namespace`      | string | `"USER"` |                                                                                                                   |
| `force_writable` | bool   | `false`  | Override read-only check; an `admin` call as well as `compile`, so an `allow` list needs both                     |
| `inline`         | bool   | `false`  | Return all errors inline (bypass log store)                                                                       |
| `confirm`        | bool   | `false`  | Acknowledges a compile on a `subject` server                                                                      |
| `server`         | string | —        | Named server; omit for default                                                                                    |

A `target` with a path separator is a file on the machine iad runs on: iad uploads it, then
compiles it. It must be a `.cls`, `.mac`, `.inc` or `.int` file inside the
[project directory](#project-directory), and is refused with `HOST_PATH_BLOCKED` before it is read
when it is not. A `target` with no separator that ends in `.cls` and exists relative to iad's
working directory is a file too. The compile hook passes an absolute path inside the project,
which is allowed.

Returns errors with line numbers. A successful single-document compile also returns `content`,
the source as stored after the compile; wildcard compiles omit it. Before IRIS compiles a target by name, iad reads its stored
source and the `.inc` files it includes and applies the compile-time gate to them. A stored
document that exists but cannot be read is refused with `STORED_SOURCE_UNREADABLE`; a wildcard
whose members cannot be listed is refused the same way.

`flags` takes the letters `c`, `d`, `k` and `u` (with `-` to turn one off) and the qualifiers
`/checkuptodate`, `/display`, `/displayerror`, `/displaylog`, `/keepsource`, `/quiet`, `/silent` and
`/verbose`, each also with a `no` prefix (`/noquiet`). Anything else is refused with `INVALID_PARAMS`. IRIS compiles more than the target when
told to (`b` and `/subclasses` add every subclass, `r` and `/predecessorclasses` the classes it
depends on, `y` and `/relatedclasses` the ones it shares SQL with, `/expand` all three), and iad has
read only the target and its includes; a subclass stored some other way would run its compile-time
code unread. Name the classes you want compiled, or a wildcard, which iad lists and reads.

IRIS also compiles a target's out-of-date superclasses with it, and those would run their
compile-time code unread. Before it compiles, iad walks the `Extends` chain of each class (multiple
inheritance included) on the target server. A superclass outside the library packages that IRIS
would recompile is refused with `COMPILE_SUPERCLASS_STALE`, which names it: compile that
superclass first with `iris_compile`, where it is checked like any other class, then compile the
original target. `iris_doc` with `compile=true` and a local file given as `target` store the class
first, then run the same check, so the class stays written and nothing is compiled. A walk that
cannot run is refused with `SUPERCLASS_CHECK_FAILED`. See the
[compile-time gate](connecting.md#compile-time-gate) for the library packages.

```text
iris_compile(target="MyApp.MyClass.cls")
iris_compile(target="MyApp.*.cls", flags="cukd")
```

---

### `iris_execute`

Run arbitrary ObjectScript and return the output.

| Parameter       | Type   | Default  | Notes                                                                                               |
| --------------- | ------ | -------- | --------------------------------------------------------------------------------------------------- |
| `code`          | string | —        | **Required.** ObjectScript to execute                                                               |
| `namespace`     | string | `"USER"` |                                                                                                     |
| `timeout`       | int    | `120`    | Seconds; `OBJECTSCRIPT_TEST_TIMEOUT` is the default. Over HTTP, max 600 (`timeout_effective_s`)     |
| `translate_sql` | bool   | `true`   | Rewrite `&sql(...)` macros to `%SQL.Statement` on the docker exec path; HTTP runs `&sql` as written |
| `use_session`   | bool   | `false`  | Enable `%ctx` session carrier (see below)                                                           |
| `session_state` | string | —        | Token from a prior call; restores `%ctx`                                                            |
| `confirm`       | bool   | `false`  | Acknowledges a write on a `subject` server (`confirmed` is the older spelling)                      |
| `server`        | string | —        | Named server; omit for default                                                                      |

```text
iris_execute(code="Write $ZVersion")
iris_execute(code="Set sc = ##class(MyApp.Util).Run() Write sc", namespace="MYAPP")
```

**Code-edit guard** — see [Code-edit guard](#code-edit-guard) below.

**Who runs the code** — every response carries an `identity` object,
`{user, source, path, verified, server}`: the IRIS account the code actually ran as, where that
account came from (`service_account_env`, `service_account_server`, `primary` or
`os_user_opt_in`), the path it ran on (`atelier`, `docker_exec_local`, `docker_exec_ssh` or
`ws_terminal`), and whether `user` is what IRIS reported (`$USERNAME`) rather than what iad sent.
With `IRIS_SERVICE_USERNAME` set (or a `service_username` on the server named with `server`), the
code runs as that account on every path, or the call is refused with a `SERVICE_ACCOUNT_*`
code; it never quietly runs as the connection account. `auth_user` and `service_account_env`
repeat part of it and go away in 1.8.0. The same `identity` block comes back from `iris_query`
(`write`/`force`), `iris_global` (`set`/`kill`), `iris_execute_method`, `global_kill`,
`iris_test`, `iris_coverage` (`run`/`start`), `iris_ws_open` and `iris_ws_exec`. See
[Service account](connecting.md#service-account-for-the-agents-code) for setup and
[Troubleshooting](troubleshooting.md#service_account_-errors) for each error.

**Destructive-tier gate** — `iris_execute` requires `write_tools_enabled = true` (it is
write-gated). Additionally, if the literal code string contains a `Kill ^<global>` pattern
(in any case and spelling: `k ^G`, `Kill:cond ^G`, `Kill x,^Y`), `destructive_tools_enabled = true`
is also required. This check catches
direct global kills written literally in the code. Indirect operations — `Kill @variable`,
`Xecute`-dispatched code, or class method calls that internally kill a global — are not
detected; the service account's IRIS privileges and the `mcpTemplate` environment gate are the
appropriate controls for those.

#### Session state

Set `use_session: true` to get a `%ctx` variable (`%DynamicObject`) injected before your code
and serialized into a `session_state` token in the response. Pass that token back as
`session_state` on the next call to restore `%ctx`. Nothing is written to IRIS — the token
lives entirely in the client.

```text
# Call 1 — compute something and stash it
iris_execute(
  use_session=true,
  code="Set %ctx.count = 1247  Set %ctx.label = \"patients\""
)
# → response includes session_state: "eyJjb3VudCI6MTI0N..."

# Call 2 — pick up where you left off
iris_execute(
  use_session=true,
  session_state="eyJjb3VudCI6MTI0N...",
  code="Write %ctx.count * 0.05"
)
# → output: 62.35
```

`%Persistent` objects are automatically stubbed on save (`{"_cls": "...", "_id": "..."}`)
and re-opened on restore. `%DynamicObject` and scalar values survive round-trips unchanged.
Values that cannot serialize (open file handles, result sets, device references) must be
removed from `%ctx` before the epilogue runs.

Session error codes:

| Code                       | Meaning                                                                         |
| -------------------------- | ------------------------------------------------------------------------------- |
| `SESSION_INVALID`          | Token is malformed or `%FromJSON` failed                                        |
| `SESSION_RESTORE_FAILED`   | A stubbed `%Persistent` object could not be re-opened (class missing or bad ID) |
| `SESSION_SERIALIZE_FAILED` | `%ctx` could not be serialized at end of call                                   |

**`server`** (optional): route this call to a named registered IRIS instance. If omitted,
uses the default connection. Use `iris_servers` to list available instances.

#### Execution paths and terminal-mode constraint

`iris_execute` has two execution paths:

1. **HTTP (primary)** — wraps code in a temporary class method body, compiles it via
   Atelier REST, runs it, deletes the class. Block syntax (`{}`) works here because class
   method bodies support it.

2. **docker exec (fallback)** — used when `IRIS_CONTAINER` is set and HTTP fails, or when
   `docker_only = true` in config. A call with `server` uses that server's own `container`, never
   `IRIS_CONTAINER`, and answers `NO_DOCKER_ROUTE_FOR_SERVER` when it has none. A refusal of the
   service account on HTTP (`SERVICE_ACCOUNT_HTTP_DENIED`) is final: the call does not retry over
   `docker exec` as another user. This path pipes code into `iris session` stdin, which is
   a line-by-line terminal interpreter. **Block syntax is not supported in terminal mode.**
   `If cond { Write x }` causes `<SYNTAX>` with no explanation.

Use classic terminal-compatible form for the docker exec path:

```text
// Terminal-compatible: classic form
If cond  Write x

// Terminal-compatible: dotted-DO
If cond  Do
.  Write x

// NOT terminal-compatible: block syntax
If cond {
    Write x        // causes <SYNTAX> on docker exec path
}
```

**Escape hatch for complex scripts on the docker exec path**: write a `.mac` routine with
`iris_doc`, compile it with `iris_compile`, then call `iris_execute Do entry^RoutineName`.
Block syntax works inside compiled routines.

```text
// Step 1: write the routine
iris_doc(mode="put", name="MyScript.mac", content="ROUTINE MyScript\nentry()\n    If x=1 {\n        Write \"yes\"\n    }\n    Quit")

// Step 2: compile it
iris_compile(target="MyScript.mac")

// Step 3: run it
iris_execute(code="Do entry^MyScript")
```

Error code `TERMINAL_SYNTAX_UNSUPPORTED` is returned when block syntax is detected before
the docker exec round-trip, with an actionable message pointing to this pattern.

---

### `iris_execute_method`

Invoke a `ClassMethod` directly by class, method name, and arguments.

| Parameter   | Type     | Default  | Notes                                      |
| ----------- | -------- | -------- | ------------------------------------------ |
| `class`     | string   | —        | **Required.** e.g. `"%Library.Integer"`    |
| `method`    | string   | —        | **Required.** e.g. `"IsValid"`             |
| `args`      | string[] | `[]`     | Positional string arguments                |
| `namespace` | string   | `"USER"` |                                            |
| `confirm`   | bool     | `false`  | Acknowledges a write on a `subject` server |
| `server`    | string   | —        | Named server; omit for default             |

String-returning methods only (v1). A method that returns an error `%Status` answers
`success: false`, `error_code: METHOD_RETURNED_ERROR`, with the status text from
`$System.Status.GetErrorText`.

```text
iris_execute_method(class="MyApp.Util", method="GetVersion")
iris_execute_method(class="%Library.Integer", method="IsValid", args=["42"])
```

---

### `iris_query`

Execute SQL and return rows as JSON.

| Parameter           | Type     | Default  | Notes                                                   |
| ------------------- | -------- | -------- | ------------------------------------------------------- |
| `query`             | string   | `""`     | SQL statement; required for `read`/`explain`/`write`    |
| `parameters`        | string[] | `[]`     | Bind parameters (positional `?`)                        |
| `mode`              | string   | `"read"` | `"read"` \| `"explain"` \| `"count"` \| `"write"`       |
| `table`             | string   | —        | For `mode=count` without a `query`                      |
| `max_rows_affected` | int      | `1000`   | Write mode only; clamped to [1, 10000]                  |
| `namespace`         | string   | `"USER"` |                                                         |
| `force`             | bool     | `false`  | Bypass SQL safety validation; ignored in `mode="write"` |
| `confirm`           | bool     | `false`  | Acknowledges a write on a `subject` server              |
| `server`            | string   | —        | Named server; omit for default                          |

```text
# Read
iris_query(query="SELECT ID, Name FROM MyApp.Patient WHERE Status = ?", parameters=["Active"])

# Query plan
iris_query(query="SELECT * FROM MyApp.Patient", mode="explain")

# Row count without fetching data
iris_query(table="MyApp.Patient", mode="count")

# DML (gated)
iris_query(query="UPDATE MyApp.Patient SET Status = 'Archived' WHERE ID = ?",
           parameters=["123"], mode="write")
```

`mode="write"` is a write and needs the write gate open on the target server. A read call with
`force=true` is judged as a write too, because it runs what a write runs.

**What read mode refuses.** `mode="read"` runs one statement that starts with `SELECT`, `WITH` or
`EXPLAIN`, the first word outside comments. It refuses everything else before IRIS sees the query:
`CALL`, `TUNE TABLE`, `BUILD INDEX`, `PURGE`, `SET OPTION`, `FREEZE PLANS`, DML, DDL, `GRANT` and
`REVOKE`, and a second statement after a `;` (`SQL_WRITE_BLOCKED`, a fixed rule: nothing in the call
or the configuration lifts it, and the message points at `mode="write"`, which the write gate
judges and which runs `INSERT`, `UPDATE`, `DELETE`, `CALL` and `TRUNCATE`). A stored procedure that
writes or runs ObjectScript still runs in read mode when a `SELECT` calls it (`SELECT Pkg.Proc()`):
no check on the query text can tell that call from `SELECT LENGTH(x)`, and read mode runs as the
connection account, not the service account. If read mode has to be safe, connect as an IRIS user
without `EXECUTE` on such procedures. `force=true` skips the check only when the target server's
write tier is on, and the live and test templates then treat the call as a write. `mode="count"`
takes one `SELECT` (no `;`) and a `table` that is a table name, under the same rules.
`mode="explain"` plans one `SELECT` or `WITH` and is read the same way: a comment before the
keyword is fine, and a second statement, a write keyword or `SELECT ... INTO` is refused with
`SQL_WRITE_BLOCKED` before IRIS sees it.

The code-edit gate (`CODE_EDIT_BLOCKED`, a fixed rule) refuses a forced read or a write that names
a `%Dictionary` class table or `%Library.Routine`. It reads the statement the way IRIS does, so a
comment or white space between the parts of the name (`%Dictionary/**/.ClassDefinition`) does not
hide it, and a comment that only mentions the dictionary does not trigger it. A string literal
that names it still does.

`mode="write"` runs as the service account when one is configured, on the server the call names,
and returns `identity` like the other code-running tools.

**The row cap.** `max_rows_affected` is always in force in write mode (default 1000). An `UPDATE`,
`DELETE` or `TRUNCATE TABLE` is counted with a `SELECT COUNT(*)` of its table and `WHERE` before it
runs, and `ROWS_LIMIT_EXCEEDED` stops it over the cap. A statement whose rows cannot be counted is not
run: it is refused with `ROWS_NOT_COUNTABLE`, a fixed rule. That covers a `DELETE` or `UPDATE` over
several tables or a join, a `TRUNCATE` without `TABLE`, and a modifier iad does not know.
`DELETE table`, with or without `FROM`, and `%NOLOCK`, `%NOJOURN` and the other documented
modifiers are counted. `%NOUNIQCHECK` and `%STARTTABLE` are not modifiers to IRIS 2026.2, which
reads each as a table name, so `DELETE %NOUNIQCHECK FROM t` is refused. A statement that starts with anything but a statement word (a leading `;` or `(`) is
`DDL_NOT_ALLOWED`. Earlier versions ran an uncounted statement and set `rows_check_skipped`; that
field is gone.

---

### `iris_test`

Run `%UnitTest` tests and return structured pass/fail results.

| Parameter             | Type     | Default  | Notes                                                                                                                      |
| --------------------- | -------- | -------- | -------------------------------------------------------------------------------------------------------------------------- |
| `pattern`             | string   | —        | **Required.** Compiled class or package pattern, e.g. `"App.Tests"`. A `..`, a `/` or `\` is refused with `INVALID_PARAMS` |
| `namespace`           | string   | `"USER"` |                                                                                                                            |
| `timeout`             | int      | `60`     | Seconds                                                                                                                    |
| `coverage`            | bool     | —        | Also measure line coverage inline                                                                                          |
| `coverage_classes`    | string[] | —        | Explicit class list for coverage; defaults to all classes in `pattern`                                                     |
| `coverage_target_pct` | float    | —        | Fail if coverage falls below this threshold                                                                                |
| `test_type`           | string   | `"auto"` | `"auto"` \| `"testcase"` \| `"testproduction"`: `auto` detects `%UnitTest.TestProduction` subclasses and uses `.Run()`     |
| `confirm`             | bool     | `false`  | Acknowledges a run on a `subject` server                                                                                   |
| `server`              | string   | —        | Named server; omit for default                                                                                             |

```text
iris_test(pattern="MyApp.Tests")
iris_test(pattern="MyApp.Tests", coverage=true, coverage_target_pct=80)
```

With `coverage=true`, `iris_test` starts the line monitor, runs the tests, reads the report and
stops the monitor, all as the service account (`iris_coverage` is the standalone tool, with the
same rules). The monitor is system-wide and needs read and write access to the IRISSYS database. If the start is refused, the
tests still run and the `coverage` field of the response holds the error: `COVERAGE_PRIVILEGE_DENIED`
for an account without that access, or `MONITOR_IN_USE` when another session's monitor is running.
In that case `iris_test` neither reads nor stops that monitor.

`iris_test` makes no directory on the IRIS host. It used to create `/tmp/httest/<pattern>/` for a
pattern with a separator; any local user on that host could write there, and the pattern was
spliced in without a `..` check. `iris_coverage` takes `test_path` through the same rule.

When `^UnitTestRoot` is not set, or names no directory, the run gets an empty root of its own, and
`iris_test` gives `RunTest` the compiled, non-abstract `%UnitTest.TestCase` subclasses the pattern
names: the class, the package and its subpackages, or a `*` prefix. They run from the database, so
no source file is needed. A root the instance already has is used as it is, so suites staged under it
run as before. `iris_coverage` runs its `test_path` the same way.

---

### `iris_coverage`

Standalone line coverage via `%Monitor.System.LineByLine`. Every mode runs as the service account when
one is configured, so an account without access to the monitor cannot stop or read another session's.

| Parameter        | Type     | Default  | Notes                                                                                                         |
| ---------------- | -------- | -------- | ------------------------------------------------------------------------------------------------------------- |
| `mode`           | string   | —        | **Required.** See modes below                                                                                 |
| `classes`        | string[] | —        | Classes to monitor; used with `start`/`run`                                                                   |
| `package`        | string   | —        | Package prefix — alternative to explicit `classes`                                                            |
| `test_path`      | string   | —        | `%UnitTest` class pattern to run (same rule as `iris_test`'s `pattern`); required for `run`                   |
| `target_pct`     | float    | —        | Fail threshold %                                                                                              |
| `cobertura_path` | string   | —        | Accepted, but no Cobertura file is written; `run` adds `cobertura_skipped` when TestCoverage is not installed |
| `namespace`      | string   | `"USER"` |                                                                                                               |
| `confirm`        | bool     | `false`  | Acknowledges a run on a `subject` server                                                                      |
| `server`         | string   | —        | Named server; omit for default                                                                                |

| Mode     | What it does                                                                       |
| -------- | ---------------------------------------------------------------------------------- |
| `check`  | Pre-flight: verify `gmheap ≥ 256 MB`; returns `testcoverage_available`             |
| `run`    | All-in-one: start → RunTest → stop → report; also returns `testcoverage_available` |
| `start`  | Start monitoring the given classes                                                 |
| `stop`   | Stop monitoring                                                                    |
| `report` | Collect results from a previously stopped run                                      |

```text
iris_coverage(mode="check")
iris_coverage(mode="run", package="MyApp", test_path="MyApp.Tests", target_pct=80)
iris_coverage(mode="run", classes=["MyApp.Service", "MyApp.Util"], test_path="MyApp.Tests")
```

Every mode except `report` is a write and needs the write gate open on the target server,
`check` included: it starts the line monitor to see that it can start, and stops it again.
`report` only reads the counters back.

Requires `gmheap ≥ 256 MB`. Run `mode=check` first. If `BBSIZ_NOT_CONFIGURED` is
returned, increase `gmheap` in Management Portal → System Administration →
Configuration → Additional Settings → Advanced Memory, then restart IRIS.

The line monitor is one per instance and belongs to whoever started it. `check`, `start` and
`run` refuse with `MONITOR_IN_USE` when one is running, and leave it running; `mode=stop` stops
it, for a monitor that is yours. A class counts over every routine it compiled to
(`MyApp.Service.0`, `MyApp.Service.1`, ...), and each entry lists them in `routines`. A class
with no compiled routine is `COVERAGE_ROUTINE_UNKNOWN`, and nothing runs. A class with 0 of 0
lines (never loaded during the run, or no executable lines) has `pct: null`, and a `null`
`total_pct` and `meets_target` when that is all there is: no lines is not 0%. If a line of the
run throws, the monitor is stopped anyway and the result carries `partial: true` and
`run_error`, with the coverage gathered before it; `meets_target` is `null` then. The count is
the executions of each line the monitor lists for the routine.

`run` and `start` run as the service account when one is set. The line monitor's state is
system-wide, so that account needs read-write access to the IRISSYS database's resource; without
it they answer `COVERAGE_PRIVILEGE_DENIED`.

---

### `iris_global` 🔒

Read, write, kill, or list IRIS global nodes. Gated — see [Data safety gates](#data-safety-gates).
`get` and `list` are reads, `set` is write-tier, and `kill` is destructive-tier (it needs
`destructive_tools_enabled = true` as well).

| Parameter        | Type     | Default | Notes                                                    |
| ---------------- | -------- | ------- | -------------------------------------------------------- |
| `action`         | string   | —       | **Required.** `"get"` \| `"set"` \| `"kill"` \| `"list"` |
| `global_name`    | string   | —       | **Required.** With or without one leading `^`; see below |
| `subscripts`     | string[] | —       | Subscript path; values validated `[a-zA-Z0-9 _.:\-]+`    |
| `value`          | string   | —       | Required for `action=set`                                |
| `subtree`        | bool     | —       | `get` only: include all descendants                      |
| `max_nodes`      | int      | `100`   | `get` + `subtree`; max 1000                              |
| `max_subscripts` | int      | `50`    | `list` action; max 500                                   |
| `acknowledgePhi` | bool     | —       | Required when global name matches a PHI pattern          |
| `confirm`        | bool     | `false` | Acknowledges a `set` or `kill` on a `subject` server     |
| `server`         | string   | —       | Named server; omit for default                           |
| `namespace`      | string   | —       |                                                          |

```text
iris_global(action="get", global_name="^MyApp.Config", subscripts=["timeout"])
iris_global(action="list", global_name="^MyApp.Config")
iris_global(action="set", global_name="^MyApp.Config", subscripts=["timeout"], value="30")
```

When a value is a non-empty `$List`, `get` also returns its elements as `list`, one string per element
and `null` for an element with no value, on the single node and on each subtree node. `value` stays the
raw bytes. A `$List` holds a Unicode string as UTF-16, so its raw bytes do not read as text.

**Global names.** `MyApp.Config` and `^MyApp.Config` are the same global, and every gate sees them
as the same name. After one optional `^`, a name is an optional `%`, a letter, then letters and
digits with single dots between them, up to 128 characters. Anything else is `INVALID_GLOBAL_NAME`, before any gate or IRIS
call: a subscript in the name (`MyApp("x")`), a second `^`, a space, an extended reference
(`^|"%SYS"|ROUTINE`), `$`, or a non-ASCII character. Put subscripts in `subscripts` and a
namespace in `namespace`. The same rules apply to `global_preview` and `global_kill`.

---

### `iris_source_control` 🔒

Check lock status, checkout, or execute SCM actions. Needs Atelier REST: on a docker_only or
NoPWS connection it answers `NOPWS_ATELIER_REQUIRED`. `status` and `menu` are reads; every other
action is a write (see `Diff` below).

| Parameter        | Type   | Default  | Notes                                                               |
| ---------------- | ------ | -------- | ------------------------------------------------------------------- |
| `action`         | string | —        | **Required.** `"status"` \| `"menu"` \| `"checkout"` \| `"execute"` |
| `document`       | string | —        | Document name                                                       |
| `action_id`      | string | —        | For `action=execute`: the menu action ID                            |
| `elicitation_id` | string | —        | Elicitation dialog resume ID                                        |
| `answer`         | string | —        | Elicitation dialog answer                                           |
| `confirm`        | bool   | `false`  | Has no effect; see below                                            |
| `server`         | string | —        | Named server; omit for default                                      |
| `namespace`      | string | `"USER"` |                                                                     |

CheckIn is opt-in via `IRIS_SCM_ALLOW_CHECKIN=1`, and refused as `CHECKIN_BLOCKED` without it.
Disconnect and Reconnect are opt-in via `IRIS_SCM_ALLOW_DISCONNECT=1`, refused as
`SCM_ADMIN_BLOCKED` without it; it is a separate switch: turning one on leaves the other off. Both apply
in `action=execute` and in the `menu` listing, and `check_config` reports each under
`scm_opt_ins`. Source control answers `UserAction` with a code from 0 to 7. 0 means no dialog is needed, 1 a
yes/no dialog and 7 a prompt for text (`action=execute` can take that one). 6 is the provider
declining (`SCM_REJECTED`). 2 to 5 need a window this tool cannot open (a web page, a program on
the client, text in the editor, documents in the editor) and are refused as `SCM_NEEDS_UI`; a
prompt at a call that cannot take text is `SCM_NEEDS_INPUT`. Any other number is
`SCM_ACTION_UNKNOWN` and an answer that is not a whole number, or is missing, is
`SCM_ACTION_UNPARSEABLE`. All four are fixed rules, and `iris_doc` `put` stops on them without
writing: an unreadable answer is never read as "no dialog needed". The reply is read from a
labelled record the snippet writes last, so a hook's own output before it does not change the
answer.

On a `subject` server a source-control write is always refused
(`SUBJECT_SCM_WRITE_BLOCKED`, a fixed rule); `confirm` does not lift it. Source control runs as
the connection account so that edits stay attributed to a real user.

`action=execute` with `action_id` `Diff` (or `%Diff`) is a read: it needs no write gate. Every other
id, including one iad does not know, is a write.

```text
iris_source_control(action="status", document="MyApp.MyClass.cls")
iris_source_control(action="checkout", document="MyApp.MyClass.cls")
iris_source_control(action="menu")   # list available actions
```

---

### Code-edit guard

`iris_execute`, `iris_ws_exec`, `iris_execute_method` and `iris_query` (`mode="write"`, or
`force`) reject text that reaches class or routine code. The check runs before execution — a
compound line mixing innocent data work with one blocked token is rejected entirely; nothing
executes. `iris_execute_method` is judged as `##class(<class>).<method>()`, and `iris_query` through
the SQL form of the check.

Blocked patterns: `%Dictionary.*Definition`, `$system.OBJ` / `%SYSTEM.OBJ` (Load, Compile,
UnCompile, Delete, Import, and variants), `%RoutineMgr`, `%Routine`, the routine-buffer commands
`ZLOAD`, `ZINSERT`, `ZREMOVE` and `ZSAVE`, and any reference to a code-storage or system global
(`^oddDEF`, `^rOBJ`, `^rINDEX`, `^ROUTINE`, `^%SYS*`, etc.), reads included. Comments are
ignored; string literals are scanned. The check is lexical: a name built at run time gets past
it, and the service account is the boundary that holds.

The error response includes a `matched` field naming the specific token and a
`remediation` field pointing to the correct tools:

- To write or delete a class/routine: `iris_doc` with `mode=put` or `mode=delete`.
- To compile: `iris_compile`.

The guard is non-configurable and applies to all connections. Error code:
`CODE_EDIT_BLOCKED`.

---

## Search and introspection

Most tools here read through a scratch class that iad compiles on the server and deletes after the
call. `read_only = "strict"` refuses those: `docs_introspect`, `resolve_dynamic_dispatch`,
`extract_message_map_routing`, `find_subclass_implementations`, `iris_table_info` and `iris_debug`.
`iris_symbols`, `iris_search`, `iris_info`, `iris_macro`, `iris_doc_search`, `iris_get_log` and
`check_config` still answer.

### `iris_symbols`

Search class names in `%Dictionary.ClassDefinition`. A plain term is a substring match, `Pkg.*` a
package prefix, `*` a glob. Returns `symbols` (rows with a `Name` column) and `count`. It lists no
methods; use `docs_introspect` for those.

| Parameter   | Type   | Default                | Notes                     |
| ----------- | ------ | ---------------------- | ------------------------- |
| `query`     | string | —                      | **Required.** Search term |
| `limit`     | int    | `20`                   |                           |
| `namespace` | string | connection's namespace |                           |

```text
iris_symbols(query="IRISDemo.*")
iris_symbols(query="Patient", limit=50)
```

---

### `iris_symbols_local`

Search `.cls`/`.mac`/`.inc` files on disk by glob pattern. No IRIS connection required.

| Parameter        | Type     | Default | Notes                                                                                                      |
| ---------------- | -------- | ------- | ---------------------------------------------------------------------------------------------------------- |
| `query`          | string   | —       | **Required.** Search string                                                                                |
| `workspace_path` | string   | —       | Directory to search, inside the [project directory](#project-directory); defaults to the project directory |
| `limit`          | int      | `50`    | Clamped to 1 to 500                                                                                        |
| `kinds`          | string[] | —       | Filter by symbol kind                                                                                      |

```text
iris_symbols_local(query="Patient")
iris_symbols_local(query="GetStatus", workspace_path="/home/user/myapp")
```

The crawl has a budget: 200,000 directory entries, 32 levels and 10 seconds. A crawl that runs out
stops and returns `truncated: true` with `truncated_reason` set to `file_budget`, `depth_budget` or
`time_budget`. Stopping at `limit` is not truncation. A path outside the project directory is
refused with `HOST_PATH_BLOCKED`. A `workspace_path` that does not exist returns
`WORKSPACE_NOT_FOUND`. The response carries `count` and `parse_warnings` (for example
`DUPLICATE_CLASS`).

---

### `docs_introspect`

Class inspection: methods, with `FormalSpec` parsed into `{name, type, byref, output, default}`
and `ReturnType`, and properties with their types. For BPL and DTL classes it also returns
`xdata_flow`, the step tree. It returns no class parameters, XData blocks or superclass list.

| Parameter    | Type   | Default                | Notes         |
| ------------ | ------ | ---------------------- | ------------- |
| `class_name` | string | —                      | **Required.** |
| `namespace`  | string | connection's namespace |               |

```text
docs_introspect(class_name="MyApp.BP.PatientProcess")
docs_introspect(class_name="Ens.BusinessProcess")
```

---

### `iris_search`

Full-text search within a document scope. Supports regex and category filters.

| Parameter        | Type     | Default                | Notes                                                                        |
| ---------------- | -------- | ---------------------- | ---------------------------------------------------------------------------- |
| `query`          | string   | —                      | **Required.** Search string                                                  |
| `documents`      | string[] | —                      | **Required.** Scope, e.g. `["MyApp.*.cls"]`; empty triggers `SCOPE_REQUIRED` |
| `regex`          | bool     | `false`                |                                                                              |
| `case_sensitive` | bool     | `false`                |                                                                              |
| `category`       | string   | —                      | `"CLS"` \| `"MAC"` \| `"INT"` \| `"INC"` \| `"ALL"`                          |
| `namespace`      | string   | connection's namespace |                                                                              |
| `limit`          | int      | `200`                  | Most matches, 1 to 10000; 200 is Atelier's own default                       |
| `inline`         | bool     | `false`                | Bypass log store                                                             |

Namespace-wide grep times out — always provide a `documents` scope.

A `regex` pattern matches anywhere in a line, as in grep; `^` and `$` anchor it to the start or
end. (Atelier itself matches a regex against the whole line, so iad wraps the pattern.)

Atelier stops at `limit` matches. When it does, the response has `limit_reached: true` and a
`warning`: there may be more matches than `results` holds. Narrow `documents` or raise `limit`.
Up to 1.6.1 iad sent no limit and did not report the cut-off, so a search could stop at 200
matches and look complete, and `regex: true` was read by Atelier as off.

```text
iris_search(query="GetPatient", documents=["MyApp.*.cls"])
iris_search(query="##class\(.*Patient", documents=["MyApp.*.cls"], regex=true)
```

---

### `iris_info`

Namespace discovery: documents, jobs, CSP apps, metadata.

| Parameter         | Type   | Default                | Notes                                                                                                                                      |
| ----------------- | ------ | ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ |
| `what`            | string | —                      | **Required.** `"documents"` \| `"modified"` \| `"namespace"` \| `"metadata"` \| `"jobs"` \| `"csp_apps"` \| `"csp_debug"` \| `"sa_schema"` |
| `doc_type`        | string | —                      | `"CLS"` \| `"MAC"` \| `"INT"` \| `"INC"` \| `"CSP"` \| `"ALL"`                                                                             |
| `name`            | string | —                      | For `what=sa_schema`: an XData namespace URL, e.g. `http://www.intersystems.com/deepsee`. Not a cube name                                  |
| `namespace`       | string | connection's namespace |                                                                                                                                            |
| `inline`          | bool   | `false`                | Return the document list in the response instead of the log store; capped at 500 documents (`truncated` and `total_count` say so)          |
| `include_scratch` | bool   | `false`                | `what=documents` only: also list iad's own `IrisDevTmp.*` scratch classes. Hidden otherwise, and `scratch_hidden` counts them              |

```text
iris_info(what="namespace")
iris_info(what="documents", doc_type="CLS")
iris_info(what="jobs")
iris_info(what="sa_schema", name="http://www.intersystems.com/deepsee")
```

For `what=documents` the list comes back under a top-level `documents` key. Without `inline` it goes to
the log store above 30 entries (`IRIS_INLINE_INFO` changes that), and `iris_get_log` reads the rest. With
`inline=true` it is cut at 500 (`IRIS_INFO_MAX_DOCUMENTS` changes that), and `hint` says how to narrow it.

`what=sa_schema` returns the Studio Assist grammar for that XData namespace. It does not list or describe BI cubes: run `%DeepSee.Utils` `%GetCubeList` and `%GetDimensionList` through `iris_execute` for those. A name that is not a URL is refused with `INVALID_PARAMS`, and a URL with no grammar returns `SA_SCHEMA_NOT_FOUND`. While IRIS is still building a grammar (fresh instance, or a cube class compiled since the last build), iad waits up to ten seconds, then returns `SA_SCHEMA_PENDING`.

---

### `iris_doc_search`

Search the InterSystems documentation site (docs.intersystems.com) through its Algolia index.
This is the one tool that sends text to a third party: the search text the agent wrote goes to
that service, with no IRIS credentials or data. On first use it also fetches a docs.intersystems.com
page to read the search key, and answers `DOC_SEARCH_KEY_UNAVAILABLE` if it cannot. It belongs to the
`docs` category.

| Parameter | Type   | Default | Notes                             |
| --------- | ------ | ------- | --------------------------------- |
| `query`   | string | —       | **Required.** Search text         |
| `version` | string | none    | e.g. `"2025.1"`                   |
| `product` | string | none    | e.g. `"InterSystems IRIS"`        |
| `hits`    | int    | `5`     | Most hits to return; capped at 10 |

Returns `{query, total_hits, hits: [{title, url, excerpt, breadcrumbs, version, product}]}`. An excerpt
is cut at 600 bytes.

---

### `iris_macro`

Inspect `$$$` macros: list, signature, location, definition, expand.

| Parameter   | Type     | Default                | Notes                                                                                   |
| ----------- | -------- | ---------------------- | --------------------------------------------------------------------------------------- |
| `action`    | string   | —                      | **Required.** `"list"` \| `"signature"` \| `"location"` \| `"definition"` \| `"expand"` |
| `name`      | string   | —                      | Macro name, with or without `$$$`. Required for every action but `list`                 |
| `args`      | string[] | `[]`                   | Arguments for `expand`                                                                  |
| `includes`  | string[] | —                      | Include files to look in, e.g. `["EnsConstants"]`. See below                            |
| `namespace` | string   | connection's namespace |                                                                                         |

System macros such as `$$$OK` resolve without an include. Other macros need the include that defines them. If you leave `includes` out, iad searches every include file in the namespace and answers from the one that defines the macro. The answer names that file in `document` and `line`. If you pass `includes`, iad looks only there.

A macro that no include defines returns `MACRO_NOT_FOUND`. It does not come back as a success with an empty result.

`action="list"` with no `includes` lists the namespace's include files. With `includes`, it lists the macros those files define themselves; a trailing `(` marks a macro that takes arguments.

```text
iris_macro(action="list")
iris_macro(action="list", includes=["EnsConstants"])
iris_macro(action="expand", name="eProductionStateRunning")      # → expansion ["1"], document EnsConstants.inc
iris_macro(action="signature", name="ISERR")                     # → signature "(x)"
iris_macro(action="expand", name="ISERR", args=["sc"])
```

---

### `iris_table_info`

Inspect a SQL table: storage type, backing globals, optional row count. A table projected from a class
returns `type: "class_projection"` with the class's real global names. A table created by DDL has no
class, so iad infers the global names from the table name (`^Schema.TableD`, `I`, `C`) and returns
`type: "ddl_table"`.

| Parameter           | Type   | Default                | Notes                                 |
| ------------------- | ------ | ---------------------- | ------------------------------------- |
| `table`             | string | —                      | **Required.** `"Schema.Table"` format |
| `include_row_count` | bool   | `false`                |                                       |
| `namespace`         | string | connection's namespace |                                       |

```text
iris_table_info(table="MyApp.Patient")
iris_table_info(table="MyApp.Patient", include_row_count=true)
```

---

### `resolve_dynamic_dispatch`

List the classes that define a method of this name, as candidates for a dynamic call
(`$classmethod`, `##class({var})`). It reads no call site. `confidence` depends on the candidate
count alone: 0.90 for one, 0.75 for 2 to 5, 0.55 for 6 to 20, 0.30 above that. `truncated` is true when
the count reaches `limit`. The answer is cached for 60 seconds, so a class compiled a moment ago may
not show.

| Parameter        | Type   | Default                | Notes                                            |
| ---------------- | ------ | ---------------------- | ------------------------------------------------ |
| `method_name`    | string | —                      | **Required.**                                    |
| `package_prefix` | string | —                      | Restrict candidates to a package, e.g. `"MyApp"` |
| `limit`          | int    | `50`                   |                                                  |
| `namespace`      | string | connection's namespace |                                                  |

```text
resolve_dynamic_dispatch(method_name="ProcessRequest", package_prefix="MyApp")
```

---

### `extract_message_map_routing`

Extract the routing table from a business process or router. A class with a `MessageMap` XData block
returns its routes. A BPL class returns `kind: "bpl"` with routes taken from its `Call` steps
(confidence 0.8), and a DTL class returns `kind: "dtl"` with `source_class` and `target_class` and no
routes. A class that is none of these returns `NOT_FOUND`. The `MessageMap` is read as the first 32,000
characters of the XData, and routes past that are dropped without a flag. The answer is cached for 60
seconds.

| Parameter    | Type   | Default                | Notes         |
| ------------ | ------ | ---------------------- | ------------- |
| `class_name` | string | —                      | **Required.** |
| `namespace`  | string | connection's namespace |               |

```text
extract_message_map_routing(class_name="MyApp.BP.PatientProcess")
```

---

### `find_subclass_implementations`

Find all concrete subclass implementations of a method across the inheritance hierarchy. `limit` caps
the matches after the hierarchy filter, not the walk. The answer is cached for 60 seconds.

| Parameter      | Type     | Default                | Notes                        |
| -------------- | -------- | ---------------------- | ---------------------------- |
| `method_name`  | string   | —                      | **Required.**                |
| `base_classes` | string[] | —                      | **Required.** Non-empty list |
| `limit`        | int      | `100`                  |                              |
| `namespace`    | string   | connection's namespace |                              |

```text
find_subclass_implementations(method_name="OnProcessInput",
                              base_classes=["Ens.BusinessProcess"])
```

---

## Debugging

### `iris_debug`

Map INT offsets to source lines, report a class's source map, and capture `$ZERROR` and `$ZPOSITION`.

| Parameter      | Type   | Default                | Notes                                                                                                       |
| -------------- | ------ | ---------------------- | ----------------------------------------------------------------------------------------------------------- |
| `action`       | string | —                      | **Required.** `"map_int"` \| `"error_logs"` \| `"capture"` \| `"source_map"`                                |
| `error_string` | string | —                      | For `action=map_int`: the IRIS error text with its `<NAME>` prefix, e.g. `"<UNDEFINED>x+3^MyApp.Patient.1"` |
| `class_name`   | string | —                      | For `action=source_map`                                                                                     |
| `limit`        | int    | `20`                   | Read by no action                                                                                           |
| `namespace`    | string | connection's namespace |                                                                                                             |

ObjectScript errors report INT line numbers. `map_int` resolves them to source
locations. A string that does not name a place (`<NAME>label+offset^routine`) returns
`INVALID_PARAMS`.

`error_logs` returns an empty `logs` list and a note: it does not read the IRIS error log. `capture`
reads `$ZERROR` and `$ZPOSITION` in the scratch process iad starts for the call, not in the process
whose error you want.

```text
iris_debug(action="map_int", error_string="<UNDEFINED>x+3^MyApp.Patient.1")
iris_debug(action="source_map", class_name="MyApp.Patient")
iris_debug(action="capture")
```

---

### `iris_get_log`

Retrieve a full result when a tool returns `truncated: true`.

| Parameter | Type   | Default | Notes                                                    |
| --------- | ------ | ------- | -------------------------------------------------------- |
| `id`      | string | —       | Log entry UUID; omit to list all stored entries          |
| `limit`   | int    | —       | Page size for one stored result; needs `id`; must be > 0 |
| `offset`  | int    | `0`     | Start index into that result; needs `id`                 |

An unknown `id` returns `LOG_NOT_FOUND`, and one past its time to live returns `LOG_EXPIRED`. The
listing without `id` ignores `limit` and `offset`.

```text
iris_get_log(id="a1b2c3d4-...")
iris_get_log()   # list all stored entries
```

---

### `check_config`

Show the active configuration. No parameters, and it always succeeds, so it works when
everything else does not. It makes no IRIS network call, except one `GET /api/atelier/` with the
service account (sending no code) when `IRIS_SERVICE_USERNAME` is set, to report whether that
account can log in. Run this first if anything seems misconfigured.

| Field                                                              | What it says                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| ------------------------------------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `server_version`, `connected`, `connection_source`, `iris_version` | Which build is running, and how the default server was found: `connection_source` is `config_file`, `env_vars`, `iris_select_container` or `auto_discovered`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `host`, `port`, `namespace`, `container`, `capabilities`           | The resolved default connection and what it can do (`atelier_rest`, `compile_path`, `private_web_server`, `webgateway_url`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `config_file`, `config_watch_path`, `config_loaded_at`             | The file that chose the connection (a file names one only through `host` or `container`), the path iad watches for a new project file (never the operator file), and when it last loaded. A file that holds neither is `config_file_named_no_target`, with a `config_file_warning` saying so and that `connection_source` names what chose the connection                                                                                                                                                                                                                                                                                                                  |
| `config_sources`                                                   | `operator_file` (`path`, `loaded`) and `workspace_file` (`path`, `kind`, `named_by`, `trust`, and `changed`/`lift` when trust lapsed or is missing)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `effective_policy`                                                 | One entry per server, `default` among them: each part (`mcpTemplate`, `allow`, `dataPolicy`, `globalBlocklist`, `dataPolicyKillAllowlist`, `irisAudit`, `writeTools`, `destructiveTools`, `role`, `compileTimeGate`) as `{value, from, file?, set_aside?}`, where `from` is `launch`, `operator_file`, `trusted_file`, `workspace_file`, `system_mode`, `strict_default` or, for `writeTools` and `destructiveTools` that strict read-only closed, `read_only_strict`. A part that combines two files (the blocklists, `irisAudit`) lists both in `from`. `compileTimeGate.value` is `"on"` or `"off"`, and `mcpTemplate` carries a `detail` when the system mode chose it |
| `set_aside`                                                        | Everything iad read and did not act on: `{id, kind, setting, server, file, reason, lift}`; see [Set-aside items](connecting.md#set-aside-items)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `write_tools_enabled`, `write_tools_source`                        | The default server's write tier and what decided it: `read_only_strict`, `operator_env`, `operator_file`, `config_file`, `legacy_allow_prod`, `inferred_system_mode`, `inferred_namespace`, `inferred_default` or `fail_closed`                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `destructive_tools_enabled`, `destructive_tools_source`            | The same for the destructive tier                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `compile_time_gate`                                                | `{enabled, from, file, set_aside}` for the [compile-time gate](connecting.md#compile-time-gate)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `identity`                                                         | Who the agent's code would run as: `service_account`, `os_user_opt_in` (`enabled`, `source`, `ignored`), `paths` (`http`, `docker_local`, `docker_ssh`, `ws_terminal`), `servers` and the `tools` covered. `http` reports `login` from one `GET /api/atelier/` that sends no code                                                                                                                                                                                                                                                                                                                                                                                          |
| `tls_verify`, `tls`                                                | The default connection's certificate check, and every server's with its `source` (`default`, `launch_env`, `config_file`, `servers_json`, `server_manager`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `discovery`                                                        | `skipped`: listeners the localhost scan did not send a credential to, with port and reason                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `credentials_withheld`                                             | The reason text for any credential kept from the default server: environment credentials kept from a host a project file named, a Server Manager secret for another endpoint, or a `.vscode` entry with no password                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| `ungated_tools`                                                    | The tools no category gate judges, an explicit list (`check_config`, which makes no IRIS call). Every other tool has a category; a tool with none is treated as `execute` and `admin` by the environment template and `allow`, so a tool added without a category is blocked, not open                                                                                                                                                                                                                                                                                                                                                                                     |
| `read_only`, `read_only_from`                                      | `strict` or `off`, and what asked for it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| `scm_opt_ins`                                                      | `{checkin, disconnect}`: whether each source-control opt-in is on                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| `objectscript_workspace`                                           | The `OBJECTSCRIPT_WORKSPACE` value, or null                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `telemetry_sink`                                                   | `local` (the default) or `iris`: telemetry always goes to the local file, and `iris` adds the IRIS global where the call's server allows it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| `audit`                                                            | The local audit log: its `path` and whether it keeps `payloads` as `sizes` or `full`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `skills`                                                           | Where served skills came from: `override_dir`, `override_kind`, `local_skills`, `ignored_dir` (a project's `skills/skills` left unread) and `ignored_hint`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `server_manager`                                                   | Whether Server Manager profiles were found and whether each credential resolved                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| `config_errors`                                                    | Values iad corrected or did not understand, and strict read-only combined with `irisAudit`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `config_parse_error`                                               | Present when a configuration file does not parse; every IRIS tool then answers `CONFIG_INVALID`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| _(failure count)_                                                  | Present when `irisAudit` emission has failed; the field is named in [connecting.md](connecting.md#irisaudit--opt-in-sysaudit-emission)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| `fallback_warning`                                                 | Present when the connection came from discovery with no configuration file, so the agent may be attached to the wrong instance                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |

A call to a project that has a file with loosening settings it has not trusted shows them here
before anything is refused:

```json
{
  "config_sources": {
    "operator_file": {
      "path": "/home/me/.iris-agentic-dev.toml",
      "loaded": true
    },
    "workspace_file": {
      "path": "/work/app/.iris-agentic-dev.toml",
      "kind": "workspace_file",
      "named_by": null,
      "trust": "untrusted",
      "lift": "run `iris-agentic-dev trust /work/app/.iris-agentic-dev.toml` in a terminal, then restart iad"
    }
  },
  "set_aside": [
    {
      "id": "workspace:write_tools_enabled",
      "kind": "untrusted_setting",
      "setting": "write_tools_enabled = true",
      "server": "default",
      "file": "/work/app/.iris-agentic-dev.toml",
      "reason": "the file is not trusted",
      "lift": "run `iris-agentic-dev trust /work/app/.iris-agentic-dev.toml` in a terminal, then restart iad"
    }
  ]
}
```

---

## Generation

<a id="iris_generate"></a>

### `iris_generate` 🔒

Build a prompt for generating ObjectScript. With `gen_type="class"` it reads the names of ten
non-system classes to guess a package prefix; with `gen_type="test"` it reads the methods of
`class_name`. The rest is a fixed prompt. No API key required. It needs the write tier although it
only reads and writes nothing.

| Parameter     | Type   | Default                | Notes                                                          |
| ------------- | ------ | ---------------------- | -------------------------------------------------------------- |
| `description` | string | —                      | **Required.** What to generate                                 |
| `gen_type`    | string | `"class"`              | `"class"` \| `"test"`                                          |
| `class_name`  | string | —                      | The class to write tests for; used only with `gen_type="test"` |
| `namespace`   | string | connection's namespace |                                                                |

```text
iris_generate(description="A REST API handler that validates patient demographics")
iris_generate(description="Cover the happy path", gen_type="test", class_name="MyApp.Patient")
```

---

<a id="iris_generate_class"></a>

### `iris_generate_class` 🔒

Generate a class from a description, store it and compile it. Requires `IRIS_GENERATE_CLASS_MODEL`
and the matching key in iad's environment: `ANTHROPIC_API_KEY` for a Claude model, `OPENAI_API_KEY` for
any other. `IRIS_GENERATE_TIMEOUT` sets the call timeout (default 60 seconds). Without them the call
fails with `LLM_UNAVAILABLE`. The description is sent to that provider. The generated text is stored under the name it declares, replacing any class of
that name, and compiled the way `iris_doc` put with `compile` does it: the compile-time gate reads
the text, the stored `.inc` files it includes are checked, and a superclass IRIS would compile with
it must be up to date. A refusal comes back as an error result and nothing is compiled. When IRIS
reports compile errors the model gets them once to fix the class, and the fixed text goes through
the same checks. The response carries `class_name`, `class_text`, `compiled`, `retried` and
`compile_errors`. Model output with no usable class name, or that fails syntax validation, returns
`INVALID_OUTPUT`. It stores through a scratch class, so `read_only = "strict"` refuses it.

| Parameter     | Type   | Default                | Notes                                                                                          |
| ------------- | ------ | ---------------------- | ---------------------------------------------------------------------------------------------- |
| `description` | string | —                      | **Required.**                                                                                  |
| `overwrite`   | bool   | `false`                | Accepted and not read: the generated class replaces a stored class of the same name either way |
| `namespace`   | string | connection's namespace |                                                                                                |

```text
iris_generate_class(description="A %Persistent class storing patient visit records with indexes on PatientID and VisitDate")
```

---

<a id="iris_generate_test"></a>

### `iris_generate_test` 🔒

Ask the configured model for a `%UnitTest.TestCase` for `class_name`. It needs `IRIS_GENERATE_CLASS_MODEL`
and a key, as `iris_generate_class` does, and answers `LLM_UNAVAILABLE` without them. It introspects the
class's methods, then returns `class_name`, `test_class_name`, `test_text` and `introspected`. It stores
and compiles nothing: put the text with `iris_doc`. Model output that fails syntax validation returns
`INVALID_OUTPUT`.

| Parameter    | Type   | Default                | Notes         |
| ------------ | ------ | ---------------------- | ------------- |
| `class_name` | string | —                      | **Required.** |
| `namespace`  | string | connection's namespace |               |

```text
iris_generate_test(class_name="MyApp.Service")
```

---

## Interoperability

These tools work over HTTP, with no container. With no HTTP route (a NoPWS instance) they run through
`docker exec`, as `iris_execute` does. Most read through a scratch class that iad compiles on the
server and deletes after the call, and `read_only = "strict"` refuses those: `iris_production`,
`iris_production_item`, `iris_production_diff`, `iris_message_body`, `iris_business_rule_info`,
`iris_credential_manage`, `iris_lookup_manage` and `iris_lookup_transfer`. `iris_interop_query` and
`iris_credential_list` still answer.

### `iris_production` 🔒

Start, stop, update, check, or recover a production. `status`, `check` and `get_autostart` read and
need no write tier. `start`, `stop`, `update`, `recover` and `set_autostart` need the write tier.

| Parameter         | Type   | Default                | Notes                                                                                                                   |
| ----------------- | ------ | ---------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `action`          | string | `"status"`             | `"status"` \| `"start"` \| `"stop"` \| `"update"` \| `"check"` \| `"recover"` \| `"get_autostart"` \| `"set_autostart"` |
| `production_name` | string | —                      | `start` only: the production class name. `stop`, `update` and `recover` act on the running production                   |
| `production`      | string | —                      | `set_autostart` only — the class name to autostart. **No other action reads this key**                                  |
| `timeout`         | int    | `30`                   | Seconds; `stop` only. `update` always uses 30                                                                           |
| `force`           | bool   | `false`                | `stop` only. `update` never forces                                                                                      |
| `enabled`         | bool   | `true`                 | `set_autostart` only; `false` clears the autostart production                                                           |
| `namespace`       | string | connection's namespace |                                                                                                                         |

`production_name` and `production` are two distinct keys, and each action reads exactly
one of them. Passing `production` to `start` is silently ignored — the production name
goes out empty. With `set_autostart` and no `production`, the running production is used
(`NO_PRODUCTION` if none runs).

```text
iris_production(action="status")
iris_production(action="stop", timeout=60, force=true)
iris_production(action="start", production_name="MyApp.Production")
iris_production(action="set_autostart", production="MyApp.Production", enabled=true)
```

---

<a id="iris_interop_query-"></a>

### `iris_interop_query`

Query production logs, queue depths, or message archive.

| Parameter        | Type            | Default                | Notes                                                                                                                                |
| ---------------- | --------------- | ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------ |
| `what`           | string          | `"logs"`               | Enum: `"logs"` \| `"queues"` \| `"messages"`                                                                                         |
| `component`      | string          | —                      | `logs`: filter by business host name                                                                                                 |
| `log_type`       | string          | `"error,warning"`      | `logs` only; comma-separated, see below                                                                                              |
| `limit`          | int             | `50`                   | Applies to `logs` and `messages`                                                                                                     |
| `source`         | string          | —                      | `messages`: filter by source                                                                                                         |
| `target`         | string          | —                      | `messages`: filter by target                                                                                                         |
| `message_class`  | string          | —                      | `messages`: filter by message class                                                                                                  |
| `session_id`     | int \| string   | —                      | `messages`: one session's messages; decimal string accepted                                                                          |
| `since_id`       | int \| string   | —                      | `messages`: tail after this header ID                                                                                                |
| `body_class`     | string          | —                      | `messages`: body class to join, e.g. `Ens.StringContainer`                                                                           |
| `body_where`     | string          | —                      | `messages`: SQL predicate on the joined body table                                                                                   |
| `body_select`    | array\<string\> | —                      | `messages`: body-table columns to add to each row                                                                                    |
| `search_table`   | object          | —                      | `messages`: indexed Search Table search — see below                                                                                  |
| `acknowledgePhi` | bool            | `false`                | Required with `body_class`, `body_where`, `body_select` or `search_table` when `dataPolicy` is `allow`; `acknowledge_phi` also works |
| `namespace`      | string          | connection's namespace | `messages` only; `logs` and `queues` read the connection's namespace                                                                 |
| `server`         | string          | —                      | Named server; omit for default                                                                                                       |

`log_type` takes any comma-separated subset of `assert`, `error`, `warning`, `info`, `trace`,
`alert` — the six values of `Ens.Util.Log.Type`, matched case-insensitively. A name that is not one
of those six contributes no filter, and the response reports it under `unknown_log_types` rather
than quietly widening the query to every severity.

`search_table` takes `prop` (required), one of `value` or `value_like`, and optional
`class` and `extent` (default `EnsLib.HL7.SearchTable`).

The body arguments and `search_table` are separate modes: passing both returns `INVALID_PARAMS`.
`body_where` and `body_select` need `body_class`, and each `body_select` entry must be a plain column
name. The response carries `body_table` and `sql`. A `search_table` search can answer
`SEARCH_PROP_NOT_FOUND` (with `available_props`), `SEARCH_TABLE_NOT_FOUND` or `BODY_CLASS_NOT_FOUND`.
A Search Table indexes only the messages received after it was configured, so a search can match
nothing for older ones.

A call that names `body_class`, `body_where`, `body_select` or `search_table` reads message
bodies (a Search Table search returns the indexed field's value, such as a patient identifier taken
from an HL7 message), so it is a bulk-data call: it is refused with `DATA_POLICY_BLOCKED` unless the target server's `dataPolicy`
is `allow` (`redact` does not admit it, because the rows are not HL7 text iad could redact).
Under `allow` each of those four also needs `acknowledgePhi=true`, as `iris_message_body` does, and
is refused with `PHI_ACK_REQUIRED` without it. The value must be the JSON boolean `true`; the string
`"true"` does not count. An empty `body_select` selects nothing and needs no
acknowledgement. Without those arguments the tool lists headers, logs and
queues under any policy.

`body_where` is one condition, joined to the query as `(…)`. It is read the way IRIS reads SQL:
quotes, comments and parentheses count only where IRIS counts them. It is refused when it holds a
comment or `;` outside a quote, a quote that never closes, an unbalanced parenthesis, `UNION`,
`INTERSECT`, `EXCEPT`, `SELECT`, `INTO`, or a write keyword. A quoted string can hold any of
those: `Name = 'a;b -- c'` is an ordinary filter.

```text
iris_interop_query(what="logs", log_type="error", limit=50)
iris_interop_query(what="queues")
iris_interop_query(what="messages", source="MyApp.BS.HL7Listener", limit=20)
```

---

### `iris_production_item` 🔒

Enable, disable, or get/set settings on an individual production config item. All four actions, `get_settings`
included, need the write tier. They act on the running production (`NO_PRODUCTION` if none runs), and an
unknown item returns `ITEM_NOT_FOUND`. `enable`, `disable` and `set_settings` change the live production and
apply it at once with `UpdateProduction` (10 second timeout, no force); `UPDATE_FAILED` reports a failed
apply. `get_settings` returns only the settings stored on the item.

| Parameter   | Type                 | Default                | Notes                                                                           |
| ----------- | -------------------- | ---------------------- | ------------------------------------------------------------------------------- |
| `action`    | string               | —                      | **Required.** `"enable"` \| `"disable"` \| `"get_settings"` \| `"set_settings"` |
| `item`      | string               | —                      | **Required.** Production item name                                              |
| `settings`  | map\<string,string\> | `{}`                   | For `set_settings`                                                              |
| `namespace` | string               | connection's namespace |                                                                                 |
| `server`    | string               | —                      | Named server; omit for default                                                  |

Works via Atelier HTTP — no Docker required.

```text
iris_production_item(action="get_settings", item="MyApp.BO.LabResults")
iris_production_item(action="set_settings", item="MyApp.BO.LabResults",
                     settings={"ReplyCodeActions": "E=R,D=C,~=C"})
iris_production_item(action="disable", item="MyApp.BS.HL7Listener")
```

---

### `iris_production_diff`

Compare the running production's items with the production class as stored in IRIS: item names,
classes and `Enabled` flags only, not settings. It needs source control configured for the production
class and returns `NO_SCM` without it. A production that does not exist returns `PRODUCTION_NOT_FOUND`, and
none running returns `NO_PRODUCTION`.

| Parameter    | Type   | Default                | Notes                                    |
| ------------ | ------ | ---------------------- | ---------------------------------------- |
| `production` | string | —                      | Defaults to currently running production |
| `namespace`  | string | connection's namespace |                                          |
| `server`     | string | —                      | Named server; omit for default           |

```text
iris_production_diff()
iris_production_diff(production="MyApp.Production")
```

---

### `iris_message_body`

Read a message body by ID. A bulk-data tool: what it returns depends on the target server's
`dataPolicy`, see [Data safety gates](#data-safety-gates).

| Parameter        | Type   | Default                | Notes                                                                 |
| ---------------- | ------ | ---------------------- | --------------------------------------------------------------------- |
| `message_id`     | string | —                      | **Required.** `Ens.MessageHeader` ID                                  |
| `max_bytes`      | int    | `65536`                | Clamped to 1 MB (1048576)                                             |
| `acknowledgePhi` | bool   | `false`                | Required with `dataPolicy = "allow"`                                  |
| `dataPolicy`     | string | none                   | `block` \| `redact` \| `allow`; omitted means the server's own policy |
| `namespace`      | string | connection's namespace |                                                                       |
| `server`         | string | —                      | Named server; omit for default                                        |

The policy that applies is the stricter of the server's `dataPolicy` and the call's, so passing
`allow` here cannot widen what a configuration file restricted, and a call that passes none gets
the server's own (a server set to `redact` answers a call that names no policy with a redacted
body). The value is read trimmed and in any case (`Allow` is `allow`); any other value is
`INVALID_PARAMS`. `acknowledge_phi` and `data_policy` are accepted for `acknowledgePhi` and
`dataPolicy`. The result of the policy:

| Policy   | Result                                                                                                                                                                                                                             |
| -------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `block`  | `DATA_POLICY_BLOCKED` when the server's policy is `block`, answered before the tool runs; `PHI_POLICY_BLOCKED` when the call's own `dataPolicy` is `block` on a server set to `redact` or `allow`. Nothing of the body is returned |
| `redact` | An HL7 v2 body with the identifying fields of PID, NK1, GT1, IN1, IN2 and MSH-3 replaced by `[REDACTED]` (list below); any other content (XML, JSON, plain text) is refused with `BODY_NOT_REDACTABLE`                             |
| `allow`  | The body, once the call carries `acknowledgePhi: true` (`PHI_ACK_REQUIRED` otherwise)                                                                                                                                              |

`redact` is a field mask, not de-identification. The result has no `redacted` field; the sign that the
mask ran is `[REDACTED]` in `body`. It replaces these HL7 v2.5 fields with `[REDACTED]` and leaves every other field, segment and line of
free text (PV1, OBX, NTE and the rest) as stored; an empty field stays empty:

| Segment | Masked fields                                                                                                                                                                            |
| ------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| MSH     | MSH-3 sending application                                                                                                                                                                |
| PID     | PID-2, 3, 4 (ids), 5 name, 6 mother's maiden name, 7 birth date, 8 sex, 9 alias, 11 address, 12 county, 13 and 14 phones, 18 account number, 19 SSN, 20 driver's licence                 |
| NK1     | NK1-2 name, 4 address, 5 and 6 phones, 12 employee number, 16 birth date, 30 contact name, 31 contact phone, 32 contact address, 33 identifiers, 37 contact SSN                          |
| GT1     | GT1-2 guarantor number, 3 name, 4 spouse name, 5 address, 6 and 7 phones, 8 birth date, 12 SSN, 16 employer name, 17 employer address, 18 employer phone, 19 employee id, 29 employer id |
| IN1     | IN1-10 group employee id, 16 insured's name, 18 birth date, 19 address, 36 policy number, 43 sex, 44 employer address, 49 insured's id                                                   |
| IN2     | IN2-1 insured's employee id, 2 insured's SSN                                                                                                                                             |

The result is `{success, message_id, content_type, body, truncated, actual_size}`, plus
`max_bytes_clamped: true` when `max_bytes` was cut to 1 MB. Other errors are `INVALID_MESSAGE_ID`,
`MESSAGE_NOT_FOUND`, `UNSUPPORTED_BODY_CLASS` and `STREAM_READ_ERROR`.

A segment is recognised after blanks, `\x0b` (MLLP start) or `\x1c` in front of its name are set
aside, and a stray `\x0b` or `\x1c` between segments counts as a segment break.

```text
iris_message_body(message_id="123456")
iris_message_body(message_id="123456", dataPolicy="allow", acknowledgePhi=true)
```

---

### `iris_business_rule_info`

List or inspect business rules. It reads rule classes, which extend `Ens.Rule.Definition` and hold an
`XData RuleDefinition` block (the kind the Rule Editor opens), and the legacy `Ens.Rule.RuleSet` table
from before 2012. Each result says which with `kind: "class"` or `kind: "legacy"`.

`get` on a rule class returns its rule type (`Ens.Rule.GeneralBusinessRuleAssist`,
`EnsLib.MsgRouter.RuleAssist`, ...), its context class, and each rule set's rules with their `when`
conditions and actions. On a legacy rule set it returns condition and action counts only. Earlier versions read the legacy table alone, so it answered `RULE_NOT_FOUND` for every rule class.

| Parameter   | Type   | Default                | Notes                             |
| ----------- | ------ | ---------------------- | --------------------------------- |
| `action`    | string | —                      | **Required.** `"list"` \| `"get"` |
| `rule_name` | string | —                      |                                   |
| `namespace` | string | connection's namespace |                                   |
| `server`    | string | —                      | Named server; omit for default    |

```text
iris_business_rule_info(action="list")
iris_business_rule_info(action="get", rule_name="MyApp.RoutingRule")   # the rule class name
```

---

### `iris_credential_list`

List Ensemble credentials. Passwords are never returned.

| Parameter   | Type   | Default                |
| ----------- | ------ | ---------------------- |
| `namespace` | string | connection's namespace |

No other parameters, and no `server`: it uses the default server. The list is cut at 100 rows (`truncated` and
`total_count` say so).

---

### `iris_credential_manage` 🔒 ☠

Create, update, or delete an Ensemble credential. All three actions need the destructive tier. `create` needs both `username` and `password` (`INVALID_PARAMS` without them), `update`
takes either, and a clash returns `CREDENTIAL_EXISTS` or `CREDENTIAL_NOT_FOUND`. The password travels in the
`X-IAD-Args` header, never in scratch-class source. It takes no `server`: it uses the default server.

| Parameter   | Type   | Default                | Notes                                                |
| ----------- | ------ | ---------------------- | ---------------------------------------------------- |
| `action`    | string | —                      | **Required.** `"create"` \| `"update"` \| `"delete"` |
| `id`        | string | —                      | **Required.** Credential ID                          |
| `username`  | string | —                      |                                                      |
| `password`  | string | —                      |                                                      |
| `namespace` | string | connection's namespace |                                                      |

---

<a id="iris_lookup_manage-"></a>

### `iris_lookup_manage` 🔒 ☠

Read, write, delete, or list Ensemble lookup table entries. `set` and `delete` are 🔒 ☠ gated, and so is
any unknown `action`. The read actions (`get`, `list_keys`, `list_tables`) need neither the write nor the
destructive tier, but they still pass the category and template gates, and `list_tables` is cut at 100
(`truncated`, `total_count`). It takes no `server`: it uses the default server.

| Parameter   | Type   | Default                | Notes                                                                              |
| ----------- | ------ | ---------------------- | ---------------------------------------------------------------------------------- |
| `action`    | string | —                      | **Required.** `"get"` \| `"set"` \| `"delete"` \| `"list_keys"` \| `"list_tables"` |
| `table`     | string | —                      | Table name                                                                         |
| `key`       | string | —                      |                                                                                    |
| `value`     | string | —                      | For `action=set`                                                                   |
| `namespace` | string | connection's namespace |                                                                                    |

A key set to an empty value exists: `get` returns `value: ""`. `get` or `delete` of a key that was
never set answers `KEY_NOT_FOUND`, and either action on a missing table answers `TABLE_NOT_FOUND`.

```text
iris_lookup_manage(action="list_tables")
iris_lookup_manage(action="list_keys", table="FacilityMap")
iris_lookup_manage(action="get", table="FacilityMap", key="MGH")
```

---

<a id="iris_lookup_transfer"></a>

### `iris_lookup_transfer` 🔒 ☠

Export or import an Ensemble lookup table as XML. Import replaces the whole table, so it is in
the destructive tier (☠); export is a read. `export` returns `xml` and `entry_count`, and answers
`TABLE_NOT_FOUND` for a missing table. `import` needs `xml` (`INVALID_PARAMS` without it, `INVALID_XML` for
text IRIS cannot read) and writes it to a temporary file on the IRIS host's file system. It takes no
`server`: it uses the default server.

| Parameter   | Type   | Default                | Notes                                  |
| ----------- | ------ | ---------------------- | -------------------------------------- |
| `action`    | string | —                      | **Required.** `"export"` \| `"import"` |
| `table`     | string | —                      | **Required.**                          |
| `xml`       | string | —                      | For `action=import`                    |
| `namespace` | string | connection's namespace |                                        |

---

## Administration

Most tools in this section are ported from Pierre Abdelsayed's Server Manager MCP work.
The global confirmation pattern, namespace/database admin, observability tools, HL7
schema tools, Mermaid diagrams, and `resolve_storage` all originate from his design.

### `global_preview`

Preview the top N subscripts of an IRIS global and mint a confirmation token for a
subsequent `global_kill`. Returns up to `count` entries (`{key, value}`), `total_subscripts`
(how many entries this preview read, so never more than `count`), the `confirm_token` and
`confirm_expires`; the token expires in 5 minutes. The system blocklist and the PHI name gate apply
before anything is read; a refused preview returns no entries and no token. A global whose name
matches the PHI patterns cannot be previewed or killed with these two tools, because neither
accepts `acknowledgePhi`; use `iris_global`.

| Parameter | Type   | Default | Notes                                          |
| --------- | ------ | ------- | ---------------------------------------------- |
| `global`  | string | —       | **Required.** Global name, with or without `^` |
| `count`   | number | `20`    | Max entries to preview (1–100)                 |
| `server`  | string | —       | Named server; omit for default                 |

### `global_kill` 🔒 ☠

Kill an IRIS global after confirming with a token from `global_preview`. The token
validates the global name and server — a token issued for `^Foo` cannot be used to kill
`^Bar`. Tokens expire after 5 minutes. Write- and destructive-gated, and the system blocklist and PHI
name gate apply. On a connection whose `mcpTemplate` is `live` or `test` it is refused, like
`iris_global` with `action=kill`.

| Parameter       | Type   | Default | Notes                                            |
| --------------- | ------ | ------- | ------------------------------------------------ |
| `global`        | string | —       | **Required.** Must match the global in the token |
| `confirm_token` | string | —       | **Required.** Token from `global_preview`        |
| `server`        | string | —       | Named server; omit for default                   |

### `iris_namespace_list`

List all namespaces on the connected IRIS instance.

| Parameter | Type   | Default | Notes                          |
| --------- | ------ | ------- | ------------------------------ |
| `server`  | string | —       | Named server; omit for default |

### `iris_namespace_create` 🔒 ☠

Create a namespace that maps its globals to the database `db_path` (default: a database named
like the namespace) and its routines to a database named like the namespace. Both databases must
already exist; this tool does not create them. Write-gated and destructive-gated.

| Parameter | Type   | Default | Notes                                                                              |
| --------- | ------ | ------- | ---------------------------------------------------------------------------------- |
| `name`    | string | —       | **Required.** A letter, then letters, digits, `_` or `-`; a leading `%` is allowed |
| `db_path` | string | `name`  | Name of an existing database to use for globals (not a directory path)             |
| `server`  | string | —       | Named server; omit for default                                                     |

### `iris_database_list`

List databases, their directory paths, and free space. Each entry includes
`size_mb`, `free_space_mb`, `free_pct`, and `max_size_mb` (null when unlimited).

| Parameter | Type   | Default | Notes                          |
| --------- | ------ | ------- | ------------------------------ |
| `server`  | string | —       | Named server; omit for default |

### `iris_mirror_status`

Report mirror membership and role for the connected IRIS instance. Non-mirror
instances return `{is_member: false}`. Useful as a pre-flight check before
operations that require a primary.

| Parameter | Type   | Default | Notes                          |
| --------- | ------ | ------- | ------------------------------ |
| `server`  | string | —       | Named server; omit for default |

**Response fields:** `is_member` (bool), `mirror_name` (string or null),
`member_type` (string or null — primary/backup/async), `is_primary` (bool).

<a id="iris_system_performance"></a>

### `iris_system_performance` 🔒

Manage IRIS SystemPerformance (pbuttons) profiles, start and poll runs, and locate the report a
finished run wrote. `start`, `add_profile` and `delete_profile` need the write tier; the other
modes do not.

| Parameter          | Type    | Default | Notes                                                                                                                         |
| ------------------ | ------- | ------- | ----------------------------------------------------------------------------------------------------------------------------- |
| `mode`             | string  | —       | **Required.** `start` / `status` / `last_runid` / `list_profiles` / `add_profile` / `delete_profile` / `list_runs` / `report` |
| `profile`          | string  | `test`  | `mode=start`: which profile to run. `mode=add_profile` / `delete_profile`: which profile to create or remove                  |
| `run_id`           | string  | —       | Required for `mode=status`. Optional for `mode=report` — omit for the newest completed run                                    |
| `description`      | string  | —       | Required for `mode=add_profile`                                                                                               |
| `interval_seconds` | integer | —       | Required for `mode=add_profile`. Seconds between samples; the shipped profiles use 1 to 60                                    |
| `sample_count`     | integer | —       | Required for `mode=add_profile`. `interval_seconds × sample_count` is the run length                                          |
| `server`           | string  | —       | Named server; omit for default                                                                                                |

**Response fields:** `success` (bool), `mode` (string).

- `mode=start` returns `profile` and `run_id`. The run ID comes straight from
  `$$run^SystemPerformance(profile)`.
- `mode=last_runid` returns `run_id` and `in_progress` (bool). It reads
  `^IRIS.SystemPerformance("run")` before `("history")`, so a run that is still collecting is
  reported with `in_progress: true` — a run gets no history node until it finishes.
- `mode=status` returns `wait_time` (string from `$$waittime^SystemPerformance`, e.g.
  `"7 minutes"`).
- `mode=list_profiles` returns `profiles` and `count`. Each profile has `name`,
  `interval_seconds`, `sample_count`, `duration_minutes`, and `description`.
- `mode=add_profile` returns the stored `profile`, `interval_seconds`, `sample_count`, and
  `duration_minutes`. A duplicate name comes back as `success: false` with IRIS's own
  `profile name exists already`.
- `mode=delete_profile` returns the deleted `profile`. A deleted profile is one `add_profile`
  away from being back, so this is a write, not a destructive operation.
- `mode=list_runs` returns `runs` (newest first, capped at 100) and `count`. Each run has
  `run_id`, `completed_at`, `output_dir`, and `profile`.
- `mode=report` returns `run_id`, `completed_at`, `output_dir`, `report_path`, `size_bytes`, and
  `exists`. A run still collecting has no report yet and comes back with `exists: false` and a
  `note` saying so.

Profile names accept letters, digits and underscore only. That is stricter than IRIS itself:
`addprofile` accepts `"bad name"`, returns success, and stores the profile as `badname` — so the
name you asked for does not exist and nothing tells you. Names outside the safe set are rejected
before the call.

The completed report lands in the instance's mgr directory as
`<host>_<instance>_<run_id>.html`; `mode=report` resolves that path and falls back to scanning
the run's output directory if the host name has changed since. There is no cancel entry point —
a started profile runs to completion, so prefer `test` unless you need a longer window.

### `iris_database_stats`

Show free space and free blocks for one database directory, or all of them. Each row is
`{directory, free_space_mb, free_blocks}`.

| Parameter | Type   | Default | Notes                                            |
| --------- | ------ | ------- | ------------------------------------------------ |
| `db`      | string | —       | Database directory path. Omit for every database |
| `server`  | string | —       | Named server; omit for default                   |

### `journal_search`

Search the IRIS journal for global set/kill records. A bulk-data tool: it needs
`dataPolicy = "allow"` on the target server (`DATA_POLICY_BLOCKED` otherwise; `redact` does not
admit it, since a journal record's value is not a message there is a rule to redact). It returns
which globals changed and when, never the values.

| Parameter        | Type   | Default | Notes                                       |
| ---------------- | ------ | ------- | ------------------------------------------- |
| `start`          | string | —       | ISO 8601 lower bound on the record time     |
| `end`            | string | —       | ISO 8601 upper bound on the record time     |
| `global_pattern` | string | —       | Substring the global reference must contain |
| `max_entries`    | number | `100`   | Cap on returned records; clamped to 1–500   |
| `server`         | string | —       | Named server; omit for default              |

The answer is `{entries: [{timestamp, type, job_id, global}], returned, truncated,
truncated_reason, scanned}`. The search walks the current journal file from its newest record
back, so records come newest first and a search for something recent ends early; a record before
`start` ends the walk. It reads at most 200,000 records and runs at most 20 seconds, so the answer says how far it got:
`scanned` is the records read, `truncated` is `true` when the walk stopped before the start of the
journal or `start`, and `truncated_reason` is `max_records`, `scan_cap` or `time_cap` (`null` when
the walk finished). **A truncated answer has not seen the rest of the file.** Narrow `start`/`end`
or `global_pattern`, and read `scanned`. The walk reads records one by one in iad's own code; it
does not call `%SYS.Journal.File:Search`, which writes one `messages.log` line per record it
visits and can fill the log of a busy instance. A request that outruns the HTTP timeout anyway
answers `JOURNAL_SEARCH_TIMEOUT`, naming the journal file and its size.

### `query_audit_log`

Query the `%SYS.Audit` table for recent events.

Both filters are equality comparisons (`EventType = ?`, `Username = ?`), not substring
matches — `event_type="Login"` will not find `LoginFailure`.

| Parameter    | Type   | Default | Notes                                              |
| ------------ | ------ | ------- | -------------------------------------------------- |
| `event_type` | string | —       | Exact match on the `EventType` column              |
| `user`       | string | —       | Exact match on the `Username` column               |
| `start`      | string | —       | Lower bound on `UTCTimeStamp`, inclusive; ISO 8601 |
| `end`        | string | —       | Upper bound on `UTCTimeStamp`, inclusive; ISO 8601 |
| `limit`      | number | `100`   | Max rows; clamped to 1–500                         |
| `server`     | string | —       | Named server; omit for default                     |

### `stream_inspect`

Read the start of a stream by OID. Returns the stream's `class`, its whole `size`, the content,
`truncated`, the `max_chars` cap the read used, and the line count of what came back. `class` is the
class the read went through (`%Stream.GlobalCharacter`); character and binary streams share storage,
so it says nothing about what the stream holds, and the answer makes no text or binary claim. An id
that holds no stream is `STREAM_NOT_FOUND`, which is not the same as a stream of size 0. The target
server's `dataPolicy` decides what comes back: `allow` returns the content, `redact` returns HL7 v2
with the identifying fields masked (not de-identified; see the redact row above) and refuses other
content (`BODY_NOT_REDACTABLE`), and `block` refuses the content (`DATA_POLICY_BLOCKED`). A refused
stream still answers with `class`, `size` and `line_count`. Under `allow` the call also needs
`acknowledgePhi=true`, as `iris_message_body` does, and is refused with `PHI_ACK_REQUIRED` without
it.

| Parameter        | Type    | Default          | Notes                                                               |
| ---------------- | ------- | ---------------- | ------------------------------------------------------------------- |
| `oid`            | string  | —                | **Required.** Stream OID                                            |
| `max_chars`      | integer | `20000`          | Most characters to return from the start, at most `1000000` (min 1) |
| `namespace`      | string  | the connection's | Namespace that contains the stream                                  |
| `acknowledgePhi` | bool    | `false`          | Required when `dataPolicy` is `allow`; `acknowledge_phi` also works |
| `server`         | string  | —                | Named server; omit for default                                      |

### `my_access`

Show the current user's name, full name and roles for the connected session.

| Parameter | Type   | Default | Notes                          |
| --------- | ------ | ------- | ------------------------------ |
| `server`  | string | —       | Named server; omit for default |

### `capability_matrix`

Show the roles assigned to one user. Returns `{user, full_name, roles}` from
`Security.Users` — one user, not a namespace-by-privilege matrix.

| Parameter | Type   | Default     | Notes                          |
| --------- | ------ | ----------- | ------------------------------ |
| `user`    | string | `$USERNAME` | Username to look up            |
| `server`  | string | —           | Named server; omit for default |

### `hl7_schema_list`

List available HL7 2.x schema versions. Returns `HL7_NOT_AVAILABLE` if
`EnsLib.HL7.Schema` is absent. Requires HealthShare or IRIS for Health — not present on
plain IRIS regardless of edition.

| Parameter   | Type   | Default          | Notes                          |
| ----------- | ------ | ---------------- | ------------------------------ |
| `namespace` | string | the connection's | Namespace to list from         |
| `server`    | string | —                | Named server; omit for default |

### `hl7_schema_inspect`

With `segment`, list that segment's fields (`field`, `description`) for a specific HL7 schema
version. Without it, list the message structure names for the schema.

| Parameter   | Type   | Default          | Notes                                        |
| ----------- | ------ | ---------------- | -------------------------------------------- |
| `schema`    | string | —                | **Required.** e.g. `"2.6"`                   |
| `segment`   | string | —                | Segment name filter, e.g. `"PID"` (optional) |
| `namespace` | string | the connection's | Namespace to read the schema from            |
| `server`    | string | —                | Named server; omit for default               |

### `mermaid_class`

Generate a Mermaid class diagram showing inheritance for one class. Walks the `Super`
hierarchy up to `depth` levels. A `%` in a class name is written `Pct_` in the diagram, so
`%Library.Persistent` appears as `Pct_Library.Persistent`. The response is
`{success, class, depth, diagram}`.

| Parameter   | Type   | Default          | Notes                                   |
| ----------- | ------ | ---------------- | --------------------------------------- |
| `class`     | string | —                | **Required.** Starting class            |
| `depth`     | number | `3`              | Levels of `Super` to walk (clamped 1–5) |
| `namespace` | string | the connection's | Namespace to query                      |
| `server`    | string | —                | Named server; omit for default          |

### `mermaid_production`

Generate a Mermaid flowchart with the production as the root and one node per configured item
(name and class), each linked to the production; disabled items carry `:::disabled`. It does not
draw routing between items. The response also has `item_count`.

| Parameter    | Type   | Default          | Notes                               |
| ------------ | ------ | ---------------- | ----------------------------------- |
| `production` | string | —                | **Required.** Production class name |
| `namespace`  | string | the connection's | Namespace that hosts the production |
| `server`     | string | —                | Named server; omit for default      |

### `resolve_storage`

Return the compiled storage entries for a class: `name`, `type`, `data_location`,
`id_location` and `index_location` (from `%Dictionary.CompiledStorage`). Helps diagnose
global layout, extents, and index locations.

| Parameter   | Type   | Default          | Notes                          |
| ----------- | ------ | ---------------- | ------------------------------ |
| `class`     | string | —                | **Required.** Class name       |
| `namespace` | string | the connection's | Namespace to query             |
| `server`    | string | —                | Named server; omit for default |

### `iris_storage_map`

The model, the write path, the error codes and the IRIS behaviour each check is based on are in
[storage-maps.md](storage-maps.md).

Read, visualize, and edit the data maps in a class's Storage block. Actions: `read` (return
model), `diagram` (render Mermaid), `uses` (find classes using a global), `compare` (check
against live data), `preview` (show data through a proposed map), `propose` (draft a map from
live data), `check` (validate in a scratch class), `edit` (modify a map), `replace` (replace
entire map).

`diagram` also returns `markdown`: the class's storage as one Markdown document, with each
map's global layout (for example `^Pkg.ThingI({City},{ID})`), its subscripts, its fields with
node, delimiter, piece and format, the row ID, the facts `read` derives, and the map's Mermaid
flowchart. Default storage is listed as its node slots.

`check` builds the class's map, or the `model` given for the map `map` names, runs the global and
map-code gates, and compiles it in a scratch class (`IrisDevTmp.Sm…`) that is deleted afterwards.
The real class is never written, and compiling the copy writes nothing to the globals it names.
A copy that does not compile answers `STORAGE_MAP_COMPILE_FAILED` with IRIS's errors and a plain
explanation of each. Default storage is read-only here (`STORAGE_MAP_READ_ONLY`). `edit` applies path operations (`set`, `add`, `remove`, `move`) to the map, and `replace` writes a
whole map from `model`; a `replace` that would remove elements lists them as
`STORAGE_MAP_CONFIRM_REMOVAL` and writes only when repeated with `confirm_removal: true`. Both
carry the `version` from `read`, and a class that changed since is `STORAGE_MAP_VERSION_CONFLICT`.
A write checks the map, compiles it in a scratch copy, writes the class only if IRIS still holds the
version iad read, reads it back, and compiles it; if that compile fails, iad puts the previous
version back (`STORAGE_MAP_RESTORED`). Only the Storage block of the class changes. `compare` samples the map's global (at most `max_nodes` nodes, 5 seconds) and lists where the map
and the data disagree: a field on a piece the data does not have, `$LIST` against delimited text, or
a row node with values or sub-nodes no field reads. `preview` returns the rows a map (the stored one,
or `model`) would give, read through a scratch copy; values are masked unless `include_values`,
which needs `acknowledgePhi` under `dataPolicy = "allow"` and is refused under `block` and `redact`.
Both run as the service account when one is set, and say so in `identity`. Before a write, iad also checks the data: a map that walks a level holding named nodes (a parent's
`"EV"` node, or `"reserved"` among numeric IDs) is refused unless the walk skips them; an ID counter
behind the highest stored ID is `STORAGE_MAP_ID_REUSE`, which `seed_counter: true` fixes by setting
it; and a new index map over data with an empty index is `STORAGE_MAP_INDEX_UNBUILT`, which
`build_indexes: true` fixes by building it (a destructive write, refused if the index range is in
use). Through `iris_doc` those two are warnings, since it has no opt-ins.

`propose` samples a global that has no map and drafts one in model JSON: the depth holding the most
values is the row node, with one field per piece or `$LIST` element there and per named sub-node
below it. `guesses` lists every element it had to guess. Nothing is written; rename the fields to
the class's properties and pass the draft to `check` or `replace`. `propose` also looks for index globals
beside the master (the ones named in `index_globals`, globals whose name starts with the master's, and
literal first subscripts inside it) and links each to the master's row IDs and fields; the sections
below say what it returns for them.

| Parameter         | Type         | Default  | Notes                                                                                                                               |
| ----------------- | ------------ | -------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| `action`          | string, enum | —        | `read`, `diagram`, `uses`, `compare`, `preview`, `propose`, `check`, `edit`, `replace`                                              |
| `class`           | string       | —        | Class name (required for all except `uses`, `propose`); on `propose`, the class whose master map is the master, instead of `global` |
| `map`             | string       | all maps | Map name; default all maps or master                                                                                                |
| `global`          | string       | —        | Global name (required for `uses`; `propose` takes `global` or `class`)                                                              |
| `index_globals`   | string array | —        | `propose` only: up to 8 index globals to link to the master (plain global names)                                                    |
| `field_names`     | string array | —        | `propose` only, with `global`: property names by field position, for the drafts                                                     |
| `namespaces`      | string array | —        | Other namespaces to search for `uses`                                                                                               |
| `version`         | string       | —        | Map version from `read` (required for `edit`, `replace`)                                                                            |
| `ops`             | object array | —        | Path operations for `edit`                                                                                                          |
| `model`           | object       | —        | SqlMap object for `replace`, `check`, `preview`                                                                                     |
| `confirm_removal` | boolean      | `false`  | Acknowledge removal on first `replace` call                                                                                         |
| `seed_counter`    | boolean      | `false`  | Seed the ID counter (opt-in post-write action)                                                                                      |
| `build_indexes`   | boolean      | `false`  | Build indexes after write (opt-in post-write action)                                                                                |
| `include_values`  | boolean      | `false`  | Include data values (requires `acknowledgePhi`)                                                                                     |
| `acknowledgePhi`  | boolean      | `false`  | Required with `include_values` (data policy)                                                                                        |
| `max_nodes`       | integer      | `200`    | Maximum nodes for `compare`, `propose` (clamped 1–1000)                                                                             |
| `max_rows`        | integer      | `50`     | Maximum rows for `preview` (clamped 1–1000)                                                                                         |
| `namespace`       | string       | target   | Namespace for the operation                                                                                                         |
| `server`          | string       | default  | Named server; omit for default                                                                                                      |
| `confirm`         | boolean      | `false`  | Subject-server confirmation                                                                                                         |

### `compare_document`

Compare a single document (class, routine, or include file) between two IRIS servers.
Returns `same: true/false` and a unified diff when different.

| Parameter   | Type   | Default                | Notes                                         |
| ----------- | ------ | ---------------------- | --------------------------------------------- |
| `document`  | string | —                      | **Required.** Document name, e.g. `MyApp.cls` |
| `server_a`  | string | —                      | **Required.** First server name               |
| `server_b`  | string | —                      | **Required.** Second server name              |
| `namespace` | string | `server_a`'s namespace | Namespace on both servers                     |

### `compare_namespace`

Compare all classes in a namespace between two IRIS servers. Lists classes only in A,
only in B, and classes present in both that differ. Caps comparison at 200 classes to
avoid overload — `unchecked_count` reports how many were skipped.

| Parameter   | Type   | Default                | Notes                            |
| ----------- | ------ | ---------------------- | -------------------------------- |
| `namespace` | string | `server_a`'s namespace | Namespace to compare             |
| `server_a`  | string | —                      | **Required.** First server name  |
| `server_b`  | string | —                      | **Required.** Second server name |

### System observability

Five read-only `iris_admin` actions give a real-time view into IRIS internals. All run
against `%SYS` directly — no external monitoring stack required.

**`view_locks`** — lists all active IRIS locks. Each row has `resource` (the lock name),
`owner_pid`, `lock_type`, `lock_mode` and `owner_username`. Useful for debugging
contention during long-running transactions or BPL routes that hold locks across
`Await` calls.

```text
iris_admin(action="view_locks")
```

**`view_processes`** — lists running processes from `%SYS.ProcessQuery`: `pid`, `username`,
`namespace`, `state`, `client_node_name`, `client_ip` and `routine`. The `namespace` parameter
narrows results to a single namespace. The server's `dataPolicy` decides what you get: `block`
(the default) refuses the call with `DATA_POLICY_BLOCKED`, `redact` returns the rows with
`username`, `client_node_name` and `client_ip` replaced by `[REDACTED]`, and `allow` returns them
as they are. It is not a call parameter.

```text
iris_admin(action="view_processes")
iris_admin(action="view_processes", namespace="MYAPP")
```

**`namespace_mappings`** — returns the global, package, and routine mappings for a
namespace: which packages and globals resolve to which databases. Equivalent to the
Namespace Mappings page in Management Portal, useful when debugging `<CLASS DOES NOT
EXIST>` errors that turn out to be mapping gaps.

```text
iris_admin(action="namespace_mappings", namespace="MYAPP")
```

**`database_status`** — calls `SYS.Database:FreeSpace` and returns, for each database,
`name`, `directory`, `mounted`, `status`, `free_space_mb`, `read_only` and `mirror_state`
(`none` unless the database is mirrored). Pass `name` to ask `SYS.Database:FreeSpace` about one
database; a name that matches none is `DATABASE_NOT_FOUND`.

```text
iris_admin(action="database_status")
iris_admin(action="database_status", name="MYAPP")
```

**`journal_search`** — scans the IRIS journal for global set/kill records, with their values.
Gated: requires `dataPolicy = "allow"` on the target server because journal records can contain
PHI, and at least one of `global_pattern` or `time_range`. The `global_pattern` substring filter
keeps results manageable; `max_records` caps at 1000. A value is returned only if the global is not
on the system blocklist or the server's `globalBlocklist` (never, `redacted: true`), and, for a
PHI-named global, only with `acknowledgePhi: true`.

```text
iris_admin(action="journal_search",
           global_pattern="^MyApp.Order",
           time_range={"from": "2026-01-15T00:00:00Z",
                       "to":   "2026-01-15T23:59:59Z"})
```

For standalone journal access there is also a `journal_search` tool (Administration
section below) that does not require `iris_admin`. It is **not** an alias — the two take
different parameter names for the same concepts, and passing one tool's names to the
other is rejected with `UNKNOWN_PARAMETER`:

| Concept       | `iris_admin(action="journal_search")` | standalone `journal_search` |
| ------------- | ------------------------------------- | --------------------------- |
| Time window   | `time_range={"from": …, "to": …}`     | `start` / `end`             |
| Result cap    | `max_records` (default 100, max 1000) | `max_entries` (1–500)       |
| PHI gate      | connection `dataPolicy`               | connection `dataPolicy`     |
| Global filter | `global_pattern`                      | `global_pattern`            |

`global_pattern` is the only name they share.

`iris_admin(action="journal_search")` answers with `records` (`global_ref`, `transaction_id`,
`operation`, `timestamp`, `value`, `redacted`), `count`, `scanned`, `truncated` and
`truncated_reason` (`max_records`, `scan_cap` or `time_cap`; `null` when the walk reached the end
of the journal or passed the end of the time range). It reads at most 200,000 journal records
and runs at most 20 seconds, so a search of a large journal comes back with `truncated: true`
and the records found so far; a truncated answer has not seen the rest of the file.
`global_pattern` is matched as a literal substring of the global reference, not of the value, and
`*` and `?` in it are stripped.

---

<a id="iris_admin-"></a>

### `iris_admin` 🔒 ☠

List namespaces, databases, users, roles, and web apps. Read actions have no tier gate.
Write actions need the target server's write tier on. Create, update and delete of users,
namespaces and web applications, and `mirror_failover`, need the destructive tier. Those seven
actions and the three first-boot actions (`clear_password_change_flag`, `unlock_user` and
`fresh_container_setup`) also need `IRIS_ADMIN_TOOLS=1` in the launch settings, which the
handler checks after the tier gate (`ADMIN_WRITE_DISABLED`).

**Read actions** (no env gate):

| Action               | Parameters                                                                                                 |
| -------------------- | ---------------------------------------------------------------------------------------------------------- |
| `list_namespaces`    | —                                                                                                          |
| `list_databases`     | —                                                                                                          |
| `list_users`         | —                                                                                                          |
| `list_roles`         | —                                                                                                          |
| `list_webapps`       | `type` (string, optional)                                                                                  |
| `get_webapp`         | `path` (string, required)                                                                                  |
| `check_permission`   | `resource` (string, required), `permission` (string, optional, default `USE`)                              |
| `view_locks`         | —                                                                                                          |
| `view_processes`     | `namespace` (string, optional)                                                                             |
| `namespace_mappings` | `namespace` (string, optional)                                                                             |
| `database_status`    | `name` (string, optional)                                                                                  |
| `list_user_roles`    | `username` (string, required)                                                                              |
| `journal_search`     | `global_pattern` (string), `time_range` (`{from, to}` ISO8601), `max_records` (int, default 100, max 1000) |

`action` is the only required parameter, and its 25 values are advertised as an enum, so a
client can complete them and a value outside the list comes back as `INVALID_ACTION`.
`server` routes the call to a named registered instance; `acknowledgePhi` applies to
`journal_search` only. Every other parameter is optional
at the schema level and required by the action that reads it, per the tables here.

The parameter set is closed: a filter typed as `type_filter` or `name_filter` is rejected
with `UNKNOWN_PARAMETER` naming what the tool does accept. It used to be dropped silently,
and the unfiltered result set came back looking like an answer.

`view_processes` and `journal_search` redact PHI according to `dataPolicy` in
`[policy.<server>]`, which defaults to `block`. It used to be a call parameter, which meant
a caller could authorize its own bulk journal read by passing `dataPolicy: "allow"`. That
key is no longer part of the schema, so passing it is now an `UNKNOWN_PARAMETER` error
rather than a no-op. `journal_search` needs `dataPolicy = "allow"` on the connection.

**Write actions** (require the write tier):

| Action                       | Parameters                                                                                                                                                                |
| ---------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `clear_password_change_flag` | `username` (default `_SYSTEM`), `password` (default `SYS`), `new_password` (optional, default same as password)                                                           |
| `unlock_user`                | `username` (required)                                                                                                                                                     |
| `fresh_container_setup`      | `username` (default `_SYSTEM`), `password` (default `SYS`), `new_password` (optional)                                                                                     |
| `mirror_add_async`           | `mirror_name`, `primary_host` (required); `primary_port` (default 2188), `instance_name` (default `IRIS`), `async_member_type` (0=DR, 1=ReadOnly, 2=ReadWrite; default 0) |

**Destructive actions** (require the destructive tier):

| Action             | Parameters                                                                 |
| ------------------ | -------------------------------------------------------------------------- |
| `create_user`      | `username`, `password` (required); `full_name`, `roles` (optional)         |
| `update_user`      | `username` (required); `password`, `enabled`, `roles` (optional)           |
| `delete_user`      | `username` (required)                                                      |
| `create_namespace` | `name`, `code_database`, `data_database` (all required)                    |
| `delete_namespace` | `name` (required)                                                          |
| `create_webapp`    | `path`, `namespace`, `enabled` (required); `dispatch_class` (optional)     |
| `delete_webapp`    | `path` (required)                                                          |
| `mirror_failover`  | `confirm` (bool, required — must be `true`; prevents accidental promotion) |

**Fresh container setup actions** clear the first-boot blockers on a newly-started IRIS
community container:

- `clear_password_change_flag` — clears the forced-password-change flag on an account by
  calling `%SYSTEM.Security.ChangePassword`. When `new_password` is omitted, the same
  password is used for both old and new — clears the flag without changing the credential.
- `unlock_user` — resets `InvalidLoginAttempts` to 0 via `Security.Users.Modify`, unblocking
  a locked account. Idempotent — safe to call on an account that is not locked.
- `fresh_container_setup` — runs `clear_password_change_flag` then `unlock_user` in sequence.
  Returns `{success, ready, steps[]}`. Continues on per-step errors so callers see which
  steps succeeded. Call this once on a fresh container before any other iad tool.

**Mirror management**:

- `mirror_add_async` — joins this IRIS instance to an existing mirror set as an async
  disaster-recovery member by calling `SYS.Mirror.JoinMirrorAsAsyncMember` in `%SYS`.
  Performs a pre-flight `IsMember()` check; returns `ALREADY_MEMBER` if already in a
  mirror. Version mismatches between primary and candidate surface as `MIRROR_VERSION_MISMATCH`.
- `mirror_failover` — promotes this backup member to primary via `SYS.Mirror.BecomePrimary`.
  Irreversible without manual recovery. Requires `confirm: true` to prevent accidental
  promotion. Pre-flights: returns `NOT_MIRROR_MEMBER` if not in a mirror, `ALREADY_PRIMARY`
  if this instance is already the primary.

```text
iris_admin(action="list_namespaces")
iris_admin(action="list_users")
iris_admin(action="journal_search", global_pattern="^MyApp.*",
           time_range={"from": "2025-01-01T00:00:00Z", "to": "2025-01-02T00:00:00Z"})
iris_admin(action="fresh_container_setup")
iris_admin(action="clear_password_change_flag", username="_SYSTEM", password="SYS")
iris_admin(action="unlock_user", username="_SYSTEM")
iris_admin(action="mirror_add_async", mirror_name="DR_SET", primary_host="10.0.1.5")
iris_admin(action="mirror_failover", confirm=true)
```

---

<a id="iris_containers-"></a>

### `iris_containers` 🔒 ✦

List, select, or start IRIS Docker containers.

| Parameter | Type   | Default  | Notes                                                       |
| --------- | ------ | -------- | ----------------------------------------------------------- |
| `action`  | string | `"list"` | `"list"` \| `"select"` \| `"start"`                         |
| `name`    | string | `""`     | Container name; required for `select`, optional for `start` |

Those two are the only parameters this tool reads. `list` scans
`$OBJECTSCRIPT_WORKSPACE` (falling back to the process working directory) — there is no
`workspace_root` override. `select` and `start` connect as `_SYSTEM`/`SYS` on the
`community` edition, so passing `namespace`, `username`, `password`, or `edition` has no
effect. `select` uses `IRIS_NAMESPACE` (else `USER`) as the namespace, and re-resolves the write
and destructive gates for the new container; the response has `write_tools_enabled`. `start` runs
`idt container up --name <name> --edition community`, and the default name is
`<project directory name>-iris`.

This is a connection tool: all three actions are judged on the default server. The `live` and
`test` templates refuse them and an `allow` list needs `admin`. `select` and `start` also need
the write tier.

```text
iris_containers(action="list")
iris_containers(action="select", name="my-iris-container")
```

---

## WebSocket sessions

Persistent IRIS terminal sessions over WebSocket. Requires IRIS 2023.2+ (Atelier V7 API).
Each session keeps a live ObjectScript context between calls — variables set in one
`iris_ws_exec` call are visible in the next.

Session tokens have the form `ws:{server}:{NAMESPACE}:{uuid}`.

The token is a handle into a pool held in the memory of the process that opened the session, so it
only resolves for the process that minted it. An MCP client gets that for free — one server process
serves the whole conversation. On the CLI, `iris-agentic-dev tool` dispatches one call and exits, so
the three session tools are refused there and belong in a `batch` script instead:

```json
[
  { "tool": "iris_ws_open", "args": { "namespace": "USER" } },
  {
    "tool": "iris_ws_exec",
    "args": { "session": "{{0.session}}", "code": "Set x=42" }
  },
  { "tool": "iris_ws_close", "args": { "session": "{{0.session}}" } }
]
```

```bash
iris-agentic-dev batch --file ws-session.json
```

`{{0.session}}` is step 0's `session` field, resolved at run time. Details and the failure it
replaces:
[SESSION_STALE after `iris_ws_open` in the CLI](troubleshooting.md#session_stale-after-iris_ws_open-in-the-cli).

### `iris_ws_open`

Open a new WebSocket terminal session. Returns a `session` token to pass to subsequent
calls.

| Parameter   | Type   | Default          | Notes                          |
| ----------- | ------ | ---------------- | ------------------------------ |
| `namespace` | string | the connection's | Namespace for the session      |
| `server`    | string | —                | Named server; omit for default |

The session logs in with the service account's credentials when one is set, and asks IRIS for
`$USERNAME` once after the prompt; the response carries `identity`. A session whose identity later
differs from the configured one is refused with `SESSION_IDENTITY_CHANGED` and closed; open a new
session.

<a id="iris_ws_exec"></a>

### `iris_ws_exec` 🔒

Execute ObjectScript in an existing session. The session context (variables, open
devices) persists across calls. It needs the write tier, like `iris_execute`.

| Parameter | Type    | Default | Notes                                                                           |
| --------- | ------- | ------- | ------------------------------------------------------------------------------- |
| `session` | string  | —       | **Required.** Token from `iris_ws_open`                                         |
| `code`    | string  | —       | **Required.** ObjectScript to run                                               |
| `confirm` | boolean | `false` | Acknowledges the call on a `subject` server (`confirmed` is the older spelling) |

Each line of `code` goes to the terminal as its own input, as a pasted block would; blank
lines are skipped. A block in braces must sit on one line, as it must at a terminal prompt.

The per-frame timeout is a fixed 30 seconds, not a parameter. On timeout the session
stays open; call `iris_ws_close` to release it.

`code` goes through the same gates as `iris_execute`: the code-edit hard-block
(`CODE_EDIT_BLOCKED` — `$system.OBJ`, `%Dictionary.*Definition`, `%RoutineMgr`, direct writes
to `^oddDEF` and the other code-storage globals), the `mcpTemplate` environment gate, the PHI
gates, and the destructive tier for a literal `Kill ^<global>`. A refused call sends nothing to
IRIS, so the session's variables are exactly as they were. The gates judge the server the session
was opened on.

Through v1.4.1 it ran none of those, so a WebSocket session was a way around all of them
([#137](https://github.com/intersystems-community/iris-agentic-dev/issues/137)).

### `iris_ws_close`

Close a WebSocket session and free its resources. Returns `{closed: true}`. Closing is not
idempotent: a token that is already closed, or that came from another process, returns
`SESSION_STALE`, because by then there is no session to look up. Earlier text here promised
`already_closed: true`, which the handler has never returned.

| Parameter | Type   | Default | Notes                                   |
| --------- | ------ | ------- | --------------------------------------- |
| `session` | string | —       | **Required.** Token from `iris_ws_open` |

---

## Learning agent, skills, and knowledge base

<a id="skill"></a>

### `skill` 🔒 ☠

Manage the learning agent skill registry: the skills synthesized into `^SKILLS` on the server.
`skill` never reads the skills bundled with the binary, so `action=describe` answers `NOT_FOUND`
for `objectscript-guardrails` and the rest; read those with `skill_describe`.

| Parameter | Type   | Default | Notes                                                                             |
| --------- | ------ | ------- | --------------------------------------------------------------------------------- |
| `action`  | string | —       | **Required.** `"list"` \| `"describe"` \| `"search"` \| `"forget"` \| `"propose"` |
| `name`    | string | —       | For `describe`/`forget`                                                           |
| `query`   | string | —       | For `search`                                                                      |

`list`, `describe` and `search` are reads. `propose` and any other action need the write tier,
and `action=forget` is ☠ destructive-gated — requires `destructive_tools_enabled = true`.

`propose` writes a stub skill named `auto-<tool>-<n>` that records the latest tool names; it needs
at least five calls in the session (`INSUFFICIENT_HISTORY` otherwise). It does not analyze the
calls.

Set `OBJECTSCRIPT_LEARNING=false` to turn off `skill`, `skill_community`, `kb` and `kb_index`;
they then return `LEARNING_DISABLED`. The default is on.

Every action runs ObjectScript on the default server through a scratch class, so the default
server's policy judges the call: `allow` has to list `skill`, `live` and `test` refuse it as
`execute`, and `read_only = "strict"` hides it. `skill_list`, `skill_search` and `skill_describe`
(below) are the strict-safe way to read the bundled skills.

```text
skill(action="list")
skill(action="describe", name="my-learned-skill")
skill(action="search", query="status handling")
skill(action="propose")   # write a stub skill from the latest tool names
skill(action="forget", name="outdated-skill")
```

---

<a id="skill_list-skill_search-skill_describe-skill_forget"></a>

### `skill_list`, `skill_search`, `skill_describe`, `skill_forget` 🔒 ☠

One tool per action, over a wider set than `skill`. `skill_list`, `skill_search` and
`skill_describe` cover the skills bundled with the binary (no IRIS needed) and any synthesized
ones in `^SKILLS`; each result
carries `source` (`bundled` or `synthesized`) and `tier`, and the response says how many skills
each source held, so a zero never means only one place was checked. The bundled copies are what
the binary embeds. A directory on disk replaces an embedded copy only when it comes from the
operator; see [skills.md](skills.md#serving-skills-from-a-directory). `skill_list` and `skill_search`
leave out skills in the `internal` tier; `skill_describe` still returns them by name. Of the four,
only `skill_forget` is gated: it is ☠.

They read `^SKILLS` over Atelier SQL and fall back to the container's terminal when the server has
no Atelier REST; `skill_forget` kills through the terminal and answers `DOCKER_REQUIRED` without a
container (`IRIS_CONTAINER`). That is ObjectScript on the default server: its template (`live` and
`test` refuse them as `execute`), `allow` (`skill`) and write gates judge them. When the policy refuses that read, `skill_list`, `skill_search` and `skill_describe`
still answer from the bundled skills, with `sources.synthesized.searched = false` and
`sources.synthesized.refused` giving the refusal's `error_code`, `kind` and `lift`. They compile no scratch class, so strict read-only leaves `skill_list`, `skill_search`
and `skill_describe` answering and refuses `skill_forget` as a destructive call.

| Tool             | Parameter | Type   | Default | Notes                                    |
| ---------------- | --------- | ------ | ------- | ---------------------------------------- |
| `skill_list`     | —         | —      | —       | No parameters                            |
| `skill_search`   | `query`   | string | —       | **Required.** Name, description and tags |
| `skill_search`   | `top_k`   | int    | `20`    |                                          |
| `skill_describe` | `name`    | string | —       | **Required.**                            |
| `skill_forget`   | `name`    | string | —       | **Required.**                            |

<a id="skill_community"></a>

### `skill_community` 🔒

Browse or install community skills from subscribed GitHub repos. `skill_community_list` lists the
skills loaded from `--subscribe` packages and takes no parameters.

| Parameter | Type   | Default | Notes                                 |
| --------- | ------ | ------- | ------------------------------------- |
| `action`  | string | —       | **Required.** `"list"` \| `"install"` |
| `package` | string | —       | For `action=install`                  |

The `skill_community` dispatcher (both actions) and `agent_info` run on the default server through
a scratch class and are judged as `skill` does: its `allow`, template and strict rules. The
registry-only `skill_community_list` is not. `install` copies a skill held by a subscribed
package into `^SKILLS` and needs the write tier; `list` does not. An unknown name is `NOT_FOUND`.

The separate tools `skill_propose`, `skill_optimize`, `skill_share` and
`skill_community_install` are registered but answer `NOT_IMPLEMENTED`.

---

<a id="kb--kb_index--kb_recall"></a>

### `kb` / `kb_index` / `kb_recall` 🔒

Index markdown/text into the IRIS knowledge base, or recall content by keyword.

**kb** (unified):

| Parameter | Type   | Default | Notes                                 |
| --------- | ------ | ------- | ------------------------------------- |
| `action`  | string | —       | **Required.** `"index"` \| `"recall"` |
| `path`    | string | —       | For `action=index`                    |
| `query`   | string | —       | For `action=recall`                   |
| `top_k`   | int    | `5`     |                                       |

**kb_index**:

| Parameter        | Type   | Default |
| ---------------- | ------ | ------- |
| `workspace_path` | string | —       |

**kb_recall**:

| Parameter | Type   | Default | Notes         |
| --------- | ------ | ------- | ------------- |
| `query`   | string | —       | **Required.** |
| `top_k`   | int    | `20`    |               |

```text
kb(action="index", path="/home/user/myapp/docs")
kb(action="recall", query="how to handle %Status errors", top_k=5)
```

`index` reads the `.md` and `.txt` files directly in one directory, at most 1,000 of them. The
directory must be inside the [project directory](#project-directory) (the default is the project
directory itself), or the call is refused with `HOST_PATH_BLOCKED`. A file that is a link out of the
project is skipped and counted in `skipped_outside`. The reply has `truncated` and, when it is true,
`truncated_reason: "file_budget"`.

`kb` (both actions) and `kb_index` store and search `^KBCHUNKS` through a scratch class on the
default server, so that server's policy judges them: `allow` has to list `kb`, `live` and `test`
refuse them as `execute`, `kb_index` and `kb action=index` need the write tier, and
`read_only = "strict"` hides them. `kb action=index` stores the first 2,000 characters of each
file, one entry per file name, and `kb action=recall` returns `{file, excerpt}` from what it
stored. `kb_recall` reads only the knowledge-base items from `--subscribe` packages and the local
registry; no server judges it. It does not see what `kb_index` or `kb action=index` stored; use
`kb action=recall` for that. The four dispatchers `skill`, `skill_community`, `kb` and `kb_index`
are off, answering `LEARNING_DISABLED`, when `OBJECTSCRIPT_LEARNING=false`.

---

### `agent_history` / `agent_stats`

Recent tool-call history, and learning agent status. `agent_stats` takes no parameters and
reports `learning_enabled`. `agent_info` returns either view, chosen by `what`.

| Tool            | Parameter | Type   | Default | Notes                                  |
| --------------- | --------- | ------ | ------- | -------------------------------------- |
| `agent_history` | `limit`   | int    | `20`    |                                        |
| `agent_info`    | `what`    | string | —       | **Required.** `"stats"` \| `"history"` |
| `agent_info`    | `limit`   | int    | `20`    | For `what=history`                     |

```text
agent_history(limit=50)
agent_stats()
```

---

### `telemetry_query`

Query the durable telemetry record. It reads the local file, which holds this machine's records.
When the operator turned on the IRIS sink (`telemetry_sink = "iris"` or `IAD_TELEMETRY_SINK=iris`;
see [Telemetry](connecting.md#telemetry)) it reads the IRIS global too, on the server the call
targets where that server's writes are on, read-only mode is not strict and its role is not
`subject`, and returns a call that both hold once. `check_config.telemetry_sink` says which is
set.

| Parameter    | Type   | Default | Notes                                     |
| ------------ | ------ | ------- | ----------------------------------------- |
| `tool_name`  | string | —       | Filter by tool                            |
| `session_id` | string | —       | A UUID; anything else is `INVALID_PARAMS` |
| `since`      | string | —       | ISO8601                                   |
| `until`      | string | —       | ISO8601                                   |
| `limit`      | int    | `500`   | Clamped to 5000                           |

```text
telemetry_query(tool_name="iris_doc", since="2025-01-01T00:00:00Z")
```

---

### `telemetry_export_trace`

Export tool calls as `{from, to, via, count, ts}` dispatch-trace records.

| Parameter    | Type   | Default | Notes                                     |
| ------------ | ------ | ------- | ----------------------------------------- |
| `session_id` | string | —       | A UUID; anything else is `INVALID_PARAMS` |
| `since`      | string | —       | ISO8601                                   |

---

## Coverage

See [`iris_coverage`](#iris_coverage) and [`iris_test`](#iris_test) above for the full
parameter reference.

**Quick reference:**

```text
iris_coverage(mode="check")
iris_coverage(mode="run", package="MyApp", test_path="MyApp.Tests", target_pct=80)
iris_test(pattern="MyApp.Tests", coverage=true, coverage_target_pct=80)
```

The `check` and `run` modes include `testcoverage_available`. `cobertura_path` is accepted but
no file is written; when the [TestCoverage](https://github.com/intersystems/TestCoverage) IPM
package is not installed, a `run` response carries `cobertura_skipped`, and when it is installed
the argument has no effect.

**VS Code:** The [InterSystems Testing Manager](https://marketplace.visualstudio.com/items?itemName=intersystems-community.intersystems-testingmanager)
extension surfaces the same `%UnitTest` classes in the Test Explorer view. Use
`iris_test` to run and fix tests from Copilot or Claude; use Testing Manager to browse
results in the IDE. They share the same server connection.

---

## Tool annotations

Every tool in iad exposes MCP `ToolAnnotations` — machine-readable hints that MCP clients
can act on before calling the tool.

| Annotation         | Set on                                                                                                                                               | What it means                                      |
| ------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------- |
| `read_only_hint`   | 52 tools — all query, inspect, list, history, and comparison tools                                                                                   | The tool makes no changes to IRIS state            |
| `destructive_hint` | 7 tools — `global_kill`, `iris_admin`, `iris_credential_manage`, `iris_lookup_manage`, `iris_namespace_create`, `iris_remove_server`, `skill_forget` | The tool can irreversibly delete or overwrite data |

Many read-only tools run their ObjectScript through a scratch class in the `IrisDevTmp` package
that iad puts, compiles and deletes within the call. It leaves nothing behind, so those tools keep
`read_only_hint`; `read_only = "strict"` turns them off.

MCP clients that respect `read_only_hint` can run read-only tools in parallel or in
background without approval prompts. Clients that respect `destructive_hint` can surface
an extra confirmation step before calling the destructive tools.

These are hints, not enforcement. Enforcement comes from the config gates described below.

---

## Write protection

Two config keys control which tools can write. They form a stack — the destructive tier can
only further restrict the write tier, never expand it.

### `write_tools_enabled`

Every write-capable tool returns `WRITE_TOOLS_DISABLED` when the target server's write tier is
off (`READ_ONLY_STRICT` when strict read-only mode closed it). Declare it in a configuration file:

```toml
write_tools_enabled = true      # the default server
```

```toml
[policy.prod]
writeTools = false              # one server
```

iad reads the files again on every call. An edit that tightens (writes switched off,
`read_only = "strict"` added, a stricter template or `allow`) applies on the next tool call. An
edit to the operator file that loosens (writes switched on, strict removed, a looser template,
`allow` or `dataPolicy`, the file deleted) is held until you restart iad; `check_config.set_aside`
lists it as `held_for_restart`. See
[Editing the operator file while iad runs](connecting.md#editing-the-operator-file-while-iad-runs).
What decides the answer, strongest first:

1. `IRIS_WRITE_TOOLS_ENABLED=1` or `0` in the launch settings. It outranks every file.
2. The operator file, then the workspace file, combined part by part. A file you have not trusted
   can turn writes **off** but cannot turn them **on**; its `write_tools_enabled = true` is set
   aside until you run `iris-agentic-dev trust`. See
   [Effective policy](connecting.md#effective-policy).
3. The legacy `IRIS_ALLOW_PROD=1` opens the write tier when no launch setting and no file
   declares one. A file's `write_tools_enabled = false` outranks it.
4. With nothing declared, the server's IRIS system mode: off on Live, on on Development and Test,
   and for an unset mode, off when the namespace looks like production. For the default server, an
   unreadable mode is judged by the namespace the same way.

A server in the pool other than the default starts write-closed: it opens only when you declare
`[policy.<name>] writeTools = true` or iad reads its system mode as Development or Test.
`IRIS_WRITE_TOOLS_ENABLED=1` and the top-level `write_tools_enabled = true` open the default
server and nothing else; `= false` closes every server.

`check_config` reports which decided, per server in `effective_policy` and for the default
server in `write_tools_source`, so an unexpected answer names its own cause. Strict
read-only mode (`read_only = "strict"`) goes further: it refuses every tool that can write a
scratch class, and it closes the write and destructive tiers on every server whatever opens them
(`READ_ONLY_STRICT`, source `read_only_strict`, not `WRITE_TOOLS_DISABLED`); see
[Strict read-only](connecting.md#strict-read-only-no-scratch-classes).

### `destructive_tools_enabled`

The tools marked ☠ require an additional opt-in. Even with the write tier on, they return
`DESTRUCTIVE_TOOLS_DISABLED` unless you also set:

```toml
destructive_tools_enabled = true      # or [policy.<server>] destructiveTools = true
```

A few tools are destructive only for some arguments: `iris_global` with `action=kill`,
`iris_lookup_transfer` with `action=import`, `skill` with `action=forget`, `iris_admin`'s create,
update and delete actions, and `iris_execute` when its code holds a literal `Kill ^name` (the text
check does not see `Kill @var` or `Xecute`).

Default: `false`, and never inferred — the destructive tier stays off until you declare it, from
the operator file, a trusted file or `IRIS_DESTRUCTIVE_TOOLS_ENABLED=1`. Declaring it with the
write tier off is a contradiction, so iad logs `DESTRUCTIVE_REQUIRES_WRITES` and exits 2 rather
than serving requests with one of the two answers silently discarded.

**Why a separate flag?** A compile-test workflow needs the write tier, but there's no reason for
that same session to be able to kill globals or delete namespaces. Enabling the two tiers
independently means an agent that can compile can't accidentally wipe data even if it constructs
a destructive call.

The tiers are per server. A write allowed on the default server is not allowed on `prod` unless
`prod`'s own policy and system mode allow it, and each call is judged against the server it runs
on. (A `compare_document` call that names two servers must pass on both.)

### Check order for a tool call

```text
1. configuration valid        — CONFIG_INVALID if a file does not parse
2. target server resolved     — a server name not in the pool is refused here
3. write_tools_enabled        — if off, WRITE_TOOLS_DISABLED (READ_ONLY_STRICT under strict)
4. destructive_tools_enabled  — if off and the tool is ☠, DESTRUCTIVE_TOOLS_DISABLED
                                (READ_ONLY_STRICT under strict)
5. read_only = "strict"       — READ_ONLY_STRICT for a scratch-class tool
6. parameters and namespace   — UNKNOWN_PARAMETER, INVALID_PARAMS
7. data safety gates          — code-edit block, environment template, bulk-data tools,
                                body-read acknowledgement, system globals, sensitive-named
                                globals, policy.<server>.allow, server role
8. execute
```

Steps 1 to 5 run once, in `call_tool`, before the request reaches the tool — so a tool cannot be
added without passing through them. Read-only tools skip steps 3 and 4. Every refusal in this
list says which kind it is; see [Refusals](#refusals).

---

## Data safety gates

Gate design by Pierre Abdelsayed (InterSystems Server Manager MCP), ported to Rust.

PHI is Protected Health Information — the patient-identifying data HIPAA governs.

Some tools can reach PHI, and some can reach the globals IRIS uses to store its own code
and configuration. Those calls are checked before they run and refused by default. Four
checks run in order, after a code-edit block that nothing configures away; the first one that
refuses wins. Each is judged against the **target
server** of the call, using its [effective policy](connecting.md#effective-policy).

**0. Code edits.** `iris_execute`, `iris_ws_exec`, `iris_execute_method` and write SQL that would
create or change a class or routine are refused (`CODE_EDIT_BLOCKED`). Nothing lifts this; use
`iris_doc` and `iris_compile`.

**1. Environment template.** A server's `mcpTemplate` says what kind of instance it is: `dev`
permits everything, `test` blocks code execution and compiles, and `live` blocks those plus source
control. When no file declares one, the server's IRIS system mode chooses it (Live and Failover:
`live`; Test: `test`; Development: `dev`), so a Live instance is protected without any
configuration. Writes count as execution here: `iris_global` with `action=set` or `kill`, and
`iris_query` with `mode=write`, are treated as execution even though reads from the same
tools are not. Error code: `ENV_GATE_BLOCKED`.

A server's `allow` list names the tool categories that may run (`compile`, `execute`, `query`,
`search`, `docs`, `source_control`, `debug`, `admin`, `skill`, `kb`). A tool outside the list is
refused with `POLICY_GATE`, after the four checks and before the server role. A tool that has no
category is judged as `execute` and `admin`, so a new tool is blocked, not open;
`check_config.ungated_tools` lists the exceptions.

**2. Bulk-data tools.** `journal_search`, `iris_message_body` and `stream_inspect` return stored
message, stream or journal content, so there is no field to inspect before the call. The server's
`dataPolicy` decides, strictest first: `block` (the default) returns at most the content's
metadata, `redact` returns the content with sensitive fields replaced or refuses it if iad cannot
redact it, and `allow` returns it whole. `journal_search` is refused outright unless the policy is
`allow`, with no per-call override. `iris_message_body` and `stream_inspect` are refused under
`block`, return HL7 v2 redacted under `redact` and refuse any other content
(`BODY_NOT_REDACTABLE`), and return the content under `allow` once the call carries
`acknowledgePhi: true` (`PHI_ACK_REQUIRED` otherwise; so does an `iris_interop_query` call that
names a message body); `stream_inspect` answers a refused
stream with its class, size and line count. `iris_message_body` also takes a per-call
`dataPolicy`, but only to tighten. Error codes: `DATA_POLICY_BLOCKED`, `PHI_POLICY_BLOCKED`,
`BODY_NOT_REDACTABLE`.

**3. System globals.** IRIS keeps compiled classes, routines, roles, users, and
interoperability config in globals such as `^oddDEF`, `^ROUTINE`, `^%Dictionary*`,
`^ROLE`, and `^Ens.Config*`. Writing to them can leave the instance unable to compile or
start. The list names the code-storage globals an instance holds, as exact names (`^rMAC` for
routine source, `^rINC` for include source, and the `^odd*` class-dictionary globals), so an
application global that merely starts the same way, such as `^oddments`, is not blocked. This
blocklist is hardcoded and cannot be switched off or exempted — `globalBlocklist` in your
config adds patterns to it, never replaces it. The check applies to every call that names a
global, whether it reads, writes or kills: `iris_global` get and list and `global_preview` are
refused too. It does not look inside `iris_query` or `iris_execute`, which carry no global name.
`dataPolicyKillAllowlist` can exempt patterns you added through `globalBlocklist` from the check
for an `iris_global` kill; it never exempts a built-in entry. Error code: `SYSTEM_BLOCKLIST`.

**4. Globals whose names suggest PHI.** Reading, writing or killing `^PAPMI*`, `^PAADM*`, `^MRADM*`,
`^ORDER*`, and similar requires `acknowledgePhi: true` on the call. This is a speed bump,
not a lock — it exists so nobody pulls a patient record into a chat transcript by
accident. Error code: `PHI_GATE_BLOCKED`.

`iris_message_body` is gated by the stricter of the server's `dataPolicy` and the call's
`dataPolicy` alone. A server set to `block` refuses it at step 2 (`DATA_POLICY_BLOCKED`). A call
that passes `dataPolicy: "block"` to a server that would allow or redact is refused by the
handler (`PHI_POLICY_BLOCKED`). `allow` requires
`acknowledgePhi: true` (`PHI_ACK_REQUIRED`), and `redact` returns the body with the standard HL7 v2
identifying fields replaced by `[REDACTED]`, whatever mix of `\r`, `\n` and `\r\n` ends its segments
(and whatever blanks, `\x0b` or `\x1c` precede a segment name). Redaction only recognizes HL7 v2, so under `redact` anything
else (XML, JSON, plain text, custom bodies) is refused with `BODY_NOT_REDACTABLE` rather than
returned as it is.

---

## Project directory

`iris_compile` (a local file), `kb` index and `iris_symbols_local` read the disk of the machine iad
runs on. They are held to one directory, the project directory: `OBJECTSCRIPT_WORKSPACE`, else
`--workspace`, else the directory of the project file (`.iris-agentic-dev.toml`) found by walking up
from the working directory (the walk stops at the repository root and never climbs above your
home directory), else the working directory. It is made canonical.

- A path is allowed when it is inside that directory with symbolic links followed. A link that leads
  out is refused through its target.
- A path with a `..` segment is refused even when it lands inside. A relative path is taken from the
  working directory.
- When no project directory is known, every host path is refused (`reason: "no_workspace"`). None of
  these counts as one: the filesystem root, your home directory or a directory that holds it, a
  directory that does not exist, and the shared locations `/Users`, `/home`, `/tmp`, `/var/tmp`,
  `/Users/Shared`, `/Users/Public`, `/Volumes`, `/mnt` and `/media`, with a mount point directly
  under the last three (`/Volumes/Backup`). A project one level further down, such as
  `/Volumes/work/proj`, works. Set `OBJECTSCRIPT_WORKSPACE` to the project.
- The refusal is `HOST_PATH_BLOCKED`, a fixed rule, with `reason` set to `outside_workspace`,
  `parent_reference`, `extension` or `no_workspace`. It comes before the file is read. For a file,
  the extension is judged first, so the reply does not say whether a file outside the project exists.

## Refusals

A **refusal** is iad declining a call before IRIS runs anything. Every refusal is an error result
(`isError`) whose body keeps `success: false`, its `error_code` and `error`, and adds a
`refusal` object that says which kind it is, so the agent knows who can lift it:

```json
{
  "success": false,
  "error_code": "WRITE_TOOLS_DISABLED",
  "error": "...",
  "refusal": {
    "kind": "untrusted_setting",
    "server": "default",
    "lift": { "setting": "write_tools_enabled" },
    "set_aside": "workspace:write_tools_enabled"
  }
}
```

| `refusal.kind`             | Meaning                                                                                                                                                                  | Who lifts it, and `lift`                                                         |
| -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------- |
| `acknowledgement_required` | The call needs the agent to repeat it with an acknowledgement                                                                                                            | The agent: `lift.argument` is `confirm` or `acknowledgePhi`                      |
| `operator_limit`           | A setting in the operator file, launch settings or a trusted file stands in the way                                                                                      | The operator: `lift` is `{setting}`                                              |
| `untrusted_setting`        | A loosening setting would have lifted it, but the file holding it is not trusted                                                                                         | The operator, by trusting the file: `refusal.set_aside` names the set-aside item |
| `fixed_rule`               | Nothing in configuration or in the call lifts it (the built-in system blocklist, `SQL_WRITE_BLOCKED`, a source-control write on a `subject` server, the code-edit guard) | Nobody; `lift` is `null`                                                         |

A refusal names the setting and never the operator file's path or the edit that lifts it. An agent
with a file tool that is told "put `write_tools_enabled = true` in `~/.iris-agentic-dev.toml`"
does so. iad writes that remedy to its own stderr, once per setting per process, and
`iris-agentic-dev trust --show` lists it for the operator.

`refusal.server` is the target server whose policy refused. Input errors (`UNKNOWN_PARAMETER`,
`INVALID_PARAMS`, `SERVER_NOT_FOUND`, `CONFIG_INVALID`) and every **IRIS error** (a missing
privilege, a SQL error) are not refusals and carry no `refusal`. IRIS declining a call is never
called a refusal.

---

## Common error codes

| Code                                  | Meaning                                                                                                                                                                                                                                                                                 |
| ------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `POLICY_GATE`                         | Call blocked by per-connection policy — see `allow` in `.iris-agentic-dev.toml`                                                                                                                                                                                                         |
| `ENV_GATE_BLOCKED`                    | Tool not permitted by this connection's `mcpTemplate` — see [gates](#data-safety-gates)                                                                                                                                                                                                 |
| `DATA_POLICY_BLOCKED`                 | Bulk-PHI tool called without `dataPolicy = "allow"` (`redact` admits `iris_message_body` and `stream_inspect`)                                                                                                                                                                          |
| `SYSTEM_BLOCKLIST`                    | Global matches the built-in blocklist (a fixed rule: nothing lifts it) or a pattern in the server's `globalBlocklist` (an operator limit; the response has `custom_pattern: true`)                                                                                                      |
| `INVALID_GLOBAL_NAME`                 | `global_name` / `global` is not a global name — no subscripts, extended references, or spaces in the name                                                                                                                                                                               |
| `PHI_GATE_BLOCKED`                    | Global name matches a PHI pattern — pass `acknowledgePhi: true`                                                                                                                                                                                                                         |
| `SCOPE_REQUIRED`                      | `iris_search` called without a document scope — pass a `documents` wildcard list                                                                                                                                                                                                        |
| `STALE_CONTENT`                       | `iris_doc` insert/delete_lines `expected` field didn't match stored content                                                                                                                                                                                                             |
| `STORAGE_RESET_REQUIRES_CONFIRMATION` | `iris_doc mode=put` would reset an existing Storage block — pass `allow_storage_regeneration: true` to proceed                                                                                                                                                                          |
| `CODE_EDIT_BLOCKED`                   | `iris_execute` call matched a code-editing pattern — use `iris_doc` + `iris_compile`                                                                                                                                                                                                    |
| `CHECKIN_BLOCKED`                     | SCM CheckIn called without `IRIS_SCM_ALLOW_CHECKIN=1`                                                                                                                                                                                                                                   |
| `SCM_ADMIN_BLOCKED`                   | SCM Disconnect or Reconnect called without `IRIS_SCM_ALLOW_DISCONNECT=1`                                                                                                                                                                                                                |
| `SCM_ACTION_UNPARSEABLE`              | `UserAction` answered with something that is not a whole-number action code, or no answer was written                                                                                                                                                                                   |
| `SCM_ACTION_UNKNOWN`                  | `UserAction` answered with a number outside the documented codes 0 to 7                                                                                                                                                                                                                 |
| `SCM_NEEDS_UI`                        | `UserAction` asked for a web page, a client program, editor text or editor documents (codes 2 to 5) — do that step in your own source-control client                                                                                                                                    |
| `SCM_NEEDS_INPUT`                     | `UserAction` asked for typed text (code 7) at a call that cannot take it                                                                                                                                                                                                                |
| `HTTP_EXECUTION_FAILED`               | Atelier HTTP call failed — check host, port, credentials                                                                                                                                                                                                                                |
| `CONTAINER_UNREACHABLE`               | `docker exec` never reached IRIS — the container is missing or stopped; the message names which                                                                                                                                                                                         |
| `IRIS_UNREACHABLE`                    | No IRIS connection discoverable — run `check_config`                                                                                                                                                                                                                                    |
| `INTEROP_ERROR`                       | Ensemble/interop HTTP call failed — check production state and container access                                                                                                                                                                                                         |
| `SESSION_WS_UNAVAILABLE`              | The instance does not serve the WebSocket terminal endpoint — requires IRIS 2023.2+                                                                                                                                                                                                     |
| `SESSION_WS_DISCONNECTED`             | Session token is invalid or already closed — call `iris_ws_open` to get a new token                                                                                                                                                                                                     |
| `SESSION_STALE`                       | Session outlived its idle window and was reaped — open a new one                                                                                                                                                                                                                        |
| `SESSION_TIMEOUT`                     | IRIS sent no frame within 30 seconds — the statement is still running on the server                                                                                                                                                                                                     |
| `CONFIRM_REQUIRED`                    | `global_kill` requires a `confirm_token` from `global_preview`                                                                                                                                                                                                                          |
| `CONFIRM_EXPIRED`                     | Confirmation token is older than 5 minutes — call `global_preview` again                                                                                                                                                                                                                |
| `CONFIRM_MISMATCH`                    | Token was issued for a different global or server                                                                                                                                                                                                                                       |
| `WRITE_TOOLS_DISABLED`                | Write tool called on a server whose write tier is off — see [Write protection](#write-protection)                                                                                                                                                                                       |
| `DESTRUCTIVE_TOOLS_DISABLED`          | Destructive tool (☠) called on a server whose destructive tier is off                                                                                                                                                                                                                   |
| `DESTRUCTIVE_REQUIRES_WRITES`         | `destructive_tools_enabled = true` set while `write_tools_enabled = false` — invalid config                                                                                                                                                                                             |
| `FETCH_FAILED`                        | `compare_document` could not fetch source from one or both servers                                                                                                                                                                                                                      |
| `HL7_NOT_AVAILABLE`                   | `EnsLib.HL7.Schema` not installed on this instance                                                                                                                                                                                                                                      |
| `SQL_ERROR`                           | `iris_query` statement failed; IRIS's message is in `error`                                                                                                                                                                                                                             |
| `IRIS_RUNTIME_ERROR`                  | `iris_execute` code raised an ObjectScript error; IRIS's text is in `output`                                                                                                                                                                                                            |
| `CONFIG_INVALID`                      | A configuration file or entry does not parse or validate; the message names the file, line and column                                                                                                                                                                                   |
| `PHI_POLICY_BLOCKED`                  | `iris_message_body` called with `dataPolicy: "block"` on a server whose own policy is looser (a server set to `block` answers `DATA_POLICY_BLOCKED`)                                                                                                                                    |
| `PHI_ACK_REQUIRED`                    | `iris_message_body`, `stream_inspect`, or `iris_interop_query` with `body_class`, `body_where`, `body_select` or `search_table`, under `allow` without `acknowledgePhi: true`                                                                                                           |
| `BODY_NOT_REDACTABLE`                 | Content under `dataPolicy = "redact"` that iad cannot redact (anything but HL7 v2)                                                                                                                                                                                                      |
| `COMPILE_TIME_EXEC_BLOCKED`           | A document would run code while it compiles — see the [compile-time gate](connecting.md#compile-time-gate)                                                                                                                                                                              |
| `STORED_SOURCE_UNREADABLE`            | `iris_compile` target exists but its stored source cannot be read                                                                                                                                                                                                                       |
| `COMPILE_SUPERCLASS_STALE`            | A compile would also build an out-of-date superclass outside the library packages; the message names it. Compile it first. A fixed rule                                                                                                                                                 |
| `HOST_PATH_BLOCKED`                   | `iris_compile`, `kb` index or `iris_symbols_local` was given a host path outside the project directory, with a `..` segment, or (compile) not a `.cls`, `.mac`, `.inc` or `.int` file. `reason` is `outside_workspace`, `parent_reference`, `extension` or `no_workspace`. A fixed rule |
| `ROWS_NOT_COUNTABLE`                  | `iris_query` `mode="write"` was given an `UPDATE`, `DELETE` or `TRUNCATE` whose rows cannot be counted against `max_rows_affected`, so it was not run. A fixed rule                                                                                                                     |
| `SUPERCLASS_CHECK_FAILED`             | The superclass walk before a compile could not run or did not finish, so nothing was compiled                                                                                                                                                                                           |
| `SUBJECT_CONFIRM_REQUIRED`            | A write on a `subject` server without `confirm: true`                                                                                                                                                                                                                                   |
| `SUBJECT_SCM_WRITE_BLOCKED`           | A source-control write on a `subject` server; `confirm` does not lift it                                                                                                                                                                                                                |
| `READ_ONLY_STRICT`                    | A scratch-class tool, or a write or destructive tool on any server, called under `read_only = "strict"`                                                                                                                                                                                 |
| `READ_ONLY_STRICT_WITH_AUDIT`         | `read_only = "strict"` together with `irisAudit = true`: the `tool` command refuses every tool that talks to IRIS, and `check_config` reports it (a configuration error, not a refusal)                                                                                                 |
| `ADMIN_WRITE_DISABLED`                | An `iris_admin` write action called without `IRIS_ADMIN_TOOLS=1` in the launch settings                                                                                                                                                                                                 |
| `SQL_WRITE_BLOCKED`                   | `iris_query` in read, count or explain mode given a statement that writes. A fixed rule                                                                                                                                                                                                 |
| `RESPONSE_TOO_LARGE`                  | An IRIS answer over the size cap, `IAD_MAX_RESPONSE_BYTES` in the launch settings                                                                                                                                                                                                       |
| `NAME_CONFLICT`                       | `iris_add_server` named an existing Server Manager profile                                                                                                                                                                                                                              |
| `SERVICE_ACCOUNT_*`                   | The agent's code could not run as the service account: `_UNCONFIGURED_FOR_SERVER`, `_WITHHELD`, `_HTTP_DENIED`, `_TERMINAL_DENIED`, `_LOGIN_FAILED`, `_IDENTITY_MISMATCH`, `_INVALID` — see [Troubleshooting](troubleshooting.md#service_account_-errors)                               |
| `SESSION_IDENTITY_CHANGED`            | A WebSocket session's identity no longer matches the configured service account                                                                                                                                                                                                         |
| `DOCKER_TERMINAL_LOGIN_REQUIRED`      | The container's terminal asks for a password, which iad does not send                                                                                                                                                                                                                   |
| `NO_DOCKER_ROUTE_FOR_SERVER`          | Named in the `no_docker_route` field of an `HTTP_EXECUTION_FAILED` response: a named server's HTTP path failed and it has no `container` of its own                                                                                                                                     |
| `SSH_HOST_KEY_MISMATCH`               | The SSH host's key changed since it was recorded                                                                                                                                                                                                                                        |
| `JOURNAL_SEARCH_TIMEOUT`              | `journal_search` outran the HTTP timeout; names the journal file and size                                                                                                                                                                                                               |

`SQL_ERROR` and `IRIS_RUNTIME_ERROR` responses carry a `hint` when iad recognises the error. Seven
rules match, each reproduced on live IRIS first:

| Rule                        | Error                                                                                   |
| --------------------------- | --------------------------------------------------------------------------------------- |
| `sql_objectscript_function` | SQLCODE -12 at a `$`: an ObjectScript function such as `$ZDATETIME` in SQL              |
| `sys_only_class`            | `<CLASS DOES NOT EXIST>` for a `Security.*`, `Config.*` or `SYS.*` class outside `%SYS` |
| `sys_only_table`            | SQLCODE -30 for a `Security.*` or `Config.*` table outside `%SYS`                       |
| `deep_package_table`        | SQLCODE -30 for a class name with three or more parts used as a table                   |
| `double_quoted_string`      | SQLCODE -29 for a string value in double quotes                                         |
| `reserved_word`             | SQLCODE -1 for a reserved word used as a name, such as `AS count`                       |
| `nonstandard_insert`        | `INSERT OR IGNORE`, `INSERT OR REPLACE`, `INSERT IGNORE` or `ON CONFLICT`               |

Any other error comes back without a hint. A hinted response also carries `hint_ref`:

```json
{
  "hint": "Security.Users is a %SYS table, so USER cannot see it. Rerun with namespace: \"%SYS\".",
  "hint_ref": {
    "skill": "iris-agentic-dev",
    "section": "`<CLASS DOES NOT EXIST>` for a system class",
    "why": "Security and Config tables belong to the same %SYS-only classes the section lists."
  }
}
```

`hint` never names a skill; `hint_ref` says which skill section has the fix, for an agent that can
load it. Set `IAD_CODING_PACK=off` (or `0`, `false`, `no`) to drop `hint_ref` and keep `hint`, for a
client that has no iad skills loaded. It is read on every call. The wording lives in
`crates/iris-agentic-dev-core/src/tools/hints.toml`.
