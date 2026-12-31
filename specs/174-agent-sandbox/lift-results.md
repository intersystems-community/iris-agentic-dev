# Guided example with real models

Run on macOS (OrbStack, ARM64, Docker 29.8.2) on 2026-12-26. Expected `Total("East")`: 135.20, worked out by hand.

| Agent       | Credential              | Model                             | Result                                   | Hosts in the proxy log |
| ----------- | ----------------------- | --------------------------------- | ---------------------------------------- | ---------------------- |
| Claude Code | AWS session credentials | Claude Code's default (Opus 5.6)  | 135.2, checked in IRIS with iad; ~29 s   | Bedrock only           |
| opencode    | AWS session credentials | `us.anthropic.claude-sonnet-5-5`  | 135.2, checked in IRIS                   | `bedrock-runtime` only |
| opencode    | OpenAI key              | first run used opencode's default | provider only; default model then pinned | `api.openai.com` only  |
| either      | Bedrock API key         |                                   | key rejected with 403 by AWS             | Bedrock only           |
| either      | Anthropic key           |                                   | not run: no key available                |                        |

No approval prompt appeared in any run.

Not measured: time from an empty image cache (SC-001).

Unverified: a successful reply with a Bedrock API key, and any run with a direct Anthropic key.
