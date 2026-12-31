# Research: opencode in a locked-down container

Researched 2026-12-25 from the official docs and source. Nothing here was run: every behaviour below is read from
docs or code, and the items to prove in CI are listed at the end.

## Version basis

- opencode is now at <https://github.com/anomalyco/opencode> (`github.com/sst/opencode` redirects there).
- The current line is **V2**, a rewrite. Latest release: `v2.6.7` (2026-12-22), commit
  `e78283a2217c8c7501c5b45a4687ab1781f8e8c2`, npm `@opencode/cli`. All source paths below are at that tag, under
  `https://github.com/anomalyco/opencode/blob/v2.6.7/`.
- The old npm package `opencode-ai` (latest `1.19.6`) is the V1 line. A local fork of
  V1 `1.14.18` was also read. **V1 config keys and env vars differ**; do not copy them from the fork.
- One V1 difference matters here: V1 lets `OPENCODE_TEST_MANAGED_CONFIG_DIR` move the managed config directory
  (`packages/opencode/src/config/managed.ts:35` in that fork). V2 has no such override. Pin V2.

## 1. Network calls and how to stop them

| Call                                                             | Destination                                                                                    | How to stop or pre-bake                                                                                                                                                    | Source                                                                                                        |
| ---------------------------------------------------------------- | ---------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------- |
| Model requests                                                   | provider hosts (section 3 for Bedrock); Anthropic `api.anthropic.com`, OpenAI `api.openai.com` | allow in the proxy                                                                                                                                                         | `packages/ai/src/protocols/anthropic-messages.ts:43`, `openai-responses.ts:26`                                |
| Provider packages                                                | npm registry                                                                                   | none needed: Anthropic, OpenAI and Bedrock adapters are compiled in. A custom `package` in config would install at runtime                                                 | `packages/core/src/provider-packages.generated.ts:50,80,524`; `packages/core/src/provider.ts` (`loadPackage`) |
| Model catalogue                                                  | `https://models.opencode.ai` (no longer models.dev)                                            | `OPENCODE_DISABLE_MODELS_FETCH=1`; the binary carries a bundled snapshot. `OPENCODE_MODELS_PATH` supplies a file, `OPENCODE_MODELS_URL` another host                       | `packages/core/src/models-dev.ts:924,1033-1050`; `packages/cli/src/server-process.ts:119-121`                 |
| Update check and install                                         | `opencode.ai/update/api/...`, then npm or `opencode.ai/v2/install`                             | **Set `OPENCODE_DISABLE_AUTOUPDATE=1`.** `"update": "disable"` works only in the _global_ user config, which the agent can edit; the updater does not read `/etc/opencode` | `packages/cli/src/services/updater.ts:198-206,608,324`                                                        |
| Share                                                            | none                                                                                           | V2 removed session sharing. The `share` key is still in the schema; set `"share": "disabled"` if wanted. I found no upload code                                            | `packages/tui/src/config/keybind.ts:128`; `packages/schema/src/config.ts:43`                                  |
| LSP downloads                                                    | none                                                                                           | V2 runs no language servers                                                                                                                                                | `services/site/src/docs/content/migrate-v1.mdx:455`                                                           |
| ripgrep                                                          | `github.com/BurntSushi/ripgrep`                                                                | release builds embed it; a `rg` on `PATH` or `OPENCODE_RIPGREP_PATH` also wins. Installing `ripgrep` in the image is a cheap backstop                                      | `packages/core/src/ripgrep/binary.ts:93-132`; `packages/cli/script/build.ts:152-160`                          |
| Plugins                                                          | npm registry, git                                                                              | only if config lists a package plugin (checked every 24 h). Deny with managed `plugin.use`                                                                                 | `packages/core/src/plugin/update.ts`; `plugin/module.ts:58-62`                                                |
| Formatters                                                       | npm (possible)                                                                                 | off by default; keep `"formatter": false`                                                                                                                                  | `services/site/src/docs/content/formatters.mdx`                                                               |
| TUI syntax grammars                                              | `github.com`, `raw.githubusercontent.com`                                                      | fetched for code highlighting in some languages. No disable switch found. Let the proxy refuse it; effect on the TUI is UNCONFIRMED (expected: no highlighting)            | `packages/tui/src/parsers-config.ts`; `routes/session/index.tsx:163`                                          |
| Web search                                                       | Exa, Firecrawl, Parallel, Tavily, TinyFish, Perplexity                                         | section 5                                                                                                                                                                  | `packages/core/src/plugin/websearch/*.ts`                                                                     |
| Skills, instructions, references from URLs                       | whatever config names                                                                          | do not configure any                                                                                                                                                       | config docs                                                                                                   |
| OpenCode Console / free "opencode" models, remote pairing tunnel | `opencode.ai`                                                                                  | only with sign-in for Console. `OPENCODE_DISABLE_FREE_MODELS=1`, a `provider.use` policy, and `experimental.server.pair` deny                                              | `packages/core/src/console-access.ts:7`; `plugin/provider/opencode.ts:213`; policies docs                     |
| Telemetry (OTLP)                                                 | `OTEL_EXPORTER_OTLP_ENDPOINT`                                                                  | sent only if set                                                                                                                                                           | `packages/cli/src/index.ts:169-170`                                                                           |

Docs: <https://opencode.ai/docs/config>, <https://opencode.ai/docs/policies>, <https://opencode.ai/docs/providers>.

Conclusion (from code, not run): with `OPENCODE_DISABLE_MODELS_FETCH=1` and `OPENCODE_DISABLE_AUTOUPDATE=1`, only
provider hosts are _needed_. Some optional calls (grammars) may still be attempted and refused.

## 2. Proxy variables

Yes. `HTTP_PROXY`, `HTTPS_PROXY` and `NO_PROXY` are documented; the CLI adds `127.0.0.1,localhost,::1` to
`NO_PROXY` itself (<https://opencode.ai/docs/network>, `packages/cli/src/index.ts:22-33`). Bun's `fetch`, which the
release binary uses, honours them (<https://bun.com/docs/guides/http/proxy>).

- V2 runs a background server. It takes the variables from the shell that started it, or from
  `opencode service set env NAME value` (network docs). Set them as container `ENV` so both see them.
- A custom CA needs `NODE_EXTRA_CA_CERTS`. Not needed for a CONNECT proxy that does not intercept TLS.
- If IRIS or any MCP server is reached over HTTP by name, add it to `NO_PROXY`.

## 3. Bedrock

**Bedrock API key:** yes. `AWS_BEARER_TOKEN_BEDROCK` is read per request and takes precedence over SigV4
(`packages/ai/src/protocols/utils/bedrock-auth.ts:128-167`; providers docs, "Bedrock").

**STS session credentials from env:** yes. SigV4 uses the AWS default chain (`fromNodeProviderChain`) and passes
`sessionToken`; `AWS_ACCESS_KEY_ID` in env enables the provider (`bedrock-auth.ts:36-57,69-79`;
`packages/core/src/plugin/provider/amazon-bedrock.ts`, `CHAIN_ENV`). Set `AWS_ACCESS_KEY_ID`,
`AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN`, `AWS_REGION`. Env variables do not refresh in a running process, so
expiry means a restart.

**Hosts** (`packages/ai/src/providers/amazon-bedrock.ts:51-53,107-113`):

- `bedrock-runtime.<region>.amazonaws.com` (Converse, which serves Claude)
- `bedrock-mantle.<region>.api.aws` (only for Mantle models: some OpenAI and open-weight ones)

Region order: config, `AWS_REGION`, `AWS_DEFAULT_REGION`, then `us-east-1`. With static env credentials or a bearer
token I expect no STS or SSO call (UNCONFIRMED at runtime). Profiles, SSO or web identity would need
`sts`/`sso`/`portal.sso` hosts; do not use them here. An `AWS_BEARER_TOKEN_BEDROCK` left in env wins over the STS
credentials.

## 4. No permission prompts

The default base policy already allows everything except `.env` reads, which ask
(<https://opencode.ai/docs/permissions>, "Defaults"). To remove all prompts:

```jsonc
{ "permissions": [{ "action": "*", "resource": "*", "effect": "allow" }] }
```

Or start with `opencode --auto`, which approves whatever is not denied (`packages/cli/src/commands/commands.ts:50-58`;
hidden aliases `--yolo`, `--dangerously-skip-permissions`). Precedence: config rules, then agent rules appended last,
so a project agent file can add `ask` rules back.

## 5. Turning off web fetch and web search, out of the agent's reach

**There is a system-level managed config.** On Linux it is `/etc/opencode/opencode.json` (or `.jsonc`). It loads last
and overrides global, project, `OPENCODE_CONFIG` and `OPENCODE_CONFIG_CONTENT`; no env var moves it in V2
(<https://opencode.ai/docs/config>, "Locations"; `packages/core/src/config/discovery.ts:30-41`;
`packages/core/src/config.ts:368-434`). Own it `root:root`, mode `0644`, directory `0755`.

```jsonc
{
  "$schema": "https://opencode.ai/config.json",
  "websearch": false,
  "share": "disabled",
  "formatter": false,
  "permissions": [{ "action": "*", "resource": "*", "effect": "allow" }],
  "policies": [
    { "action": "tool.use", "resource": "webfetch:*", "effect": "deny" },
    { "action": "tool.use", "resource": "websearch:*", "effect": "deny" },
    { "action": "websearch.use", "resource": "*", "effect": "deny" },
    { "action": "provider.use", "resource": "*", "effect": "deny" },
    { "action": "provider.use", "resource": "anthropic", "effect": "allow" },
    { "action": "provider.use", "resource": "openai", "effect": "allow" },
    {
      "action": "provider.use",
      "resource": "amazon-bedrock",
      "effect": "allow",
    },
    { "action": "plugin.use", "resource": "*", "effect": "deny" },
    { "action": "experimental.server.pair", "resource": "*", "effect": "deny" },
  ],
}
```

- **Use `policies`, not `permissions`, for the denies.** Agent permission rules are appended after global ones, so a
  project agent could re-allow a permission deny. A `tool.use` policy applies after agent rules and saved approvals,
  and managed policies outrank all others (policies docs, "Tools" and "Precedence").
- `"websearch": false` removes the search tool from model requests (<https://opencode.ai/docs/websearch>,
  "Disable"). For `webfetch`, the policy blocks the call; I did not confirm that the tool disappears from the list.
- Code Mode's own `fetch` is checked against the same `webfetch` action (`packages/core/src/codemode/fetch.ts:51-63`).
- A policy statement that fails validation is **dropped with only a log warning** (policies docs). CI must prove the
  deny works.
- `plugin.use *` deny: I did not confirm that it leaves built-in plugins alone. Test it, or drop the line.
- Limits: this governs opencode's own tools. The agent has a shell and can `curl` through the proxy, or run a
  different opencode binary that it unpacks in the workspace with another config path compiled in. Only the proxy
  stops network access. Provider-side web tools remain reachable, as `design.md` already states.

## 6. Stdio MCP server, and listing it without a model call

In `/etc/opencode/opencode.json` or user/project config (<https://opencode.ai/docs/mcp-servers>):

```jsonc
{
  "mcp": {
    "servers": {
      "iad": {
        "type": "local",
        "command": ["/usr/local/bin/iris-agentic-dev", "mcp"],
        "environment": { "IRIS_HOST": "iris", "IRIS_WEB_PORT": "52773" },
        "codemode": false,
      },
    },
  },
}
```

- V2 uses `mcp.servers.<name>` and `disabled`, not V1's `mcp.<name>` and `enabled`.
- `codemode` defaults to `true` (tools reached through a code tool); `false` lists them as `iad_<tool>`.
- The iad arguments and env names above are placeholders; take them from iad's own docs.
- CLI form: `opencode mcp add <name> --env K=V -- <command>`.
- **List without a model call:** `opencode mcp list` prints each server and `connected` / `failed: <error>` /
  `pending` (`packages/cli/src/commands/handlers/mcp/list.ts`). It starts the background server and returns the
  current status, so CI should retry while `pending`. It shows connection state, not tool names. A tool-name listing
  without a model call: UNCONFIRMED.
- Managed `mcp.use` policies can pin which servers may load.

## 7. Pinned install, Linux x86-64 and arm64

Release assets (<https://github.com/anomalyco/opencode/releases/tag/v2.6.7>), digests from the GitHub API; the
release also ships `SHA256SUMS`:

| Asset (glibc)                 | SHA-256                                                            |
| ----------------------------- | ------------------------------------------------------------------ |
| `opencode-linux-x64.tar.gz`   | `528ca8f31e1260ac12e3a1898227637fec5254fd0286f0b56dbe740b8ba87217` |
| `opencode-linux-arm64.tar.gz` | `0dfa90d9c80b232d017b6d14432306e47ed491eb9e99efdf2a8c2b4e261ee184` |

Use `-musl` assets on Alpine. The `x64` and `x64-baseline` assets have identical digests in this release.

```dockerfile
ARG OPENCODE_VERSION=2.6.7
ARG TARGETARCH
RUN case "$TARGETARCH" in \
      amd64) a=x64;   s=528ca8f31e1260ac12e3a1898227637fec5254fd0286f0b56dbe740b8ba87217 ;; \
      arm64) a=arm64; s=0dfa90d9c80b232d017b6d14432306e47ed491eb9e99efdf2a8c2b4e261ee184 ;; \
    esac \
 && curl -fsSLo /tmp/oc.tgz "https://github.com/anomalyco/opencode/releases/download/v${OPENCODE_VERSION}/opencode-linux-$a.tar.gz" \
 && echo "$s  /tmp/oc.tgz" | sha256sum -c - \
 && tar -xzf /tmp/oc.tgz -C /usr/local/bin \
 && opencode --version
ENV OPENCODE_DISABLE_AUTOUPDATE=1 OPENCODE_DISABLE_MODELS_FETCH=1 OPENCODE_DISABLE_FREE_MODELS=1
```

The tarball layout (a bare `opencode` binary) is UNCONFIRMED; the `--version` line catches a wrong guess. Other
routes: `npm install -g @opencode/cli@2.6.7` (postinstall picks the platform binary), the install script with
`--version 2.6.7`, or the image `ghcr.io/anomalyco/opencode:2.6.7` (Alpine; the docs show tag `2.0.0`, so check that
this tag exists). x64 needs SSE4.2 and POPCNT (<https://opencode.ai/docs>).

## To prove in CI (none of this was run)

1. With the proxy allowing only the provider, opencode starts, lists iad as `connected` and answers one prompt.
2. The proxy log shows which other hosts were refused.
3. `webfetch` and `websearch` fail or are absent, including with a project config that tries to re-enable them.
4. No permission prompt appears, including on a `.env` read.
5. Bedrock works with each credential form and only the listed hosts.

## Prior work

The prior-art search returned no lead about opencode. Its hits (Bedrock token handling in `ai-core` and
`productivity-framework`, IRIS proxy code) are other programs' code and do not apply.

## Measured 2026-12-25 (T004)

Setup: opencode 2.6.7 arm64 (SHA-256 matched section 7; the tarball is a bare `opencode` binary) and iad 1.8.2
`linux-aarch64` in `debian:bookworm-slim` on Docker 29.8.2 (OrbStack), non-root user. Network created with
`--internal -o com.docker.network.bridge.gateway_mode_ipv4=isolated`; squid on that and an outside network,
`http_access deny all`. `/etc/opencode/opencode.json` was section 5's file plus section 6's `mcp` block, mounted
read-only; env as in section 7 plus `HTTP_PROXY`, `HTTPS_PROXY`, `NO_PROXY`. Keys were placeholders, so no real model
answered. Direct egress failed and `github.com` did not resolve.

**Result: it runs behind the allowlist.** The TUI starts under tmux, shows "No provider selected" with no key, and
"1 MCP". No real reply was tested.

### Hosts contacted

| Run                                                      | Hosts (all refused by squid)                                              |
| -------------------------------------------------------- | ------------------------------------------------------------------------- |
| TUI start, `mcp list`, `models`, `debug`                 | none (`strace`: loopback, Docker DNS, lookups of `iris` from iad only)    |
| TUI rendering a reply with code blocks                   | `github.com:443` (4 attempts, syntax grammars); the reply still displayed |
| `run` with `OPENAI_API_KEY`                              | `api.openai.com:443`                                                      |
| `run` with `ANTHROPIC_API_KEY`                           | `api.anthropic.com:443`                                                   |
| `run` with `AWS_BEARER_TOKEN_BEDROCK` or STS credentials | `bedrock-runtime.us-east-2.amazonaws.com:443` (no STS or SSO call)        |
| Control: TUI without the three `OPENCODE_DISABLE_*` vars | `models.opencode.ai:443`, `opencode.ai:443`                               |

A refused model host is retried for over 45 s (`ERR_PROXY_TUNNEL ... 403`), so CI needs its own timeout.

### Config validation

- `opencode debug config` showed all nine managed policies; no diagnostic for the managed file.
- A bad statement is dropped with a `WARN` in `~/.local/share/opencode/log/opencode.log`:
  `message="configuration normalization diagnostic" source=<file> path=$.policies.3 kind=invalid`. Seen for an unknown
  action and for a bad `effect`. CI should fail on that message.

### Tools, policies and prompts (stub model)

A local Anthropic-format stub (`providers.anthropic.settings.baseURL` in user config) recorded the request and issued
tool calls, with a project `opencode.json` that re-allowed `webfetch`/`websearch` and set a websearch provider.

- **This is the no-model way to list tool names**: 93 tools, 82 `iad_*` plus `edit`, `execute`, `glob`, `grep`,
  `question`, `read`, `shell`, `skill`, `subagent`, `webfetch`, `write`. No CLI command or HTTP API path that lists tool
  names was found.
- `webfetch` stays in the list and fails with "Blocked by configuration policy".
- `websearch` is absent: "No tool named \"websearch\" is currently available".
- `read` and `shell` read a `.env` file with no prompt.
- `plugin.use *` deny left the built-in tools and providers working.
- A title request goes to a second model (`claude-haiku-5-5` for Anthropic), so a Bedrock account needs access to it
  too or a configured small model (not tested).

### `opencode mcp list`

`✓ iad  connected`. The first call on a fresh start printed `No MCP servers configured` (seen twice), so CI must retry
on that text as well as on `pending`. The server log has `message="mcp connected" server=iad tools=82`.

### Provider and model with one key in env

| Env only                   | Providers listed by `opencode models` | `GET /api/model/default`                 |
| -------------------------- | ------------------------------------- | ---------------------------------------- |
| none                       | none                                  | null                                     |
| `OPENAI_API_KEY`           | `openai` (81 models)                  | `openai/gpt-6.1-terra-healthcare`        |
| `AWS_BEARER_TOKEN_BEDROCK` | `amazon-bedrock` (170)                | `amazon-bedrock/us.openai.gpt-6.3-astra` |
| `ANTHROPIC_API_KEY`        | `anthropic` (19)                      | `anthropic/claude-sonnet-5-6`            |

The OpenAI and Bedrock defaults are poor picks (Bedrock's is not a Claude model), so set `model` or pass `-m`.
`AWS_REGION` chose the host.

Non-interactive: `opencode run -m <provider>/<model> [--format json] "prompt" </dev/null`. Add `--auto` if the config
does not allow everything, `--standalone` to use a private server that takes this shell's env (the background service
keeps the env it started with).

`opencode service stop` reported "Server process N is still running" with `sleep` as PID 1; probably an unreaped
process, so try `docker run --init` (not tested).
