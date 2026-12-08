//! Validation with structured diagnostics.
//!
//! Validation reads a message and reports what does not conform to
//! [Conventional Commits v1.0.0](https://www.conventionalcommits.org/en/v1.0.0/).
//! It never rewrites the message and never decides how a caller should
//! react: every finding is data — a code, a severity, an explanation, and a
//! location — and the caller chooses whether an error blocks a merge, a
//! warning is printed, or nothing happens at all.
//!
//! Two entry points exist because callers arrive with different shapes.
//! [`validate`] checks the structured model, which is what a caller sending
//! discrete fields gets. [`validate_text`] takes the raw message, parses it,
//! validates the result, and folds the parser's [`ParseNote`]s into the same
//! list, so a caller never has to reconcile two reporting formats.
//!
//! ## Codes
//!
//! Codes are a stable public API: consumers match on them, so a published
//! code keeps its number, its severity, and its meaning. Numbers are grouped
//! by the part of the message they describe, and empty ranges are reserved for
//! parts that have no rule yet, so adding a rule never renumbers an existing
//! one.
//!
//! | Range | Part of the message |
//! |---|---|
//! | `CC0xx` | Structure: blank lines between the header, body, and footers |
//! | `CC1xx` | Header: type, subject, and the breaking-change marker |
//! | `CC2xx` | Body (reserved) |
//! | `CC3xx` | Footers |
//! | `CC4xx` | Trailers, e.g. `Co-authored-by` |
//!
//! | Code | Severity | Meaning |
//! |---|---|---|
//! | `CC001` | error | Content follows the header without a blank line. |
//! | `CC002` | warning | Footer block is not separated from the body by a blank line. |
//! | `CC100` | error | No `type:` prefix. |
//! | `CC101` | error | Empty subject. |
//! | `CC102` | warning | Subject is over [`Options::subject_soft_limit`] (50 by default). |
//! | `CC103` | error | Subject is over [`Options::subject_hard_limit`] (72 by default). |
//! | `CC110` | info | `!` marker with no `BREAKING CHANGE` footer. |
//! | `CC111` | info | `BREAKING CHANGE` footer with no `!` marker. |
//! | `CC300` | error | Footer token is empty or contains whitespace. |
//! | `CC301` | error | Breaking-change footer is not spelled in uppercase. |
//! | `CC302` | warning | Footer has an empty value. |
//! | `CC400` | warning | Co-author is neither `Name <email>` nor a bare email. |

use std::fmt;

use crate::message::{CommitMessage, Footer};
use crate::parse::{ParseNote, parse};

/// How much a diagnostic matters, as data rather than as a decision.
///
/// CCMCP reports severities and leaves the reaction to the caller: a pipeline
/// may fail on [`Severity::Error`], a linter may print [`Severity::Warning`],
/// and both may ignore [`Severity::Info`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
pub enum Severity {
    /// The message does not conform to the specification.
    Error,
    /// The message conforms, but a reader or tool is likely to be misled.
    Warning,
    /// Worth knowing, and conformant as far as the specification goes.
    Info,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
        })
    }
}

/// A stable identifier for one validation rule.
///
/// Each variant is the JSON string its code is published as, so a consumer
/// matching on codes sees the same spelling in Rust and over the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Code {
    /// `CC001` — content follows the header without a blank line (rule 6).
    #[cfg_attr(feature = "serde", serde(rename = "CC001"))]
    MissingBlankLineAfterHeader,
    /// `CC002` — footer block is not separated from the body (rule 8).
    #[cfg_attr(feature = "serde", serde(rename = "CC002"))]
    MissingBlankLineBeforeFooters,
    /// `CC100` — no `type:` prefix (rule 1).
    #[cfg_attr(feature = "serde", serde(rename = "CC100"))]
    MissingType,
    /// `CC101` — empty subject (rule 5).
    #[cfg_attr(feature = "serde", serde(rename = "CC101"))]
    MissingSubject,
    /// `CC102` — subject over [`Options::subject_soft_limit`].
    #[cfg_attr(feature = "serde", serde(rename = "CC102"))]
    SubjectTooLong,
    /// `CC103` — subject over [`Options::subject_hard_limit`].
    #[cfg_attr(feature = "serde", serde(rename = "CC103"))]
    SubjectOverHardLimit,
    /// `CC110` — `!` marker with no `BREAKING CHANGE` footer (rule 13).
    #[cfg_attr(feature = "serde", serde(rename = "CC110"))]
    MarkerWithoutFooter,
    /// `CC111` — `BREAKING CHANGE` footer with no `!` marker (rule 11).
    #[cfg_attr(feature = "serde", serde(rename = "CC111"))]
    FooterWithoutMarker,
    /// `CC300` — footer token is not a single word (rules 8 and 9).
    #[cfg_attr(feature = "serde", serde(rename = "CC300"))]
    MalformedFooterToken,
    /// `CC301` — breaking-change footer is not uppercase (rules 12 and 15).
    #[cfg_attr(feature = "serde", serde(rename = "CC301"))]
    BreakingFooterNotUppercase,
    /// `CC302` — footer has no value (rule 8).
    #[cfg_attr(feature = "serde", serde(rename = "CC302"))]
    EmptyFooterValue,
    /// `CC400` — co-author is neither `Name <email>` nor a bare email.
    #[cfg_attr(feature = "serde", serde(rename = "CC400"))]
    MalformedCoAuthor,
}

impl Code {
    /// Every published code, in ascending order.
    ///
    /// This is the list the diagnostics reference transcribes, so a new
    /// variant has to be added here as well as to the exhaustive matches in
    /// [`Code::as_str`] and [`Code::severity`], which is where the compiler
    /// will point first.
    pub const ALL: &[Self] = &[
        Self::MissingBlankLineAfterHeader,
        Self::MissingBlankLineBeforeFooters,
        Self::MissingType,
        Self::MissingSubject,
        Self::SubjectTooLong,
        Self::SubjectOverHardLimit,
        Self::MarkerWithoutFooter,
        Self::FooterWithoutMarker,
        Self::MalformedFooterToken,
        Self::BreakingFooterNotUppercase,
        Self::EmptyFooterValue,
        Self::MalformedCoAuthor,
    ];

    /// The severity every diagnostic with this code carries.
    ///
    /// Severity belongs to the code rather than to the call site, so one rule
    /// cannot report the same problem at two different strengths.
    pub fn severity(self) -> Severity {
        match self {
            Self::MissingBlankLineAfterHeader
            | Self::MissingType
            | Self::MissingSubject
            | Self::SubjectOverHardLimit
            | Self::MalformedFooterToken
            | Self::BreakingFooterNotUppercase => Severity::Error,
            Self::MissingBlankLineBeforeFooters
            | Self::SubjectTooLong
            | Self::EmptyFooterValue
            | Self::MalformedCoAuthor => Severity::Warning,
            Self::MarkerWithoutFooter | Self::FooterWithoutMarker => Severity::Info,
        }
    }

    /// The code as it is published and as it appears in reports.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MissingBlankLineAfterHeader => "CC001",
            Self::MissingBlankLineBeforeFooters => "CC002",
            Self::MissingType => "CC100",
            Self::MissingSubject => "CC101",
            Self::SubjectTooLong => "CC102",
            Self::SubjectOverHardLimit => "CC103",
            Self::MarkerWithoutFooter => "CC110",
            Self::FooterWithoutMarker => "CC111",
            Self::MalformedFooterToken => "CC300",
            Self::BreakingFooterNotUppercase => "CC301",
            Self::EmptyFooterValue => "CC302",
            Self::MalformedCoAuthor => "CC400",
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Where in the message a diagnostic points.
///
/// Locations name a field of [`CommitMessage`] rather than a span of text:
/// the parser is deliberately tolerant and keeps no offsets, and a diagnostic
/// pointing at a guessed range would be less useful than one naming the field
/// the caller has to fix.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Location {
    /// The message as a whole.
    Message,
    /// The header line: type, scope, and `!` marker.
    Header,
    /// The subject, the description after the colon.
    Subject,
    /// One footer, by index into [`CommitMessage::footers`].
    Footer(usize),
    /// One `Co-authored-by:` trailer, by index into [`CommitMessage::coauthors`].
    Coauthor(usize),
}

/// One finding: what is wrong, how much it matters, and where to look.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Diagnostic {
    /// The rule that produced this diagnostic.
    pub code: Code,
    /// How much it matters. Always [`Code::severity`] for the code.
    pub severity: Severity,
    /// The field to look at.
    pub location: Location,
    /// A human-readable explanation, specific enough to act on.
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.code, self.severity, self.message)
    }
}

/// Limits and thresholds a caller can tune.
///
/// Both are measured in characters of the trimmed subject and are independent:
/// a subject over the hard limit reports only the error, so raising the soft
/// limit above the hard one changes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Options {
    /// Subject length that earns a warning. Defaults to 50.
    pub subject_soft_limit: usize,
    /// Subject length that earns an error. Defaults to 72.
    pub subject_hard_limit: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            subject_soft_limit: 50,
            subject_hard_limit: 72,
        }
    }
}

/// Report everything about a structured message that does not conform.
///
/// The message is only read. Diagnostics come back in a stable order: the
/// header, then the breaking-change agreement, then footers and trailers in
/// the order the message lists them.
#[must_use]
pub fn validate(message: &CommitMessage, options: &Options) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    header_diagnostics(message, options, &mut diagnostics);
    breaking_diagnostics(message, &mut diagnostics);
    footer_diagnostics(message, &mut diagnostics);
    coauthor_diagnostics(message, &mut diagnostics);

    diagnostics
}

/// Parse a raw message and validate it in one step.
///
/// Structural problems only visible in the raw text — a missing blank line, a
/// footer block glued to the body — come first, then the field-level
/// diagnostics from [`validate`].
#[must_use]
pub fn validate_text(input: &str, options: &Options) -> Vec<Diagnostic> {
    let parsed = parse(input);
    let mut diagnostics: Vec<Diagnostic> = parsed.notes.iter().filter_map(diagnostic_for_note).collect();

    diagnostics.extend(validate(&parsed.message, options));

    diagnostics
}

fn header_diagnostics(message: &CommitMessage, options: &Options, diagnostics: &mut Vec<Diagnostic>) {
    let header = &message.header;

    if trimmed(header.r#type.as_deref()).is_none() {
        diagnostics.push(report(
            Code::MissingType,
            Location::Header,
            "The message has no type prefix; a Conventional Commits message opens with \
             `type: `, e.g. `feat: `.",
        ));
    }

    let subject = header.subject.trim();

    if subject.is_empty() {
        diagnostics.push(report(
            Code::MissingSubject,
            Location::Subject,
            "The subject is empty; a description is required after the colon.",
        ));

        return;
    }

    let length = subject.chars().count();

    if length > options.subject_hard_limit {
        diagnostics.push(report(
            Code::SubjectOverHardLimit,
            Location::Subject,
            format!(
                "The subject is {length} characters, over the {} character limit.",
                options.subject_hard_limit
            ),
        ));
    } else if length > options.subject_soft_limit {
        diagnostics.push(report(
            Code::SubjectTooLong,
            Location::Subject,
            format!(
                "The subject is {length} characters, over the {} character soft limit.",
                options.subject_soft_limit
            ),
        ));
    }
}

/// Whether the header's `!` and the footers agree about being breaking.
///
/// Rule 11 accepts either marker on its own, so a disagreement is not a
/// violation and reports [`Severity::Info`]. It is reported at all because a
/// consumer reading only one of the two markers misses the break.
fn breaking_diagnostics(message: &CommitMessage, diagnostics: &mut Vec<Diagnostic>) {
    let footer = message.footers.iter().position(is_breaking_footer);

    match (message.header.breaking, footer) {
        (true, None) => diagnostics.push(report(
            Code::MarkerWithoutFooter,
            Location::Header,
            "The header is marked breaking with `!`, but no `BREAKING CHANGE` footer says what \
             breaks.",
        )),
        (false, Some(index)) => diagnostics.push(report(
            Code::FooterWithoutMarker,
            Location::Footer(index),
            "A `BREAKING CHANGE` footer is present, but the header carries no `!` marker.",
        )),
        _ => {}
    }
}

fn footer_diagnostics(message: &CommitMessage, diagnostics: &mut Vec<Diagnostic>) {
    for (index, footer) in message.footers.iter().enumerate() {
        let token = footer.token.trim();

        if token.is_empty() {
            diagnostics.push(report(
                Code::MalformedFooterToken,
                Location::Footer(index),
                "The footer has no token.",
            ));
        } else if is_breaking_change_spelling(token) && !is_accepted_breaking_spelling(token) {
            diagnostics.push(report(
                Code::BreakingFooterNotUppercase,
                Location::Footer(index),
                format!("The breaking-change footer `{token}` must be the uppercase `{BREAKING_CHANGE}`."),
            ));
        } else if token != BREAKING_CHANGE && token.contains(char::is_whitespace) {
            diagnostics.push(report(
                Code::MalformedFooterToken,
                Location::Footer(index),
                format!(
                    "The footer token `{token}` contains whitespace; a token is a single word, as \
                     in `Acked-by`."
                ),
            ));
        }

        if footer.value.trim().is_empty() {
            diagnostics.push(report(
                Code::EmptyFooterValue,
                Location::Footer(index),
                format!("The `{token}` footer has no value."),
            ));
        }
    }
}

fn coauthor_diagnostics(message: &CommitMessage, diagnostics: &mut Vec<Diagnostic>) {
    for (index, coauthor) in message.coauthors.iter().enumerate() {
        if is_coauthor_shape(&coauthor.value) {
            continue;
        }

        diagnostics.push(report(
            Code::MalformedCoAuthor,
            Location::Coauthor(index),
            format!(
                "The co-author `{}` is neither `Name <email>` nor a bare email address.",
                coauthor.value.trim()
            ),
        ));
    }
}

/// The diagnostic for a parse note, or `None` when a field-level rule already
/// reports the same problem.
///
/// A header with no `type: subject` structure parses to a header with no
/// type, so [`Code::MissingType`] covers it and a note-driven duplicate would
/// only report one defect twice.
pub(crate) fn diagnostic_for_note(note: &ParseNote) -> Option<Diagnostic> {
    match note {
        ParseNote::MissingType => None,
        ParseNote::MissingBlankLineAfterHeader => Some(report(
            Code::MissingBlankLineAfterHeader,
            Location::Message,
            "The body starts on the line after the header; the specification requires one blank \
             line between them.",
        )),
        ParseNote::MissingBlankLineBeforeFooters => Some(report(
            Code::MissingBlankLineBeforeFooters,
            Location::Message,
            "The footers are not separated from the body by a blank line.",
        )),
    }
}

fn report(code: Code, location: Location, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        severity: code.severity(),
        code,
        location,
        message: message.into(),
    }
}

fn trimmed(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

/// Whether a footer is the breaking-change footer.
///
/// Both spellings the specification allows count, and only the uppercase ones
/// do: a lowercased token is a separate problem (`CC301`), not a marker, so it
/// cannot stand in for the `!` either.
fn is_breaking_footer(footer: &Footer) -> bool {
    let token = footer.token.trim();

    token == BREAKING_CHANGE || token == BREAKING_HYPHEN
}

/// Whether the token means "breaking change" in any casing.
fn is_breaking_change_spelling(token: &str) -> bool {
    token.eq_ignore_ascii_case(BREAKING_CHANGE) || token.eq_ignore_ascii_case(BREAKING_HYPHEN)
}

/// Whether the token is spelled the way rules 12 and 16 require.
fn is_accepted_breaking_spelling(token: &str) -> bool {
    token == BREAKING_CHANGE || token == BREAKING_HYPHEN
}

/// Whether a co-author value has the `Name <email>` or bare-email shape.
///
/// The value text decides rather than the parser's `name`/`email` split,
/// because a caller sending structured fields may supply the trailer without
/// that split.
fn is_coauthor_shape(value: &str) -> bool {
    let value = value.trim();

    if let (Some(open), Some(close)) = (value.find('<'), value.rfind('>'))
        && close > open
    {
        return !value[..open].trim().is_empty() && !value[open + 1..close].trim().is_empty();
    }

    !value.is_empty() && !value.contains(char::is_whitespace) && value.contains('@')
}

const BREAKING_CHANGE: &str = "BREAKING CHANGE";
const BREAKING_HYPHEN: &str = "BREAKING-CHANGE";
