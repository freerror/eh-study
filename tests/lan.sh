#!/bin/sh
# Exercise the real HTTPS gateway without publishing a test library on the LAN.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
export EH_STUDY_LAN_IP=192.168.1.23
export EH_STUDY_PASSWORD_HASH=
project=eh-study-lan-test-$$
compose() {
    docker compose -p "$project" -f compose.yaml -f "$tmp/test.yaml" "$@"
}
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/library" "$tmp/certs"
printf '%s\n' 'services:' '  lan:' '    ports: !override ["127.0.0.1::8443"]' \
    "    volumes: [\"$tmp/certs:/certs\"]" '  web:' "    volumes: [\"$tmp/library:/app/data\"]" > "$tmp/test.yaml"
if compose config -q 2>/dev/null; then
    echo 'LAN configuration accepted a missing password hash' >&2
    exit 1
fi
lan_ip=$EH_STUDY_LAN_IP
EH_STUDY_LAN_IP=
trap 'compose down -v --rmi local; rm -rf "$tmp"' EXIT
start() {
    compose up --build --wait
    address=$(compose port lan 8443)
    origin=https://${EH_STUDY_LAN_IP:-127.0.0.1}:8443
    # --wait only guarantees running containers. Wait for the exported CA.
    tries=0
    until [ -s "$tmp/certs/eh-study-root.crt" ] && [ -r "$tmp/certs/eh-study-root.crt" ]; do
        tries=$((tries + 1))
        [ "$tries" -lt 10 ] || exit 1
        sleep 1
    done
    [ "$(ls -A "$tmp/certs")" = eh-study-root.crt ]
}
check() {
    expected=$1 path=$2
    shift 2
    actual=$(curl -sS --max-time 10 --noproxy '*' --connect-to "::$address" --cacert "$tmp/root.crt" \
        -o "$tmp/body" -w '%{http_code}' "$origin$path" "$@")
    if [ "$actual" != "$expected" ]; then
        echo "$path returned $actual, expected $expected" >&2
        exit 1
    fi
}
# A fresh local install needs neither credentials nor manual certificate generation.
start
mv "$tmp/certs/eh-study-root.crt" "$tmp/root.crt"
check 200 / --fail --retry 10 --retry-all-errors --retry-delay 1 --retry-max-time 15
check 200 /api -H "Origin: $origin" --json '{"kind":"library"}'
check 403 /api -H 'Origin: http://127.0.0.1:8443' --json '{"kind":"library"}'
compose down

# Switching to LAN must preserve the same CA and require authentication.
password=$(openssl rand -hex 24)
EH_STUDY_PASSWORD_HASH=$(printf '%s' "$password" | docker run --rm -i caddy:2.11-alpine caddy hash-password --algorithm argon2id)
EH_STUDY_LAN_IP=$lan_ip
start
cmp "$tmp/root.crt" "$tmp/certs/eh-study-root.crt"
check 200 / -u "study:$password" --fail --retry 10 --retry-all-errors --retry-delay 1 --retry-max-time 15
grep -q 'eh-study' "$tmp/body"
check 401 /
check 401 /app.js
check 401 / -u study:wrong
create='{"kind":"create","title":"Private target"}'
check 401 /api -H "Origin: $origin" --json "$create"
check 401 /api -u study:wrong -H "Origin: $origin" --json "$create"
check 403 /api -u "study:$password" -H 'Origin: http://127.0.0.1:4317' --json "$create"
check 403 /api -u "study:$password" -H 'Origin: https://example.org' --json "$create"
check 403 /api -u "study:$password" --json "$create"
check 200 /api -u "study:$password" -H "Origin: $origin" --json '{"kind":"library"}'
grep -q '"targets":\[\]' "$tmp/body"
check 200 /api -u "study:$password" -H "Origin: $origin" --json "$create"
grep -q 'Private target' "$tmp"/library/*/*_Entry_*.md
check 401 /api -H "Origin: $origin" --json '{"kind":"library"}'
