# Examples

Every payload below is a real response from the server, not a hand-written
illustration. Each example shows the `tools/call` frame a client sends and the
payload that comes back in `result.content[0].text`, pretty-printed. The
commit-message examples use `format_and_validate`; the pull request examples
use `format_and_validate_pull_request`.

The tool contracts themselves — every input field and its meaning — live in
[`mcp-tool.md`](mcp-tool.md); the diagnostics codes live in
[`diagnostics.md`](diagnostics.md).

## Structured input

Send the pieces in their fields and CCMCP assembles the message. This request
carries a breaking header, a body, a footer, and a co-author:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "format_and_validate",
    "arguments": {
      "type": "feat",
      "scope": "api",
      "breaking": true,
      "subject": "drop the legacy route",
      "body": "The /v1/widgets route is replaced by /v2/widgets, which pages and filters the same collection. Callers still on /v1 keep working until the next major release.",
      "footers": [
        {
          "token": "BREAKING CHANGE",
          "value": "/v1/widgets is gone in the next major release."
        },
        {
          "token": "Refs",
          "value": "#42"
        }
      ],
      "coauthors": [
        {
          "value": "Ada Lovelace <ada@example.com>"
        }
      ]
    }
  }
}
```

The response:

```json
{
  "formatted": "feat(api)!: drop the legacy route\n\nThe /v1/widgets route is replaced by /v2/widgets, which pages and\nfilters the same collection. Callers still on /v1 keep working until the\nnext major release.\n\nBREAKING CHANGE: /v1/widgets is gone in the next major release.\nRefs: #42\nCo-authored-by: Ada Lovelace <ada@example.com>",
  "parsed": {
    "header": {
      "type": "feat",
      "scope": "api",
      "breaking": true,
      "subject": "drop the legacy route"
    },
    "body": "The /v1/widgets route is replaced by /v2/widgets, which pages and filters the same collection. Callers still on /v1 keep working until the next major release.",
    "footers": [
      {
        "token": "BREAKING CHANGE",
        "value": "/v1/widgets is gone in the next major release."
      },
      {
        "token": "Refs",
        "value": "#42"
      }
    ],
    "coauthors": [
      {
        "value": "Ada Lovelace <ada@example.com>"
      }
    ]
  }
}
```

`formatted` is the assembled message with no trailing newline; `parsed` is the
model CCMCP understood. Note that `coauthors[0]` carries only `value`: the
`name`/`email` split is something the *parser* produces, and a structured
request supplies the trailer as written.

No `diagnostics` key means nothing was found — the array is omitted rather
than sent empty.

## Raw-message input

Send one blob and CCMCP parses it, then formats and validates the result:

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "tools/call",
  "params": {
    "name": "format_and_validate",
    "arguments": {
      "message": "fix: correct the retry budget\n\nThe budget was reset per attempt, so a flapping caller could spend\nunbounded retries. It is now spent once per window.\n\nReviewed-by: Ada Lovelace <ada@example.com>"
    }
  }
}
```

The response:

```json
{
  "formatted": "fix: correct the retry budget\n\nThe budget was reset per attempt, so a flapping caller could spend\nunbounded retries. It is now spent once per window.\n\nReviewed-by: Ada Lovelace <ada@example.com>",
  "parsed": {
    "header": {
      "type": "fix",
      "subject": "correct the retry budget"
    },
    "body": "The budget was reset per attempt, so a flapping caller could spend\nunbounded retries. It is now spent once per window.",
    "footers": [
      {
        "token": "Reviewed-by",
        "value": "Ada Lovelace <ada@example.com>"
      }
    ]
  }
}
```

Here the parser *did* split the co-author, so `name` and `email` are present.
A raw message and discrete fields can be combined: each supplied field
replaces its counterpart in the parsed message.

## A response with diagnostics

A message with a missing blank line after the header, an over-long subject, a
`!` marker with no `BREAKING CHANGE` footer, and a malformed co-author:

```json
{
  "jsonrpc": "2.0",
  "id": 3,
  "method": "tools/call",
  "params": {
    "name": "format_and_validate",
    "arguments": {
      "message": "feat(cli)!: replace the flag parser with one that reads defaults\nThe old parser could not express a default value.\n\nCo-authored-by: someone"
    }
  }
}
```

The response:

```json
{
  "formatted": "feat(cli)!: replace the flag parser with one that reads defaults\n\nThe old parser could not express a default value.\n\nCo-authored-by: someone",
  "parsed": {
    "header": {
      "type": "feat",
      "scope": "cli",
      "breaking": true,
      "subject": "replace the flag parser with one that reads defaults"
    },
    "body": "The old parser could not express a default value.",
    "coauthors": [
      {
        "value": "someone"
      }
    ]
  },
  "diagnostics": [
    {
      "code": "CC001",
      "severity": "error",
      "location": "Message",
      "message": "The body starts on the line after the header; the specification requires one blank line between them."
    },
    {
      "code": "CC102",
      "severity": "warning",
      "location": "Subject",
      "message": "The subject is 52 characters, over the 50 character soft limit."
    },
    {
      "code": "CC110",
      "severity": "info",
      "location": "Header",
      "message": "The header is marked breaking with `!`, but no `BREAKING CHANGE` footer says what breaks."
    },
    {
      "code": "CC400",
      "severity": "warning",
      "location": {
        "Coauthor": 0
      },
      "message": "The co-author `someone` is neither `Name <email>` nor a bare email address."
    }
  ]
}
```

Diagnostics arrive in a stable order — structural notes first, then the
header, then the breaking-change agreement, then footers and trailers in the
order the message lists them — and `formatted` is produced regardless. Nothing
here stopped the call: a diagnostic is data, and the caller decides what it
means.

## `validate_only`

Set `validate_only` to skip formatting; `formatted` comes back `null` while
`parsed` and `diagnostics` are still produced:

```json
{
  "jsonrpc": "2.0",
  "id": 4,
  "method": "tools/call",
  "params": {
    "name": "format_and_validate",
    "arguments": {
      "message": "oops",
      "validate_only": true
    }
  }
}
```

```json
{
  "formatted": null,
  "parsed": {
    "header": {
      "subject": "oops"
    }
  },
  "diagnostics": [
    {
      "code": "CC100",
      "severity": "error",
      "location": "Header",
      "message": "The message has no type prefix; a Conventional Commits message opens with `type: `, e.g. `feat: `."
    }
  ]
}
```

## Pull request: structured input

`format_and_validate_pull_request` works the same way. Send the pieces in
their fields — title fields, a `##`-sectioned description, footers, and
co-authors — and CCMCP assembles the pull request:

```json
{
  "jsonrpc": "2.0",
  "id": 5,
  "method": "tools/call",
  "params": {
    "name": "format_and_validate_pull_request",
    "arguments": {
      "type": "feat",
      "scope": "api",
      "subject": "drop the legacy route",
      "description": {
        "sections": [
          {
            "heading": "Summary",
            "content": "The /v1/widgets route is replaced by /v2/widgets, which pages and filters the same collection. Callers still on /v1 keep working until the next major release."
          },
          {
            "heading": "Testing",
            "content": "`cargo test` and a live call against the staging endpoint."
          }
        ]
      },
      "footers": [
        {
          "token": "Closes",
          "value": "#42"
        }
      ],
      "coauthors": [
        {
          "value": "Ada Lovelace <ada@example.com>"
        }
      ]
    }
  }
}
```

The response:

```json
{
  "formatted": "feat(api): drop the legacy route\n\n## Summary\nThe /v1/widgets route is replaced by /v2/widgets, which pages and filters the same collection. Callers still on /v1 keep working until the next major release.\n\n## Testing\n`cargo test` and a live call against the staging endpoint.\n\nCloses: #42\nCo-authored-by: Ada Lovelace <ada@example.com>",
  "parsed": {
    "header": {
      "type": "feat",
      "scope": "api",
      "subject": "drop the legacy route"
    },
    "description": {
      "sections": [
        {
          "heading": "Summary",
          "content": "The /v1/widgets route is replaced by /v2/widgets, which pages and filters the same collection. Callers still on /v1 keep working until the next major release."
        },
        {
          "heading": "Testing",
          "content": "`cargo test` and a live call against the staging endpoint."
        }
      ]
    },
    "footers": [
      {
        "token": "Closes",
        "value": "#42"
      }
    ],
    "coauthors": [
      {
        "value": "Ada Lovelace <ada@example.com>"
      }
    ]
  }
}
```

As with the commit tool, `coauthors[0]` carries only `value`: a structured
request supplies the trailer as written, and only the parser splits `name`
and `email` out of it.

## Pull request: raw-text input

Send one blob in `pull_request` — title, description, and footers — and
CCMCP parses it, then formats and validates the result:

```json
{
  "jsonrpc": "2.0",
  "id": 6,
  "method": "tools/call",
  "params": {
    "name": "format_and_validate_pull_request",
    "arguments": {
      "pull_request": "fix(auth): correct the session expiry check\n\n## Summary\nSessions expired a minute early under clock skew, logging callers out mid-request. The comparison now allows a minute of slack.\n\n## Testing\n`cargo test auth` plus a manual login session that survives the skew window.\n\nCloses: #57\nCo-authored-by: Ada Lovelace <ada@example.com>"
    }
  }
}
```

The response:

```json
{
  "formatted": "fix(auth): correct the session expiry check\n\n## Summary\nSessions expired a minute early under clock skew, logging callers out mid-request. The comparison now allows a minute of slack.\n\n## Testing\n`cargo test auth` plus a manual login session that survives the skew window.\n\nCloses: #57\nCo-authored-by: Ada Lovelace <ada@example.com>",
  "parsed": {
    "header": {
      "type": "fix",
      "scope": "auth",
      "subject": "correct the session expiry check"
    },
    "description": {
      "sections": [
        {
          "heading": "Summary",
          "content": "Sessions expired a minute early under clock skew, logging callers out mid-request. The comparison now allows a minute of slack."
        },
        {
          "heading": "Testing",
          "content": "`cargo test auth` plus a manual login session that survives the skew window."
        }
      ]
    },
    "footers": [
      {
        "token": "Closes",
        "value": "#57"
      }
    ],
    "coauthors": [
      {
        "value": "Ada Lovelace <ada@example.com>",
        "name": "Ada Lovelace",
        "email": "ada@example.com"
      }
    ]
  }
}
```

Here the parser *did* split the co-author, so `name` and `email` are present.
A raw pull request and discrete fields can be combined: each supplied field
replaces its counterpart in the parsed pull request.

## Pull request: a breaking change

A breaking title (`!`) is expected to carry a `## Breaking Changes` section.
This request also shows the description's `preamble` — prose before the first
section heading — coming back verbatim in the formatted output:

```json
{
  "jsonrpc": "2.0",
  "id": 7,
  "method": "tools/call",
  "params": {
    "name": "format_and_validate_pull_request",
    "arguments": {
      "type": "feat",
      "scope": "mcp",
      "breaking": true,
      "subject": "drop the legacy HTTP transport",
      "description": {
        "preamble": "This removes the last caller of the deprecated transport adapter.",
        "sections": [
          {
            "heading": "Summary",
            "content": "The legacy adapter is replaced by the Streamable HTTP endpoint shipped in 0.4."
          },
          {
            "heading": "Breaking Changes",
            "content": "Clients configured with the legacy adapter must move to `POST /api/mcp`."
          },
          {
            "heading": "Testing",
            "content": "`cargo test -p ccmcp --lib` and a replay of the old adapter tests over the new endpoint."
          }
        ]
      },
      "footers": [
        {
          "token": "BREAKING CHANGE",
          "value": "The legacy transport adapter is gone; configure `POST /api/mcp` instead."
        }
      ]
    }
  }
}
```

The response:

```json
{
  "formatted": "feat(mcp)!: drop the legacy HTTP transport\n\nThis removes the last caller of the deprecated transport adapter.\n\n## Summary\nThe legacy adapter is replaced by the Streamable HTTP endpoint shipped in 0.4.\n\n## Breaking Changes\nClients configured with the legacy adapter must move to `POST /api/mcp`.\n\n## Testing\n`cargo test -p ccmcp --lib` and a replay of the old adapter tests over the new endpoint.\n\nBREAKING CHANGE: The legacy transport adapter is gone; configure `POST /api/mcp` instead.",
  "parsed": {
    "header": {
      "type": "feat",
      "scope": "mcp",
      "breaking": true,
      "subject": "drop the legacy HTTP transport"
    },
    "description": {
      "preamble": "This removes the last caller of the deprecated transport adapter.",
      "sections": [
        {
          "heading": "Summary",
          "content": "The legacy adapter is replaced by the Streamable HTTP endpoint shipped in 0.4."
        },
        {
          "heading": "Breaking Changes",
          "content": "Clients configured with the legacy adapter must move to `POST /api/mcp`."
        },
        {
          "heading": "Testing",
          "content": "`cargo test -p ccmcp --lib` and a replay of the old adapter tests over the new endpoint."
        }
      ]
    },
    "footers": [
      {
        "token": "BREAKING CHANGE",
        "value": "The legacy transport adapter is gone; configure `POST /api/mcp` instead."
      }
    ]
  }
}
```

The `!` marker, the `Breaking Changes` section, and the `BREAKING CHANGE`
footer all agree, so nothing is reported — a diagnostic like `PR203` would
appear only if one of them were missing.

## Pull request: a response with diagnostics

A description with no `Testing` section comes back with a `PR202` warning;
`formatted` is still produced:

```json
{
  "jsonrpc": "2.0",
  "id": 8,
  "method": "tools/call",
  "params": {
    "name": "format_and_validate_pull_request",
    "arguments": {
      "type": "fix",
      "scope": "parser",
      "subject": "tolerate a trailing comma in footers",
      "description": {
        "sections": [
          {
            "heading": "Summary",
            "content": "A trailing comma after the last footer previously aborted the parse. It is now ignored."
          }
        ]
      }
    }
  }
}
```

The response:

```json
{
  "formatted": "fix(parser): tolerate a trailing comma in footers\n\n## Summary\nA trailing comma after the last footer previously aborted the parse. It is now ignored.",
  "parsed": {
    "header": {
      "type": "fix",
      "scope": "parser",
      "subject": "tolerate a trailing comma in footers"
    },
    "description": {
      "sections": [
        {
          "heading": "Summary",
          "content": "A trailing comma after the last footer previously aborted the parse. It is now ignored."
        }
      ]
    }
  },
  "diagnostics": [
    {
      "code": "PR202",
      "severity": "warning",
      "location": "Message",
      "message": "The description has no `Testing` section; it should explain how the change was verified, and may be omitted only when no verification applies."
    }
  ]
}
```

As with the commit tool, a diagnostic is data: the call succeeded and the
caller decides whether the warning blocks anything.

## When the call itself fails

A diagnostic is a payload, never an error. A call fails only when the request
itself is wrong.

Arguments that do not fit the schema — an unknown field, a `footers` entry
with no `value` — come back as a `result` carrying `isError: true`, because
the tool ran and is reporting bad input back to the model:

```json
{
  "jsonrpc": "2.0",
  "id": 9,
  "method": "tools/call",
  "params": {
    "name": "format_and_validate",
    "arguments": {
      "nonsense": true
    }
  }
}
```

```json
{
  "content": [
    {
      "type": "text",
      "text": "Invalid arguments: unknown field `nonsense`, expected one of `message`, `type`, `scope`, `breaking`, `subject`, `body`, `footers`, `coauthors`, `validate_only`, `options`."
    }
  ],
  "isError": true
}
```

Failures of the *protocol* — a malformed frame, an unknown method, a call
naming no tool or an unknown one — are JSON-RPC errors instead. The full
split, including the HTTP status each one carries, is in
[`mcp-http.md`](mcp-http.md#error-mapping).
