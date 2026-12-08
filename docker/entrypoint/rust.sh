#!/bin/sh
# Build the workspace, make sure the app has a .env and an encryption key,
# then exec the app binary with the service's command.
#
# A compile failure prints the errors and exits the container. Compose runs
# these services with restart: "no", so a broken build never restarts into
# the same failure — fix the errors, then `docker compose restart <service>`.
set -eu

cd /app

if ! cargo build; then
    echo "" >&2
    echo "Build failed — fix the errors above, then run: docker compose restart <service>" >&2
    exit 1
fi

# First run on a fresh checkout: seed .env from the template — atomically,
# so the parallel rust services never read a half-written file — and mint
# an encryption key once. An APP_KEY already in the environment or .env wins.
if [ ! -f .env ] && [ -f .env.example ]; then
    cp .env.example .env.ccmcp-tmp
    mv .env.ccmcp-tmp .env
fi
if [ -z "${APP_KEY:-}" ] && [ -f .env ] && ! grep -q '^APP_KEY=..' .env; then
    ./target/debug/ccmcp key:generate
fi

# The laravel command service passes `idle` to stay up for
# `docker compose exec`; every other command runs through the app binary.
if [ "${1:-serve}" = "idle" ]; then
    exec sleep infinity
fi

exec ./target/debug/ccmcp "$@"