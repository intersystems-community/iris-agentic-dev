# 0005: The agent sandbox's boundary is containers and networks

Date: 2026-12-26. Status: accepted.

## Context

The sandbox lets a coding agent work without approval prompts. iad's gates cover only calls made through iad, and an
agent also has a shell, files and a network. Each agent has its own permission and network settings, which differ
between vendors and change between versions.

## Decision

Every promise about what the agent cannot do is enforced by Docker: no host mounts, an internal network with no host
address (`gateway_mode_ipv4=isolated`), one proxy with a fixed host list as the only way out, and dropped
capabilities. Agent settings only turn prompts off and web tools off; no promise depends on them. Each promise has a
test that tries it as root and needs no model call.

Inside the boundary everything is open: iad's write, destructive and admin tools are on, and the agent runs without
approvals.

## Consequences

- Another agent is a new build stage, not a new security review.
- Docker Engine 28 is required.
- The model credential is inside the boundary, so the agent can use and leak it to the provider. The README says so.
- Container and kernel escapes are out of scope. A virtual machine per session would cover them and was rejected for
  setup cost.
