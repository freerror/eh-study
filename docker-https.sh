#!/bin/sh
set -eu

# Only the default loopback address may run without a password.
if [ "$EH_STUDY_LAN_IP" = 127.0.0.1 ] && [ -z "$EH_STUDY_PASSWORD_HASH" ]; then
    export EH_STUDY_ACCESS=loopback
else
    : "${EH_STUDY_PASSWORD_HASH:?Set a password hash for LAN access}"
fi

# Caddy creates its CA on first start. Export only the public certificate.
(
    root=/data/caddy/pki/authorities/local/root.crt
    until [ -s "$root" ]; do sleep 1; done
    install -m 0644 "$root" /certs/eh-study-root.crt
    echo 'Public CA certificate: ./certs/eh-study-root.crt'
) &
exec caddy run --config /etc/caddy/Caddyfile
