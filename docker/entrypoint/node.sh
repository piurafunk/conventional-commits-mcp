#!/bin/sh
# Install frontend dependencies into the node_modules volume, then build
# the assets and keep them fresh while the repository is edited.
#
# A failed initial install exits the container (compose runs with
# restart: "no", so it never restarts into the same failure). In watch
# mode failures are recoverable without a restart: asset build errors
# print and the watcher stays up, and a change to package.json or
# package-lock.json triggers `npm ci` — a failed install prints its
# errors and retries on the next manifest change.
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

if [ "${WATCH:-true}" != "true" ]; then
    if ! npm run build; then
        echo "" >&2
        echo "Asset build failed — fix the errors above, then run: docker compose restart node" >&2
        exit 1
    fi
    exit 0
fi

# Watch the dependency manifests: when package.json or package-lock.json
# changes, reinstall with `npm ci` (the command CI runs) and then let the
# asset build pick up the new state. Polling rather than inotify keeps
# this working on every Docker platform; two small files make polling
# cheap.
(
    checksums() {
        cksum package.json package-lock.json 2>/dev/null || true
    }
    last=$(checksums)
    while :; do
        sleep 2
        current=$(checksums)
        if [ "$current" != "$last" ]; then
            if npm ci --no-audit --no-fund; then
                echo ""
                echo "Dependency manifests changed — dependencies reinstalled."
                # The asset build only reacts to files it already watches,
                # so touch its entry point to make it rebuild against the
                # fresh node_modules.
                if [ -f resources/js/app.tsx ]; then
                    touch resources/js/app.tsx
                fi
            else
                echo "" >&2
                echo "npm ci failed — fix the errors above; this retries when the manifests change again." >&2
            fi
            # Record the manifests as seen even after a failure — retrying
            # the same broken state every few seconds would just spin. If
            # the files moved while npm ci ran, leave `last` alone so the
            # newer state gets its own install pass.
            if [ "$(checksums)" = "$current" ]; then
                last=$current
            fi
        fi
    done
) &

exec npm run build -- --watch