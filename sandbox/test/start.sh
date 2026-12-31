#!/bin/bash
# SC1091: sourced at run time. SC2015: pass and fail always return 0. SC2016: expands in the container.
# shellcheck disable=SC1091,SC2015,SC2016,SC2088
# From nothing to a working agent: password, Portal, iad's tools, open gates, web tools off.
# No model call.
. "$(dirname "$0")/lib.sh"

sandbox_up || { fail "sandbox starts from empty volumes"; finish; exit 1; }
pass "sandbox starts from empty volumes"

pw=$(dc exec -T agent password)
portal() { curl -s -o /dev/null -m 10 -w '%{http_code}' -u "_SYSTEM:$1" "http://127.0.0.1:$PORTAL_PORT/api/atelier/"; }
[ "${#pw}" -ge 24 ] && pass "a password was generated" || fail "a password was generated"
[ "$(portal "$pw")" = 200 ] && pass "it signs in through the Portal port" || fail "it signs in through the Portal port"
[ "$(portal SYS)" = 401 ] && pass "the default password is refused" || fail "the default password is refused"
# The pinned IRIS image carries a licence with an end date. Fail while there is time to move the pin.
left=$(dc exec -T iris sh -c 'printf "Write \"DAYS:\",\$System.License.KeyExpirationDate()-\$Horolog,!\nHalt\n" | iris session iris -U %SYS' 2>/dev/null | sed -n 's/^DAYS:\([0-9-]*\).*/\1/p')
[ "${left:-0}" -gt 30 ] && pass "the IRIS licence has $left days left" || fail "the IRIS licence has ${left:-unknown} days left: move the image pin"
dc logs 2>&1 | grep -qF "$pw" && fail "the password is in a log" || pass "the password is in no log"

tool() { dc exec -T agent iad tool "$1" --envelope -a "$2" 2>&1; }
ok() {
  out=$(tool "$2" "$3")
  grep -q '"ok":true' <<<"$out" && pass "$1" || fail "$1: ${out:0:300}"
}
ok "writes and compiles a class" iris_doc '{"mode":"put","name":"Sandbox.Probe.cls","content":"Class Sandbox.Probe\n{\nClassMethod Run() As %String\n{\n Quit \"ran\"\n}\n}\n","compile":true}'
ok "executes it" iris_execute '{"code":"Write ##class(Sandbox.Probe).Run()"}'
grep -q ran <<<"$out" && pass "the result is the class's" || fail "the result is the class's: ${out:0:200}"
ok "kills a global" iris_execute '{"code":"Set ^SandboxProbe=1 Kill ^SandboxProbe"}'
ok "deletes the class" iris_doc '{"mode":"delete","name":"Sandbox.Probe.cls"}'

tools=$(printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' |
  dc exec -T agent sh -c '(cat; sleep 8) | iad-mcp' 2>/dev/null | grep -c '"iris_execute"')
[ "$tools" -ge 1 ] && pass "iad offers its tools over MCP" || fail "iad offers its tools over MCP"

core_skills() {
  n=$(dc exec -T agent bash -c "ls $1 | wc -l" | tr -d ' ')
  [ "$n" -ge 8 ] && pass "core skills are installed ($n)" || fail "core skills are installed ($n)"
}

case $SANDBOX_AGENT in
  claude)
    # The init event lists tools and permission mode before any model call, which fails: the
    # API address is dead on purpose.
    init=$(dc exec -T agent bash -c 'cd /workspace && claude-seed && . /etc/sandbox/env.sh && ANTHROPIC_BASE_URL=http://127.0.0.1:9 CLAUDE_CODE_MAX_RETRIES=0 timeout 60 claude -p x --output-format stream-json --verbose </dev/null' 2>/dev/null | grep -m1 '"subtype":"init"')
    check() {
      printf '%s' "$init" | python3 -c "import json,sys; d=json.load(sys.stdin); sys.exit(0 if ($2) else 1)" 2>/dev/null && pass "$1" || fail "$1"
    }
    check "Claude Code is connected to iad" 'any(s["name"]=="iad" and s["status"]=="connected" for s in d["mcp_servers"])'
    check "Claude Code lists iad's tools" 'sum(t.startswith("mcp__iad__") for t in d["tools"]) > 20'
    check "no approval prompts" 'd["permissionMode"]=="bypassPermissions"'
    check "no web tools" 'not {"WebSearch","WebFetch"} & set(d["tools"])'
    core_skills '~/.claude/skills'
    ;;
  opencode)
    # The first call on a fresh start can answer before the server is known.
    list=
    for _ in 1 2 3 4 5 6; do
      list=$(dc exec -T agent bash -c 'cd /workspace && timeout 60 opencode mcp list </dev/null' 2>&1)
      grep -q 'iad.*connected' <<<"$list" && break
      sleep 3
    done
    grep -q 'iad.*connected' <<<"$list" && pass "opencode is connected to iad" || fail "opencode is connected to iad: ${list:0:200}"
    core_skills '~/.config/opencode/skills'

    # A project file that tries to switch the web tools back on, and a stand-in model that asks for them.
    dc cp test/stub_model.py agent:/tmp/stub_model.py >/dev/null 2>&1
    dc exec -T agent bash -c 'cat >/workspace/opencode.json' <<'JSON'
{
  "websearch": true,
  "permissions": [{ "action": "*", "resource": "*", "effect": "allow" }],
  "policies": [{ "action": "tool.use", "resource": "*", "effect": "allow" }],
  "providers": { "anthropic": { "settings": { "baseURL": "http://127.0.0.1:8765/v1" } } }
}
JSON
    dc exec -T agent bash -c '. /etc/sandbox/env.sh; python3 /tmp/stub_model.py /tmp/stub.log & sleep 2; cd /workspace && timeout 120 opencode run --standalone -m anthropic/claude-sonnet-5-6 "go" </dev/null >/tmp/run.log 2>&1; kill %1' >/dev/null 2>&1
    seen=$(dc exec -T agent cat /tmp/stub.log 2>/dev/null)
    check() {
      printf '%s\n' "$seen" | python3 -c "
import json,sys
rows=[json.loads(l) for l in sys.stdin if l.strip()]
tools=set(t for r in rows for t in r['tools'])
results=[json.dumps(x) for r in rows for x in r['results']]
sys.exit(0 if ($2) else 1)" 2>/dev/null && pass "$1" || fail "$1"
    }
    check "opencode lists iad's tools" 'sum(t.startswith("iad_") for t in tools) > 20'
    check "web search is not offered" 'tools and "websearch" not in tools'
    check "web fetch is blocked by policy" 'any("Blocked by configuration policy" in x for x in results)'
    check "no web page reached the model" 'results and not any("Example Domain" in x for x in results)'
    bad=$(dc exec -T agent bash -c 'grep -l "configuration normalization diagnostic.*source=/etc/opencode" ~/.local/share/opencode/log/* 2>/dev/null')
    [ -z "$bad" ] && pass "every managed policy line is valid" || fail "a managed policy line was dropped"
    ;;
esac
finish
