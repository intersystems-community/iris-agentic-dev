# Contract: what the user and CI can rely on

All commands run in `sandbox/`.

| Command                                                  | Result                                                 |
| -------------------------------------------------------- | ------------------------------------------------------ |
| `docker compose up -d`                                   | Sandbox running, or a non-zero exit naming the problem |
| `docker compose exec agent start`                        | The chosen agent, interactive, no approval prompts     |
| `docker compose exec agent password`                     | The IRIS password, for the Portal                      |
| `docker compose exec proxy refused`                      | One line per refused connection: time, `host:port`     |
| `docker compose cp -a <src> agent:/workspace/…` and back | Files move; `-a` lets the agent edit them              |
| `docker compose down`                                    | Stops; work kept                                       |
| `docker compose down -v`                                 | Full reset                                             |

## Settings the user may give

| Variable        | Default               | Meaning                   |
| --------------- | --------------------- | ------------------------- |
| `SANDBOX_AGENT` | `claude`              | `claude` or `opencode`    |
| `PORTAL_PORT`   | `52773`               | Host port, on `127.0.0.1` |
| `SANDBOX_MODEL` | by agent and provider | Model ID                  |
| `IRIS_CPUSET`   | empty                 | CPUs for IRIS             |
| `SANDBOX_NET`   | `172.30.174`          | Inside network prefix     |
| credentials     | none                  | See `data-model.md`       |

## Checks a release runs (no model call, no real key)

1. `up` with a placeholder key succeeds; every refused credential form fails with its message.
2. As the ordinary user and as root, from `agent` and from code run inside IRIS: host service at every address the
   container can name, outside IP, outside name, DNS, proxy to a non-listed host, proxy to an IP literal, proxy to
   another port, raw socket, host file: all fail. A listener is started on the CI host so "fail" means blocked, not
   absent. Each negative check has a positive control.
3. The forwarder gives nothing inside a way out; the Portal port listens on `127.0.0.1` only.
4. The refused attempts appear in `refused`; `agent` cannot change that log.
5. The default IRIS password is refused.
6. Claude Code: `system/init` lists iad tools. opencode: `mcp list` shows iad connected, and iad's `tools/list` with
   the same command and environment is non-empty.
7. Web tools: absent or denied for both agents, including after a project config tries to re-enable them.
8. Static: no bind mount, socket, privilege or added capability in the resolved compose file; pinned iad version
   equals the workspace version.
