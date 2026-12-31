# Data model: agent sandbox

## Services

| Service     | Networks        | Volumes                    | Lives     |
| ----------- | --------------- | -------------------------- | --------- |
| `setup`     | none            | conf, passwords, data (rw) | runs once |
| `iris`      | inside          | IRIS data, IRIS password   | long      |
| `agent`     | inside          | workspace, agent password  | long      |
| `proxy`     | inside, outside | proxy log                  | long      |
| `forwarder` | inside, outside | none                       | long      |

No service has a host bind mount, the Docker socket, `privileged` or an added capability. `agent`, `proxy` and
`forwarder` drop all capabilities they can; `iris` drops at least `NET_RAW`.

## Networks

- `inside`: `internal`, gateway mode `isolated`, IPv6 off, a fixed address per service (`iris` `.1`, so a daemon
  that ignores `isolated` cannot give the host that address and `up` fails).
- `outside`: ordinary bridge. Only `proxy` and `forwarder` join it.

## Model credential

Exactly one of:

| Form                | Set by the user                                      | Provider  | Agents   |
| ------------------- | ---------------------------------------------------- | --------- | -------- |
| Anthropic key       | `ANTHROPIC_API_KEY`                                  | anthropic | both     |
| OpenAI key          | `OPENAI_API_KEY`                                     | openai    | opencode |
| Bedrock API key     | `AWS_BEARER_TOKEN_BEDROCK`, `AWS_REGION`             | bedrock   | both     |
| Session credentials | `AWS_ACCESS_KEY_ID` (`ASIA…`), secret, token, region | bedrock   | both     |

Refused: none; two providers; both Bedrock forms; `AKIA` or missing session token; OpenAI with Claude Code; missing or
malformed region. The region must match `^[a-z]{2}(-[a-z]+)+-[0-9]$` before it enters the allowlist.

Only `agent` receives secret values. `setup` receives presence flags, the region and the access key ID. `proxy` reads
the provider name and region from `setup`, and is recreated when they change.

## Allowlist (derived, not editable)

| Provider  | Hosts, port 443                                                            |
| --------- | -------------------------------------------------------------------------- |
| anthropic | `api.anthropic.com`                                                        |
| openai    | `api.openai.com`                                                           |
| bedrock   | `bedrock-runtime.<region>.amazonaws.com`, `bedrock.<region>.amazonaws.com` |

## Refusal log entry

Time, destination host and port. No path, header or body.

## State

`up` → `setup` checks the credential → password written only if the agent's copy is absent → IRIS healthy → agent ready. IRIS keeps its
data in durable storage (`ISC_DATA_DIRECTORY`) on the IRIS data volume. `down` keeps volumes. `down -v` removes them,
so the next `up` makes a new password.
