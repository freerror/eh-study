#!/bin/sh
# Exercise the real HTTPS gateway without publishing a test library on the LAN.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
export EH_STUDY_LAN_IP=192.168.1.23
export EH_STUDY_PASSWORD_HASH=
project=eh-study-lan-test-$$
compose() {
    docker compose -p "$project" -f compose.yaml -f compose.lan.yaml -f "$tmp/test.yaml" "$@"
}
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/library"
printf '%s\n' 'services:' '  lan:' '    ports: !override ["127.0.0.1::8443"]' \
    '  web:' "    volumes: [\"$tmp/library:/app/data\"]" > "$tmp/test.yaml"
if compose config -q 2>/dev/null; then
    echo 'LAN configuration accepted a missing password hash' >&2
    exit 1
fi
password=$(openssl rand -hex 24)
EH_STUDY_PASSWORD_HASH=$(printf '%s' "$password" | docker run --rm -i caddy:2.11-alpine caddy hash-password --algorithm argon2id)
trap 'compose down -v --rmi local; rm -rf "$tmp"' EXIT
compose up --build --wait
address=$(compose port lan 8443)
# --wait only guarantees running containers. Wait for the CA and then the app.
tries=0
until compose cp lan:/data/caddy/pki/authorities/local/root.crt "$tmp/root.crt"; do
    tries=$((tries + 1))
    [ "$tries" -lt 10 ] || exit 1
    sleep 1
done
origin=https://$EH_STUDY_LAN_IP:8443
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
