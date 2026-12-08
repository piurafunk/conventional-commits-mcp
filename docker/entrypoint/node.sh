#!/bin/sh
# Install frontend dependencies into the node_modules volume, then build
# the assets and keep them fresh while the repository is edited.
#
# npm failures exit the container (compose runs with restart: "no", so it
# never restarts into the same failure). Asset build errors print and the
# watcher stays up, so the next save rebuilds.
set -eu

cd /app

# Reinstall only when dependencies are missing or the lockfile moved;
# force a fresh install with `docker compose exec node npm ci`. The marker
# file — not the directory — proves an install happened: a fresh volume
# mounts node_modules as an empty directory.
if [ ! -f node_modules/.package-lock.json ] || [ package-lock.json -nt node_modules ]; then
    if ! npm ci --no-audit --no-fund; then
        echo "" >&2
        echo "npm ci failed — fix the errors above, then run: docker compose restart node" >&2
        exit 1
    fi
fi

if [ "${WATCH:-true}" = "true" ]; then
    exec npm run build -- --watch
fi

if ! npm run build; then
    echo "" >&2
    echo "Asset build failed — fix the errors above, then run: docker compose restart node" >&2
    exit 1
fi