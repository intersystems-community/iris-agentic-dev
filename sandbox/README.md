# Agent sandbox

Watch a coding agent build on IRIS without asking you to approve each step. `docker compose up -d` starts a
disposable IRIS, one agent (Claude Code or opencode) and iad. The agent cannot see your files, and the only place on
the network it can reach is your model provider.

Use it to try iad and to let an agent experiment. It is not a way to work against a development or shared server.

## What you need

- Docker Engine 28 or later, with Compose. Check with `docker version`.
- One model credential (see [Credentials](#credentials)).
- A copy of this repository at a release tag. The sandbox downloads the iad release that matches it and checks it
  against the release's checksums.

## Start

```bash
cd sandbox
export ANTHROPIC_API_KEY=...          # or another credential, below
docker compose up -d
docker compose exec agent start
```

The first `up` downloads IRIS and builds the agent image, so it takes much longer than later ones.

At the agent's prompt, paste:

> Read EXAMPLE.md and build what it asks for.

The agent writes a class `Demo.Sale`, loads six rows and runs a test. `Demo.Sale.Total("East")` must return
**135.20**, which is 3 × 19.50 + 10 × 2.75 + 4 × 12.30.

To look at what it built, open <http://127.0.0.1:52773/csp/sys/UtilHome.csp> and sign in as `_SYSTEM`. The password
was generated at first start:

```bash
docker compose exec agent password
```

## Credentials

Set exactly one of these in the shell where you run `docker compose up`.

| Credential              | Variables                                                                       | Agents   |
| ----------------------- | ------------------------------------------------------------------------------- | -------- |
| Anthropic API key       | `ANTHROPIC_API_KEY`                                                             | both     |
| OpenAI API key          | `OPENAI_API_KEY`                                                                | opencode |
| Bedrock API key         | `AWS_BEARER_TOKEN_BEDROCK`, `AWS_REGION`                                        | both     |
| AWS session credentials | `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN`, `AWS_REGION` | both     |

For session credentials from an AWS profile:

```bash
eval "$(aws configure export-credentials --profile <name> --format env)"
export AWS_REGION=us-east-1
```

The sandbox refuses long-lived AWS access keys (`AKIA…`), no credential, and credentials for two providers.
`docker compose logs setup` says which. If your shell already has `ANTHROPIC_API_KEY` or `OPENAI_API_KEY` set and you
want Bedrock, unset it first.

Make a key for the sandbox alone, with a spending limit. For Bedrock, make a short-term API key: the sandbox cannot
tell a short-term key from a long-term one.

Session credentials expire. When the agent reports an authentication error, export new ones and run
`docker compose up -d` again. Your work stays.

With Bedrock, a model name that starts with `us.`, `eu.` or `global.` lets AWS process your data in other regions.

## What the agent cannot do

`test/boundary.sh` tries to break these from inside the sandbox, as an ordinary user and as root, from the agent and
from code running in IRIS.

- Read or write your files. No host folder is mounted.
- Control Docker. No container has the Docker socket, extra privileges or added capabilities.
- Reach the internet, your machine or your network, except the model provider's hosts on port 443. This includes
  name lookups for outside hosts.
- Reach another IRIS. The sandbox holds no credential for one.
- Change the list of allowed hosts, or the record of refused connections.

Claude Code's and opencode's own web search and web fetch are off.

### The limit

The agent holds your model credential. It can send anything it can read to the model provider, and it can call the
provider directly, including any server-side tools the provider offers that reach the web. Don't put anything in the
sandbox that must not go to your provider.

These promises rest on Docker's containers and networks. A container or kernel escape is outside them.

To see what was refused:

```bash
docker compose exec proxy refused
```

The list shows what reached the proxy: time, host and port. Attempts to connect directly, without the proxy, fail
and are not listed.

## Your own code

The agent has no network, so it cannot clone or install anything. Copy files in and out:

```bash
docker compose cp -a ./my-code agent:/workspace/my-code    # -a lets the agent edit them
docker compose cp agent:/workspace/my-code ./from-sandbox
```

Treat what you copy out as untrusted: an agent wrote it. Read it before you run it.

## Stop and reset

```bash
docker compose down       # stops; files and IRIS data stay
docker compose down -v    # removes everything, including the password
```

## Settings

| Variable        | Default            | What it does                                                              |
| --------------- | ------------------ | ------------------------------------------------------------------------- |
| `SANDBOX_AGENT` | `claude`           | `claude` or `opencode`. After changing it: `docker compose up -d --build` |
| `SANDBOX_MODEL` | the agent's choice | Model ID, in the agent's own form                                         |
| `PORTAL_PORT`   | `52773`            | Port for the Management Portal, on `127.0.0.1` only                       |
| `IRIS_CPUSET`   | all cores          | For example `0-7`, if IRIS stops with a core-limit license error          |
| `SANDBOX_NET`   | `172.30.174`       | First three parts of the inside network, if it clashes with yours         |

With opencode, the sandbox picks a model if you don't: `claude-sonnet-5-6` with an Anthropic key, `gpt-6.3-astra`
with an OpenAI key, `claude-sonnet-5-5` with Bedrock.

## Good to know

- `docker compose config` and `docker inspect` show the credential you set. Don't paste their output anywhere.
- IRIS Community edition licenses expire. The one in the pinned image ends on 27 March 2027; after that, use a newer
  release of this repository.
- Tested automatically on Linux (x86-64 and ARM64) and by hand on macOS. Windows is untested.
