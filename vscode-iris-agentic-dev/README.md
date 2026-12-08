# iris-agentic-dev for VS Code

**MCP tools for ObjectScript and IRIS development — wired directly into GitHub Copilot.**

Ask your AI assistant to compile a class, run a query, search your codebase, inspect a
production, or look up InterSystems documentation — all from the chat panel, without
switching windows or terminals.

![iris-agentic-dev tools in the VS Code Copilot tools panel](https://raw.githubusercontent.com/intersystems-community/iris-agentic-dev/master/docs/images/copilot-tools-panel.png)

---

## What it does

This extension registers the `iris-agentic-dev` MCP server with VS Code Copilot agent mode.
Once installed, Copilot gains a full suite of IRIS-aware tools:

| Category          | What you can ask Copilot to do                                                    |
| ----------------- | --------------------------------------------------------------------------------- |
| **Compile & run** | Compile a class or package, execute ObjectScript inline, run `%UnitTest` suites   |
| **Query**         | Run SQL against any namespace, inspect globals, list namespaces                   |
| **Search**        | Full-text search across your IRIS codebase, find subclass implementations         |
| **Source**        | Read and write class/routine source, manage documents                             |
| **Interop**       | Inspect productions, query event logs, view message traces, manage business rules |
| **Docs**          | Search docs.intersystems.com, introspect classes and methods                      |
| **Config**        | Check connection state, list containers, manage credentials                       |

Connection is automatic — the extension reads your `objectscript.conn` (or InterSystems
Server Manager) so there's nothing extra to configure.

---

## Getting started

### 1. Install this extension

Search for **iris-agentic-dev** in the VS Code Extensions panel, or install from the
[Marketplace page](https://marketplace.visualstudio.com/items?itemName=intersystems-community.vscode-iris-agentic-dev).

The extension automatically downloads the `iris-agentic-dev` binary on first activation —
no separate install required. The binary is cached in VS Code's global storage and updated
automatically when you update the extension.

**Already have the binary?** If `iris-agentic-dev` is on your PATH (e.g. via Homebrew), or you
have set `iris-agentic-dev.serverPath`, that path takes priority — no download occurs.

**How the download is checked.** Each release of the extension carries the SHA-256 of every
server binary it can install. The download is hashed before it is put in place; if the hash
differs, or the connection ends short of the declared length, the file is deleted, the failure
is reported in the **iris-agentic-dev** output channel and in a notification, and nothing runs.
Downloads and redirects are accepted only from GitHub's release hosts over HTTPS. A build of the
extension that was not produced by the release workflow has no hashes and installs nothing; in
that case install the server yourself and set `iris-agentic-dev.serverPath`.

### 2. Open Copilot Chat in agent mode

Press `Ctrl+Shift+I` (or `Cmd+Shift+I` on Mac), switch to **Agent** mode, and ask:

```text
Check my IRIS connection and show me what's running.
```

Copilot calls `check_config` and returns your active connection details:

![check_config result in Copilot chat](https://raw.githubusercontent.com/intersystems-community/iris-agentic-dev/master/docs/images/check-config-result.png)

---

## Example prompts

```text
Compile MyApp.REST.Dispatch and show me any errors.
```

```text
Run the unit tests in MyApp.Tests and summarize failures.
```

```text
Search for all classes that extend %CSP.REST in the USER namespace.
```

```text
What's the current status of the PatientIntake production?
```

```text
Find the InterSystems docs for $ZDateTimeH and show me the format codes.
```

---

## Requirements

- **VS Code 1.99+** with GitHub Copilot (agent mode)
- **InterSystems ObjectScript extension** with an active server connection
  (`intersystems-community.vscode-objectscript`)

The `iris-agentic-dev` binary is downloaded automatically on first activation. Supported
platforms: macOS (Apple Silicon and Intel), Linux x64, Windows x64. For unsupported
platforms, download manually from
[GitHub Releases](https://github.com/intersystems-community/iris-agentic-dev/releases)
and set `iris-agentic-dev.serverPath`.

**Windows note:** The binary downloads correctly but is unsigned, so Windows SmartScreen
may block it from running. If that happens, you may be able to work around it using Docker —
see [docs/windows-docker.md](https://github.com/intersystems-community/iris-agentic-dev/blob/master/docs/windows-docker.md).

---

## Settings

| Setting                          | Default     | Description                                                                                                                                                                                                       |
| -------------------------------- | ----------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `iris-agentic-dev.serverPath`    | _(auto)_    | Full path to the iris-agentic-dev binary. Leave empty to use PATH or auto-install. User or remote settings only; a workspace cannot set it.                                                                       |
| `iris-agentic-dev.containerName` | _(empty)_   | Docker container name for tools that need direct container access. User settings only: a workspace value is ignored. Name a project's container in its `.iris-agentic-dev.toml` and run `iris-agentic-dev trust`. |
| `iris-agentic-dev.namespace`     | _(conn ns)_ | Namespace override. Leave empty to use the objectscript.conn namespace.                                                                                                                                           |
| `iris-agentic-dev.toolset`       | `baseline`  | `baseline` — standard tools. `merged` — adds interop and container tools.                                                                                                                                         |
| `iris-agentic-dev.tlsVerify`     | `true`      | Set `false` for self-signed TLS certificates.                                                                                                                                                                     |
| `iris-agentic-dev.scheme`        | _(auto)_    | Force `http` or `https`. Leave empty to auto-detect.                                                                                                                                                              |

---

## Troubleshooting

**Tools don't appear in Copilot**
Check the **iris-agentic-dev** Output channel (View → Output → iris-agentic-dev) for
download or launch errors. If the auto-install failed (e.g. network error or unsupported
platform), download manually from
[GitHub Releases](https://github.com/intersystems-community/iris-agentic-dev/releases)
and set `iris-agentic-dev.serverPath` in VS Code settings.

You can also verify the binary from a terminal:

```bash
iris-agentic-dev tool check_config --args '{}'
```

**Connection not detected**
Make sure the ObjectScript extension has an active connection (green status bar icon).
`check_config` shows exactly which connection source was used and what was resolved.

**Self-signed certificate errors**
Set `iris-agentic-dev.tlsVerify: false` in your workspace settings.

---

## Using Cursor instead of VS Code + Copilot?

This extension targets **GitHub Copilot in VS Code**. Cursor’s agent uses
`~/.cursor/mcp.json` and does not follow the same auto-registration path. Prefer the
manual MCP setup in
[docs/cursor-quickstart.md](https://github.com/intersystems-community/iris-agentic-dev/blob/master/docs/cursor-quickstart.md).

---

## Links

- [GitHub repository](https://github.com/intersystems-community/iris-agentic-dev)
- [Full tool reference](https://github.com/intersystems-community/iris-agentic-dev/blob/master/docs/tools.md)
- [Connection configuration](https://github.com/intersystems-community/iris-agentic-dev/blob/master/docs/connecting.md)
- [Cursor quick start](https://github.com/intersystems-community/iris-agentic-dev/blob/master/docs/cursor-quickstart.md)
- [Release notes](https://github.com/intersystems-community/iris-agentic-dev/releases)
- [Report an issue](https://github.com/intersystems-community/iris-agentic-dev/issues)

---

## Workspace trust

The server runs with your IRIS credentials, so the extension treats an untrusted workspace as
unsafe to act on. In Restricted Mode it reads nothing from the workspace (`objectscript.conn`,
`intersystems.servers`, `.vscode/settings.json`) and does not start the server; it offers the
server as soon as you trust the workspace.

When a workspace and your user settings both define an `intersystems.servers` entry with the same
name, yours wins and the workspace entry is ignored. The password stored by Server Manager is
used only with your own entry; a server that is defined only in the workspace gets a password
prompt that names the host instead.
