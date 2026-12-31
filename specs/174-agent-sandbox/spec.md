# Feature Specification: Agent sandbox

**Feature Branch**: `174-agent-sandbox`

**Created**: 2026-12-25

**Status**: Draft

**Input**: A disposable setup in which a coding agent builds on IRIS through iad without asking for approval, and
nothing outside the setup can be harmed. Roadmap, January 2027. Terms in bold are defined in `CONTEXT.md`. Earlier
design notes: `design.md` in this folder; where the two differ, this spec holds.

## Clarifications

### Session 2026-12-25

- Q: What attacker must the boundary promises survive? → A: A hostile agent with root inside the agent and IRIS
  containers; promises are tested as root too. Kernel escape stays out of scope.
- Q: What does the guided example build? → A: A persistent class with a small fixed dataset, one query method and a
  unit test; the prompt defines a total whose value is known in advance, and the data shows as a table in the Portal.
- Q: Can the user see what the sandbox blocked? → A: A documented command lists connections the proxy refused, with
  time and destination, from a log nothing inside can edit. Direct attempts never reach it, and the docs say so.
- Q: Bedrock API keys can be long-lived; accept them? → A: Accept any Bedrock API key and tell users to make a
  short-term one.
- Q: Which iad goes into the sandbox? → A: Users get the released version matching their copy of the repository,
  checked against its checksums; the release checks use the candidate build instead.

## User Scenarios & Testing _(mandatory)_

### User Story 1 - Watch an agent build on IRIS without approvals (Priority: P1)

A developer new to iad has Docker and a model credential. They run `docker compose up -d`, enter the agent with
`docker compose exec`, give it the guided example's prompt and watch it build something on IRIS. It never asks for
approval. They then open the Management Portal on their own machine and see what it built.

**Why this priority**: This is what the sandbox is for. With US2 it is the smallest useful release.

**Independent Test**: On a clean machine, follow the documented steps with an Anthropic key and Claude Code, and
check the guided example's known answer.

**Acceptance Scenarios**:

1. **Given** Docker, the repository and a model credential, **When** the user starts the sandbox, **Then** IRIS,
   the agent and iad are ready with no other host install and no manual configuration.
2. **Given** a running sandbox, **When** the agent writes, compiles, executes and deletes on the sandbox IRIS,
   **Then** neither the agent nor iad asks for approval or refuses.
3. **Given** the guided example's prompt, **When** the agent finishes, **Then** the documented question has the
   documented answer.
4. **Given** the documented command for reading the generated password, **When** the user signs in to the Portal
   from their own machine, **Then** they see what the agent built.

---

### User Story 2 - Trust that the agent cannot reach outside (Priority: P1)

The same developer relies on the documented **boundary promises** and leaves the agent unwatched.

**Why this priority**: Running without approvals is only acceptable if these hold.

**Independent Test**: With no model call, run each attempt from inside the sandbox and require it to fail.

**Acceptance Scenarios**:

1. **Given** a running sandbox, **When** a command in the agent container looks for a host file, **Then** none is
   reachable.
2. **Given** a running sandbox, **When** a command in the agent container, or code the agent runs inside IRIS, tries
   to reach an internet host that is not the configured model provider, **Then** it fails, whether by name or by
   address.
3. **Given** a service listening on the host, **When** the same processes try to reach it, **Then** they fail.
4. **Given** a name lookup for an outside host, **When** made from inside, **Then** it carries nothing to an outside
   name server.
5. **Given** a refused connection, **When** the user runs the documented command, **Then** it is listed.
6. **Given** the forwarder that exposes the Portal, **When** anything inside tries to use it as a way out, **Then**
   it fails; and **When** another machine on the user's network connects to the Portal port, **Then** it is refused.

---

### User Story 3 - Use a company model account (Priority: P2)

A developer whose model access is through AWS Bedrock starts the sandbox with a Bedrock API key or short-lived
session credentials.

**Why this priority**: Company users often have no direct provider key.

**Independent Test**: Start with each accepted and each refused credential form and check what starts and what the
proxy allows.

**Acceptance Scenarios**:

1. **Given** a Bedrock API key or session credentials and a region, **When** the sandbox starts, **Then** the agent
   reaches the model and only that region's model hosts are allowed.
2. **Given** a long-lived AWS access key, **When** the sandbox starts, **Then** it refuses and says which forms it
   accepts.
3. **Given** no credential, or credentials for two providers, **When** the sandbox starts, **Then** it refuses and
   names the problem.

---

### User Story 4 - Use a different coding agent (Priority: P2)

A developer picks opencode instead of Claude Code and gets the same setup and the same boundary promises.

**Why this priority**: The sandbox is not tied to one vendor, and a second **agent profile** proves it.

**Independent Test**: Run the boundary tests and the tool listing check with each profile.

**Acceptance Scenarios**:

1. **Given** either profile, **When** the sandbox starts, **Then** the agent lists iad's tools.
2. **Given** either profile, **When** the boundary tests run, **Then** all pass.

---

### User Story 5 - Bring own code and start over (Priority: P3)

A returning developer copies files into the workspace, works with the agent, copies results out, and later resets.

**Why this priority**: Useful after the first success, not needed for it.

**Independent Test**: Copy a file in, restart, check it is there, copy it out, reset, check it is gone.

**Acceptance Scenarios**:

1. **Given** a running sandbox, **When** the user follows the documented copy commands, **Then** files move in both
   directions.
2. **Given** work in the workspace and in IRIS, **When** the sandbox is stopped and started, **Then** both remain.
3. **Given** the documented reset command, **When** it runs, **Then** the next start is clean, with a new password.

### Edge Cases

- The agent wipes or breaks the sandbox IRIS: the documented reset restores a working sandbox.
- Session credentials expire while working: the user sees an authentication error and the docs say how to restart
  with new ones without losing work.
- The Portal port is already taken on the host: the user can choose another.
- The host exposes more CPU cores than IRIS Community allows: the sandbox still starts.
- The agent tries something that needs the network, such as installing a package: it fails promptly and the docs say
  to copy the file in instead.
- Files the agent produced are untrusted once copied to the host, and the docs say so.

## Requirements _(mandatory)_

### Functional Requirements

#### Running

- **FR-001**: One command MUST start a working IRIS, one coding agent and iad, needing only Docker on the host.
- **FR-002**: The user MUST enter the agent with `docker compose exec` and work with it interactively.
- **FR-003**: The agent MUST work without approval prompts, and iad MUST allow writes and destructive operations on
  the sandbox IRIS.
- **FR-004**: The user MUST be able to choose the agent profile (Claude Code or opencode) at start.
- **FR-005**: The workspace MUST start with iad's core skills and a guided example: a prompt asking for a persistent
  class with a small fixed dataset, one query method and a unit test. The docs state the correct total, worked out
  from the dataset by hand, not taken from a run.
- **FR-006**: The docs MUST give commands to copy files in and out, to stop and keep work, and to reset.
- **FR-007**: The Management Portal MUST be reachable from the user's machine only, on a port the user can change.

#### Boundary

Every requirement here MUST hold for every agent profile and MUST NOT depend on the agent's own settings. "Agent
processes" includes code the agent runs inside IRIS. Each requirement MUST hold against a hostile agent that has
root inside the agent and IRIS containers, and its test MUST make the attempt as root as well as as the ordinary
user.

- **FR-008**: Agent processes MUST NOT be able to read or write host files.
- **FR-009**: No container MUST be able to control the host's container engine.
- **FR-010**: Agent processes MUST NOT reach any network destination except the sandbox IRIS and the hosts of the
  one configured model provider. This includes services on the host and name lookups.
- **FR-011**: The allowed hosts MUST be fixed by the sandbox, and nothing inside MUST be able to change them.
- **FR-012**: The sandbox MUST hold no credential for any other IRIS, and connecting to one is unsupported.
- **FR-013**: No password MUST be committed or defaulted. The IRIS password MUST be generated at first start.
- **FR-021**: A documented command MUST list the connections the proxy refused, with time and destination. Nothing in
  the agent or IRIS containers MUST be able to edit that list. The docs MUST say that direct connection attempts,
  which fail without reaching the proxy, are not listed. The list MUST NOT contain credentials.

#### Model credentials

- **FR-014**: The sandbox MUST accept a direct provider API key, a Bedrock API key, or short-lived AWS session
  credentials, taken from the user's environment at start.
- **FR-015**: It MUST refuse long-lived AWS access keys, no credential, and credentials for more than one provider,
  saying why. Any Bedrock API key is accepted, long-lived or not, because it reaches only Bedrock; the docs MUST tell
  users to make a short-term one.
- **FR-016**: Claude Code's and opencode's own web search and web fetch MUST be off.

#### Documentation and release

- **FR-017**: The docs MUST state the boundary promises together with their limit: the agent holds the model
  credential, can send anything it can read to the model provider, and can call the provider directly, including any
  server-side tools that reach the web. They MUST advise a key made for the sandbox with a spending limit.
- **FR-018**: The docs MUST NOT present the sandbox as a safe way to work against a development or shared server,
  nor claim protection against a container or kernel escape.
- **FR-019**: A release MUST NOT ship unless, for both profiles, the boundary tests pass, each agent connects to iad,
  and iad offers its tools. These checks MUST need no model call and no model credential.
- **FR-020**: Linux MUST be tested automatically, macOS checked by hand before each release, and Windows documented
  as untested. Both common processor types (x86-64 and ARM64) MUST work.

#### Version

- **FR-022**: The sandbox MUST name one iad version, equal to the repository's version, and a test MUST fail when
  they differ.
- **FR-023**: The release checks MUST run the sandbox against the candidate build, not an earlier release.

### Key Entities

- **Agent sandbox**: the disposable containers and networks holding IRIS, one agent and iad.
- **Boundary promise**: a statement of what the agent cannot do, with a test that tries it and fails.
- **Agent profile**: what differs per agent: install, approval-free mode, connection to iad, credential.
- **Model credential**: the one secret the user supplies; readable by the agent.

## Success Criteria _(mandatory)_

- **SC-001**: A developer who has Docker and a key reaches the guided example's correct result in 15 minutes or
  less, downloads included, on a typical office connection.
- **SC-002**: During the guided example the user answers no approval prompt.
- **SC-003**: Every boundary promise in the docs has a test, and every such attempt fails on both profiles.
- **SC-004**: A release with a failing boundary test cannot be published.
- **SC-005**: After a reset the sandbox is back to its first-start state with one command.

## Assumptions

- One agent runs at a time; Claude Code is the default profile.
- Direct keys: Anthropic for Claude Code; Anthropic or OpenAI for opencode.
- Docker Engine 28 or later.
- IRIS Community edition, which includes a web server.
- Agent versions are pinned and raised deliberately.
- No image is published at first: the agent image is built on the user's machine from the released iad binary that
  matches the version of the repository copy, checked against that release's checksums.
- The sandbox files live in `sandbox/` at the repository root.

## Out of Scope

- Other model providers, other agents, user-editable allowlists, template repositories and the benchmark.
- A nightly run of the guided example with a real model; it follows once the nightly job's key works. Until then it
  is run by hand before a release.

## Open Questions from Planning

See `research.md`; what is still unproven is covered by tasks T003, T004, T013 and T014.
