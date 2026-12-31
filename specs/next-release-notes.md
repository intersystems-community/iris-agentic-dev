# Next release notes (staging)

Baseline: v1.8.2, whose notes are final in `docs/release-notes/v1.8.2.md`. What follows is
staged for the release after it.

I add an entry here as each user-facing change lands, so release notes are not
reconstructed from `git log` at tag time. At release time this drains into
`docs/release-notes/vX.Y.Z.md`, which is what `docs/release-checklist.md` step 3 gates on
and what becomes the GitHub release body via `gh release edit <tag> --notes`. The VS Code
extension's `CHANGELOG.md` is built from those files (#136).

Rules for anything written here:

- Keep the three sections below, in this order, and end the drained file with a
  `vX.Y.Z...vA.B.C` compare link.
- Internal-only work (refactors, test infrastructure, CI) stays out unless a caller can
  observe the difference.
- Name the tool, flag, or file and give the number. "Improved performance" is not an entry;
  "suite went from 254 s to 61 s" is.
- Run `/no-ai-slop` detect on the drained file and fix every finding before publishing.
- First person singular. This is a one-person project.

## What's new

- An agent sandbox in `sandbox/`. `docker compose up -d` starts a disposable IRIS, Claude Code or opencode, and iad,
  and the agent works without asking for approval. It cannot read your files, and the only hosts it can reach are
  your model provider's. It needs Docker Engine 28 and one credential: an Anthropic or OpenAI key, a Bedrock API key
  or AWS session credentials. [sandbox/README.md](../sandbox/README.md) lists what it blocks and what it does not.

## Notable fixes

Nothing staged.

## Breaking changes

Nothing staged.
