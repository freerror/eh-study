#!/usr/bin/env bash
set +x
set -euo pipefail
cd "$(dirname "$0")/.."

fail() { printf '%s\n' "$*" >&2; exit 1; }
[[ $# == 0 ]] || fail 'Usage: ./scripts/first_run.sh'
docker compose version >/dev/null || fail 'Install Docker with Compose first.'
docker info >/dev/null || fail 'Start Docker and check that you can access it.'
command -v curl >/dev/null || fail 'Install curl to verify the HTTPS server.'

# Ask the kernel which interface it would use. No network request is sent.
lan_address() {
    if command -v ip >/dev/null; then
        ip -4 route get 1.1.1.1 | awk '{for (i=1; i<NF; i++) if ($i=="src") {print $(i+1); exit}}'
    elif command -v ipconfig >/dev/null; then
        ipconfig getifaddr "$(route -n get default | awk '/interface:/ {print $2}')"
    fi
}
address=${EH_STUDY_LAN_IP:-$(lan_address || true)}
octet='(0|[1-9][0-9]?|1[0-9]{2}|2[0-4][0-9]|25[0-5])'
private_ip="^(10\.$octet|192\.168|172\.(1[6-9]|2[0-9]|3[01]))\.$octet\.$octet$"
[[ $address =~ $private_ip ]] ||
    fail 'No private IPv4 address detected. Set EH_STUDY_LAN_IP to this server’s home network address.'

[[ ! -L .env && ( ! -e .env || -f .env ) ]] || fail 'Expected .env to be a regular file.'
url="https://$address:21310"
printf 'Setting up eh-study at %s\n' "$url"
unset password EH_STUDY_PASSWORD_HASH EH_STUDY_LAN_IP
IFS= read -rs -p 'Choose a password for study: ' password || fail 'Password input cancelled.'
printf '\n'
[[ $password =~ [^[:space:]] ]] || fail 'The password cannot be blank.'
# Keep the password off command lines, out of child environments and off disk.
hash=$(printf '%s' "$password" | docker run --rm -i caddy:2.11-alpine caddy hash-password --algorithm argon2id)
[[ $hash == '$argon2id$'* ]] || fail 'Could not generate an Argon2id hash.'

# Replace just our two settings. Never execute the contents of an existing .env.
tmp=$(mktemp .env.XXXXXXXX)
trap 'rm -f "$tmp"' EXIT
if [[ -f .env ]]; then
    awk '!/^[[:space:]]*(export[[:space:]]+)?EH_STUDY_(LAN_IP|PASSWORD_HASH)[[:space:]]*=/' .env > "$tmp"
fi
printf "EH_STUDY_LAN_IP=%s\nEH_STUDY_PASSWORD_HASH='%s'\n" "$address" "$hash" >> "$tmp"
docker compose --env-file "$tmp" config -q
mv "$tmp" .env
docker compose --env-file .env up --build --wait

# Containers may be running before Caddy has issued its first certificate.
probe() {
    curl -q --silent --max-time 3 --noproxy '*' --cacert certs/eh-study-root.crt \
        --output /dev/null --write-out '%{http_code}' "$@" "$url/"
}
credentials=$(printf 'study:%s' "$password" | base64 | tr -d '\n')
unset password
for attempt in {1..20}; do
    if [[ -s certs/eh-study-root.crt && $(probe) == 401 ]] &&
        [[ $(printf 'Authorization: Basic %s\n' "$credentials" | probe --header @-) == 200 ]]; then
        printf '\nOn another device on your home network, open %s\n' "$url"
        printf 'Accept the local certificate and sign in as study with your chosen password.\n'
        exit 0
    fi
    sleep 1
done
fail 'Could not verify the HTTPS login. Check docker compose logs and the server address.'
