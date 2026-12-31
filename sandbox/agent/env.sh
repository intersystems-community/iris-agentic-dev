# shellcheck shell=bash
# Sourced by the sandbox commands: the sandbox IRIS, iad's gates, and the model provider.
pw=$(cat /run/sec/agent.pwd)
export IRIS_HOST=iris IRIS_WEB_PORT=52773 IRIS_NAMESPACE=USER IRIS_USERNAME=_SYSTEM IRIS_PASSWORD="$pw"
unset pw
# This IRIS is disposable and belongs to the sandbox, so every tier is open.
export IRIS_WRITE_TOOLS_ENABLED=1 IRIS_DESTRUCTIVE_TOOLS_ENABLED=1 IRIS_ADMIN_TOOLS=1
# shellcheck disable=SC1091 # mounted in the container
. /conf/provider.env
export SANDBOX_PROVIDER=$PROVIDER
if [ "$PROVIDER" = bedrock ]; then
  export CLAUDE_CODE_USE_BEDROCK=1
fi
unset PROVIDER REGION
if [ -n "${SANDBOX_MODEL:-}" ] && [ "$SANDBOX_AGENT" = claude ]; then
  export ANTHROPIC_MODEL=$SANDBOX_MODEL
fi
