//! Tolerant parser for Conventional Pull Requests.
//!
//! This is the PR mirror of [`crate::parse`]: it extracts what is clearly
//! present, records ambiguity as [`PullRequestNote`]s for a future validator
//! to report on, and never fails or rewrites the input. A PR title is a
//! Conventional Commits header, so the header split, footer-region walk, and
//! trailer machinery are shared with the commit parser through its
//! `pub(crate)` helpers; only what is genuinely PR-shaped lives here — the
//! `Draft:` title prefix, the `Token #value` footer separator, and the
//! `##`-sectioned description.

use crate::parse;
use crate::pull_request::{Description, PullRequest, Section};

/// A parsed pull request plus notes about what the parser had to guess at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ParsedPullRequest {
    /// The extracted pieces. Always present, even for a malformed request.
    pub pull_request: PullRequest,
    /// Ambiguities and structural gaps, in the order they were found.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub notes: Vec<PullRequestNote>,
}

/// Something the parser could not resolve cleanly.
///
/// These are inputs to validation, not errors: parsing always succeeds.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum PullRequestNote {
    /// The title line had no `type: subject` structure.
    MissingType,
    /// The description followed the title without a blank line.
    MissingBlankLineAfterTitle,
    /// A footer block was not separated from the description by a blank line.
    MissingBlankLineBeforeFooters,
    /// The description carried prose but no `##` section headings.
    MissingSectionHeadings,
}

const DRAFT_PREFIX: &str = "draft:";

/// Extract a [`PullRequest`] from a raw pull request text.
pub fn parse_pull_request(input: &str) -> ParsedPullRequest {
    // Trailing whitespace per line is not content, and this also folds CRLF.
    let lines: Vec<&str> = input.split('\n').map(str::trim_end).collect();

    let Some(title_index) = lines.iter().position(|line| !line.is_empty()) else {
        return ParsedPullRequest::default();
    };

    let mut notes = Vec::new();
    let (title, draft) = split_draft_prefix(lines[title_index]);
    let (header, has_colon) = parse::header_parts(title);
    if !has_colon {
        notes.push(PullRequestNote::MissingType);
    }

    let rest = &lines[title_index + 1..];

    if rest.first().is_some_and(|line| !line.is_empty()) {
        notes.push(PullRequestNote::MissingBlankLineAfterTitle);
    }

    let footer_start = parse::footer_region_start(rest, &looks_like_pr_footer);
    let (footers, coauthors) = parse::parse_trailers(&rest[footer_start..], split_pr_footer);

    // Footer block glued straight to the description. Index 0 is the "no
    // blank line after the title" case, which is already noted above, and a
    // request with no footer region at all has nothing to separate.
    if footer_start >= 2 && footer_start < rest.len() && !rest[footer_start - 1].is_empty() {
        notes.push(PullRequestNote::MissingBlankLineBeforeFooters);
    }

    let description = description_of(&rest[..footer_start], &mut notes);

    ParsedPullRequest {
        pull_request: PullRequest {
            header,
            draft,
            description,
            footers,
            coauthors,
        },
        notes,
    }
}

/// Peel the `Draft:` prefix platforms without a draft feature allow.
///
/// The spec says tooling MUST ignore the prefix when validating the title,
/// so it is removed before the header split — otherwise `Draft` would be
/// read as the commit type. The match is case-insensitive, for the same
/// reason the spec forbids case-sensitive handling of the units.
fn split_draft_prefix(line: &str) -> (&str, bool) {
    if line.len() > DRAFT_PREFIX.len() && line[..DRAFT_PREFIX.len()].eq_ignore_ascii_case(DRAFT_PREFIX) {
        (line[DRAFT_PREFIX.len()..].trim_start(), true)
    } else {
        (line, false)
    }
}

/// Split the description into its preamble and `##`-headed sections.
///
/// Section bodies are kept verbatim, so a later formatter can re-emit the
/// Markdown without changing meaning. Prose without any heading is kept as
/// the preamble and noted, since the spec requires sections.
fn description_of(lines: &[&str], notes: &mut Vec<PullRequestNote>) -> Option<Description> {
    let mut preamble: Vec<&str> = Vec::new();
    let mut sections: Vec<Section> = Vec::new();
    // The section being collected: heading plus the lines under it.
    let mut current: Option<(String, Vec<&str>)> = None;

    for line in lines {
        match section_heading(line) {
            Some(heading) => {
                if let Some((heading, body)) = current.take() {
                    sections.push(Section {
                        heading,
                        content: join(&body),
                    });
                }
                current = Some((heading.to_string(), Vec::new()));
            }
            None => match &mut current {
                Some((_, body)) => body.push(line),
                None => preamble.push(line),
            },
        }
    }
    if let Some((heading, body)) = current {
        sections.push(Section {
            heading,
            content: join(&body),
        });
    }

    let preamble = trim_block(&preamble);
    let has_content = preamble.is_some() || !sections.is_empty();

    if !has_content {
        return None;
    }
    if sections.is_empty() {
        notes.push(PullRequestNote::MissingSectionHeadings);
    }

    Some(Description { preamble, sections })
}

/// The heading text of a level-two (`##`) heading line, or `None`.
///
/// Only ATX headings with a space after the markers count, so `###` nests
/// inside the section above it and `##Heading` stays prose, matching how
/// Markdown itself reads them.
fn section_heading(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("##")?;
    rest.chars().next()?.is_whitespace().then(|| rest.trim())
}

/// Join collected lines, dropping blank lines around the block.
fn join(lines: &[&str]) -> String {
    trim_block(lines).unwrap_or_default()
}

fn trim_block(lines: &[&str]) -> Option<String> {
    let first = lines.iter().position(|line| !line.is_empty())?;
    let last = lines.iter().rposition(|line| !line.is_empty())?;
    Some(lines[first..=last].join("\n"))
}

/// Whether a line has the shape of a CPR footer trailer.
fn looks_like_pr_footer(line: &str) -> bool {
    split_pr_footer(line).is_some()
}

/// Split a CPR footer line, or `None` when the line is not one.
///
/// The spec allows two separators: the commit trailer's `Token: value`, and
/// `Token #value` (as in `Closes #482`). The colon form is tried first, so a
/// value that itself contains ` #` — `Refs: 7 #related` — is not cut in half.
fn split_pr_footer(line: &str) -> Option<(&str, &str)> {
    if let Some(trailer) = parse::split_trailer(line) {
        return Some(trailer);
    }

    let (token, value) = line.split_once(" #")?;
    let token = token.trim_end();

    // The token must be a single word (the exception `BREAKING CHANGE` has no
    // space to split on here), which is also what keeps prose like
    // "the fix #12 landed" out of the footer set.
    parse::is_footer_token(token).then(|| (token, value.trim_start()))
}
