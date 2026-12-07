# Examples

Every payload below is a real response from the server, not a hand-written
illustration. Each example shows the `tools/call` frame a client sends and the
payload that comes back in `result.content[0].text`, pretty-printed.

The tool contract itself — every input field and its meaning — lives in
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

## When the call itself fails

A diagnostic is a payload, never an error. A call fails only when the request
itself is wrong.

Arguments that do not fit the schema — an unknown field, a `footers` entry
with no `value` — come back as a `result` carrying `isError: true`, because
the tool ran and is reporting bad input back to the model:

```json
{
  "jsonrpc": "2.0",
  "id": 5,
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
