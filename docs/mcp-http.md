# MCP over HTTP: design notes

This document settles the design decisions for the Streamable HTTP
transport (issue #22). It began as a design spike; issue #24 implemented
the endpoint described here, and this document is its complete design
record. Sessions and SSE streaming were considered alongside it and
rejected, not deferred — #25 was closed as not planned. The STDIO
transport (`src/mcp/`) and the tool contract (`docs/mcp-tool.md`) are
the baseline every decision below aligns with.

Framework citations refer to the docs bundled with `laravel-rust` 0.2.0
(`routing.md`, `handlers.md`, `requests.md`, `responses.md`,
`middleware.md`, `errors.md`) and to the `laravel-rust-http` 0.2.0 source.

## Decisions at a glance

| Question | Decision |
| --- | --- |
| Raw body access for `-32700` | Route middleware calls `load_input()` and intercepts the parse failure; the handler then reads exact bytes with `request.content()` (see [Raw body access](#raw-body-access)). |
| Sessions | **Stateless**: no `Mcp-Session-Id`, no `DELETE` termination (see [Stateless vs. session-bearing](#stateless-vs-session-bearing)). |
| Content negotiation | `application/json` responses only — decided; SSE on POST and a GET stream were considered and rejected (see [Content negotiation](#content-negotiation)). |
| Endpoint path | `POST /api/mcp`, defined in `src/routes/api.rs` (see [Endpoint path](#endpoint-path)). |
| Error mapping | Same split as STDIO: protocol violations are JSON-RPC errors, tool failures are `isError` results (see [Error mapping](#error-mapping)). |
| Framing reuse | Reuse `handle_frame` as-is; no extraction needs to land first (see [Framing reuse](#framing-reuse)). |
| Body limit | Keep the framework default (`LimitBody`, 2 MB); no override (see [Body limits](#body-limits)). |
| CORS | Keep the existing `api/*` allow-any configuration; no change (see [CORS](#cors)). |
| Content type | A POST whose content type is not `application/json` is refused with `415` (see [Open questions](#open-questions)). |
| Authentication | None; CCMCP ships unauthenticated (see [Open questions](#open-questions)). |

## Raw body access

The requirement: a malformed JSON-RPC payload must produce a JSON-RPC
`-32700` parse error, not the framework's own rejection of the request.
This is the one genuinely sharp edge in the design, so it is spelled out
from the source.

**The obstacle.** A handler that takes `Request` as an argument gets its
body loaded before the handler runs: the `FromRequest` implementation for
`Request` calls `load_input()` and turns any failure into the response
(`laravel-rust-http` `src/http/request.rs`, `impl FromRequest for Request`;
the type-level docs say the same). For a body whose `Content-Type` is
`application/json` (or any `*+json` type — `BodyKind::of`), a non-empty
body is parsed by `body_input` → `parse_json_body`, and invalid JSON
fails with `400` and the message `Invalid JSON body: …`
(`http/input.rs`, `invalid_json`). So a plain handler **cannot** answer a
malformed JSON body itself: the extractor rejects the request first, and
the client would see the framework's error shape (`{ "message": … }` on
`api` routes, per `errors.md`), not a `-32700` error object.

**The escape hatch.** Middleware receive a `Request` whose body has *not*
been read yet, and `load_input` is public: "To read body input in a
middleware, call `load_input` first" (`requests.md`, middleware note;
`request.rs`, `pub async fn load_input`). That gives a route-scoped
middleware exactly the control CCMCP needs:

1. The middleware calls `request.load_input().await`.
2. On `Err` — for a JSON content type, this is the invalid-JSON `400` —
   the middleware **does not call `next`**; it returns its own response:
   a JSON-RPC error object with code `-32700` and `id: null`.
3. On `Ok`, it calls `next.run(request)`. The loaded body and input travel
   to the handler through the request extensions (`LoadedInput`, picked up
   by `Request::from_http`: "Input already read from the body stays with
   the request, so a later `from_http` doesn't read the body again"), and
   the handler's `Request` extraction then finds the body already read —
   `load_input` on a loaded request "does nothing" for JSON.

**Getting the bytes.** Once loaded, `request.content()`
(`pub const fn content(&self) -> Option<&Bytes>`, `request.rs`) returns
the body *exactly as the client sent it* — the same API the Stripe
webhook example in `requests.md` ("The raw body and JSON") uses. `Bytes`
is `bytes::Bytes`, reachable as `laravel::axum::body::Bytes` (`laravel`
re-exports `axum`). The handler converts the bytes to `&str` and hands
them to the existing frame handler, which already answers a malformed
frame with `-32700` (`src/mcp/handler.rs`) — so the middleware and the
frame handler agree on the error by construction.

**Content-type corner.** `BodyKind::of` only parses bodies whose content
type is JSON-ish; anything else is `BodyKind::Other`, which `load_input`
accepts without parsing, so a malformed body sent with a foreign content
type would reach the handler with its raw bytes intact. The middleware
does not wait for that: it refuses a content type that is not
`application/json` with `415` before loading anything (see
[`415` for non-JSON content types](#open-questions)), so the foreign
content type never reaches `handle_frame` at all.

**Oversized bodies need no special handling.** A body over the route's
limit gets `413` "before the route's middleware and handler run"
(`middleware.md`, body size section), so the middleware never has to
distinguish `413` from a parse failure.

**Verification status.** Confirmed by reading the 0.2.0 source and docs
at the citations above, not by a running probe (none was committed; this
spike ships no code). The implementing issue should open with one
feature test — POST malformed JSON, assert `-32700` — before building
anything on this path.

## Stateless vs. session-bearing

**Decision: stateless.** No `Mcp-Session-Id` assignment, no session
validation middleware, no `DELETE` termination route.

The Streamable HTTP transport makes sessions optional, and CCMCP has
nothing for a session to hold: every tool is pure and stateless,
funneling into its service entry point in `ccmcp-core`. `initialize` can
answer with the same static capability document on every call.

Sessions were considered and rejected rather than deferred. They existed
in the spec to support streaming and resume, and CCMCP offers neither:
streaming would only benefit a long-running task, and CCMCP is pure,
synchronous spec logic over a message already in hand — there is nothing
to stream, and therefore nothing for a session to carry. What
statelessness gives up, concretely — all of it settled as rejected:

- **Server-initiated messages over a persistent GET stream.** Only the
  GET-side stream and resume tokens would ever need a session, and both
  go with the rejected streaming idea.
- **Cross-request state** (progress notifications tied to a call,
  sampling results, roots). CCMCP declares no such capability.
- **Spec session lifecycle** (`Mcp-Session-Id` header echo, `404` on
  unknown sessions, `DELETE` for termination). With no sessions, the
  spec's own posture applies: `GET` and `DELETE` on the endpoint answer
  `405 Method Not Allowed`.

Statelessness also sidesteps a framework interaction worth recording:
Laravel saves the session *after* the handler returns and *before* the
response body is sent, so any streaming work would have to keep session
mutations in the handler. A stateless endpoint never touches that
machinery — and the session middleware belongs to the `web` group
regardless, which this endpoint will not be in.

Revisit only if a capability that needs server state is added.

## Content negotiation

MCP clients send `Accept: application/json, text/event-stream` on POST.
A server may answer either type.

**Decision: JSON-only — settled, not a placeholder.** The endpoint
always answers `Content-Type: application/json` with a single JSON-RPC
response frame. SSE was considered and rejected along with sessions:
the endpoint has no long-running work to stream, so `text/event-stream`
responses, the GET stream, and resume semantics are out of scope
permanently, not pending. (The framework does offer streaming APIs —
`laravel::http::Streamed`, `laravel::http::sse::EventStream`, per
`responses.md` — should that ever change, but nothing planned will
need them.)

Because the answer is always JSON, there is nothing to negotiate:
no `406`, no `Vary`. The framework's negotiation helpers
(`request.prefers(..)`, `request.wants_json()` — `requests.md`, content
negotiation) go unused.

## Endpoint path

**Decision: `POST /api/mcp`**, defined in `src/routes/api.rs`.

- The `api` group prepends `/api` to every URI in that file and runs
  routes stateless (`routing.md`), which matches the stateless decision
  above and keeps the endpoint out of the session/CSRF machinery of the
  `web` group (`PreventRequestForgery` is a `web`-group middleware; the
  `api` group carries no CSRF token requirement, so MCP clients need no
  token dance).
- The `/api` prefix leaves room for later subpaths without colliding
  with the Inertia web surface.
- The default CORS policy already covers `api/*` (see [CORS](#cors)).

`GET` and `DELETE` on the path answer `405` while the server is
stateless (see above).

## Error mapping

STDIO already settled the tool-level half (issue #10, merged; the split
is documented in `src/mcp/handler.rs`): *failures of the protocol* are
JSON-RPC errors; *failures of the tool* — arguments that do not fit the
schema — are `isError: true` results, because the tool ran and is
reporting bad input back to the model. HTTP aligns with that split
exactly; it does not reopen it. What HTTP adds is only the transport
status for each case:

| Failure | JSON-RPC code | HTTP status |
| --- | --- | --- |
| Content type is not `application/json` | — | `415` |
| Body is not valid JSON | `-32700` parse error | `400` |
| Body unreadable for other reasons | `-32700` parse error | `400` |
| Valid JSON, not a JSON-RPC request object | `-32600` invalid request | `200` |
| Unknown method | `-32601` method not found | `200` |
| `tools/call` naming no tool / an unknown tool | `-32602` invalid params | `200` |
| Tool arguments that fail the schema | — (an `isError: true` *result*) | `200` |
| Unexpected internal failure | `-32603` internal error | `200` |
| Body over the size limit | — | `413` (framework-generated, before routing) |
| `GET` / `DELETE` on the endpoint | — | `405` |
| A frame that owes no reply (a bare notification) | — | `202`, empty body |

The reasoning for `200` on JSON-RPC errors: once the envelope parsed,
the JSON-RPC layer owns the semantics, and the error object travels in
the response body — this is how the reference clients expect to read
results. Only the pre-JSON-RPC rejections (`415`, `-32700`, limits,
method not allowed) surface as HTTP errors. The one place the framework
would otherwise leak its own shape — the invalid-JSON `400` — is
converted to `-32700` by the middleware ([Raw body
access](#raw-body-access)), so nothing on this endpoint ever returns the
`{ "message": … }` error JSON.

Core spec diagnostics stay the payload, never errors — unchanged from
STDIO.

## Framing reuse

**Decision: reuse `src/mcp/handler.rs::handle_frame` directly.** No
extraction into a shared module needs to land first, and the design does
not depend on #23.

`handle_frame(frame: &str, config: &Config) -> Option<Value>` is already
transport-agnostic: it lives beside `stdio.rs`, not inside it; it takes a
raw frame string; and it owns every protocol verdict — parse failure,
version negotiation, unknown methods, the `isError` split, and the
rejection of array frames (batch requests were dropped from the
specification). The HTTP handler is a thin adapter: read `content()`,
decode UTF-8, call `handle_frame`, serialize the returned frame (or send
`202 Accepted` with an empty body when it returns `None`).

Two small wiring notes for the implementation, not design risks:

- `mod handler` is private in `src/mcp/mod.rs`; the HTTP adapter needs
  it `pub(crate)` or re-exported.
- A notification frame returns `None`, so the transport owes no response
  frame. The shipped posture is an empty `202 Accepted`, pinned by
  `a_bare_notification_gets_an_accepted_reply` in `tests/mcp.rs`; MCP
  clients rarely POST bare notifications.

If #23 later extracts framing into a shared module, that is a mechanical
move over this same function; nothing in the HTTP design blocks on it.

## Body limits

**Posture: keep the framework defaults; add no per-route `LimitBody`.**
A JSON or form body read into memory is capped at 2 MB by default, and a
JSON body's cumulative key length is capped at ten times the limit, with
`413` returned before routing (`middleware.md`, body size). Conventional
Commits messages are kilobytes; the defaults are generous headroom
against arbitrary-JSON abuse on a public endpoint, and the `413` needs
no MCP-side handling (it precedes middleware and handler). Raise or
lower only with evidence.

## CORS

**Posture: no change.** The repository already configures `cors` for
`api/*` with any origin, any method, any header, and no credentials
(`src/config/cors.rs`), and an endpoint under `/api` is covered by it
out of the box (`routing.md`, CORS: "By default, any origin may call
routes under `api/*`"). Most MCP clients are non-browser processes and
never preflight; browser-based clients benefit from the open policy. The
Inertia middleware is a `web`-group concern and does not apply. Revisit
origins and `credentials` together with any future authentication —
they are only meaningful once the endpoint has an identity concept.

## Open questions

Recorded during the spike. Items 1, 3, and 4 are settled by the
implementation (#24); they stay here because the reasoning is still the
reasoning.

1. **No live probe** — *settled.* The spike confirmed the raw-body flow
   from the 0.2.0 source and docs but ran no request against it. The
   implementation opened with the feature test it called for
   (`a_malformed_json_body_gets_a_parse_error` in `tests/mcp.rs`) and the
   flow is confirmed by a running server.
2. **Distinguishing load failures inside middleware.** `Error` exposes
   no public status getter (only a builder `status(..)`), so telling
   "invalid JSON" from "body unreadable" would mean inspecting the error
   chain. The mapping the spike recommended — both are `400` + `-32700`
   — is what shipped, so the distinction stays unnecessary.
3. **`415` for non-JSON content types** — *settled: `415` ships.* The
   MCP specification says a server *should* reject a POST whose content
   type is not `application/json` with `415`. The spike leaned the other
   way, letting the raw bytes through to `handle_frame` on the argument
   that its `-32700`/`-32600` verdict is more diagnostic. The
   implementation takes the strict-conformance path instead:
   `json_body` refuses a foreign content type with an empty `415` before
   reading the body, and `-32700` is reserved for a body that names
   `application/json` and is not valid JSON. Pinned by
   `a_foreign_content_type_is_refused`.
4. **Authentication** — *settled: none.* CCMCP ships unauthenticated and
   does not anticipate authenticated usage, so there is no token check
   and no identity concept. Deployment-level protection belongs to
   whatever hosts the endpoint. The CORS `credentials: false` posture
   above follows from that. See the README's non-goals.
