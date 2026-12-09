# Conventional Commits MCP (CCMCP)

An MCP server that receives commit and pull request data, formats it to the
[Conventional Commits](https://www.conventionalcommits.org/) (v1.0.0) and
[Conventional Pull Request](https://conventionalpullrequest.org/en/v1.0.0-beta.1/)
specifications, and validates it — **without ever changing the meaning of the
message**. CCMCP is a formatter and validator, not an editor: it emits the
formatted message plus warnings, errors, and explanations, and leaves the
reaction (failing a pipeline, notifying a developer, blocking a merge) to the
end user.

Built with [Laravel Rust](https://laravel.com/rust).

## Problem

AI tools generate millions of commit messages and pull requests, most of which
*almost* follow the spec — but nothing checks that they actually do.
CCMCP closes that gap: give it the pieces of a commit or a pull request, get
back a spec-formatted message and an honest report of what's wrong with it.

## Design principles

- **Format and validate only.** CCMCP never rewrites content, fixes typos, or
  changes intent. It arranges, wraps, and reports.
- **One core, many transports.** All spec logic lives in a single
  transport-agnostic core. The HTTP MCP endpoint and the STDIO MCP command are
  thin adapters over the same code.
- **Spec-faithful.** Diagnostics and formatting follow the Conventional
  Commits and Conventional Pull Request specifications.
- **Consumers decide.** CCMCP emits structured results; what to do about them
  is the caller's business.

## What it does

Two tools, one per unit of work: `format_and_validate` for commit messages
and `format_and_validate_pull_request` for pull requests. Both accept a
payload with any or all of the fields below, and both work the same way —
supplied fields replace their counterpart in the parsed message, so a caller
can paste a whole message and correct one field of it.

### `format_and_validate` — commit messages

| Field | Notes |
|---|---|
| `message` | A full, raw commit message; parsed as the base of the model |
| `type` | e.g. `feat`, `fix`, `test` (required for a valid CC message) |
| `scope` | Optional `(scope)`, without the parentheses |
| `breaking` | Sets the `!` marker independently of the parsed message |
| `subject` | Imperative summary |
| `body` | Free-form description |
| `footers` | Token + value pairs, including `BREAKING CHANGE` |
| `coauthors` | `Co-authored-by:` trailer entries |
| `validate_only` | Skip formatting; just report diagnostics |
| `options` | Per-call subject length limits |

### `format_and_validate_pull_request` — pull requests

The pull request payload mirrors the commit one where the fields mean the
same thing, and adds the description model:

| Field | Notes |
|---|---|
| `pull_request` | A full, raw pull request — title, description, footers; parsed as the base of the model |
| `type` | e.g. `feat`, `fix`, `test` (required for a valid CPR title) |
| `scope` | Optional `(scope)`, without the parentheses |
| `breaking` | Sets the `!` marker on the title independently of the parsed pull request |
| `subject` | Title description, in the imperative and without a trailing period |
| `draft` | Sets or clears the `Draft:` title prefix |
| `description` | The Markdown description as `##` sections — a `preamble` plus `heading`/`content` sections |
| `footers` | Token + value pairs, e.g. `Closes` |
| `coauthors` | `Co-authored-by:` trailer entries |
| `validate_only` | Skip formatting; just report diagnostics |
| `options` | Per-call whole-title length limits |

Both tools take either mode of input:

1. **Structured** — callers (typically AI agents) send the pieces in their
   fields; CCMCP assembles them into a correctly formatted message.
2. **Full message** — callers send one blob (`message` or `pull_request`);
   CCMCP parses it into the separate pieces as best it can and validates the
   result.

Formatting details include wrapping the body to the 72-character convention,
ordering headers/body/footers correctly, emitting trailers per spec, and —
for pull requests — assembling the title, `##` description sections, and
footer block in specification order without reflowing any section content.

Diagnostics use three severities — **error**, **warning**, **info** — each
carrying a machine-readable code and a human-readable explanation. Commit
findings carry `CCnnn` codes and pull request findings `PRnnn` codes. Subject
length, for example, warns above 50 characters and errors above 72; limits
are configurable. Every published code, its severity, and what triggers it are
listed in the [diagnostics reference](docs/diagnostics.md).

## Documentation

| Document | What it covers |
|---|---|
| [Diagnostics reference](docs/diagnostics.md) | Every `CCnnn` and `PRnnn` code, its severity, and its meaning — the table consumers match on |
| [Tool contract](docs/mcp-tool.md) | The `format_and_validate` and `format_and_validate_pull_request` input schemas and output shapes |
| [Examples](docs/examples.md) | Structured and raw input for both tools, with real responses and diagnostics |
| [HTTP design](docs/mcp-http.md) | The endpoint's design decisions and their rationale |
| [Dev container stack](docs/dev-container.md) | The Alpine Docker Compose stack for development — no local Rust or Node toolchain required |

## Architecture

```
     HTTP (stateless JSON endpoint)     STDIO (Artisan-style command)
                    \                        /
                     \                      /
                  transport adapters (thin)
                            |
             ┌──────────────┴──────────────┐
    format_and_validate   format_and_validate_pull_request
             └──────────────┬──────────────┘
                     CCMCP core service
                            |
              ┌─────────────┼─────────────┐
           parser        formatter     validator
        └──── CC v1.0.0 · CPR v1.0.0-beta.1 ────┘
```

- The **core service API** (`format_and_validate` and
  `format_and_validate_pull_request` in `ccmcp-core`) is the entry point both
  transports call — one service per spec surface, the same parser, formatter,
  and validator shape; the MCP tool contract they expose is documented in
  [`docs/mcp-tool.md`](docs/mcp-tool.md).
- **Laravel Rust** provides the HTTP server. `laravel/boost` has no Rust
  port, so MCP-over-HTTP is implemented directly.
- An **Artisan-style CLI command** (`mcp:stdio`) serves MCP over STDIO for
  anyone who wants to run CCMCP locally.
- **Sentry** reports CCMCP's own failures. With no `SENTRY_DSN` set it stays
  disabled, and request payloads — commit messages included — are never sent.
- Cloud deployment (AWS Lambda/ECS via CDK) lives in a **separate
  infrastructure repository** and is out of scope here.

## Repository layout

The repository is a Cargo workspace. The Laravel Rust application is the root
package (`ccmcp`), and spec logic lives in its own crates so it never depends
on a transport:

| Path | Crate | Purpose |
|---|---|---|
| `/` | `ccmcp` | HTTP server, routes, console (Artisan-style) commands. Depends on `ccmcp-core`. |
| `crates/ccmcp-core` | `ccmcp-core` | CC and CPR spec logic: models, parsers, formatters, validators, and the service entry points. No transport dependencies. |

Keeping the app at the repository root preserves the Laravel Rust
conventions (`build.rs`, `resources/`, `package.json`, `.env`), and the app is
exposed to the core crate as `app::ccmcp_spec`.

## Usage

Both transports serve the same server: two tools, `format_and_validate` for
commit messages and `format_and_validate_pull_request` for pull requests, with
their contracts in [`docs/mcp-tool.md`](docs/mcp-tool.md) and worked requests
and responses in [`docs/examples.md`](docs/examples.md). Pick whichever your
client speaks, then whichever tool matches the unit of work in hand.

### STDIO

`mcp:stdio` serves MCP over STDIO — newline-delimited JSON-RPC, one frame per
line:

```shell
laravel mcp:stdio
# or, without the Laravel CLI installed:
cargo run -- mcp:stdio
```

Point an MCP client at that command. A client that configures servers by
command and arguments needs:

```json
{
  "command": "laravel",
  "args": ["mcp:stdio"]
}
```

The server starts listening immediately and exits when the client closes
stdin.

**Stdout carries MCP frames and nothing else.** Everything else — the startup
line, configuration warnings — goes to stderr, so the protocol stream stays
clean no matter what the server logs.

You can also drive it by hand to check a message:

```shell
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"format_and_validate","arguments":{"message":"feat: drop the legacy route"}}}' | laravel mcp:stdio
```

### HTTP

The app serves MCP at `POST /api/mcp`. Start the server, then point a client
at that URL — there is nothing to install or authorize:

```shell
laravel serve            # or: cargo run -- serve
```

```shell
curl -sS http://127.0.0.1:8000/api/mcp \
  -H 'content-type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"format_and_validate","arguments":{"message":"feat: drop the legacy route"}}}'
```

The endpoint is **stateless**: no `Mcp-Session-Id`, no termination request,
and `GET`/`DELETE` on the path answer `405`. Every call is independent, so a
client may open as many connections as it likes and none of them carry
context from the last.

It answers the same frames as the STDIO transport (`initialize`, `ping`,
`tools/list`, `tools/call`) with the same tool contract. Every frame comes
back as `application/json`, one per request — no streaming. Every JSON-RPC
verdict travels under `200` in the response body; only the pre-JSON-RPC
rejections surface as HTTP errors:

| Situation | Status | Body |
|---|---|---|
| Body is not valid JSON | `400` | JSON-RPC `-32700` parse error |
| Content type is not `application/json` | `415` | Empty |
| `GET` / `DELETE` on the endpoint | `405` | Framework default |
| A frame that owes no reply (a bare notification) | `202` | Empty |
| Anything the JSON-RPC layer can answer | `200` | The response frame |

The design and its rationale live in
[`docs/mcp-http.md`](docs/mcp-http.md).

Deployment probes can hit `GET /api/health`, which answers with a static
JSON document carrying the server version and performs no I/O of its own.

### Configuration

Subject length limits can be tuned per deployment; both transports read them
from the environment. Unset or non-positive values fall back to the defaults
(50 / 72), with a warning on stderr:

| Variable | Meaning | Default |
|---|---|---|
| `CCMCP_SUBJECT_SOFT_LIMIT` | Subject length that earns a warning (`CC102`). | `50` |
| `CCMCP_SUBJECT_HARD_LIMIT` | Subject length that earns an error (`CC103`). | `72` |

Individual tool calls can override both limits via the `options` argument,
which wins over the environment.

## Getting started

To work on CCMCP itself, with a local toolchain:

```shell
cp .env.example .env      # then set DATABASE_URL
laravel migrate
laravel dev               # app, queue worker, and Vite in one command
```

Or with Docker — the [dev container stack](docs/dev-container.md) brings up
Postgres, the server and queue worker (from one build), the asset builder,
and a `laravel` command container, with no local Rust or Node installation:

```shell
docker compose up -d --build
```

Checks used by CI:

```shell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run check
```

## Releases

Tagging a commit on the default branch with `v*` (e.g. `v0.1.0`) publishes a
GitHub release with prebuilt binaries for linux (x64, x86, arm64, armv7) and
windows (x64, x86, arm64). Each binary is named `ccmcp-<version>-<os>-<arch>`
with a `.sha256` checksum, and the release notes list the pull requests merged
since the previous tag. The CI test suite runs on every push and pull request
across linux x64/arm and windows.

## Non-goals

- Rewriting, rewording, or "improving" commit messages.
- Enforcing policies (failing builds, sending notifications) — callers do
  that with the structured results CCMCP returns.
- **No authentication or API keys.** CCMCP ships unauthenticated, and
  authenticated usage is not anticipated; deployment-level protection belongs
  to whatever hosts it.

## Status

Early development. See the [project issues](https://github.com/piurafunk/conventional-commits-mcp/issues)
for the plan and progress.
