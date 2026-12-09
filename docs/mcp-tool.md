# The MCP tools

Both transports (Streamable HTTP and STDIO) expose two tools that funnel into
the service layer in `crates/ccmcp-core/src`: `format_and_validate` for
commit messages (`service.rs`) and `format_and_validate_pull_request` for
pull requests (`pull_request/service.rs`). Clients pick the tool that matches
the unit of work in hand; each one is a thin adapter over its service entry
point, which itself carries no transport types.

This document is the contract those transports implement. Every JSON block
here is compared against the definition the server advertises, by tool name.

## `format_and_validate`

- **Name:** `format_and_validate`
- **Description:** Format a Conventional Commits message and report
  diagnostics without ever changing the message's meaning. Accept either
  discrete fields (`type`, `scope`, `subject`, `body`, `footers`,
  `coauthors`), a raw `message`, or both — supplied fields replace their
  counterpart in the parsed message.

### Input schema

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

### Output shape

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
## `format_and_validate_pull_request`

The pull request half of the same design, over the Conventional Pull
Request specification (v1.0.0-beta.1) instead of Conventional Commits.

- **Name:** `format_and_validate_pull_request`
- **Description:** Format a Conventional Pull Request and report diagnostics
  without ever changing its meaning. Accept either discrete fields (`type`,
  `scope`, `breaking`, `subject`, `draft`, `description`, `footers`,
  `coauthors`), a raw `pull_request`, or both — supplied fields replace their
  counterpart in the parsed pull request.

### Input schema

The schema mirrors `PullRequestServiceRequest` field for field. As with the
commit tool, `additionalProperties: false` makes the tool reject unknown
fields rather than silently drop them. There is no separate `title` field: a
full title goes through the raw `pull_request` text, so one input shape keeps
the per-field precedence rules predictable.

```json
{
  "name": "format_and_validate_pull_request",
  "description": "Format a Conventional Pull Request and report spec diagnostics. Pass discrete fields (type, scope, breaking, subject, draft, description, footers, coauthors), a raw pull request, or both; supplied fields override the parsed pull request's counterpart. Set validate_only to skip formatting.",
  "inputSchema": {
    "type": "object",
    "additionalProperties": false,
    "properties": {
      "pull_request": {
        "type": "string",
        "description": "A full, raw pull request: title, description, and footers. Parsed as the base of the model."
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
        "description": "Whether the title is marked breaking (!). Overrides the parsed marker."
      },
      "subject": {
        "type": "string",
        "description": "Title description, in the imperative and without a trailing period. Overrides the parsed subject."
      },
      "draft": {
        "type": "boolean",
        "description": "Whether the pull request is a draft. Overrides the `Draft:` title prefix the parser read from the raw text, and the formatter carries the merged flag back into that prefix."
      },
      "description": {
        "type": "object",
        "additionalProperties": false,
        "description": "The Markdown description, organized into `##` sections. Replaces the parsed description.",
        "properties": {
          "preamble": {
            "type": "string",
            "description": "Prose before the first section heading, when the description opens with prose rather than a section."
          },
          "sections": {
            "type": "array",
            "description": "The `##`-headed sections, in the order they appear. The specification asks for a `Summary` section, a `Testing` section unless no verification applies, and a `Breaking Changes` section when the title is marked breaking.",
            "items": {
              "type": "object",
              "additionalProperties": false,
              "required": ["heading", "content"],
              "properties": {
                "heading": {
                  "type": "string",
                  "description": "Heading text after the `##` markers, e.g. Summary. Compared case-insensitively."
                },
                "content": {
                  "type": "string",
                  "description": "Section body, verbatim Markdown. Blank lines inside are content, and nothing is reflowed."
                }
              }
            }
          }
        }
      },
      "footers": {
        "type": "array",
        "description": "Footer trailers, e.g. `Closes #123`. Replaces the parsed footers.",
        "items": {
          "type": "object",
          "additionalProperties": false,
          "required": ["token", "value"],
          "properties": {
            "token": { "type": "string", "description": "Footer token, e.g. Closes or BREAKING CHANGE." },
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
        "description": "Whole-title length limits for validation.",
        "properties": {
          "subject_soft_limit": {
            "type": "integer",
            "minimum": 1,
            "default": 50,
            "description": "Whole-title length that earns a warning (PR101)."
          },
          "subject_hard_limit": {
            "type": "integer",
            "minimum": 1,
            "default": 72,
            "description": "Whole-title length that earns an error (PR102)."
          }
        }
      }
    }
  }
}
```

Every property is optional. An empty request is still valid: the response
reports `CC100` (no type), `CC101` (empty subject), and `PR200` (no
description) as diagnostics rather than failing the call.

`options.subject_soft_limit` and `options.subject_hard_limit` move the whole
title limits for this tool — the specification measures title length against
the whole title, not the description after the colon — so `PR101` and `PR102`
are the codes whose thresholds they change. The defaults are the same 50/72
the commit tool uses, and both fall back to the server configuration
(`CCMCP_SUBJECT_SOFT_LIMIT` and `CCMCP_SUBJECT_HARD_LIMIT`) when a call omits
them.

### Output shape

The response is the serialized `PullRequestServiceResponse`:

```json
{
  "formatted": "feat(api): drop the legacy route\n\n## Summary\nThe route is replaced by `/v2/widgets`.\n\n## Testing\n`cargo test`\n\nCloses: #123",
  "parsed": {
    "header": { "type": "feat", "scope": "api", "breaking": false, "subject": "drop the legacy route" },
    "draft": false,
    "description": {
      "sections": [
        { "heading": "Summary", "content": "The route is replaced by `/v2/widgets`." },
        { "heading": "Testing", "content": "`cargo test`" }
      ]
    },
    "footers": [{ "token": "Closes", "value": "#123" }]
  },
  "diagnostics": [
    { "code": "PR111", "severity": "error", "location": "Subject", "message": "..." }
  ]
}
```

| Field | Type | Notes |
|---|---|---|
| `formatted` | string or null | The formatted pull request, or `null` when `validate_only` was set. No trailing newline. |
| `parsed` | object | The parsed model after the request's fields were applied: `header` (`type?`, `scope?`, `breaking?`, `subject`), `draft?`, `description?` (`preamble?`, `sections?[]` of `heading`, `content`), `footers?[]` (`token`, `value`), `coauthors?[]` (`value`, `name?`, `email?`). |
| `diagnostics` | array | Omitted when empty. Each entry: `code` (`CCnnn` or `PRnnn`), `severity` (`error` / `warning` / `info`), `location`, `message` (a human-readable explanation). |

`location` follows the same rule as the commit tool: plain strings for
message-, header-, and subject-level findings, and an object carrying an index
for a footer or trailer — `{"Footer": 1}`, `{"Coauthor": 0}` — indexing into
the `footers` or `coauthors` array of the same response's `parsed` model. The
`PRnnn` codes, their severities, and what triggers them are listed in
[`diagnostics.md`](diagnostics.md).

As with the commit tool, parse notes are not exposed separately: the
structural notes they carry are already reported as diagnostics (`PR001`,
`PR002`, `PR003`), and the remaining one (`MissingType`) is covered by
`CC100`, so a separate notes list would only duplicate the diagnostics array.
