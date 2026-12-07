# The `format_and_validate` MCP tool

Both transports (Streamable HTTP and STDIO) expose exactly one tool that
funnels into the service layer in `crates/ccmcp-core/src/service.rs`. This
document is the contract those transports implement; the service layer
itself carries no transport types.

- **Name:** `format_and_validate`
- **Description:** Format a Conventional Commits message and report
  diagnostics without ever changing the message's meaning. Accept either
  discrete fields (`type`, `scope`, `subject`, `body`, `footers`,
  `coauthors`), a raw `message`, or both — supplied fields replace their
  counterpart in the parsed message.

## Input schema

The schema mirrors the service request field for field; nothing the service
ignores appears here, and nothing the service accepts is missing.
`additionalProperties: false` makes the tool reject unknown fields rather
than silently drop them.

```json
{
  "name": "format_and_validate",
  "description": "Format a Conventional Commits message and report spec diagnostics. Pass discrete fields (type, scope, subject, body, footers, coauthors), a raw message, or both; supplied fields override the parsed message's counterpart. Set validate_only to skip formatting.",
  "inputSchema": {
    "type": "object",
    "additionalProperties": false,
    "properties": {
      "message": {
        "type": "string",
        "description": "A full, raw commit message. Parsed as the base of the model."
      },
      "type": {
        "type": "string",
        "description": "Change type, e.g. feat, fix, test. Overrides the parsed type."
      },
      "scope": {
        "type": "string",
        "description": "Scope without parentheses. Overrides the parsed scope."
      },
      "breaking": {
        "type": "boolean",
        "description": "Whether the change is marked breaking (!). Overrides the parsed marker."
      },
      "subject": {
        "type": "string",
        "description": "Imperative summary. Overrides the parsed subject."
      },
      "body": {
        "type": "string",
        "description": "Free-form description. Overrides the parsed body."
      },
      "footers": {
        "type": "array",
        "description": "Footer trailers. Replaces the parsed footers.",
        "items": {
          "type": "object",
          "additionalProperties": false,
          "required": ["token", "value"],
          "properties": {
            "token": { "type": "string", "description": "Footer token, e.g. BREAKING CHANGE." },
            "value": { "type": "string", "description": "Value after the colon." }
          }
        }
      },
      "coauthors": {
        "type": "array",
        "description": "Co-authored-by trailers. Replaces the parsed co-authors.",
        "items": {
          "type": "object",
          "additionalProperties": false,
          "required": ["value"],
          "properties": {
            "value": {
              "type": "string",
              "description": "Trailer value as written, e.g. Ada Lovelace <ada@example.com>."
            },
            "name": { "type": "string", "description": "Display name, when present." },
            "email": { "type": "string", "description": "Email address, when present." }
          }
        }
      },
      "validate_only": {
        "type": "boolean",
        "default": false,
        "description": "Skip formatting; formatted comes back null."
      },
      "options": {
        "type": "object",
        "additionalProperties": false,
        "description": "Subject length limits for validation.",
        "properties": {
          "subject_soft_limit": {
            "type": "integer",
            "minimum": 1,
            "default": 50,
            "description": "Subject length that earns a warning (CC102)."
          },
          "subject_hard_limit": {
            "type": "integer",
            "minimum": 1,
            "default": 72,
            "description": "Subject length that earns an error (CC103)."
          }
        }
      }
    }
  }
}
```

Every property is optional. An empty request is still valid: the response
reports `CC100` (no type) and `CC101` (empty subject) as diagnostics rather
than failing the call.

## Output shape

The response is the serialized service response:

```json
{
  "formatted": "feat(api)!: drop the legacy route\n\nThe route is replaced by /v2/widgets.\n\nBREAKING CHANGE: /v1/widgets is gone",
  "parsed": {
    "header": { "type": "feat", "scope": "api", "breaking": true, "subject": "drop the legacy route" },
    "body": "The route is replaced by /v2/widgets.",
    "footers": [{ "token": "BREAKING CHANGE", "value": "/v1/widgets is gone" }]
  },
  "diagnostics": [
    { "code": "CC102", "severity": "warning", "location": "Subject", "message": "..." }
  ]
}
```

| Field | Type | Notes |
|---|---|---|
| `formatted` | string or null | The formatted message, or `null` when `validate_only` was set. No trailing newline. |
| `parsed` | object | The parsed model after the request's fields were applied: `header` (`type?`, `scope?`, `breaking?`, `subject`), `body?`, `footers?[]` (`token`, `value`), `coauthors?[]` (`value`, `name?`, `email?`). |
| `diagnostics` | array | Omitted when empty. Each entry: `code` (`CCnnn`), `severity` (`error` / `warning` / `info`), `location`, `message` (a human-readable explanation). |

`location` names the part of the message to look at. Message-level and
header-level locations are plain strings — `"Message"`, `"Header"`,
`"Subject"` — and a footer or trailer location carries its index as an
object: `{"Footer": 1}` or `{"Coauthor": 0}`, indexing into the `footers`
or `coauthors` array of the same response's `parsed` model. Every code,
its severity, and what triggers it are listed in
[`diagnostics.md`](diagnostics.md).

Parse notes are not exposed separately: the structural notes they carry are
already reported as diagnostics (`CC001`, `CC002`), and the remaining one
(`MissingType`) is covered by `CC100`, so a separate notes list would only
duplicate the diagnostics array.