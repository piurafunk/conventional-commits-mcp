#!/bin/sh
# Build the workspace, make sure the app has a .env and an encryption key,
# then run the app.
#
# With no command the container runs the dev stack's pair — the HTTP server
# and the queue worker — together from that one build. Pass a command to run
# something else instead (a one-off, or a different process).
#
# WATCH=true (set by the `app` compose service) turns the container into a dev
# watcher: cargo-watch rebuilds on every source change and restarts the
# processes, and a compile failure prints the errors and waits for the next
# change — the container never exits and never restarts into the same broken
# state. Fix the code and the next rebuild recovers; nothing needs a manual
# restart.
#
# Without WATCH, a compile failure prints the errors and exits the container.
# Compose runs these services with restart: "no", so a broken build never
# restarts into the same failure.
set -eu

cd /app

# The dev stack's long-lived processes. They share one build, so a source
# change recompiles once and both restart together.
pair="serve queue:work"

# cargo-watch's watched inputs: the Rust build only, so frontend, npm-
# manifest, and docs edits don't restart the server — a spurious restart
# would also queue behind whatever cargo build holds the workspace lock. An
# allowlist rather than an ignore list because .gitignore rules do not apply
# here: the bind-mounted checkout's .git file points outside the container.
# Add new top-level Rust inputs when they appear.
watch_inputs="-w src -w crates -w database -w Cargo.toml -w Cargo.lock -w build.rs -w .cargo -w rust-toolchain.toml"

# Start each command as a child of this shell and treat the group as one unit:
# when any process exits, stop the rest and exit too, so a crashed server does
# not leave a queue worker running behind it.
run_pair() {
    pids=""
    for cmd in "$@"; do
        # Unquoted on purpose: a command may carry arguments.
        ./target/debug/ccmcp $cmd &
        pids="$pids $!"
    done

    # Wait for the first process to exit, then stop its siblings.
    status=0
    wait -n $pids || status=$?

    for pid in $pids; do
        kill "$pid" 2>/dev/null || true
    done
    wait 2>/dev/null || true

    exit "$status"
}

# The `laravel` command service passes `idle` to stay up for
# `docker compose exec`. It compiles nothing: the CLI builds on demand when a
# command runs, so keeping a warm workspace is the `app` service's job.
if [ "${1:-}" = "idle" ]; then
    exec sleep infinity
fi

# cargo-watch re-enters the entrypoint here after each rebuild. The build and
# the first-run seeding below have already run by then.
if [ "${1:-}" = "__run" ]; then
    # shellcheck disable=SC2086
    run_pair $pair
fi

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
    echo "Build failed — fix the errors above, then run: docker compose restart app" >&2
    exit 1
fi

# First run on a fresh checkout: seed .env from the template and mint an
# encryption key once. An APP_KEY already in the environment or .env wins.
# Skip the key generation when a broken watch-mode build left no binary
# behind.
if [ ! -f .env ] && [ -f .env.example ]; then
    cp .env.example .env.ccmcp-tmp
    mv .env.ccmcp-tmp .env
fi
if [ -z "${APP_KEY:-}" ] && [ -f .env ] && ! grep -q '^APP_KEY=..' .env && [ -x ./target/debug/ccmcp ]; then
    ./target/debug/ccmcp key:generate
fi

if [ "$#" -eq 0 ]; then
    # No command: run the dev stack's pair. The build runs inside the -s
    # command and gates the run with &&, so a failed rebuild prints the
    # compiler errors and never relaunches a stale binary; cargo-watch stays
    # alive and the next successful change recovers.
    if [ "$watch" = true ]; then
        # shellcheck disable=SC2086
        exec cargo watch --why $watch_inputs -s "cargo build && ccmcp-rust __run"
    fi
    # shellcheck disable=SC2086
    run_pair $pair
fi

# An explicit command: run it as a single process, argv preserved.
if [ "$watch" = true ]; then
    # shellcheck disable=SC2086
    exec cargo watch --why $watch_inputs -x "run -- $*"
fi
exec ./target/debug/ccmcp "$@"