# Diagnostics reference

Every finding CCMCP reports is a diagnostic: a stable **code**, a **severity**,
a **location**, and a human-readable **message**. Diagnostics are data, not
decisions — CCMCP never rewrites the message and never decides what a finding
should cost you. Failing a pipeline, printing a warning, blocking a merge, or
ignoring the lot is the caller's call.

```json
{
  "code": "CC102",
  "severity": "warning",
  "location": "Subject",
  "message": "The subject is 52 characters, over the 50 character soft limit."
}
```

| Field | Meaning |
|---|---|
| `code` | A stable `CCnnn` identifier. Consumers match on these. |
| `severity` | `error`, `warning`, or `info` — always the code's own severity. |
| `location` | The part of the message to look at (see [Locations](#locations)). |
| `message` | An explanation, specific enough to act on. |

## Severities

Severity belongs to the code, not to the call site, so one rule can never
report the same problem at two different strengths.

| Severity | Meaning |
|---|---|
| `error` | The message does not conform to the specification. |
| `warning` | The message conforms, but a reader or tool is likely to be misled. |
| `info` | Worth knowing, and conformant as far as the specification goes. |

## Codes

Codes are a stable public API: consumers match on them, so a published
code keeps its number, its severity, and its meaning. Numbers are grouped
by the part of the message they describe, and empty ranges are reserved for
parts that have no rule yet, so adding a rule never renumbers an existing
one.

| Range | Part of the message |
|---|---|
| `CC0xx` | Structure: blank lines between the header, body, and footers |
| `CC1xx` | Header: type, subject, and the breaking-change marker |
| `CC2xx` | Body (reserved) |
| `CC3xx` | Footers |
| `CC4xx` | Trailers, e.g. `Co-authored-by` |

| Code | Severity | Meaning |
|---|---|---|
| `CC001` | error | Content follows the header without a blank line. |
| `CC002` | warning | Footer block is not separated from the body by a blank line. |
| `CC100` | error | No `type:` prefix. |
| `CC101` | error | Empty subject. |
| `CC102` | warning | Subject is over `options.subject_soft_limit` (50 by default). |
| `CC103` | error | Subject is over `options.subject_hard_limit` (72 by default). |
| `CC110` | info | `!` marker with no `BREAKING CHANGE` footer. |
| `CC111` | info | `BREAKING CHANGE` footer with no `!` marker. |
| `CC300` | error | Footer token is empty or contains whitespace. |
| `CC301` | error | Breaking-change footer is not spelled in uppercase. |
| `CC302` | warning | Footer has an empty value. |
| `CC400` | warning | Co-author is neither `Name <email>` nor a bare email. |

## Locations

`location` names a field of the message rather than a span of text. The parser
is deliberately tolerant and keeps no offsets, and a diagnostic pointing at a
guessed range would be less useful than one naming the field to fix.

| Location | Serializes as | Points at |
|---|---|---|
| `Message` | `"Message"` | The message as a whole |
| `Header` | `"Header"` | The header line: type, scope, and `!` |
| `Subject` | `"Subject"` | The subject |
| `Footer(i)` | `{"Footer": i}` | The `i`th footer |
| `Coauthor(i)` | `{"Coauthor": i}` | The `i`th `Co-authored-by` trailer |

The index is an index into the `footers` or `coauthors` array of the `parsed`
model in the same response, so a consumer can always resolve a diagnostic back
to the piece of the message it describes.

## Ordering

Diagnostics arrive in a stable order, and a consumer may rely on it:

1. Structural notes from the raw message, in the order the parser found them
   (`CC001`, `CC002`).
2. Header findings — `CC100`, `CC101`, then `CC102` or `CC103`.
3. The breaking-change agreement — `CC110` or `CC111`.
4. Footer findings, in the order the footers are listed.
5. Trailer findings, in the order the trailers are listed.

## Tuned codes

`CC102` and `CC103` are the only codes whose threshold moves. Both measure the
trimmed subject in characters, and they are independent: a subject over the
hard limit reports only `CC103`, so raising the soft limit above the hard one
changes nothing.

| Source | How |
|---|---|
| Per call | `options.subject_soft_limit` / `options.subject_hard_limit` |
| Environment | `CCMCP_SUBJECT_SOFT_LIMIT` / `CCMCP_SUBJECT_HARD_LIMIT` |
| Default | `50` / `72` |

A call's `options` win over the environment, and an unset or non-positive
environment value falls back to the default.

## Source of truth

The tables above are transcribed from the `## Codes` section of the module
documentation in
[the validator's source](../crates/ccmcp-core/src/validate.rs),
not written independently. That comment is the contract: if this page and the
comment ever disagree, the comment is right and this page is wrong.
