# The coding agent with iad. `SANDBOX_AGENT` in compose picks the last stage.
ARG IAD_VERSION=1.8.2

# The released iad binary, checked against the release's checksums. CI replaces this stage with the
# build under test: `--build-context iadbin=<dir containing iris-agentic-dev>`.
FROM alpine:3.20 AS iadbin-download
ARG IAD_VERSION
ARG TARGETARCH
RUN set -eu; \
    case "$TARGETARCH" in amd64) a=x86_64 ;; arm64) a=aarch64 ;; *) echo "unsupported $TARGETARCH"; exit 1 ;; esac; \
    base="https://github.com/intersystems-community/iris-agentic-dev/releases/download/v$IAD_VERSION"; \
    cd /tmp; \
    wget -q "$base/iris-agentic-dev-linux-$a" "$base/SHA256SUMS"; \
    grep " iris-agentic-dev-linux-$a\$" SHA256SUMS | sha256sum -c -; \
    install -D -m 755 "iris-agentic-dev-linux-$a" /out/iris-agentic-dev

FROM scratch AS iadbin
COPY --from=iadbin-download /out/iris-agentic-dev /iris-agentic-dev

FROM debian:bookworm-slim AS base
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl git jq ripgrep python3 netcat-openbsd \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --uid 10001 --create-home --shell /bin/bash sandbox \
 && mkdir -p /workspace /etc/sandbox \
 && chown sandbox:sandbox /workspace
COPY --from=iadbin /iris-agentic-dev /usr/local/bin/iris-agentic-dev
COPY --chmod=755 bin/ /usr/local/bin/
COPY env.sh /etc/sandbox/env.sh
# The core skills from this copy of the repository, so they match the binary.
COPY --from=skills . /tmp/skills
RUN for d in /tmp/skills/*/; do \
      grep -q '^tier: core' "$d/SKILL.md" 2>/dev/null || continue; \
      mkdir -p /opt/sandbox/skills && cp -r "$d" "/opt/sandbox/skills/$(basename "$d")"; \
    done; \
    rm -rf /tmp/skills; test -n "$(ls /opt/sandbox/skills)"
# A new workspace volume starts with the guided example in it.
COPY --from=example --chown=sandbox:sandbox EXAMPLE.md /workspace/EXAMPLE.md
WORKDIR /workspace
CMD ["sleep", "infinity"]

FROM base AS claude
ARG CLAUDE_VERSION=2.1.358
ARG TARGETARCH
RUN set -eu; \
    case "$TARGETARCH" in \
      amd64) a=x64;   s=b4867406bbf4053e627d466a46dde08b509962e4f0cd240deefc08ed440617d5 ;; \
      arm64) a=arm64; s=8e28298e689f84b8fbe66f09ecf9acade601a50383a2bf4631bb33dd1c21c401 ;; \
    esac; \
    curl --retry 5 --retry-all-errors -fsSLo /usr/local/bin/claude "https://downloads.claude.ai/claude-code-releases/$CLAUDE_VERSION/linux-$a/claude"; \
    echo "$s  /usr/local/bin/claude" | sha256sum -c -; \
    chmod 755 /usr/local/bin/claude
COPY claude/managed-settings.json /etc/claude-code/managed-settings.json
RUN mkdir -p /home/sandbox/.claude \
 && cp -r /opt/sandbox/skills /home/sandbox/.claude/skills \
 && chown -R sandbox:sandbox /home/sandbox
# The second is an environment variable only; in a settings file it is ignored.
ENV SANDBOX_AGENT=claude CLAUDE_CODE_EVEN_MORE_DANGEROUSLY_SKIP_PERMISSIONS=1
USER sandbox
RUN claude mcp add --scope user iad -- /usr/local/bin/iad-mcp
# Run time only: set earlier, these would send the image build through a proxy that is not there.
ENV HTTPS_PROXY=http://proxy:3128 HTTP_PROXY=http://proxy:3128 \
    https_proxy=http://proxy:3128 http_proxy=http://proxy:3128 \
    NO_PROXY=localhost,127.0.0.1,iris no_proxy=localhost,127.0.0.1,iris \
    IAD_NO_KEYCHAIN=1

FROM base AS opencode
ARG OPENCODE_VERSION=2.6.7
ARG TARGETARCH
RUN set -eu; \
    case "$TARGETARCH" in \
      amd64) a=x64;   s=528ca8f31e1260ac12e3a1898227637fec5254fd0286f0b56dbe740b8ba87217 ;; \
      arm64) a=arm64; s=0dfa90d9c80b232d017b6d14432306e47ed491eb9e99efdf2a8c2b4e261ee184 ;; \
    esac; \
    curl --retry 5 --retry-all-errors -fsSLo /tmp/oc.tgz "https://github.com/anomalyco/opencode/releases/download/v$OPENCODE_VERSION/opencode-linux-$a.tar.gz"; \
    echo "$s  /tmp/oc.tgz" | sha256sum -c -; \
    tar -xzf /tmp/oc.tgz -C /usr/local/bin opencode; \
    rm /tmp/oc.tgz
COPY opencode/opencode.json /etc/opencode/opencode.json
RUN mkdir -p /home/sandbox/.config/opencode \
 && cp -r /opt/sandbox/skills /home/sandbox/.config/opencode/skills \
 && chown -R sandbox:sandbox /home/sandbox
ENV SANDBOX_AGENT=opencode OPENCODE_DISABLE_AUTOUPDATE=1 OPENCODE_DISABLE_MODELS_FETCH=1 OPENCODE_DISABLE_FREE_MODELS=1
USER sandbox
# Run time only: set earlier, these would send the image build through a proxy that is not there.
ENV HTTPS_PROXY=http://proxy:3128 HTTP_PROXY=http://proxy:3128 \
    https_proxy=http://proxy:3128 http_proxy=http://proxy:3128 \
    NO_PROXY=localhost,127.0.0.1,iris no_proxy=localhost,127.0.0.1,iris \
    IAD_NO_KEYCHAIN=1
