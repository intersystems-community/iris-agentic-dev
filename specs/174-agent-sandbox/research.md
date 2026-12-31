# Research: agent sandbox

Date: 2026-12-25. Detail and sources: `research-claude-code.md`, `research-opencode.md`. "Measured" means run that
day on OrbStack, Docker Engine 29.8.2, arm64. Linux behaviour is still to be proven in CI.

## R1. Internal network and the host

- **Measured**: on an `internal: true` network there is no default route, outside names get SERVFAIL, and a published
  port does nothing.
- **Measured**: with a plain internal network, a service in the Linux host's network namespace was reachable at the
  network's gateway address. With `com.docker.network.bridge.gateway_mode_ipv4=isolated` the host has no IPv4 address
  on the bridge.
- The bridge keeps an IPv6 link-local address. Containers get no IPv6 address (measured), and raw sockets must be
  dropped so root cannot craft frames to it.
- Docker's documentation states the gateway exposure and the `isolated` mode. The mode arrived in Engine 28.0.
- **Decision**: isolated internal network, IPv6 off, Engine 28 or later, `NET_RAW` dropped everywhere agent code can
  run.
- **Rejected**: plain `internal: true` (exposes host services on Linux); a firewall inside the agent container (root
  there could remove it).

## R2. IRIS

- **Measured** (IRIS Community 2026.1 image): `--password-file` sets the password, the default password is then
  refused, the Atelier API answers, IRIS runs as `irisowner` with no effective capabilities and no `sudo`, and starts
  with `NET_RAW` dropped.
- **Measured**: IRIS consumes the password file (leaves `.done`), and the image reports no health status.
- **Decision**: a one-shot setup step writes two copies of one random password, one for IRIS and one for the agent,
  into separate volumes. The sandbox defines its own healthcheck.
- **Measured**: with `ISC_DATA_DIRECTORY` on a named volume, data and password survive removing and recreating the
  container, and a second start succeeds although the password file is gone.
- **Decision**: durable storage on the data volume. The setup step writes a password only when the agent's copy does
  not exist, and never rewrites IRIS's file afterwards.
- **Decision**: `containers.intersystems.com/intersystems/iris-community` 2026.1, pinned by digest
  `sha256:acc863ad1262b80793ead13f29b2ce2cc6ba926062f989c96a9c220bc3932bd0`.
- **Measured**: anonymous pull token and a manifest with `linux/amd64` and `linux/arm64`; web server answers Atelier;
  ARM64 starts under OrbStack. x86-64 and CI runners: not yet run, the `sandbox` CI job does that.
- **Measured**: its Community license ends 2027-03-27 (`$System.License.KeyExpirationDate()`). `start.sh` fails from
  30 days before, and the release checklist says to move the pin.
- **CPU limit**: optional `IRIS_CPUSET`, empty by default. An empty value works on an 8-core engine. A host with more
  than 8 cores: not yet run.

## Results

- **Engine without `isolated`**: not tested on a real engine older than 28. With the driver option removed, `up` fails
  with "Address already in use", because Docker then gives the host `.1`, which `iris` holds.
- **Addresses are fixed** (iris `.1`, proxy `.2`, forwarder `.3`, agent `.4`). An `ip_range` or gateway in IPAM moved
  the host's address elsewhere and hid the exposure.
- **The checks can fail**: against a plain internal network `boundary.sh` fails 9 checks.
- **macOS, ARM64**: `boundary.sh` 89 of 89, `start.sh` both agents, `credentials.sh` and `lifecycle.sh` pass.
- **Linux**: waits for the CI job.

## R3. Proxy and forwarder

- **Decision**: Squid for the proxy (name allowlist, CONNECT to port 443 only, IP literals refused, log format
  without paths). `socat` for the forwarder, listening on the outside network only.
- **Rejected**: tinyproxy (weaker allowlist and logging); one container for both jobs (mixes the way out with the way
  in).

## R4. Claude Code

- Pin a binary, verified by SHA-256 (2.1.358 measured).
- Hosts: `api.anthropic.com`, or `bedrock.<region>` and `bedrock-runtime.<region>.amazonaws.com`.
- Needs `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`, `CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL=1`,
  `DISABLE_UPDATES=1`, seeded onboarding and trust answers. The onboarding keys are undocumented.
- Web tools denied in `/etc/claude-code/managed-settings.json` (deny holds in bypass mode).
- Bypass mode refuses root; `rm` on critical paths still prompts unless switched off.
- MCP tool names appear in the `system/init` event with no model call (measured: 82 iad tools).

## R5. opencode

- V2 only (`anomalyco/opencode`, 2.6.7). The local fork is V1 and its keys differ.
- `OPENCODE_DISABLE_MODELS_FETCH=1`, `OPENCODE_DISABLE_AUTOUPDATE=1`, `OPENCODE_DISABLE_FREE_MODELS=1`.
- Managed config `/etc/opencode/opencode.json`; use `policies` for denies. An invalid policy line is only logged, so
  the test must prove the deny.
- `opencode mcp list` shows connection state, not tool names.
- Nothing about opencode has been run yet.

## R6. Bedrock credentials

- Both agents take `AWS_BEARER_TOKEN_BEDROCK` or `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN`.
- Long-term access key IDs start `AKIA`, short-lived ones `ASIA`.
- A Bedrock API key can also be long-term, and no documented way tells the two apart. **Decided** (FR-015): accept any Bedrock API key, since it reaches Bedrock only, and tell users
  to make a short-term one.
