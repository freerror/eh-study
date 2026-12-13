#!/bin/sh
set -eu

# Docker creates missing bind directories as root. Use the checkout owner's
# UID/GID for a fresh directory, without rewriting existing library contents.
if [ "$(stat -c %u data)" = 0 ] && [ -z "$(ls -A data)" ]; then
    chown --reference="$0" data
fi

# Markdown files are private to their creator. Keep them usable by the host TUI.
exec setpriv --reuid="$(stat -c %u data)" --regid="$(stat -c %g data)" \
    --clear-groups bun web/server.js
