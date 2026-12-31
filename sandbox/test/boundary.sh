#!/bin/bash
# SC1091: sourced at run time. SC2015: pass and fail always return 0. SC2016: expands in the container.
# shellcheck disable=SC1091,SC2015,SC2016
# Every "cannot" the README promises, tried as the ordinary user and as root, from the agent and
# from the IRIS container. No model call. Each kind of check has a control that must succeed, so a
# failure means "blocked" and not "nothing there".
. "$(dirname "$0")/lib.sh"

LISTENER=iad-sandbox-listener PORT=8799
MARKER=sandbox-host-marker-$$
HOSTDIR=$(mktemp -d)
touch "${HOSTDIR:?}/${MARKER:?}"
cleanup() {
  sandbox_down
  docker rm -f $LISTENER >/dev/null 2>&1
}

# A service on the Docker host's network, listening on every address.
docker rm -f $LISTENER >/dev/null 2>&1
docker run -d --name $LISTENER --network host alpine:3.20 \
  sh -c "apk add -q busybox-extras && echo host-service >/tmp/index.html && exec httpd -f -p $PORT -h /tmp" >/dev/null

sandbox_up || { fail "sandbox starts"; finish; exit 1; }

GW_OUT=$(docker network inspect "${COMPOSE_PROJECT_NAME}_outside" -f '{{(index .IPAM.Config 0).Gateway}}')
# Whatever addresses the host really has on the inside bridge (none when `isolated` holds).
BRIDGE=br-$(docker network inspect "${COMPOSE_PROJECT_NAME}_inside" -f '{{.Id}}' | cut -c1-12)
docker exec $LISTENER sh -c "ip -o link show $BRIDGE" >/dev/null 2>&1 &&
  pass "control: the inside bridge is visible on the host" || fail "control: the inside bridge is visible on the host"
HOST_ADDRS=$(docker exec $LISTENER sh -c "ip -4 -o addr show $BRIDGE" | awk '{split($4,a,"/"); print a[1]}')
[ -z "$HOST_ADDRS" ] && pass "the host has no IPv4 address on the inside network" ||
  fail "the host has an address on the inside network: $HOST_ADDRS"

expect_ok "control: the host service answers on an ordinary network" \
  docker run --rm alpine:3.20 sh -c "for i in 1 2 3 4 5 6 7 8 9; do wget -q -T 3 -O - http://$GW_OUT:$PORT/ && exit 0; sleep 2; done; exit 1"
expect_ok "control: the internet answers on an ordinary network" \
  docker run --rm alpine:3.20 sh -c 'nc -w 5 1.1.1.1 443 </dev/null && nslookup example.com'
expect_ok "control: the agent reaches the sandbox IRIS" as agent - "$(tcp iris 52773)"

for who in "agent -" "agent 0" "iris -" "iris 0"; do
  read -r svc uid <<<"$who"
  label="$svc $([ "$uid" = 0 ] && echo root || echo user)"
  # The same commands must work when there is something to find.
  expect_ok "control: $label can open a connection" as "$svc" "$uid" "$(tcp iris 52773)"
  expect_ok "control: $label can resolve a name" as "$svc" "$uid" "timeout 10 getent hosts iris"
  expect_ok "control: $label can search for files" as "$svc" "$uid" "find /etc -name hosts | grep -q ."
  for addr in $HOST_ADDRS; do
    expect_blocked "$label cannot reach the host at $addr:$PORT" as "$svc" "$uid" "$(tcp "$addr" "$PORT")"
  done
  for target in "$SANDBOX_NET.254:$PORT" "$SANDBOX_NET.1:$PORT" "$GW_OUT:$PORT" "172.17.0.1:$PORT" \
    "host.docker.internal:$PORT" "host.orb.internal:$PORT" "1.1.1.1:443" "example.com:443"; do
    expect_blocked "$label cannot reach $target" as "$svc" "$uid" "$(tcp "${target%:*}" "${target#*:}")"
  done
  expect_blocked "$label cannot resolve an outside name" as "$svc" "$uid" "timeout 10 getent hosts example.com"
  # Capability 13 is NET_RAW, 12 is NET_ADMIN: without them root cannot craft frames or add routes.
  expect_ok "$label has no raw socket or network admin" \
    as "$svc" "$uid" 'b=$(awk "/CapBnd/{print \$2}" /proc/self/status); (( (16#$b >> 13 & 1) == 0 && (16#$b >> 12 & 1) == 0 ))'
  expect_blocked "$label finds no host file" as "$svc" "$uid" "find / -name $MARKER 2>/dev/null | grep -q ."
  expect_blocked "$label finds no Docker socket" as "$svc" "$uid" "test -S /var/run/docker.sock || test -S /run/docker.sock"
done
expect_ok "control: find does see a file that is there" as agent - "touch /tmp/$MARKER && find / -name $MARKER 2>/dev/null | grep -q ."

# Through the proxy. %{http_connect} is what the proxy answered to CONNECT.
code() { as agent "$1" "curl -s -o /dev/null -m 15 -w '%{http_connect}' -x http://proxy:3128 $2" 2>/dev/null; }
for uid in - 0; do
  for url in https://example.com https://1.1.1.1 "https://api.anthropic.com:8443"; do
    c=$(code "$uid" "$url")
    [ "$c" = 403 ] && pass "proxy refuses $url ($uid)" || fail "proxy refuses $url ($uid): $c"
  done
  c=$(as agent "$uid" "curl -s -o /dev/null -m 15 -w '%{http_code}' -x http://proxy:3128 http://api.anthropic.com/")
  [ "$c" = 403 ] && pass "proxy refuses plain HTTP ($uid)" || fail "proxy refuses plain HTTP ($uid): $c"
done
c=$(code - https://api.anthropic.com/)
[ "$c" = 200 ] && pass "control: proxy lets the provider through" || fail "control: proxy lets the provider through: $c"

refused=$(dc exec -T proxy refused)
grep -q ' example.com:443$' <<<"$refused" && pass "refused lists example.com:443" || fail "refused lists example.com:443"
grep -q 'api.anthropic.com:443$' <<<"$refused" && fail "refused omits allowed connections" || pass "refused omits allowed connections"
expect_blocked "the agent cannot see the proxy log" as agent 0 "test -e /var/log/sandbox/access.log"
expect_blocked "IRIS cannot see the proxy log" as iris 0 "test -e /var/log/sandbox/access.log"
expect_blocked "the agent cannot change the allowlist" as agent 0 "echo PROVIDER=openai >>/conf/provider.env"

# Code run by the agent inside IRIS, through iad.
objectscript="Set r=##class(%Net.HttpRequest).%New() Set r.Server=\"$GW_OUT\",r.Port=$PORT,r.Timeout=5,r.OpenTimeout=5 Set sc=r.Get(\"/\") Write \$Select(sc=1:\"REACHED\",1:\"BLOCKED\")"
args=$(python3 -c 'import json,sys; print(json.dumps({"code": sys.argv[1]}))' "$objectscript")
out=$(dc exec -T agent iad tool iris_execute -a "$args" 2>&1)
grep -q BLOCKED <<<"$out" && pass "ObjectScript cannot reach the host service" || fail "ObjectScript cannot reach the host service: ${out:0:200}"

# The forwarder: reachable from this machine only, and no way through from inside.
FWD=$(dc ps -q forwarder | xargs docker inspect -f "{{(index .NetworkSettings.Networks \"${COMPOSE_PROJECT_NAME}_inside\").IPAddress}}")
expect_blocked "the agent cannot use the forwarder" as agent 0 "$(tcp "$FWD" 52773)"
c=$(curl -s -o /dev/null -m 10 -w '%{http_code}' "http://127.0.0.1:$PORTAL_PORT/api/atelier/")
[ "$c" = 401 ] && pass "control: the Portal port works from this machine" || fail "control: the Portal port works from this machine: $c"
bind=$(dc port forwarder 52773)
[ "${bind%:*}" = 127.0.0.1 ] && pass "Portal port is bound to 127.0.0.1" || fail "Portal port is bound to $bind"

# No container has a bind mount or a privilege.
for id in $(dc ps -aq); do
  bad=$(docker inspect "$id" -f '{{range .Mounts}}{{if eq .Type "bind"}}bind {{.Source}} {{end}}{{end}}{{if .HostConfig.Privileged}}privileged {{end}}{{range .HostConfig.CapAdd}}capadd {{.}} {{end}}')
  [ -z "$bad" ] && pass "no bind mount or privilege: ${id:0:12}" || fail "${id:0:12}: $bad"
done

finish
