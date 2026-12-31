# Research: Claude Code inside the agent sandbox

Date: 2026-12-25. CLI measured: Claude Code 2.1.358.

## How to read the evidence

- A URL means the official page says it.
- **[measured]** means I ran the installed CLI with an empty `HOME`, placeholder credentials and a local proxy that
  logged each CONNECT and answered 403. This was macOS arm64, not the Linux container, and no model call succeeded, so
  hosts reached only after a successful reply would not show. Re-run these checks on Linux in the CI job.
- **UNCONFIRMED** means neither.

Prior work: the automatic search returned leads in ai-core, arno-fhir, iris-vector-graph and others (proxy and Bedrock
code). None covers running Claude Code behind an egress allowlist, so none applies.

## 1. Hosts, traffic switches, first run

### Hosts

| Provider      | Allow on port 443                                                          |
| ------------- | -------------------------------------------------------------------------- |
| Anthropic key | `api.anthropic.com`                                                        |
| Bedrock       | `bedrock-runtime.<region>.amazonaws.com`, `bedrock.<region>.amazonaws.com` |

- The documented list of hosts is at <https://code.claude.com/docs/en/network-config#network-access-requirements>. The
  others on it (`claude.ai`, `platform.claude.com`, `downloads.claude.ai`, `github.com`, `registry.npmjs.org`,
  `raw.githubusercontent.com`, the Datadog intakes and more) serve sign-in, install, update, plugins or telemetry.
- With Bedrock, model traffic and authentication go to AWS, not Anthropic. The one exception is the WebFetch domain
  check (same page, "Cloud provider and LLM gateway routing").
- [measured] With the settings below and onboarding seeded, an interactive start contacted only `api.anthropic.com`
  (key), or only `bedrock.us-east-1` and `bedrock-runtime.us-east-1` (Bedrock).

### Environment variables

```sh
CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1        # updates, telemetry, error reports, feedback, release notes
CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL=1   # not covered by the line above
DISABLE_UPDATES=1                                 # also blocks manual update and install
```

- <https://code.claude.com/docs/en/env-vars> and <https://code.claude.com/docs/en/data-usage#telemetry-services>.
- The first variable does not stop the WebFetch check or the marketplace install; each has its own switch
  (<https://code.claude.com/docs/en/data-usage#default-behaviors-by-api-provider>).
- [measured] Without the marketplace variable, an interactive start tried `github.com` and `downloads.claude.ai`, even
  with the first variable set.
- Finer-grained equivalents: `DISABLE_TELEMETRY`, `DISABLE_ERROR_REPORTING`, `DISABLE_AUTOUPDATER`,
  `DISABLE_FEEDBACK_COMMAND`, `CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY` (same env-vars page).

### First run

- No login is needed with either credential. No `claude.ai` contact was seen. [measured]
- **A fresh interactive start with an Anthropic key fails behind the allowlist.** Onboarding checks
  `api.anthropic.com` **and** `platform.claude.com` and exits if either fails
  (<https://code.claude.com/docs/en/errors#unable-to-connect-to-anthropic-services>). [measured: both CONNECTs, then
  exit]. Seed `hasCompletedOnboarding` rather than allow the extra host.
- A fresh Bedrock start shows the theme picker, not a sign-in. [measured]
- `claude -p` showed none of these dialogs. [measured]

The dialogs seen on an interactive start, and what removed each [measured]:

| Dialog                                  | Pre-accept with                                                                   |
| --------------------------------------- | --------------------------------------------------------------------------------- |
| Onboarding and connectivity check       | `~/.claude.json`: `"hasCompletedOnboarding": true`                                |
| "Use this API key?" (default is **No**) | `~/.claude.json`: `"customApiKeyResponses": {"approved": ["<last 20 chars>"]}`    |
| "Trust this folder?"                    | `~/.claude.json`: `"projects": {"<workspace>": {"hasTrustDialogAccepted": true}}` |
| Bypass mode warning                     | settings: `"skipDangerousModePermissionPrompt": true`                             |
| "Make auto mode your default?"          | settings: `"disableAutoMode": "disable"`                                          |

- Documented: trust key <https://code.claude.com/docs/en/permissions#project-allow-rules-and-workspace-trust>; key
  approval <https://code.claude.com/docs/en/authentication#authentication-precedence>; bypass key and `disableAutoMode`
  <https://code.claude.com/docs/en/settings-reference>.
- `hasCompletedOnboarding` and the `customApiKeyResponses` format are **not documented** as settings. They worked on
  2.1.358, so a version bump needs a test. `customApiKeyResponses` depends on the user's key, so the entrypoint must
  write it at start.
- `IS_DEMO=1` is documented to skip onboarding (env-vars page). [measured] It skipped the theme picker but still showed
  the trust dialog.
- With a key, the status bar showed "Remote managed settings failed to load (unexpected error)" because the proxy
  refused the request. It did not block the prompt. [measured] Whether it clears when `api.anthropic.com` answers is
  UNCONFIRMED.

## 2. HTTPS_PROXY and NO_PROXY

- Both are honoured, lower case too, in the order `https_proxy`, `HTTPS_PROXY`, `http_proxy`, `HTTP_PROXY`. `NO_PROXY`
  takes a comma or space list. SOCKS is not supported.
  <https://code.claude.com/docs/en/network-config#proxy-configuration>
- Write the value as a full URL (`http://proxy:3128`), same page, "Verify your configuration".
- [measured] Model and control-plane calls arrived at the proxy as CONNECTs.
- **[measured] iad also honours `HTTP_PROXY`.** Started by Claude Code with no IRIS configured, its discovery probes to
  `localhost:<port>` went to the proxy. Set `NO_PROXY=localhost,127.0.0.1,<iris service name>`, or the Atelier calls to
  IRIS go to the egress proxy and fail.

## 3. Bedrock credentials and hosts

### Variables

```sh
CLAUDE_CODE_USE_BEDROCK=1
AWS_REGION=eu-central-1
# either a Bedrock API key
AWS_BEARER_TOKEN_BEDROCK=...
# or short-lived STS credentials
AWS_ACCESS_KEY_ID=...
AWS_SECRET_ACCESS_KEY=...
AWS_SESSION_TOKEN=...
```

- <https://code.claude.com/docs/en/amazon-bedrock>. Without `AWS_REGION` or a profile region it falls back to
  `us-east-1`, so the entrypoint should require the region.
- A Bedrock API key covers Bedrock and Bedrock Runtime actions only
  (<https://docs.aws.amazon.com/bedrock/latest/userguide/api-keys-use.html>).
- **Spec point (FR-014, FR-015).** Bedrock API keys come in two kinds: short-term (up to 12 hours, one Region) and
  long-term (until a chosen expiry, creates an IAM user)
  (<https://docs.aws.amazon.com/bedrock/latest/userguide/api-keys.html>). The spec refuses long-lived access keys but
  accepts "a Bedrock API key", which may be long-lived. Decide whether that is intended. How to tell the two apart
  from the string is UNCONFIRMED.
- STS access key IDs start `ASIA`, long-term ones `AKIA`
  (<https://docs.aws.amazon.com/IAM/latest/UserGuide/reference_identifiers.html#identifiers-prefixes>). Refuse `AKIA`
  or a missing `AWS_SESSION_TOKEN`.
- `sts.*` is contacted only to check expiry before an `awsAuthRefresh` command (amazon-bedrock page), which the sandbox
  should not configure.

### Hosts per region

- Runtime (`InvokeModelWithResponseStream`): `bedrock-runtime.<region>.amazonaws.com`. Control plane
  (`ListInferenceProfiles`, `GetInferenceProfile`): `bedrock.<region>.amazonaws.com`.
  <https://docs.aws.amazon.com/general/latest/gr/bedrock.html>;
  <https://code.claude.com/docs/en/amazon-bedrock#iam-configuration>
- [measured] For `eu-central-1`, `us-east-1` and `us-west-2`, with bearer token and with session credentials, only
  those two hosts for the configured region were contacted.
- Cross-region inference: the client calls its own region's endpoint with a profile ID (`us.`, `eu.`, `apac.`,
  `global.`), and Bedrock routes on the AWS network
  (<https://docs.aws.amazon.com/bedrock/latest/userguide/cross-region-inference.html>). No other region's host is
  needed. The data may still be processed in another region.
- Default prefixes by region: <https://code.claude.com/docs/en/amazon-bedrock#cross-region-inference-profile-prefixes>.
- If profile listing fails, Claude Code applies the prefix unchecked (same page), so the control plane host is useful
  but probably not required. Running with it blocked was not tested to a successful reply: UNCONFIRMED.
- Exceptions that add hosts, none of which the sandbox should set:
  `ANTHROPIC_SMALL_FAST_MODEL_AWS_REGION` (another region), `CLAUDE_CODE_USE_MANTLE` (another endpoint),
  `ANTHROPIC_BEDROCK_BASE_URL` (override) (amazon-bedrock page).
- Pin models with `ANTHROPIC_DEFAULT_SONNET_MODEL`, `..._OPUS_MODEL`, `..._HAIKU_MODEL`
  (<https://code.claude.com/docs/en/amazon-bedrock#4-pin-model-versions>).
- WebSearch is not available on Bedrock at all (<https://code.claude.com/docs/en/tools-reference#websearch-tool-behavior>).

## 4. No permission prompts

- Flag `--dangerously-skip-permissions` (same as `--permission-mode bypassPermissions`), or settings
  `{"permissions": {"defaultMode": "bypassPermissions"}}`. The mode is ignored from project and local settings; use
  user or managed. <https://code.claude.com/docs/en/permission-modes#skip-all-checks-with-bypasspermissions-mode> and
  <https://code.claude.com/docs/en/settings>
- First interactive use shows a warning; `"skipDangerousModePermissionPrompt": true` in user, local or managed settings
  pre-accepts it (<https://code.claude.com/docs/en/settings-reference#skipdangerousmodepermissionprompt>).
- **It refuses as root or under sudo** on Linux and macOS (permission-modes page). The agent must run as non-root.
  Whether `IS_SANDBOX=1` lifts this is undocumented: UNCONFIRMED. The sandbox does not need it.
- Some things still prompt in bypass mode, mainly `rm` on critical paths and explicit `ask` rules
  (<https://code.claude.com/docs/en/permission-modes#actions-no-mode-auto-approves>). This matters for SC-002: an
  `rm -rf` on the workspace root or a top-level directory will ask. The same page documents a switch to turn off that
  prompt.

## 5. WebSearch and WebFetch off

File: `/etc/claude-code/managed-settings.json`
(<https://code.claude.com/docs/en/managed-settings>).

```json
{
  "permissions": {
    "defaultMode": "bypassPermissions",
    "deny": ["WebSearch", "WebFetch"]
  },
  "skipDangerousModePermissionPrompt": true,
  "disableAutoMode": "disable",
  "skipWebFetchPreflight": true,
  "env": {
    "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC": "1",
    "CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL": "1",
    "CLAUDE_CODE_DISABLE_WEB_FETCH": "1",
    "DISABLE_UPDATES": "1"
  }
}
```

- **Deny rules apply in bypass mode**: "Deny rules block in every mode, including `bypassPermissions`"
  (<https://code.claude.com/docs/en/permission-modes>). A bare tool name removes the tool
  (<https://code.claude.com/docs/en/permissions#webfetch>).
- [measured, with the same keys in user settings, not the managed file] `system/init` listed no `Web*` tool and reported
  `permissionMode: bypassPermissions`. Loading from `/etc/claude-code/` was not tested: add it to the CI check.
- The WebFetch preflight **is** a network call: it sends the hostname to `api.anthropic.com`, on every provider, and
  the nonessential-traffic variable does not stop it. `skipWebFetchPreflight: true` does
  (<https://code.claude.com/docs/en/data-usage#webfetch-domain-safety-check>). With WebFetch denied it should never
  run; the setting is a backstop.
- `CLAUDE_CODE_DISABLE_WEB_FETCH=1` also removes WebFetch (env-vars page).
- Limits: a hostile root in the container can edit or ignore this file. It is not a boundary; the proxy is. These rules
  only cover Claude Code's own tools. `curl` from Bash still reaches allowed hosts
  (<https://code.claude.com/docs/en/permissions>), and the provider's server-side tools stay reachable with the key,
  as FR-017 already says.

## 6. stdio MCP server

Register without prompts (user scope, so no `.mcp.json` approval). The server name goes before `-e`, or `-e` swallows
it [measured]:

```sh
claude mcp add --scope user iad -e IAD_NO_KEYCHAIN=1 -- /usr/local/bin/iris-agentic-dev mcp
```

- <https://code.claude.com/docs/en/mcp>; `claude mcp add --help`. Also `claude mcp add-json`, `--mcp-config <file>` with
  `--strict-mcp-config`, or `/etc/claude-code/managed-mcp.json`
  (<https://code.claude.com/docs/en/managed-settings>).

Connection check, no model call:

```sh
claude mcp list        # iad: ... - ✔ Connected
```

- It reports status, not tool names. In an untrusted folder it says "Not checked", so run it in the trusted workspace
  [measured]; <https://code.claude.com/docs/en/mcp#server-status>.

Tool names, no model call: no subcommand lists them (`claude mcp --help`). The `system/init` event does
(<https://code.claude.com/docs/en/headless#stream-responses>):

```sh
ANTHROPIC_API_KEY=placeholder ANTHROPIC_BASE_URL=http://127.0.0.1:9 CLAUDE_CODE_MAX_RETRIES=0 \
  claude -p x --output-format stream-json --verbose </dev/null
```

- Read the first `"subtype":"init"` line: `mcp_servers[].status` and `tools[]` (names `mcp__iad__*`). The command then
  ends in a connection error with cost 0.
- [measured] with the API unreachable via a dead `HTTPS_PROXY`: status `connected`, 82 `mcp__iad__` tools, result
  `is_error` with cost 0. This meets FR-019. The `ANTHROPIC_BASE_URL` form above is an untested variant; the measured
  one used `HTTPS_PROXY=http://127.0.0.1:9`.

## 7. Pinned install, Linux x86-64 and arm64

- Native installer with a version: `curl -fsSL https://claude.ai/install.sh | bash -s <version>`
  (<https://code.claude.com/docs/en/setup#install-a-specific-version>). It pipes a remote script into a shell.
- Better for an image build: download the binary and verify it
  (<https://code.claude.com/docs/en/setup#binary-integrity-and-code-signing>):
  - `https://downloads.claude.ai/claude-code-releases/<version>/manifest.json` and `manifest.json.sig`
  - key `https://downloads.claude.ai/keys/claude-code.asc`, fingerprint listed on that page
  - binary `.../<version>/linux-x64/claude` or `.../<version>/linux-arm64/claude` (`-musl` variants for Alpine). The
    docs give the base URL; the binary path is [measured] by HEAD request for 2.1.358.
  - 2.1.358 SHA-256: linux-x64 `b4867406bbf4053e627d466a46dde08b509962e4f0cd240deefc08ed440617d5`, linux-arm64
    `8e28298e689f84b8fbe66f09ecf9acade601a50383a2bf4631bb33dd1c21c401`.
- Alternatives: `npm install -g @anthropic-ai/claude-code@<version>` (platforms include `linux-x64` and
  `linux-arm64`), or the signed apt repository (same setup page).
- Set `DISABLE_UPDATES=1` so the pin holds. The binary is about 330 to 350 MB, which counts against SC-001.
- The build needs `downloads.claude.ai`; the running sandbox does not.

## Open items

1. Re-run the host capture inside the Linux container with real credentials and a successful reply.
2. Test `/etc/claude-code/managed-settings.json` on Linux.
3. Decide whether long-term Bedrock API keys are acceptable.
4. Decide whether to disable the critical-path `rm` prompt, which SC-002 could hit.

## Measured 2026-12-25 (T005)

Read from the docs, not run.

- The switch is an **environment variable**, not a settings key: `CLAUDE_CODE_EVEN_MORE_DANGEROUSLY_SKIP_PERMISSIONS=1`.
  Source:
  <https://code.claude.com/docs/en/permission-modes#turn-off-the-critical-path-removal-prompt-in-bypasspermissions-mode>
- Requires Claude Code v2.1.311 or later (2.1.358 qualifies).
- Read from the launch environment only; a settings file's `env` block, managed settings included, is ignored
  (<https://code.claude.com/docs/en/settings-reference#variables-claude-code-ignores-in-env>). Set it with Docker `ENV`
  or in the launcher.
- Works only in `bypassPermissions` mode (not plan mode), for Bash and Monitor `rm`/`rmdir`, including commands Claude
  Code cannot fully parse. Explicit `ask` rules and the other "no mode auto-approves" items still prompt.
- The docs warn that `rm -rf ~` then runs without asking; they advise it only in an isolated environment.
