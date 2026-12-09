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
| `code` | A stable `CCnnn` or `PRnnn` identifier. Consumers match on these. |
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

Conventional Pull Request findings carry the `PRnnn` series, grouped the
same way. A CPR rule that is literally a CC rule reuses its `CCnnn` code: a
CPR title is a valid CC 1.0.0 header, and CPR footers are commit trailer
shapes.

| Range | Part of the pull request |
|---|---|
| `PR0xx` | Structure: blank lines and `##` section headings |
| `PR1xx` | Title: whole-title length, tracker keys, markers, and tags |
| `PR2xx` | Description: the `Summary`, `Testing`, and `Breaking Changes` sections |
| `PR3xx` | Footers (reserved: CPR footer shape rules reuse `CC3xx` and `CC4xx`) |

| Code | Severity | Meaning |
|---|---|---|
| `PR001` | error | Description follows the title without a blank line. |
| `PR002` | warning | Footer block is not separated from the description by a blank line. |
| `PR003` | error | Description carries prose but no `##` section headings. |
| `PR101` | warning | Whole title is over `options.subject_soft_limit` (50 by default). |
| `PR102` | error | Whole title is over `options.subject_hard_limit` (72 by default). |
| `PR110` | error | Title contains an issue tracker key, status marker, or tag. |
| `PR111` | error | The title's description ends with a period. |
| `PR200` | error | Pull request has no description. |
| `PR201` | error | Description has no `Summary` section. |
| `PR202` | warning | Description has no `Testing` section. |
| `PR203` | error | Title is marked breaking but there is no `Breaking Changes` section. |

The `Draft:` title prefix is never reported: the specification says tooling
must ignore it, and the parser sets it aside before the title is judged.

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

Pull request diagnostics reuse these locations: `Message` points at the whole
request — including its description — and `Header` and `Subject` point at the
title.

## Ordering

Diagnostics arrive in a stable order, and a consumer may rely on it:

1. Structural notes from the raw message, in the order the parser found them
   (`CC001`, `CC002`).
2. Header findings — `CC100`, `CC101`, then `CC102` or `CC103`.
3. The breaking-change agreement — `CC110` or `CC111`.
4. Footer findings, in the order the footers are listed.
5. Trailer findings, in the order the trailers are listed.

For pull requests the same holds: structural notes (`PR001`, `PR002`,
`PR003`) come first, then title findings — `CC100`, `CC101`, then `PR101` or
`PR102`, then `PR110`, then `PR111` — then description findings (`PR200` on
its own, or `PR201`, `PR202`, `PR203`), then footer findings and trailer
findings in the order the request lists them.

## What is not checked

Some Conventional Pull Request rules are not decidable from the request text,
and CCMCP does not pretend otherwise:

| Rule | Why it is not checked |
|---|---|
| Imperative mood of the title description (SHOULD) | Mood needs a lexicon, not a shape check. |
| `Screenshots` section for UI changes (SHOULD) | Whether a change touches a user interface is not knowable from text. |
| Closing keywords name the resolved issue (MUST) | Which issue a pull request resolves is platform behavior, not text shape, so no `Closes`/`Fixes`/`Resolves` check is invented. |
| One logical change, reviewable size | Those rules judge the diff, not the request. |

The `PR110` detection is likewise shape-based: it catches bracketed tags
(`[WIP]`, in any case) and uppercase project-key tokens (`JIRA-123`), but it
cannot know every project's tracker format. Bracketed text whose `]` is
immediately followed by `(` is a Markdown link or image, not a tag, and a
bare issue number (`#123`) is none of the three the rule forbids; both stay
quiet.

## Tuned codes

`CC102`, `CC103`, `PR101`, and `PR102` are the codes whose threshold moves.
All measure in characters, and each pair is independent: over the hard limit
reports only `CC103` or `PR102`, so raising the soft limit above the hard one
changes nothing. `CC102` and `CC103` measure the trimmed subject of a commit
message; `PR101` and `PR102` measure the whole title of a pull request.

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

The tools that report these diagnostics are contracted in
[`mcp-tool.md`](mcp-tool.md); worked requests and the real responses that
carry these diagnostics are in [`examples.md`](examples.md).
