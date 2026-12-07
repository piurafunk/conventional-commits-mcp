---
name: conventional-commits
description: Derives Conventional Commits (v1.0.0) messages from a set of staged changes and splits work into reviewable commits. Use whenever committing, writing or reviewing a commit message, splitting a branch into commits, or changing the parser, formatter, or validator.
---

# Conventional Commits

This repository formats and validates Conventional Commits messages, so its own
history is the reference. Every commit here follows
[v1.0.0](https://www.conventionalcommits.org/en/v1.0.0/) exactly.

## Message structure

```text
[type][!][ (scope)]: subject

body

footers
```

`type` and `subject` are required. One blank line separates the subject from
the body and the body from the footers; the subject is a single line.

## Deriving a message from a change

Read the diff before writing anything.

1. **Survey the change**: `git status`, `git diff --staged --stat`, then the
   per-file diff. If the staged set covers more than one concern, it is almost
   certainly more than one commit — see *Splitting the work* below.
2. **Choose the type** from what the commit does to the project:

   | Type | Use when the commit… |
   |---|---|
   | `feat` | adds a capability a user of this repo can use (new MCP tool, diagnostic, CLI flag) |
   | `fix` | corrects behavior something already had |
   | `refactor` | restructures code with no behavior change |
   | `test` | adds or adjusts tests only |
   | `perf` | makes the same behavior faster or lighter |
   | `docs` | changes README, AGENTS.md, skills, or doc comments only |
   | `build` | changes Cargo manifests, lockfile, workspace layout, dependencies |
   | `ci` | changes `.github/workflows/` or runner configuration |
   | `style` | changes formatting only (`cargo fmt`, `vp check`), no logic |
   | `chore` | anything else that touches neither source nor tests |

   Ask what a user of the repository would notice. `feat` and `fix` cover most
   commits; if two types genuinely apply, the change should be split.
3. **Choose the scope** — the crate or area the change is about, lowercase and
   singular: `parser`, `formatter`, `validator`, `core`, `mcp`, `stdio`,
   `http`, `console`, `deps`. Omit the scope when the change spans the whole
   repository (scaffolding, CI, workspace-wide work) or when naming one would
   add nothing.
4. **Write the subject** in the imperative mood — "add", "reject", "honor",
   never "added", "adds", or "adding". State the outcome, not the mechanism or
   the file names. Target 50 characters (CCMCP warns above it); 72 is a hard
   limit. No trailing period.
5. **Write the body** when the diff cannot explain itself: the *why*, the bug
   or constraint behind the change, and any trade-off you took. Wrap at 72
   columns. Use complete sentences, and separate bullets with blank lines.
   Skip the body only for a genuinely self-evident one-line change.
6. **Add footers** last, each as `token: value`: `Co-authored-by:`, issue
   references (`Closes #14`), and `BREAKING CHANGE: <description>` for
   breaking changes — those also need `!` immediately after the type or scope.

## Splitting the work

Commits are the unit of review, and this repo merges rebase-only, so each one
must stand alone:

- Land related files together (a module plus its direct dependents), then the
  wiring that registers them (`mod` declarations, routes, workspace members),
  then the tests for that code, then any fixes testing or linting surfaced.
- Never commit code that does not compile or that fails the workspace checks;
  the commit that introduces a problem is the commit that fixes it.
- Never squash a mixed "feature + refactor + reformat" change into one message.
  Either split the commits or describe every distinct part honestly.

## Anti-patterns

- `git commit -m 'work'`, `wip`, `update`, `fix stuff` — no type, no scope, no
  why.
- A subject that enumerates the diff ("change lib.rs, add tests") instead of
  the outcome.
- A body that narrates the code line by line.
- Past or progressive tense in the subject.
- Wrapping the subject onto a second line, or letting it pass 72 characters.
- `--no-verify`, `--no-gpg-sign`, or amending away a hook failure.

## Example

```text
feat(validator): report subjects over 50 characters

A subject that only warns is easy to ignore, and CCMCP's callers need the
severity as data rather than as prose. Warn above 50 characters and error
above 72, both configurable, so consumers can decide how strict to be.

Closes #7

Co-authored-by: Someone <someone@example.com>
```

## Dogfooding

The CCMCP server in this repo is the canonical formatter and validator. Once
its MCP tools are implemented, send the assembled message through the server's
validation tool instead of re-checking the rules by hand, and act on the
diagnostics it returns.