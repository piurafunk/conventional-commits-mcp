# MCP over HTTP: design notes

This document settles the design decisions for the Streamable HTTP
transport (issue #22). It began as a design spike; issue #24 implemented
the JSON-only slice described here, and the deferred decisions (sessions
and SSE streaming) belong to #25. The STDIO transport (`src/mcp/`) and
the tool contract (`docs/mcp-tool.md`) are the baseline every decision
below aligns with.

Framework citations refer to the docs bundled with `laravel-rust` 0.2.0
(`routing.md`, `handlers.md`, `requests.md`, `responses.md`,
`middleware.md`, `errors.md`) and to the `laravel-rust-http` 0.2.0 source.

## Decisions at a glance

| Question | Decision |
| --- | --- |
| Raw body access for `-32700` | Route middleware calls `load_input()` and intercepts the parse failure; the handler then reads exact bytes with `request.content()` (see [Raw body access](#raw-body-access)). |
| Sessions | **Stateless**: no `Mcp-Session-Id`, no `DELETE` termination (see [Stateless vs. session-bearing](#stateless-vs-session-bearing)). |
| Content negotiation | `application/json` responses only for now; SSE on POST and the GET stream land with #25 (see [Content negotiation](#content-negotiation)). |
| Endpoint path | `POST /api/mcp`, defined in `src/routes/api.rs` (see [Endpoint path](#endpoint-path)). |
| Error mapping | Same split as STDIO: protocol violations are JSON-RPC errors, tool failures are `isError` results (see [Error mapping](#error-mapping)). |
| Framing reuse | Reuse `handle_frame` as-is; no extraction needs to land first (see [Framing reuse](#framing-reuse)). |
| Body limit | Keep the framework default (`LimitBody`, 2 MB); no override (see [Body limits](#body-limits)). |
| CORS | Keep the existing `api/*` allow-any configuration; no change (see [CORS](#cors)). |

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
accepts without parsing. A malformed body sent with a foreign content
type therefore reaches the handler with its raw bytes intact, and
`handle_frame`'s own `-32700`/`-32600` verdict applies. The middleware
makes the two paths behave identically.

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
nothing for a session to hold: one tool, pure and stateless, funneling
into `service::format_and_validate`. `initialize` can answer with the
same static capability document on every call.

What statelessness gives up, concretely:

- **Server-initiated messages over a persistent GET stream.** Out of
  scope anyway until #25, and #25 can still stream SSE *as the POST
  response* without sessions; only the GET-side stream and resume
  tokens need a session.
- **Cross-request state** (progress notifications tied to a call,
  sampling results, roots). CCMCP declares no such capability.
- **Spec session lifecycle** (`Mcp-Session-Id` header echo, `404` on
  unknown sessions, `DELETE` for termination). With no sessions, the
  spec's own posture applies: `GET` and `DELETE` on the endpoint answer
  `405 Method Not Allowed`.

Statelessness also sidesteps a framework interaction worth recording:
Laravel saves the session *after* the handler returns and *before* the
response body is sent, so any future streaming work would have to keep
session mutations in the handler. A stateless endpoint never touches
that machinery — and the session middleware belongs to the `web` group
regardless, which this endpoint will not be in.

Revisit only if a capability that needs server state is added.

## Content negotiation

MCP clients send `Accept: application/json, text/event-stream` on POST.
A server may answer either type.

**Decision: JSON-only for the first HTTP slice.** The endpoint always
answers `Content-Type: application/json` with a single JSON-RPC
response frame. `text/event-stream` responses, the GET stream, and
resume semantics are deferred to #25, where the framework's streaming
APIs (`laravel::http::Streamed`, `laravel::http::sse::EventStream` —
both confirmed present in `responses.md`) come into play.

Because the answer is always JSON, there is nothing to negotiate yet:
no `406`, no `Vary`. When #25 arrives, the framework already offers the
negotiation helpers — `request.prefers(..)` and `request.wants_json()`
(`requests.md`, content negotiation) — so the switch is additive.

## Endpoint path

**Decision: `POST /api/mcp`**, defined in `src/routes/api.rs`.

- The `api` group prepends `/api` to every URI in that file and runs
  routes stateless (`routing.md`), which matches the stateless decision
  above and keeps the endpoint out of the session/CSRF machinery of the
  `web` group (`PreventRequestForgery` is a `web`-group middleware; the
  `api` group carries no CSRF token requirement, so MCP clients need no
  token dance).
- The `/api` prefix leaves room for later subpaths (#25 may add
  `/api/mcp` variants) without colliding with the Inertia web surface.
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
| Body is not valid JSON | `-32700` parse error | `400` |
| Body unreadable for other reasons | `-32700` parse error | `400` |
| Valid JSON, not a JSON-RPC request object | `-32600` invalid request | `200` |
| Unknown method | `-32601` method not found | `200` |
| `tools/call` naming no tool / an unknown tool | `-32602` invalid params | `200` |
| Tool arguments that fail the schema | — (an `isError: true` *result*) | `200` |
| Unexpected internal failure | `-32603` internal error | `200` |
| Body over the size limit | — | `413` (framework-generated, before routing) |
| `GET` / `DELETE` on the endpoint | — | `405` |

The reasoning for `200` on JSON-RPC errors: once the envelope parsed,
the JSON-RPC layer owns the semantics, and the error object travels in
the response body — this is how the reference clients expect to read
results. Only the pre-JSON-RPC rejections (`-32700`, limits, method
not allowed) surface as HTTP errors. The one place the framework would
otherwise leak its own shape — the invalid-JSON `400` — is converted to
`-32700` by the middleware ([Raw body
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
`204`-style silence — see below — when it returns `None`).

Two small wiring notes for the implementation, not design risks:

- `mod handler` is private in `src/mcp/mod.rs`; the HTTP adapter needs
  it `pub(crate)` or re-exported.
- A notification frame returns `None`, so the transport owes no response
  frame; the HTTP posture for a POST that carries only notifications
  (empty `202 Accepted`-style reply or an empty body) is an
  implementation detail to pin down with a test, since MCP clients rarely
  POST bare notifications.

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

Recorded rather than chased, per the spike's budget:

1. **No live probe.** The raw-body flow is confirmed from the 0.2.0
   source and docs at the citations above, but no request was ever run
   against it in this spike. The first implementation step must be a
   feature test proving the middleware intercepts malformed JSON into
   `-32700`.
2. **Distinguishing load failures inside middleware.** `Error` exposes
   no public status getter (only a builder `status(..)`), so telling
   "invalid JSON" from "body unreadable" would mean inspecting the error
   chain. The recommended mapping — both are `400` + `-32700` — makes
   the distinction unnecessary today.
3. **`415` for non-JSON content types.** The MCP specification says a
   server *should* reject a POST whose content type is not
   `application/json` with `415`. This design instead lets the raw bytes
   through to `handle_frame`, whose `-32700`/`-32600` verdict is more
   diagnostic than a bare `415`. If strict spec conformance is wanted,
   the middleware can add the check cheaply — worth a user decision, not
   an implementation one.
4. **Authentication.** Out of scope for this spike and unasked in the
   issue, but a public endpoint that executes nothing yet accepts
   arbitrary JSON may eventually want a token check. It interacts with
   the CORS `credentials` posture above and should be its own decision.