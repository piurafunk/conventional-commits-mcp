#!/bin/sh
# Build the workspace, make sure the app has a .env and an encryption key,
# then run the app binary with the service's command.
#
# WATCH=true (set by the `app` and `queue` compose services) turns the
# container into a dev watcher: cargo-watch rebuilds and restarts the
# command on every source change, and a compile failure prints the errors
# and waits for the next change — the container never exits and never
# restarts into the same broken state. Fix the code and the next rebuild
# recovers; nothing needs a manual restart.
#
# Without WATCH, a compile failure prints the errors and exits the
# container. Compose runs these services with restart: "no", so a broken
# build never restarts into the same failure.
set -eu

cd /app

watch=false
if [ "${WATCH:-false}" = "true" ]; then
    watch=true
fi

if [ "$watch" = true ]; then
    # Warm the workspace up front so the key generation below can run the
    # binary, but a broken first build must not kill the container —
    # cargo-watch reports the same errors on its first run, then waits.
    cargo build || echo "Build failed — fix the errors above; cargo-watch rebuilds on the next change." >&2
elif ! cargo build; then
    echo "" >&2
    echo "Build failed — fix the errors above, then run: docker compose restart <service>" >&2
    exit 1
fi

# A cold start builds the workspace in every rust container at once
# against the shared target volume, so the binary may still be getting
# linked by another service when we need to run it — exec fails with a
# transient "Text file busy" and the service dies before the app ever
# starts. Wait for the binary to run (bounded, so a genuinely broken
# binary still surfaces; skipped when a broken watch-mode build left no
# binary at all) before using it.
if [ -x ./target/debug/ccmcp ]; then
    tries=0
    while [ "$tries" -lt 60 ] && ! ./target/debug/ccmcp --version >/dev/null 2>&1; do
        tries=$((tries + 1))
        sleep 1
    done
fi

# First run on a fresh checkout: seed .env from the template — atomically,
# so the parallel rust services never read a half-written file — and mint
# an encryption key once. An APP_KEY already in the environment or .env
# wins. The `migrate` service normally seeds this first; skip the key
# generation when a broken watch-mode build left no binary behind.
if [ ! -f .env ] && [ -f .env.example ]; then
    cp .env.example .env.ccmcp-tmp
    mv .env.ccmcp-tmp .env
fi
if [ -z "${APP_KEY:-}" ] && [ -f .env ] && ! grep -q '^APP_KEY=..' .env && [ -x ./target/debug/ccmcp ]; then
    ./target/debug/ccmcp key:generate
fi

# The laravel command service passes `idle` to stay up for
# `docker compose exec`; every other command runs through the app binary.
if [ "${1:-serve}" = "idle" ]; then
    exec sleep infinity
fi

if [ "$watch" = true ]; then
    # cargo-watch rebuilds and restarts the command on source changes and
    # stays alive through build failures. It watches only the Rust build
    # inputs, so frontend, npm-manifest, and docs edits don't restart the
    # server — a spurious restart would also queue behind whatever cargo
    # build holds the workspace lock. An allowlist rather than an ignore
    # list because .gitignore rules do not apply here: the bind-mounted
    # checkout's .git file points outside the container. Add new top-level
    # Rust inputs to the -w list when they appear.
    exec cargo watch --why \
        -w src -w crates -w database \
        -w Cargo.toml -w Cargo.lock -w build.rs -w .cargo -w rust-toolchain.toml \
        -x "run -- $*"
fi

exec ./target/debug/ccmcp "$@"