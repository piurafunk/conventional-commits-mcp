# Dev container stack

The repository ships an Alpine-based Docker Compose stack so you can develop
CCMCP without a local Rust or Node toolchain. The repository is
**bind-mounted into every container**, so build output lands in the working
tree's `target/` and `public/build/` rather than a hidden volume.

## Quick start

```shell
docker compose up -d --build
```

That brings up the whole stack:

| Service | Role |
|---|---|
| `postgres` | `postgres:18-alpine` — the same image CI uses. The app's default sessions, cache, and queue all run on the database, so the dev stack includes one. Redis is not needed with the default `.env` settings. |
| `app` | The only service that compiles. It builds the workspace once, then runs **both** the HTTP server (and the MCP endpoint) on <http://localhost:8000> and the queue worker (`queue:work`) from that single build, rebuilding and restarting them together on Rust source changes. On a fresh checkout it also seeds `.env` from `.env.example` and generates `APP_KEY`. |
| `node` | Installs frontend dependencies and builds the Inertia/Vite assets, keeps rebuilding them while you edit, and reinstalls when `package.json` or `package-lock.json` changes. |
| `laravel` | The command container: the `laravel` CLI over the shared workspace, idling so you can `docker compose exec` into it. It compiles nothing at startup — the CLI builds on demand when you run a command. |

Startup order is handled by health checks: `app` waits for `postgres` to be
healthy. Migrations are **not** run automatically — see below.

Verify it came up:

```shell
curl -sS http://127.0.0.1:8000/api/health   # {"status":"ok",...}
curl -sS http://127.0.0.1:8000/             # the Inertia welcome page
```

### Migrations

The stack does not migrate the database for you. On a fresh checkout the app
boots and serves, but database-backed routes (the welcome page uses sessions)
and the queue worker return errors until the tables exist. Run the migrations
once through the command container:

```shell
docker compose exec laravel laravel migrate
```

## Day-to-day commands

App console commands run through the `laravel` command container. Note the
first `laravel` is the compose service, the second is the CLI binary:

```shell
docker compose exec laravel laravel route:list
docker compose exec laravel laravel migrate
docker compose exec laravel laravel mcp:stdio
```

The CI checks run in the same container — the service environment already
points `DATABASE_URL` at the stack's Postgres:

```shell
docker compose exec laravel cargo test --workspace
docker compose exec laravel cargo fmt --all --check
docker compose exec laravel cargo clippy --workspace --all-targets -- -D warnings
docker compose exec node npm run check
docker compose exec node npm run types:check
```

Arbitrary commands work too (`docker compose exec laravel sh`, one-off runs
with `docker compose run --rm --entrypoint sh app`).

### Iterating

Nothing needs a manual restart — every watch rebuilds on change:

- **Frontend**: the `node` container watches `resources/` and rebuilds;
  the server picks up the new manifest on the next request.
- **Backend**: `app` runs under `cargo-watch`, which rebuilds the workspace
  once and restarts both the server and the queue worker on every Rust source
  change. The rebuild is incremental because the Cargo caches live in a volume
  and `target/` is in the working tree.
- **Dependency changes**: a change to `package.json` or
  `package-lock.json` triggers `npm ci` in the `node` container, and the
  asset build rebuilds against the fresh dependencies. Force it sooner
  with `docker compose exec node npm ci`.

### How the watchers work

- **Rust (`app`)**: the rust image carries `cargo-watch`, and the entrypoint
  runs the server and queue worker under it when `WATCH=true` (set for the
  `app` service in `compose.yaml`). One build feeds both processes: a source
  change recompiles once, then cargo-watch restarts the pair. On a build
  failure it prints the compiler errors and waits for the next change — no
  exit, no restart loop, and the `&&` between the build and the run means a
  failed rebuild never relaunches a stale binary. It watches only the Rust
  build inputs — `src/`, `crates/`, `database/`, the Cargo manifests,
  `build.rs`, `.cargo/`, and `rust-toolchain.toml` — so frontend,
  npm-manifest, and docs edits don't restart the server (an allowlist rather
  than an ignore list, because `.gitignore` rules don't apply to the
  bind-mounted checkout: its `.git` file points outside the container).
- **Node (`node`)**: the entrypoint keeps the Vite watch build in the
  foreground and polls `package.json`/`package-lock.json` in the
  background; a manifest change runs `npm ci` and touches the Vite entry
  so the rebuild picks up the new dependencies. A failed install prints
  its errors and retries on the next manifest change.
- **One-off commands**: `docker compose run` on `app` inherits the service's
  `WATCH=true` and would watch instead of exiting — pass `-e WATCH=false`, or
  use the `laravel` container, for one-offs.

### Failures are deliberate

Nothing restarts into the same broken state: compose is configured with
`restart: "no"` everywhere. The watchers never exit on failure — a compile
error in `app` or a failed `npm ci` in `node` prints the errors in
`docker compose logs <service>` and waits for the next change, so fixing
the code is enough. A watched process that crashes at runtime also stays
down until the next source change revives it. A first-start failure (a
broken build before the watcher is up) prints the errors and exits; fix
them, then `docker compose restart <service>`.

### Tearing down

```shell
docker compose down        # stop; volumes (and build caches) survive
docker compose down -v     # also drop the volumes — the next up recompiles
                           # everything from scratch
```

`target/` lives in the working tree, so `docker compose down` leaves your
build output in place; delete it with `cargo clean` (or `rm -rf target`) when
you want a from-scratch rebuild without touching the volumes.

## Volumes and the working tree

| Volume | Mounted at | Holds |
|---|---|---|
| `cargo-home` | `/usr/local/cargo` | The crate registry and the shared build cache (`.cargo/config.toml` points Cargo's intermediate directory here), so dependencies compile once for the whole stack. |
| `node-modules` | `/app/node_modules` | Frontend dependencies. |
| `pgdata` | `/var/lib/postgresql` | The database. |

Only one service compiles, so there is no per-service target to share: the
workspace build output goes to the checkout's own `target/`, which the bind
mount already makes available on the host. Cargo's dependency cache still
lives in the `cargo-home` volume so dependencies compile once.

Working-tree files the containers create on first run:

- `.env` — copied from `.env.example` (atomically) if you don't have one,
  and `APP_KEY` is generated into it once. Compose-set environment variables
  (`APP_ENV`, `DATABASE_URL`, `SERVER_HOST`) override `.env` values, so the
  stack works with your own `.env` too.
- `public/build/` — the built frontend assets.
- `target/` — the Rust build output (a musl-static `ccmcp` binary from the
  Alpine containers).

Containers run as root, so those files are root-owned on the host; remove
them with `sudo`, or from a container, when you need to.

## Why not `laravel dev`?

`laravel dev` runs the app's `npm run dev` script — server, queue worker, and
Vite under `concurrently`/`nodemon` in **one** shell. That requires Node and
the Rust toolchain side by side, which is exactly what the split-container
setup avoids. The compose stack covers the same roles across containers:
`app` (server and queue worker, from one build) and `node` (assets).

## What the `laravel` CLI needs at runtime

Findings that shaped this stack (Laravel CLI 0.5.x, Laravel for Rust 0.2):

- The CLI ships a **musl-static Linux build** (the official installer picks
  it up on Alpine), so it runs in the Alpine images unmodified.
- For day-to-day commands, `laravel <command>` runs `cargo build` and then
  execs the project's own binary (`target/debug/ccmcp`). It needs the Rust
  toolchain — but **not** Node or PHP. That is why the command container is
  built from the same Rust image as the server and worker: the CLI cannot
  live apart from `cargo`.
- The PHP assumptions around `laravel make:test` and friends belong to the
  classic PHP installer; this application has no such commands, and nothing
  in the Rust CLI's command path touches PHP.
- The only Node-touching commands are scaffold-time: `laravel new` installs
  frontend dependencies while creating an application. Scaffolding is already
  done for this repository, so the dev stack never needs it.