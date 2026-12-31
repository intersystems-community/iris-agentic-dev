#!/bin/bash
# SC1091: sourced at run time. SC2015: pass and fail always return 0. SC2016: expands in the container.
# shellcheck disable=SC1091,SC2015,SC2016
# Which credentials start the sandbox, and what each one lets the proxy reach. No model call.
. "$(dirname "$0")/lib.sh"

docker build -q -t iad-sandbox-test-setup setup >/dev/null || exit 1
pre() { docker run --rm --network none -e CONF_DIR=/tmp "$@" iad-sandbox-test-setup sh -c 'preflight && cat /tmp/provider.env' 2>&1; }
accepts() {
  local name=$1 want=$2
  shift 2
  out=$(pre "$@") && grep -qx "PROVIDER=$want" <<<"$out" && pass "accepts $name" || fail "accepts $name: $out"
}
refuses() {
  local name=$1 want=$2
  shift 2
  if out=$(pre "$@"); then fail "refuses $name (accepted)"; else
    grep -q "$want" <<<"$out" && pass "refuses $name" || fail "refuses $name: $out"
  fi
}
B=(-e HAS_BEDROCK_KEY=1 -e AWS_REGION=us-east-1)
S=(-e AWS_ACCESS_KEY_ID=ASIAEXAMPLE -e HAS_AWS_SECRET=1 -e HAS_AWS_TOKEN=1 -e AWS_REGION=eu-central-1)

accepts "an Anthropic key" anthropic -e HAS_ANTHROPIC=1
accepts "an OpenAI key with opencode" openai -e HAS_OPENAI=1 -e SANDBOX_AGENT=opencode
accepts "a Bedrock API key" bedrock "${B[@]}"
accepts "session credentials" bedrock "${S[@]}"
refuses "nothing" "no model credential"
refuses "two providers" "more than one provider" -e HAS_ANTHROPIC=1 -e HAS_OPENAI=1
refuses "an Anthropic key and Bedrock" "more than one provider" -e HAS_ANTHROPIC=1 "${B[@]}"
refuses "both Bedrock forms" "Unset one form" "${B[@]}" -e AWS_ACCESS_KEY_ID=ASIAEXAMPLE
refuses "a long-lived access key" "long-lived" -e AWS_ACCESS_KEY_ID=AKIAEXAMPLE -e HAS_AWS_SECRET=1 -e AWS_REGION=us-east-1
refuses "a long-lived key with a token" "long-lived" -e AWS_ACCESS_KEY_ID=AKIAEXAMPLE -e HAS_AWS_SECRET=1 -e HAS_AWS_TOKEN=1 -e AWS_REGION=us-east-1
refuses "session credentials without a token" "AWS_SESSION_TOKEN" -e AWS_ACCESS_KEY_ID=ASIAEXAMPLE -e HAS_AWS_SECRET=1 -e AWS_REGION=us-east-1
refuses "Bedrock without a region" "AWS_REGION" -e HAS_BEDROCK_KEY=1
refuses "a region that is not one" "AWS_REGION" -e HAS_BEDROCK_KEY=1 -e AWS_REGION=us-east-1.evil.example
refuses "a two-line region" "AWS_REGION" -e HAS_BEDROCK_KEY=1 -e $'AWS_REGION=us-east-1\nevil.example'
refuses "OpenAI with Claude Code" "cannot use OPENAI_API_KEY" -e HAS_OPENAI=1
refuses "an unknown agent" "SANDBOX_AGENT" -e HAS_ANTHROPIC=1 -e SANDBOX_AGENT=other

# In the whole sandbox: a refusal stops everything, and only the agent holds a secret.
sandbox_down
if OPENAI_API_KEY=placeholder dc up -d --build >/dev/null 2>&1; then fail "up fails on two providers"; else pass "up fails on two providers"; fi
dc logs setup 2>&1 | grep -q "more than one provider" && pass "the setup log says why" || fail "the setup log says why"
[ -z "$(dc ps -q --status running)" ] && pass "nothing is left running" || fail "something is running after a refusal"
sandbox_down

unset ANTHROPIC_API_KEY
export AWS_BEARER_TOKEN_BEDROCK=placeholder-token AWS_REGION=eu-central-1
if sandbox_up; then
  allow=$(dc exec -T proxy cat /tmp/allow.txt)
  [ "$allow" = $'bedrock-runtime.eu-central-1.amazonaws.com\nbedrock.eu-central-1.amazonaws.com' ] &&
    pass "Bedrock allows that region's two hosts only" || fail "allowlist: $allow"
  for svc in setup proxy forwarder iris; do
    dc ps -aq $svc | xargs docker inspect -f '{{json .Config.Env}}' | grep -q placeholder-token &&
      fail "$svc holds the secret" || pass "$svc holds no secret"
  done
  dc exec -T agent bash -c '. /etc/sandbox/env.sh; [ "$CLAUDE_CODE_USE_BEDROCK" = 1 ]' &&
    pass "the agent is set to use Bedrock" || fail "the agent is set to use Bedrock"
  # A new credential on a running sandbox: the old provider's hosts must go.
  unset AWS_BEARER_TOKEN_BEDROCK AWS_REGION
  export ANTHROPIC_API_KEY=sk-ant-placeholder-not-a-key
  dc up -d --wait >/dev/null 2>&1
  allow=$(dc exec -T proxy cat /tmp/allow.txt)
  [ "$allow" = api.anthropic.com ] && pass "changing provider changes the allowlist" || fail "allowlist after change: $allow"
else
  fail "sandbox starts with a Bedrock API key"
fi
finish
