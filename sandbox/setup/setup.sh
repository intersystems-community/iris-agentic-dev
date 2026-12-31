#!/bin/sh
# Runs before anything else on every `up`.
set -eu
preflight
chmod 644 /conf/provider.env

# IRIS runs as 51773, the agent as 10001.
chown 51773:51773 /durable /pw/iris
# Create the password only on first start. IRIS deletes its copy after use and never reads a second
# one, so writing a new password later would leave the agent with one IRIS does not know.
if [ ! -s /pw/agent/agent.pwd ]; then
  umask 077
  pw=$(head -c 24 /dev/urandom | base64 | tr -dc A-Za-z0-9)
  printf '%s' "$pw" >/pw/iris/iris.pwd
  printf '%s' "$pw" >/pw/agent/agent.pwd
  chown 51773:51773 /pw/iris/iris.pwd
  chmod 600 /pw/iris/iris.pwd
  chown 10001:10001 /pw/agent/agent.pwd
  chmod 400 /pw/agent/agent.pwd
fi
