#!/bin/sh
# Exercise the real HTTPS gateway without publishing a test library on the LAN.
set -eu
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
# The installer writes .env and starts Compose. Give it an isolated checkout.
cp -R scripts compose.yaml Caddyfile docker-*.sh .dockerignore Dockerfile Cargo.* src web "$tmp/"
cd "$tmp"
mkdir data certs
export COMPOSE_PROJECT_NAME=eh-study-lan-test-$$
export COMPOSE_FILE=compose.yaml:compose.override.yaml
port=21310
printf '%s\n' 'services:' '  lan:' "    ports: !override [\"127.0.0.1::$port\"]" > compose.override.yaml
compose() { docker compose "$@"; }
export EH_STUDY_LAN_IP=192.168.1.23
export EH_STUDY_PASSWORD_HASH=
if compose config -q 2>/dev/null; then
    echo 'LAN configuration accepted a missing password hash' >&2
    exit 1
fi
lan_ip=$EH_STUDY_LAN_IP
EH_STUDY_LAN_IP=
trap 'compose down -v --rmi local; rm -rf "$tmp"' EXIT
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
compose up --build --wait
address=$(compose port lan "$port")
origin=https://127.0.0.1:$port
# --wait only guarantees running containers. Wait for the exported CA.
tries=0
until [ -s certs/eh-study-root.crt ] && [ -r certs/eh-study-root.crt ]; do
    tries=$((tries + 1))
    [ "$tries" -lt 10 ] || exit 1
    sleep 1
done
[ "$(ls -A certs)" = eh-study-root.crt ]
mv certs/eh-study-root.crt root.crt
check 200 / --fail --retry 10 --retry-all-errors --retry-delay 1 --retry-max-time 15
check 200 /api -H "Origin: $origin" --json '{"kind":"library"}'
check 403 /api -H "Origin: http://127.0.0.1:$port" --json '{"kind":"library"}'
compose down

# Simulate the server's route and redirect only the installer's HTTPS probe.
unset EH_STUDY_LAN_IP EH_STUDY_PASSWORD_HASH
mkdir bin
printf '#!/bin/sh\necho "1.1.1.1 via 192.168.1.1 dev eth0 src %s uid 1000"\n' "$lan_ip" > bin/ip
printf '#!/bin/sh\nexec "%s" "$@" --connect-to "::$(docker compose port lan %s)"\n' "$(command -v curl)" "$port" > bin/curl
chmod +x bin/*
install_lan() {
    printf '%s\n' "$1" | PATH="$tmp/bin:$PATH" ./scripts/first_run.sh > setup.log
}
if EH_STUDY_LAN_IP=0.0.0.0 install_lan 'invalid bind' 2>/dev/null || [ -e .env ]; then
    echo 'Setup accepted a wildcard bind address' >&2
    exit 1
fi
if install_lan '   ' 2>/dev/null || [ -e .env ]; then
    echo 'Setup accepted a blank password or installed incomplete settings' >&2
    exit 1
fi
password="$(openssl rand -hex 24)"' $pecial:#\chars'
install_lan "$password"
origin=https://$lan_ip:$port
address=$(compose port lan "$port")
grep -Fq "$origin" setup.log
grep -Fxq "EH_STUDY_LAN_IP=$lan_ip" .env
grep -Fq "EH_STUDY_PASSWORD_HASH='\$argon2id\$" .env
[ "$(ls -l .env | cut -c1-10)" = '-rw-------' ]
if grep -Fq "$password" .env setup.log; then exit 1; fi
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
grep -q 'Private target' data/*/*_Entry_*.md
check 401 /api -H "Origin: $origin" --json '{"kind":"library"}'

# Running again rotates credentials without losing unrelated settings or notes.
printf 'OTHER_SETTING=keep\n' >> .env
replacement=$(openssl rand -hex 24)
install_lan "$replacement"
address=$(compose port lan "$port")
grep -Fxq 'OTHER_SETTING=keep' .env
[ "$(grep -c '^EH_STUDY_' .env)" = 2 ]
check 401 / -u "study:$password"
check 200 /api -u "study:$replacement" -H "Origin: $origin" --json '{"kind":"library"}'
grep -q 'Private target' "$tmp/body"
