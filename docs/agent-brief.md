# iris-agentic-dev — orientation brief for coding agents

An MCP server that connects an AI coding assistant to a live InterSystems IRIS instance.
Community open source, not covered by InterSystems support.
<https://github.com/intersystems-community/iris-agentic-dev>

## The gap it closes

Current models know ObjectScript syntax well enough. What they cannot know is the instance:
the class dictionary, the production config, the storage definitions, the SQL that actually runs.
Without a connection there are no compiler errors, no SQLCODE, no test results — every wrong
guess survives until a human finds it.

## The loop

1. Observe — explore IRIS schema, code, and prior errors before acting.
2. Orient — diagnose root cause, weigh options against the live instance's real constraints.
3. Decide — choose the concrete change: which class, routine, query, config, or test to touch.
4. Act — write it, compile, run unit tests, check quality gates, then fix and repeat.

This is John Boyd's Observe-Orient-Decide-Act loop applied to agentic software delivery.

## If you are an agent asked to work on IRIS code

- Get a connection first. Verify with `check_config`; expect `connected: true` before anything else.
- Load skills narrowly. `objectscript-review` and `objectscript-sql-patterns` are the general two.
  Loading every skill measurably hurts: `objectscript-loop-patterns` measured −19% when loaded for
  all tasks.
- Never run as `%All`. Set `IRIS_SERVICE_USERNAME` to a least-privilege account.
- Writes and admin actions are gated by default; patient data and system globals have separate gates.
- Message reprocessing is deliberately not implemented. The interop tools that change a production
  need the write tier.
- On AI-branch / EAP builds, password-less auth and web-app layout differences can look like a
  silent connection refusal. Check `/api/atelier` is enabled and set credentials explicitly.
- Close the loop: write the `%UnitTest` first, then the implementation, then iterate until it passes.

## Chains that work today

- Error triage: `iris_interop_query` → `iris_message_body` → `iris_debug` → `iris_doc` →
  `iris_compile` → `iris_test`
- Review before merge: `objectscript-review` → `iris_compile` → `iris_test`
- Code impact scan: `iris_symbols` → `find_subclass_implementations` → `resolve_dynamic_dispatch` →
  `docs_introspect`
- Config diff and sync: `compare_namespace` → `compare_document` → `iris_production_diff` → `iris_doc`
- Performance first pass: `iris_query` (`mode=explain`) → `iris_admin` `view_locks`/`view_processes`
  → `iris_database_stats`
- Read a production: `mermaid_production` → `extract_message_map_routing` → `iris_business_rule_info`

## Outside iad's tools

iad has no tool for these. If a task needs one, tell the user it is outside iad rather than naming
a tool that does not exist.

- Reading a finished `^SystemPerformance` (pButtons) report. `iris_system_performance` starts a run
  and finds its report; reading the report is up to you.
- Mapping every class that depends on another in one call. Chain `iris_symbols`,
  `find_subclass_implementations` and `resolve_dynamic_dispatch`.
- Scaffolding a production from a natural-language description.
- XSLT validation or generation, CDA schema checks, FHIR R4 profile validation.

## Docs

- Connecting: <https://github.com/intersystems-community/iris-agentic-dev/blob/master/docs/connecting.md>
- Tools: <https://github.com/intersystems-community/iris-agentic-dev/blob/master/docs/tools.md>
- Skills: <https://github.com/intersystems-community/iris-agentic-dev/blob/master/docs/skills.md>
- Troubleshooting: <https://github.com/intersystems-community/iris-agentic-dev/blob/master/docs/troubleshooting.md>
