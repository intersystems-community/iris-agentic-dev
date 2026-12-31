# Tasks: Agent sandbox

Inputs: `plan.md`, `spec.md`, `research.md`, `data-model.md`, `contracts/sandbox-interface.md`, `quickstart.md`.

Rules: a test is written and seen to fail before the task that makes it pass. Every negative check has a positive
control, so "failed" means blocked. No mocked IRIS. A phase ends when its gate passes.

US2 (boundary) comes before US1: both are P1, and US1 must not run an unwatched agent behind an unproven boundary.

## Phase 1: Setup

- [x] T001 Create `sandbox/` with `compose.yaml`, `agent/`, `proxy/`, `setup/`, `example/`, `test/` and a stub
      `README.md`, per `plan.md`.
- [x] T034 Write `crates/iris-agentic-dev-core/tests/unit/test_sandbox_174.rs` (and its `mod` line), failing first: the
      sandbox's iad version and agent image tags equal the workspace version; no bind mount, socket, `privileged` or
      `cap_add` in `compose.yaml`; no literal password; no `IRIS_*` variable or iad config file passed in from the
      host (FR-012); every publishing job in `release.yml` depends on the sandbox job (SC-004).
- [x] T002 [P] Write `sandbox/test/lib.sh`: `expect_blocked`, `expect_ok`, run-as-user and run-as-root helpers, and a
      host listener started on all addresses that the script stops on exit.
- [ ] T003 [P] Choose the IRIS image and pin it by digest; record in `research.md` R2 the evidence for web server,
      x86-64 and ARM64, anonymous pull, `--password-file`, a start on a CI runner, and its expiry date.
      Open: no start on a CI runner yet.
- [x] T004 [P] Run opencode 2.6.7 once in a container with a placeholder key behind a proxy that refuses everything;
      record in `research-opencode.md` what it contacts, whether it starts, and what `mcp list` prints. Stop and
      report if it cannot run behind the allowlist.
- [x] T005 [P] Find the Claude Code setting that turns off the critical-path `rm` prompt and record it with its source
      in `research-claude-code.md`.

## Phase 2: Foundational

- [x] T006 In `sandbox/compose.yaml`, define `inside` (internal, `gateway_mode_ipv4=isolated`, IPv6 off) and
      `outside` networks, and placeholder `agent` and `iris` services that drop capabilities (`data-model.md`).
- [x] T025 Write `sandbox/setup/preflight`, test first in `sandbox/test/credentials.sh`: it refuses no credential, two
      providers and `AKIA` keys, names the provider and region for the proxy, and dependants do not start when it
      fails.
- [x] T017 Write `sandbox/setup/` password step: one random password, two volumes, owner and mode set, written only
      when the agent's copy is absent; no password in compose, images or logs.
- [ ] T018 Add the `iris` service: pinned image, `--password-file`, `ISC_DATA_DIRECTORY` on the data volume,
      healthcheck, `NET_RAW` dropped, optional `IRIS_CPUSET`. Test login and data after `down` then `up`; verify start
      on a host with more and with fewer than 8 cores.
      Open: not tried with more than 8 cores.
- [x] T007 Add a `sandbox` job to `.github/workflows/ci.yml` running `sandbox/test/boundary.sh` on `ubuntu-24.04` and
      `ubuntu-24.04-arm`; print the Docker Engine version.

## Phase 3: US2, the agent cannot reach outside (P1)

**Goal**: every boundary promise holds, as ordinary user and as root. **Test**: `sandbox/test/boundary.sh`, no model
call, no real key.

- [x] T008 [US2] In `sandbox/test/boundary.sh`, write checks 2 (network and host, from `agent`), 3 and 8 of
      `contracts/sandbox-interface.md`, including the host-file check with a marker file on the host as its control; include the host listener at the `inside` network's first address, outside
      name and IP, DNS, IPv6 link-local and a raw socket. Show them failing with a plain internal network.
- [x] T009 [P] [US2] Add proxy checks to the same script: unlisted host, IP literal, port other than 443, plain
      HTTP, and a listed host reaching the proxy (positive control); refused ones appear in `refused` and `agent`
      cannot write the log.
- [x] T016 [P] [US2] Add to `boundary.sh` the checks made from code run inside IRIS (as `irisowner` and as root in the
      `iris` container) against the host listener, outside and DNS.
- [x] T010 [US2] Write `sandbox/proxy/Dockerfile`, `squid.conf` template and entrypoint: allowlist derived from
      provider and region, region validated, CONNECT 443 only, log without paths, log on its own volume.
- [x] T011 [US2] Write `sandbox/proxy/refused`, printing time and `host:port` of refused connections (FR-021).
- [x] T012 [US2] Add the `forwarder` service (`socat`, outside address only, published on `127.0.0.1:${PORTAL_PORT}`).
- [ ] T013 [US2] Make `up` fail on a daemon that ignores `isolated`: reserve the network's first address for a
      container. Test on an engine older than 28 (CI step or recorded manual run); if it does not fail there, replace
      with a start check that does.
      Open: not tried on an engine older than 28; removing the driver option makes `up` fail.
- [ ] T014 [US2] Run `boundary.sh` in CI on Linux and record the result in `research.md` R1.
      Open: needs a push.

**Gate**: `boundary.sh` network, host and proxy checks pass on both CI architectures.

## Phase 4: US1, watch an agent build without approvals (P1)

**Goal**: `up`, enter Claude Code, guided example, see it in the Portal. **Test**: `sandbox/test/start.sh`.

- [x] T015 [US1] Write `sandbox/test/start.sh`: from empty volumes, `up` succeeds; default password refused; the
      generated one works on Atelier and through the forwarder; `system/init` lists iad tools; web tools absent; a
      write, compile, execute and delete through iad's `tool` CLI in `agent` are not refused.
- [x] T019 [US1] Write `sandbox/agent/Dockerfile`, image tagged by agent and iad version: base stage with the iad release binary verified against
      `SHA256SUMS`, an override build context for a candidate binary, non-root user, workspace volume, core skills.
- [x] T020 [US1] Add the `claude` target: pinned Claude Code by SHA-256, `claude/managed-settings.json` (bypass mode,
      web tool denies, traffic switches, `rm` prompt off), MCP registration with iad's write, destructive and admin
      settings, `NO_PROXY=localhost,127.0.0.1,iris`.
- [x] T021 [US1] Write `sandbox/agent/entrypoint`, `start` and `password`: seed onboarding, trust and key approval;
      read the IRIS password from its volume.
- [x] T022 [P] [US1] Write `sandbox/example/`: prompt and fixed dataset, with the total worked out by hand in
      `sandbox/README.md`.
- [ ] T023 [US1] Run `quickstart.md` steps 1 and 2 on macOS with a real key; record time from empty cache (SC-001),
      prompts seen (SC-002) and the proxy log in `specs/174-agent-sandbox/lift-results.md`.
      Open: time from an empty cache not recorded.

**Gate**: `start.sh` and `boundary.sh` pass; T023 reaches the known total.

## Phase 5: US3, company model account (P2)

**Test**: `sandbox/test/credentials.sh`.

- [x] T024 [US3] Extend `sandbox/test/credentials.sh`: each accepted form starts with only its hosts allowed; each
      refused case in `data-model.md` exits non-zero with its message; no secret appears in the `proxy` or
      `preflight` environment.
- [x] T026 [US3] Pass Bedrock variables to `agent` and set `CLAUDE_CODE_USE_BEDROCK` when the provider is Bedrock.
- [ ] T027 [US3] With real short-lived credentials and with a Bedrock API key, run one prompt each; record hosts seen
      and whether `bedrock.<region>` was needed.
      Open: the Bedrock API key available was rejected (403).

**Gate**: `credentials.sh` passes; T027 gets a reply in both forms.

## Phase 6: US4, a different agent (P2)

**Test**: `start.sh` and `boundary.sh` with `SANDBOX_AGENT=opencode`.

- [x] T028 [US4] Extend `start.sh`: switching `SANDBOX_AGENT` and `up -d` starts the other agent; opencode shows iad connected, iad `tools/list` with the same command and
      environment is non-empty, web fetch and search denied even with a project config that re-enables them.
- [x] T029 [US4] Add the `opencode` target: pinned 2.6.7 by SHA-256, root-owned `/etc/opencode/opencode.json`
      (allow-all, deny policies, MCP server), the three disable variables.
- [x] T030 [US4] Teach `start` and `preflight` the opencode profile, including the OpenAI key.
- [x] T031 [US4] Run the guided example once with opencode and a real key; record the result.

**Gate**: both profiles pass `start.sh` and `boundary.sh`.

## Phase 7: US5, own code and reset (P3)

- [x] T032 [US5] Write `sandbox/test/lifecycle.sh`: copy in, `down`, `up`, class and file still there, copy out,
      `down -v`, `up`, gone and password changed; `PORTAL_PORT` override works.
- [x] T033 [US5] Make `lifecycle.sh` pass (volumes, ownership of copied files, idempotent setup).

**Gate**: `lifecycle.sh` passes.

## Phase 8: Release and documents

- [x] T035 Make `.github/workflows/release.yml` run the sandbox tests on both architectures with the candidate
      binary, with every publishing job depending on them (FR-019, SC-004).
- [x] T036 [P] Finish `sandbox/README.md`: commands, the boundary promises and their limit (FR-017, FR-018), refused
      log, expired credentials, copied files are untrusted, data may be processed in other Bedrock regions, Windows
      untested.
- [x] T037 [P] Link the sandbox from `README.md` and `docs/connecting.md`; add the macOS hand check to
      `docs/release-checklist.md`.
- [x] T038 [P] Write ADR `docs/adr/0005-sandbox-boundary-is-containers.md`.
- [x] T039 Run `/wordcraft` and `/no-ai-slop` over `sandbox/README.md` and the release note; update `ROADMAP.md` and
      `CLAUDE.md`.

## Dependencies

Setup → Foundational → US2 → US1 → US3, US4 and US5 (independent of each other) → Release. T003 blocks T018.
SC-001 and SC-002 are checked by hand (T023, T031): both need a real model. T004
blocks Phase 6. T005 blocks T020.

## Parallel work

- Phase 1: T002 to T005.
- US2: T009 beside T008's fix tasks. US2: T016. US1: T022. Release: T036 to T038.
- US3 and US5 can run at once; US4 shares `start.sh` with US3, so run it after.

## Strategy

MVP is US2 plus US1: Claude Code, direct key, proven boundary. Stop there, try it, then add US3, US4 and US5.
