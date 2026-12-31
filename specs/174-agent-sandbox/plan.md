# Implementation Plan: Agent sandbox

**Branch**: `174-agent-sandbox` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

## Summary

A Compose project in `sandbox/`: IRIS and one coding agent with iad on an isolated internal network, a Squid proxy as
the only way out, and a forwarder that brings the Portal to `127.0.0.1`. No Rust product code changes. See
[research.md](research.md).

## Technical Context

**Language/Version**: Compose file, Dockerfiles, POSIX shell; one Rust unit test for the version pin

**Primary Dependencies**: Docker Engine ≥ 28, Compose v2; Squid, socat; Claude Code and opencode V2 (pinned binaries);
IRIS Community (image open, research R2)

**Storage**: named volumes only

**Testing**: a boundary test script run against the real running sandbox; Rust unit test

**Target Platform**: Linux x86-64 and ARM64 (CI), macOS (by hand), Windows untested

**Performance Goals**: first correct result within 15 minutes, downloads included

**Constraints**: no bind mounts, no Docker socket, no added privileges, no default password

## Constitution Check

| Principle                  | Status | Notes                                                             |
| -------------------------- | ------ | ----------------------------------------------------------------- |
| I. Zero-Install Binary     | PASS   | The binary is unchanged; the sandbox is optional                  |
| II. ObjectScript Sanity    | PASS   | The code run inside IRIS by tests is verified live by those tests |
| III. HTTP-First            | PASS   | iad reaches IRIS over Atelier only                                |
| IV. Test-First             | PASS   | Each boundary check is written and seen to fail before its fix    |
| V. Output Shape Parity     | N/A    | No tool                                                           |
| VI. Environment Guard      | PASS   | Gates opened only by the sandbox's own settings, on its own IRIS  |
| VII. Dependency Minimalism | PASS   | No new crate                                                      |
| VIII, X. Coverage          | N/A    | No product Rust or ObjectScript                                   |
| IX. Tool Lift              | N/A    | No new tool                                                       |
| XII. Hermetic tests        | PASS   | The test script sets every variable it depends on                 |

Re-checked after design: no change.

## Project Structure

```text
sandbox/
├── compose.yaml
├── README.md                 # commands, promises and their limit, guided example
├── agent/                    # Dockerfile (base + claude, opencode targets), entrypoint, start, password
│   ├── claude/               # managed settings, seeded answers, MCP registration
│   └── opencode/             # managed config
├── proxy/                    # Dockerfile, squid.conf template, refused
├── setup/                    # password generation, credential preflight
├── example/                  # prompt and dataset
└── test/                     # boundary.sh, negative compose overrides
crates/iris-agentic-dev-core/tests/unit/test_sandbox_174.rs
.github/workflows/            # sandbox job in ci.yml; release.yml gate before publishing
```

## Design decisions

- **One variable picks the agent**: `SANDBOX_AGENT` selects the image build target.
- **Image tags** carry the agent and the iad version (`iad-sandbox-agent:<agent>-<version>`), or `up -d` would reuse
  a stale image after `git pull` or an agent change.
- **Durable IRIS**: `ISC_DATA_DIRECTORY` on the data volume (research R2).
- **Engine too old**: a container holds the network's first address. If the daemon ignores `isolated`, that address
  is the host's and `up` fails. To be proven on an old engine or replaced by another start check.
- **Candidate build in CI**: the agent Dockerfile takes the iad binary from a named build context; the default stage
  downloads the pinned release and verifies `SHA256SUMS`.
- **Release gate**: `release.yml` runs `boundary.sh` on x86-64 and ARM64 with the candidate binary; publishing jobs
  depend on it.
- **Critical-path `rm` prompt**: switched off in the sandbox (FR-003, SC-002).
- **Non-proxy variables**: `NO_PROXY=localhost,127.0.0.1,iris`, or iad's calls to IRIS go to the proxy.

## Order of work

1. Networks, preflight, password step and IRIS.
2. Proxy, forwarder and the boundary script, proven on Linux CI: this is where the risk is.
3. Claude Code profile, then guided example (US1).
4. Bedrock forms (US3).
5. opencode profile (US4).
6. Persistence, copy, reset, docs (US5).
7. Release gate.

## Risks

- Linux host isolation rests on one Docker option; the CI listener test is the proof.
- Claude Code's seeded answers are undocumented and can break on a version bump.
- opencode V2 has not been run at all.
- IRIS Community image expiry breaks a released sandbox about a year on.
