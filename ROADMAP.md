# Roadmap

**Reviewed for:** v1.7.2 on 2026-12-11

Work is planned in monthly blocks, each with one theme. A block holds what I plan to finish that
month, in order. Months are targets, not promises: a security fix or a bug that blocks people
jumps the queue, whatever the month's theme. The roadmap is reviewed at every release (step 3 of
[the release checklist](docs/release-checklist.md)), and CI fails when the line above names an
older version than the one being built, or when the first block is a month that has passed.

To ask for something, or to argue for moving it up, open an
[issue](https://github.com/intersystems-community/iris-agentic-dev/issues). To report a
vulnerability, follow [SECURITY.md](SECURITY.md) instead.

## December 2026: SQL storage maps

1.8.0, planned for December 17. A pre-release is out for trying on a test instance:
[storage-maps-prerelease-2](https://github.com/intersystems-community/iris-agentic-dev/releases/tag/storage-maps-prerelease-2).

- **SQL storage maps for tables over existing globals.** Read a map, draw it, check it against
  the data and edit it without losing anything, with a compile check before the real class is
  touched. `propose` drafts a map from a global, with its index globals and collations. These are
  tools a GUI like Studio's mapping editor could be built on.
  ([vscode-objectscript#1701](https://github.com/intersystems-community/vscode-objectscript/issues/1701))
- **Bugs:** `iris_doc mode=list` fails for MAC, INT and INC (#140); the first message to the agent
  points at the wrong place for skill descriptions (#167); a changelog for the VS Code
  extension, so its Marketplace page shows what each update changes (#136).
- **Wallet facts in the `iris-ai-hub` skill:** the rule for collection names and the `secret://`
  syntax a ConfigStore entry uses to name a wallet secret.
- **CodeQL stops scanning test code.** The alerts it raised there are dismissed with that reason,
  so the ones left are in shipped code.

The storage map tools go through the same gates as every other tool: write and destructive limits,
per-server policy, the service account.

## January 2027: getting started

- **A container setup to copy.** A docker-compose file with IRIS, an agent and iad, with network
  settings that make it safe to let the agent work without asking about each step.
- **Template repositories** for common starting points (a REST API, an interoperability
  production, FHIR), with skills and context already in place.
- **A published benchmark** anyone can re-run: the same IRIS tasks with and without iad, and with
  and without skills, each scored by code that runs on live IRIS.
- **Use the password InterSystems Studio saved** on Windows, so a Studio user does not type it
  again. ([spec 153](specs/153-studio-credentials/spec.md))

Carried over from November:

- **Every scanner finding fixed, or dismissed with a written reason.** CodeQL, Dependabot and the
  OpenSSF Scorecard all run on this repository. After that, a new high or critical finding blocks
  the merge instead of waiting for a review.
- **Fuzz the parsers the gates depend on:** the SQL lexer that decides whether a query writes,
  the checks that find code IRIS would run while compiling, and the config file reader.
- **No default password.** 1.7.2 sends your own account only to the port `IRIS_WEB_PORT` names;
  any other listener found by scanning still gets one login attempt with the default password.
  Discovery will list what it found and connect only to a server you named, and a connection with
  no password set will ask for one instead of trying the default.
- **No plain-text password on Windows** for an MCP client that runs outside VS Code. (#141)
- **Homebrew formula changes go through a checked pull request,** which confirms each download
  comes from the project's own release and matches its checksum.
- **winget package.** The first submission is waiting for review in Microsoft's package
  repository. (#102)
- **Bug:** AI Hub EAP images detected as having no web server when their REST API works (#165).

## February 2027: security follow-ups

What 1.7.2 left open.

- **Class code that SQL runs stays away from code storage.** A stored procedure, trigger or
  computed field can still reach the globals that hold code; the 1.7.2 advisory names the IRIS
  privileges to withhold until this ships.
- **A server entry at the default connection's address can have its own account,** named by the
  operator rather than by `iris_add_server`.

## March 2027: interoperability parity

Match what [iris-interop-dev](https://github.com/intersystems-ib/iris-interop-dev) offers.

- Add and remove production items in a way that survives a recompile.
- Line coverage for production code.
- Query plan cost, for comparing two ways of writing a query.
- SQL Gateway connections.
- Server discovery from VS Code settings before any network scan.

## Backlog

Specified or asked for, not scheduled.

- **Submit each release to winget automatically**, once a dedicated bot account exists
  ([spec 152](specs/152-winget/spec.md), decision D2).
- **A signed Windows binary.** It waits on code signing outside this project, so it has no month
  yet. Until it is signed, SmartScreen may block the binary; the Docker image is the workaround
  ([docs/windows-docker.md](docs/windows-docker.md)).
- **MCP sampling for log analysis.** (#24)
- **A wallet tool** that creates collections and stores secrets without the secret passing
  through ObjectScript source.
- **AI Hub deployment mode.** Ship iad's tools and skills as AI Hub tools and skills, served by the
  IRIS instance that runs AI Hub, and add a relay so that instance can also manage other IRIS
  servers, each under the same gates and per-server policy iad applies today.

## Shipped

Recent releases. The full history is in [docs/release-notes/](docs/release-notes/).

- **1.7.2** (2026-12-09): a class can no longer put its storage on code-storage globals, a
  wrong password no longer runs in the account's live session or the operator's container, and a
  project file's loopback address no longer gets your credentials. Advisories
  [GHSA-4q59-h2x2-2jmx](https://github.com/intersystems-community/iris-agentic-dev/security/advisories/GHSA-4q59-h2x2-2jmx)
  and
  [GHSA-gwfc-238m-4572](https://github.com/intersystems-community/iris-agentic-dev/security/advisories/GHSA-gwfc-238m-4572).
  [Release notes](docs/release-notes/v1.7.2.md)
- **1.7.1** (2026-11-01): the rest of the security fixes, under advisory
  [GHSA-3wfx-w6qw-hqf4](https://github.com/intersystems-community/iris-agentic-dev/security/advisories/GHSA-3wfx-w6qw-hqf4),
  and signed releases with build provenance.
  [Release notes](docs/release-notes/v1.7.1.md)
- **1.7.0** (2026-10-25): a repository's config file can no longer loosen a limit until you trust
  it, every gate judges the server the call runs on, and agent code runs as the service account
  or not at all. [Release notes](docs/release-notes/v1.7.0.md)
- **1.6.4** (2026-10-23): output capture on Windows IRIS, and MCP clients follow the binary the
  VS Code extension updates. [Release notes](docs/release-notes/v1.6.4.md)
- **1.6.3** (2026-10-22): a cloned repository cannot send your IRIS password to its own server,
  and Live instances are recognised as Live. [Release notes](docs/release-notes/v1.6.3.md)
