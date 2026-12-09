//! Validation for Conventional Pull Requests.
//!
//! This is the pull request mirror of [`crate::validate`]: it reads a
//! [`PullRequest`], reports what does not conform to the
//! [Conventional Pull Request specification](https://conventionalpullrequest.org/en/v1.0.0-beta.1/),
//! and never rewrites it. Severities follow the spec's RFC 2119 keywords:
//! MUST violations are [`Severity::Error`], SHOULD violations are
//! [`Severity::Warning`]. Findings specific to pull requests carry `PRnnn`
//! codes; a rule that is literally a CC rule reuses its `CCnnn` code,
//! because a CPR title is a valid CC 1.0.0 header and CPR footers are commit
//! trailer shapes.
//!
//! ## Interpretations
//!
//! The spec measures title length against the whole title, while
//! [`Options`]' limits name the commit subject. The same limits (50/72 by
//! default) judge the whole CPR title here, with the CC split: over the soft
//! limit warns ([`Code::PrTitleOverSoftLimit`]), over the hard limit errors
//! ([`Code::PrTitleOverHardLimit`]) and suppresses the warning. The model
//! stores the title's pieces rather than the line as written, so the whole
//! title is reconstructed in its canonical shape for measuring and scanning.
//!
//! Rule 9 forbids issue tracker keys, status markers, and tags in the title.
//! Its categories are open, so detection is shape-based: a bracketed tag
//! (`[WIP]`, in any case) or an uppercase project-key token (`JIRA-123`).
//! Bracketed text whose `]` is immediately followed by `(` is a Markdown
//! link or image, not a tag, and a bare issue number (`#123`) is none of
//! the three; both stay quiet.
//!
//! ## What is not checked
//!
//! Some rules are not decidable from the request text, and CCMCP does not
//! pretend otherwise:
//!
//! * The imperative-mood SHOULD for the title description (Title rule 7) —
//!   mood needs a lexicon, not a shape check.
//! * The `Screenshots` guidance for UI changes (Description rule 5) —
//!   whether a change touches a user interface is not knowable from text.
//! * Which issues a pull request resolves (Footers rule 4) — whether a
//!   `Closes`/`Fixes`/`Resolves` footer names the right issue is platform
//!   behavior, not text shape, so no closing-keyword check is invented.
//! * The one-change and size rules (Scope and lifecycle) — they judge the
//!   diff, not the request.
//!
//! The `PR3xx` range stays reserved: no footer finding is specific enough to
//! CPR to earn a code of its own, so the footer shape rules reuse `CC3xx`
//! and `CC4xx` exactly as the commit validator does.

use crate::message::Header;
use crate::pull_request::{PullRequest, PullRequestNote, parse_pull_request};
use crate::validate::{Code, Diagnostic, Location, Options, coauthor_diagnostics, footer_diagnostics, report, trimmed};

/// Report everything about a structured pull request that does not conform.
///
/// The request is only read. Diagnostics come back in a stable order: the
/// title, then the description, then footers and trailers in the order the
/// request lists them.
#[must_use]
pub fn validate_pull_request(pull_request: &PullRequest, options: &Options) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    title_diagnostics(pull_request, options, &mut diagnostics);
    description_diagnostics(pull_request, &mut diagnostics);
    footer_diagnostics(&pull_request.footers, &mut diagnostics);
    coauthor_diagnostics(&pull_request.coauthors, &mut diagnostics);

    diagnostics
}

/// Parse raw pull request text and validate it in one step.
///
/// Structural problems only visible in the raw text — a missing blank line,
/// a description without section headings — come first, then the field-level
/// diagnostics from [`validate_pull_request`].
#[must_use]
pub fn validate_pull_request_text(input: &str, options: &Options) -> Vec<Diagnostic> {
    let parsed = parse_pull_request(input);
    let mut diagnostics: Vec<Diagnostic> = parsed.notes.iter().filter_map(diagnostic_for_pr_note).collect();

    diagnostics.extend(validate_pull_request(&parsed.pull_request, options));

    diagnostics
}

fn title_diagnostics(pull_request: &PullRequest, options: &Options, diagnostics: &mut Vec<Diagnostic>) {
    let header = &pull_request.header;

    if trimmed(header.r#type.as_deref()).is_none() {
        diagnostics.push(report(
            Code::MissingType,
            Location::Header,
            "The title has no type prefix; a Conventional Pull Request title is a \
             Conventional Commits header, e.g. `feat: `.",
        ));
    }

    let subject = header.subject.trim();

    if subject.is_empty() {
        diagnostics.push(report(
            Code::MissingSubject,
            Location::Subject,
            "The title has no description after the colon; a description is required.",
        ));

        return;
    }

    // Title rule 8 measures the whole title, not the description after the
    // colon, so CC102 and CC103 do not apply here.
    let length = title_text(header).chars().count();

    if length > options.subject_hard_limit {
        diagnostics.push(report(
            Code::PrTitleOverHardLimit,
            Location::Header,
            format!(
                "The title is {length} characters, over the {} character limit.",
                options.subject_hard_limit
            ),
        ));
    } else if length > options.subject_soft_limit {
        diagnostics.push(report(
            Code::PrTitleOverSoftLimit,
            Location::Header,
            format!(
                "The title is {length} characters, over the {} character soft limit.",
                options.subject_soft_limit
            ),
        ));
    }

    marker_diagnostics(header, diagnostics);

    if subject.ends_with('.') {
        diagnostics.push(report(
            Code::PrTitleEndsWithPeriod,
            Location::Subject,
            "The title's description ends with a period; a Conventional Pull Request \
             title description must not end with one.",
        ));
    }
}

fn description_diagnostics(pull_request: &PullRequest, diagnostics: &mut Vec<Diagnostic>) {
    let Some(description) = pull_request.description.as_ref() else {
        diagnostics.push(report(
            Code::PrMissingDescription,
            Location::Message,
            "The pull request has no description; the specification requires one, \
             written in Markdown and organized into `##` sections.",
        ));

        return;
    };

    // Heading matching is case-insensitive: the spec forbids tooling that
    // treats the units case-sensitively.
    let has_section = |name: &str| {
        description
            .sections
            .iter()
            .any(|section| section.heading.trim().eq_ignore_ascii_case(name))
    };

    if !has_section("Summary") {
        diagnostics.push(report(
            Code::PrMissingSummarySection,
            Location::Message,
            "The description has no `Summary` section; it must explain what the pull \
             request changes and why.",
        ));
    }
    if !has_section("Testing") {
        diagnostics.push(report(
            Code::PrMissingTestingSection,
            Location::Message,
            "The description has no `Testing` section; it should explain how the change \
             was verified, and may be omitted only when no verification applies.",
        ));
    }
    if pull_request.header.breaking && !has_section("Breaking Changes") {
        diagnostics.push(report(
            Code::PrMarkerWithoutBreakingSection,
            Location::Message,
            "The title is marked breaking with `!`, but the description has no \
             `Breaking Changes` section describing what breaks and how to migrate.",
        ));
    }
}

/// The diagnostic for a parse note, or `None` when a field-level rule already
/// reports the same problem.
///
/// A title with no `type: subject` structure parses to a header with no
/// type, so [`Code::MissingType`] covers it and a note-driven duplicate
/// would only report one defect twice.
pub(crate) fn diagnostic_for_pr_note(note: &PullRequestNote) -> Option<Diagnostic> {
    match note {
        PullRequestNote::MissingType => None,
        PullRequestNote::MissingBlankLineAfterTitle => Some(report(
            Code::PrMissingBlankLineAfterTitle,
            Location::Message,
            "The description starts on the line after the title; the specification \
             requires one blank line between them.",
        )),
        PullRequestNote::MissingBlankLineBeforeFooters => Some(report(
            Code::PrMissingBlankLineBeforeFooters,
            Location::Message,
            "The footers are not separated from the description by a blank line.",
        )),
        PullRequestNote::MissingSectionHeadings => Some(report(
            Code::PrDescriptionWithoutSections,
            Location::Message,
            "The description carries prose but no `##` section headings; the \
             specification requires the description to be organized into level-two \
             sections.",
        )),
    }
}

/// The title as one line, reconstructed from the model's parts.
///
/// The spec measures the whole title, but the model stores its pieces, so
/// the canonical `type(scope)!: description` shape is rebuilt here. The
/// `Draft:` prefix is not part of the title — the parser sets it aside, and
/// the spec says tooling must ignore it — and a title with no type is
/// measured on its description alone, since there is nothing else to
/// reconstruct.
fn title_text(header: &Header) -> String {
    let Some(r#type) = trimmed(header.r#type.as_deref()) else {
        return header.subject.trim().to_string();
    };
    let scope = header
        .scope
        .as_deref()
        .map(|scope| format!("({scope})"))
        .unwrap_or_default();
    let breaking = if header.breaking { "!" } else { "" };

    format!("{type}{scope}{breaking}: {}", header.subject.trim())
}

/// Report tracker keys, status markers, or tags in the title (rule 9).
///
/// One diagnostic per title, at the part the first marker sits in: the type
/// and scope belong to the header, the description to the subject.
fn marker_diagnostics(header: &Header, diagnostics: &mut Vec<Diagnostic>) {
    for (part, location) in [
        (header.r#type.as_deref(), Location::Header),
        (header.scope.as_deref(), Location::Header),
        (Some(header.subject.as_str()), Location::Subject),
    ] {
        let Some(marker) = part.and_then(first_marker) else {
            continue;
        };

        diagnostics.push(report(
            Code::PrTitleContainsMarkers,
            location,
            format!(
                "The title contains `{marker}`; issue tracker keys, status markers, \
                 and tags such as `[WIP]` or `JIRA-123` belong in the footers, not \
                 the title."
            ),
        ));

        return;
    }
}

/// The first marker-shaped token in a title part: a bracketed tag like
/// `[WIP]`, or an issue tracker key like `JIRA-123`.
fn first_marker(part: &str) -> Option<String> {
    let chars: Vec<char> = part.chars().collect();
    let mut index = 0;

    while index < chars.len() {
        match chars[index] {
            '[' => {
                if let Some(offset) = chars[index + 1..].iter().position(|ch| *ch == ']') {
                    let end = index + 1 + offset;
                    // A `]` immediately followed by `(` makes the brackets a
                    // Markdown link or image, not a tag.
                    let opens_a_link = chars.get(end + 1).is_some_and(|ch| *ch == '(');
                    if !opens_a_link && is_tag_content(&chars[index + 1..end]) {
                        return Some(chars[index..=end].iter().collect());
                    }
                }
                index += 1;
            }
            ch if ch.is_ascii_uppercase() => {
                let run_end = uppercase_run_end(&chars, index);
                if let Some(marker) = tracker_key(&chars, index, run_end) {
                    return Some(marker);
                }
                index = run_end;
            }
            _ => index += 1,
        }
    }

    None
}

/// Whether the text between brackets reads as a tag: letters, digits,
/// spaces, hyphens, or slashes, with at least one letter or digit.
fn is_tag_content(content: &[char]) -> bool {
    !content.is_empty()
        && content
            .iter()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, ' ' | '-' | '/'))
        && content.iter().any(|ch| ch.is_ascii_alphanumeric())
}

/// End of the run of uppercase letters and digits starting at `start`.
fn uppercase_run_end(chars: &[char], start: usize) -> usize {
    let mut end = start;

    while end < chars.len() && (chars[end].is_ascii_uppercase() || chars[end].is_ascii_digit()) {
        end += 1;
    }

    end
}

/// The tracker-key token spanning `chars[start..run_end]` if the run is
/// followed by `-` and at least one digit, at a word boundary on both sides.
///
/// The uppercase-only shape is deliberate: a case-insensitive rule would
/// flag prose like "phase-2", and the spec's examples (`JIRA-123`) are
/// uppercase project keys.
fn tracker_key(chars: &[char], start: usize, run_end: usize) -> Option<String> {
    if run_end - start < 2 || chars.get(run_end) != Some(&'-') {
        return None;
    }

    let digits_end = chars[run_end + 1..]
        .iter()
        .position(|ch| !ch.is_ascii_digit())
        .map_or(chars.len(), |offset| run_end + 1 + offset);

    if digits_end == run_end + 1 {
        return None;
    }

    let bounded_before = start == 0 || !chars[start - 1].is_alphanumeric();
    let bounded_after = digits_end == chars.len() || !chars[digits_end].is_alphanumeric();

    (bounded_before && bounded_after).then(|| chars[start..digits_end].iter().collect())
}
