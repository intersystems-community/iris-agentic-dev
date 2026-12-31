# Agent sandbox: design

Status: draft, not approved. Roadmap item: January 2027, "A container setup to copy".

## Intent

A developer new to iad wants to watch an agent build something on IRIS without approving each step. The setup must
make that safe because everything inside it is disposable and nothing outside it can be harmed. The containers and the
network are the boundary. iad's gates are opened inside it, so they do not stop the agent partway.

## Goals

- One `docker compose up` gives a working IRIS, an agent (Claude Code) and iad, with no host install beyond Docker.
- The agent may break, wipe or rewrite the sandbox's IRIS and its own workspace. iad allows writes and destructive
  operations there without asking.
- The user can open the sandbox's Management Portal from their own machine to see what the agent built.
- The agent cannot read or write host files.
- The agent's own processes cannot reach the network except the model provider.
- The sandbox holds no credential for any other IRIS.
- Claude Code's web search and web fetch tools are off, in managed settings the agent cannot edit.
- CI proves each "cannot" statement, and that the web tools are off, by trying it and requiring failure.

## Non-goals

- Connecting to a real or shared IRIS server. The sandbox does not support it, and the docs say so.
- Hiding the model credential from the agent's reach over the network to its own provider. The agent can send
  anything it has to the model provider.
- Protecting against a container or kernel escape.
- Stopping the agent from calling the model provider's API itself and asking for server-side web tools. The proxy
  forwards encrypted traffic to the provider and does not inspect it, and the agent holds the key.
- VS Code or other clients connecting from the host. The Portal is the one supported use of the forwarded port.
- Template repositories and the benchmark (separate January items).

## Anti-goals

- Docs that say the agent cannot reach the internet, without the limit about the provider's API.
- A setup that works only after the user loosens the network or mounts a host folder.
- Docs that call this a safe way to work against a development server.

## Constraints

- No Docker socket in any container. iad reaches IRIS over the Atelier web API only, so the IRIS image must have a
  web server (Community 2026.2 does).
- No host bind mount. Work lives in a named Docker volume; the user copies out what they want.
- The agent needs no published port. An internal network cannot publish one, so a small forwarder carries the IRIS web
  port to the host and binds `127.0.0.1` only. It forwards inbound connections and gives nothing inside a way out. The
  same port serves the Atelier API, behind the same password.
- No password committed to the repository and no default password left working.
- IRIS Community limits apply (`cpuset` of at most 8 cores on large hosts).

## Approaches

| Approach                        | Trade-off                                                                                 | Verdict |
| ------------------------------- | ----------------------------------------------------------------------------------------- | ------- |
| A. Compose with an egress proxy | Plain compose, testable in CI. A third container and an allowlist to maintain             | Chosen  |
| B. Firewall in agent container  | One container fewer, but it needs added network privileges and fails if the agent is root | No      |
| C. Docker sandbox VMs           | Stronger isolation, tied to particular Docker tooling, not the compose file promised      | No      |

## Parts

```text
 [agent: Claude Code + iad] ──┐
                              ├── internal network, no internet
 [IRIS Community]  ───────────┘
        agent ──> [proxy] ──> model API only
 host browser (127.0.0.1) ──> [forwarder] ──> IRIS web port
```

- `iris`: Community image, on the internal network only.
- `agent`: Claude Code and the released iad binary, non-root, on the internal network only, workspace volume
  mounted.
- `proxy`: on the internal and an external network. It forwards HTTPS to an allowlist of model-provider hosts and
  refuses everything else. It is the only way out.
- `forwarder`: on both networks, one direction only: host to the IRIS web port.

## Calls made while writing (check these)

- iad is opened through the operator file built into the agent image. The agent can edit it; the gates are not the
  boundary here.
- The user reads the generated password with a documented `docker compose` command to sign in to the Portal.
- Claude Code is the only agent shipped. Others can be added later.
- The model credential comes from the user's environment at `up` time. `ANTHROPIC_API_KEY` is the first supported
  form.
- The IRIS password is generated at first start and shared with the agent container through a volume.
- The files live in `sandbox/` at the repository root, and a release publishes no new image at first: compose builds
  the agent image locally from the release binary, verified against `SHA256SUMS`.

## Left to the builder

Proxy software, image bases, how the password is generated and passed, healthchecks and start order, and the CI job.
