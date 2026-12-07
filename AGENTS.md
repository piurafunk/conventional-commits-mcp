# Conventional Commits MCP (CCMCP)

An MCP server that formats and validates commit messages against the
[Conventional Commits](https://www.conventionalcommits.org/) spec (v1.0.0).
CCMCP arranges and reports — it never rewrites the meaning of a message. See
`README.md` for the product design, payload fields, and diagnostics model.

## Repository layout

The repository is a Cargo workspace; the Laravel for Rust application is the
root package.

| Path | Crate | Purpose |
|---|---|---|
| `/` | `ccmcp` (library name `app`) | MCP transports (Streamable HTTP endpoint, STDIO command), routes, console commands. Depends on `ccmcp-core`. |
| `crates/ccmcp-core` | `ccmcp-core` | Spec logic: parser, formatter, validator. No transport dependencies. |

The app reaches the core as `app::ccmcp_spec` (see `src/lib.rs`).

- Spec logic lives in `crates/ccmcp-core` and must never depend on HTTP, MCP,
  or CLI types. Transports stay thin adapters over the core.
- The root package keeps the Laravel for Rust layout (`src/`, `resources/`,
  `database/`, `build.rs`, `package.json`).

## Checks

CI runs these workspace-wide. Run at least the ones your change touches before
committing:

```shell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run check
```

## Committing

Commits are the unit of review. This repo merges rebase-only, so every commit
in a branch lands on `master` individually and has to stand on its own — keep
history linear and each commit meaningful.

Commit progress along the plan in logical, reviewable chunks, in this order:

1. **The change itself** — related files land together (a module plus its
   direct dependents: types, implementation, re-exports).
2. **Registration and wiring** — `mod` declarations in `src/lib.rs` and
   `mod.rs` files, routes, workspace members, config, migration lists.
3. **Tests** for the code that chunk added.
4. **Fixes** surfaced by testing, linting, or formatting.

Every chunk compiles and passes its checks on its own; never push a broken
commit whose successor fixes it. Keep chunks small enough that a reviewer can
read the diff without scrolling forever, but never so small that a commit
reopens files the previous one just wrote.

Never use `git commit --no-verify` and never bypass hooks — commits are GPG
signed globally and CI enforces the checks above.

## Commit messages

Follow [Conventional Commits v1.0.0](https://www.conventionalcommits.org/en/v1.0.0/)
— this repo validates its own dogfood:

- `type(scope)!: subject`, blank line, then body and footers.
- Subject in imperative mood, no trailing period. Target 50 characters; 72 is
  a hard limit.
- Body wrapped at 72 columns, explaining *why* rather than restating the diff.
- Breaking changes get `!` and a `BREAKING CHANGE:` footer.

Use the `conventional-commits` skill to derive a message from a set of changes.

## Laravel for Rust application

This is a full-stack Laravel for Rust application with an Inertia + React + TypeScript + Tailwind frontend. The stock guidance below still applies to everything under `src/`, `resources/`, `database/`, and `tests/`.

### Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (including `HandleInertiaRequests`).
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` — SQL migrations.
- `resources/js/pages/` — Inertia React page components.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).

### Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)

### Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

### Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `conventional-commits` — Deriving a Conventional Commits message from staged changes, and splitting work into reviewable commits. Load this before every `git commit`.
- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + React + TypeScript pages, forms, shared props, and Vite Plus assets.
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.
