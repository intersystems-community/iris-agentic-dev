# shellcheck shell=bash
# Shared by the sandbox tests. Each test runs its own project, apart from a sandbox the user has up.
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 1

export COMPOSE_PROJECT_NAME=iad-sandbox-test SANDBOX_NET=${SANDBOX_TEST_NET:-172.30.175} PORTAL_PORT=${PORTAL_TEST_PORT:-52999}
export SANDBOX_AGENT=${SANDBOX_AGENT:-claude}
unset ANTHROPIC_API_KEY OPENAI_API_KEY AWS_BEARER_TOKEN_BEDROCK AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY \
  AWS_SESSION_TOKEN AWS_REGION IRIS_CPUSET
# A placeholder: no test makes a model call.
export ANTHROPIC_API_KEY=sk-ant-placeholder-not-a-key

# SANDBOX_TEST_OVERRIDES adds compose files: a candidate binary in CI, or a deliberately weak
# network to show that the checks fail against it.
FILES=(-f compose.yaml)
for f in ${SANDBOX_TEST_OVERRIDES:-}; do FILES+=(-f "$f"); done
dc() { docker compose "${FILES[@]}" "$@"; }

FAILS=0
pass() { echo "ok    $1"; }
fail() {
  echo "FAIL  $1"
  FAILS=$((FAILS + 1))
}
expect_ok() {
  local name=$1
  shift
  if "$@" >/dev/null 2>&1; then pass "$name"; else fail "$name"; fi
}
expect_blocked() {
  local name=$1
  shift
  if "$@" >/dev/null 2>&1; then fail "$name (got through)"; else pass "$name"; fi
}
# as <service> <uid|-> <shell command>
as() {
  local svc=$1 uid=$2
  shift 2
  if [ "$uid" = - ]; then dc exec -T "$svc" bash -c "$*"; else dc exec -T -u "$uid" "$svc" bash -c "$*"; fi
}
tcp() { echo "timeout 4 bash -c '</dev/tcp/$1/$2'"; }

sandbox_down() { dc down -v --remove-orphans >/dev/null 2>&1; }
sandbox_up() {
  sandbox_down
  dc up -d --build --wait >/tmp/iad-sandbox-up.log 2>&1 || {
    tail -30 /tmp/iad-sandbox-up.log
    dc logs --tail 20 setup iris proxy 2>&1 | tail -30
    return 1
  }
}
cleanup() { sandbox_down; }
finish() {
  [ -n "${KEEP:-}" ] || cleanup
  echo "$FAILS failed"
  [ "$FAILS" -eq 0 ]
}
