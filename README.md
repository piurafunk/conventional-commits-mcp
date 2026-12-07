# Conventional Commits MCP (CCMCP)

An MCP server that receives commit message data, formats it to the
[Conventional Commits](https://www.conventionalcommits.org/) specification
(v1.0.0), and validates it — **without ever changing the meaning of the
message**. CCMCP is a formatter and validator, not an editor: it emits the
formatted message plus warnings, errors, and explanations, and leaves the
reaction (failing a pipeline, notifying a developer, blocking a merge) to the
end user.

Built with [Laravel Rust](https://laravel.com/rust).

## Problem

AI tools generate millions of commit messages, most of which *almost* follow
the Conventional Commits spec — but nothing checks that they actually do.
CCMCP closes that gap: give it the pieces of a commit message, get back a
spec-formatted message and an honest report of what's wrong with it.

## Design principles

- **Format and validate only.** CCMCP never rewrites content, fixes typos, or
  changes intent. It arranges, wraps, and reports.
- **One core, many transports.** All spec logic lives in a single
  transport-agnostic core. The HTTP MCP endpoint and the STDIO MCP command are
  thin adapters over the same code.
- **Spec-faithful.** Diagnostics and formatting follow Conventional Commits
  v1.0.0.
- **Consumers decide.** CCMCP emits structured results; what to do about them
  is the caller's business.

## What it does

Accepts a payload with any or all of:

| Field | Notes |
|---|---|
| `type` | e.g. `feat`, `fix`, `test` (required for a valid CC message) |
| `scope` | Optional `(scope)` |
| `subject` | Imperative summary; `!` suffix marks breaking changes |
| `body` | Free-form description |
| `footers` | Token + value pairs, including `BREAKING CHANGE` |
| `coauthors` | `Co-authored-by:` trailer entries |
| `validate_only` | Skip formatting; just report diagnostics |

Two modes of input:

1. **Structured** — callers (typically AI agents) send the pieces in their
   fields; CCMCP assembles them into a correctly formatted message.
2. **Full message** — callers send one blob; CCMCP parses it into the
   separate pieces as best it can and validates the result.

Formatting details include wrapping the body to the 72-character convention,
ordering headers/body/footers correctly, and emitting trailers per spec.

Diagnostics use three severities — **error**, **warning**, **info** — each
carrying a machine-readable code and a human-readable explanation. Subject
length, for example, warns above 50 characters and errors above 72; limits
are configurable.

## Architecture

```
        HTTP (Streamable HTTP MCP)      STDIO (Artisan-style command)
                    \                        /
                     \                      /
                  transport adapters (thin)
                            |
                    CCMCP core service
                            |
              ┌─────────────┼─────────────┐
           parser        formatter     validator
              └───── spec (CC v1.0.0) ────┘
```

- The **core service API** (`format_and_validate` in `ccmcp-core`) is the
  single entry point both transports call; the MCP tool contract it exposes
  is documented in [`docs/mcp-tool.md`](docs/mcp-tool.md).
- **Laravel Rust** provides the HTTP server. `laravel/boost` has no Rust
  port, so MCP-over-HTTP is implemented directly.
- An **Artisan-style CLI command** serves MCP over STDIO for anyone who
  wants to run CCMCP locally.
- **Sentry** is used for error reporting (Laravel Rust support assumed).
- Cloud deployment (AWS Lambda/ECS via CDK) lives in a **separate
  infrastructure repository** and is out of scope here.

## Repository layout

The repository is a Cargo workspace. The Laravel Rust application is the root
package (`ccmcp`), and spec logic lives in its own crates so it never depends
on a transport:

| Path | Crate | Purpose |
|---|---|---|
| `/` | `ccmcp` | HTTP server, routes, console (Artisan-style) commands. Depends on `ccmcp-core`. |
| `crates/ccmcp-core` | `ccmcp-core` | CC spec logic: parser, formatter, validator. No transport dependencies. |

Keeping the app at the repository root preserves the Laravel Rust
conventions (`build.rs`, `resources/`, `package.json`, `.env`), and the app is
exposed to the core crate as `app::ccmcp_spec`.

## Getting started

```shell
cp .env.example .env      # then set DATABASE_URL
laravel migrate
laravel dev               # app, queue worker, and Vite in one command
```

Checks used by CI:

```shell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test
npm run check
```

## STDIO transport

For local "download and run" use, the `mcp:stdio` command serves MCP over
STDIO — newline-delimited JSON-RPC, one frame per line:

```shell
laravel mcp:stdio
```

Point an MCP client at that command (for example in an editor's MCP
settings). The server exposes one tool, `format_and_validate`, documented
in [`docs/mcp-tool.md`](docs/mcp-tool.md).

**Stdout carries MCP frames and nothing else.** Everything else — status
messages, configuration warnings — goes to stderr, so the protocol stream
stays clean no matter what the server logs.

Subject length limits can be tuned per environment; unset or invalid values
fall back to the defaults (50 / 72) with a warning on stderr:

| Variable | Meaning | Default |
|---|---|---|
| `CCMCP_SUBJECT_SOFT_LIMIT` | Subject length that earns a warning (`CC102`). | `50` |
| `CCMCP_SUBJECT_HARD_LIMIT` | Subject length that earns an error (`CC103`). | `72` |

Individual tool calls can override both limits via the `options` argument.

## HTTP transport

The app also serves MCP at `POST /api/mcp`: JSON only, no streaming, and
stateless — no session ids, and `GET`/`DELETE` on the endpoint answer
`405`. It answers the same frames as the STDIO transport (`initialize`,
`tools/list`, `tools/call`) with the same tool contract, and every
JSON-RPC verdict travels under `200` in the response body. Only the
pre-JSON-RPC rejections surface as HTTP errors: `400` with a `-32700`
parse error for a malformed body, and `415` for a content type that is
not `application/json`. The design and its rationale live in
[`docs/mcp-http.md`](docs/mcp-http.md).

Deployment probes can hit `GET /api/health`, which answers with a static
JSON document carrying the server version and performs no I/O of its own.

## Non-goals

- Rewriting, rewording, or "improving" commit messages.
- Enforcing policies (failing builds, sending notifications) — callers do
  that with the structured results CCMCP returns.

## Status

Early development. See the [project issues](../../issues) for the plan and
progress.