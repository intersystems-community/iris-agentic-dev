#!/bin/bash
# SC1091: sourced at run time. SC2015: pass and fail always return 0. SC2016: expands in the container.
# shellcheck disable=SC1091,SC2015,SC2016
# Work survives stop and start; reset removes it all. No model call.
. "$(dirname "$0")/lib.sh"
tmp=$(mktemp -d)
echo "from the host" >"${tmp:?}/in.txt"

sandbox_up || { fail "sandbox starts"; finish; exit 1; }
expect_ok "the guided example is in the workspace" as agent - 'grep -q Demo.Sale /workspace/EXAMPLE.md'
pw1=$(dc exec -T agent password)
chmod 600 "$tmp/in.txt"
mkdir "${tmp:?}/code" && echo x >"${tmp:?}/code/f.txt"
# -a gives the files to the agent's user; without it they keep the host's and the agent cannot edit them.
expect_ok "copies a file in" dc cp -a "$tmp/in.txt" agent:/workspace/in.txt
expect_ok "copies a folder in" dc cp -a "$tmp/code" agent:/workspace/code
expect_ok "the agent can add to the folder" as agent - 'echo y >>/workspace/code/f.txt && touch /workspace/code/new.txt'
expect_ok "the agent can change it" as agent - 'echo changed >>/workspace/in.txt'
expect_ok "writes a global" dc exec -T agent iad tool iris_execute -a '{"code":"Set ^SandboxKept=\"kept\""}'
kept() { dc exec -T agent iad tool iris_execute -a '{"code":"Write $Get(^SandboxKept,\"lost\")"}' 2>&1; }

dc down >/dev/null 2>&1
dc up -d --wait >/dev/null 2>&1 && pass "starts again" || fail "starts again"
[ "$(dc exec -T agent password)" = "$pw1" ] && pass "same password" || fail "same password"
expect_ok "the file is still there" as agent - 'grep -q changed /workspace/in.txt'
kept | grep -q kept && pass "IRIS data is still there" || fail "IRIS data is still there"
expect_ok "copies a file out" dc cp agent:/workspace/in.txt "$tmp/out.txt"
expect_ok "with the agent's change" grep -q changed "$tmp/out.txt"

# Another agent, same work: the image is chosen by name, so `up` cannot reuse the wrong one.
SANDBOX_AGENT=opencode dc up -d --build --wait >/dev/null 2>&1 && pass "switches to opencode" || fail "switches to opencode"
expect_ok "opencode is the agent now" as agent - 'command -v opencode && ! command -v claude && grep -q changed /workspace/in.txt'
dc up -d --wait >/dev/null 2>&1
expect_ok "and back to Claude Code" as agent - 'command -v claude && ! command -v opencode'

dc down -v >/dev/null 2>&1
dc up -d --wait >/dev/null 2>&1 && pass "starts after reset" || fail "starts after reset"
[ "$(dc exec -T agent password)" != "$pw1" ] && pass "new password after reset" || fail "new password after reset"
expect_blocked "the file is gone" as agent - 'test -e /workspace/in.txt'
kept | grep -q lost && pass "IRIS data is gone" || fail "IRIS data is gone"

c=$(curl -s -o /dev/null -m 10 -w '%{http_code}' "http://127.0.0.1:$PORTAL_PORT/api/atelier/")
[ "$c" = 401 ] && pass "PORTAL_PORT chooses the port ($PORTAL_PORT)" || fail "PORTAL_PORT chooses the port: $c"
finish
