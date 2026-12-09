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
//! Conventional Pull Requests are validated by the same machinery:
//! [`crate::pull_request::validate::validate_pull_request`] checks the
//! structured [`crate::PullRequest`] model, and
//! [`crate::pull_request::validate::validate_pull_request_text`] parses and
//! validates raw request text. A CPR title is a CC header, so a CPR rule that
//! is literally a CC rule — a missing type, a malformed footer token — reuses
//! the `CCnnn` codes below, and the `PRnnn` series carries the findings that
//! are specific to pull requests. One [`Diagnostic`] type serves both
//! specifications.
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
//!
//! Pull request findings carry the `PRnnn` series, grouped the same way:
//!
//! | Range | Part of the pull request |
//! |---|---|
//! | `PR0xx` | Structure: blank lines and `##` section headings |
//! | `PR1xx` | Title: whole-title length, tracker keys, markers, and tags |
//! | `PR2xx` | Description: the `Summary`, `Testing`, and `Breaking Changes` sections |
//! | `PR3xx` | Footers (reserved: CPR footer shape rules reuse `CC3xx` and `CC4xx`) |
//!
//! | Code | Severity | Meaning |
//! |---|---|---|
//! | `PR001` | error | Description follows the title without a blank line. |
//! | `PR002` | warning | Footer block is not separated from the description by a blank line. |
//! | `PR003` | error | Description carries prose but no `##` section headings. |
//! | `PR101` | warning | Whole title is over [`Options::subject_soft_limit`] (50 by default). |
//! | `PR102` | error | Whole title is over [`Options::subject_hard_limit`] (72 by default). |
//! | `PR110` | error | Title contains an issue tracker key, status marker, or tag. |
//! | `PR111` | error | The title's description ends with a period. |
//! | `PR200` | error | Pull request has no description. |
//! | `PR201` | error | Description has no `Summary` section. |
//! | `PR202` | warning | Description has no `Testing` section. |
//! | `PR203` | error | Title is marked breaking but there is no `Breaking Changes` section. |

use std::fmt;

use crate::message::{Coauthor, CommitMessage, Footer};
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
    /// `PR001` — the description follows the title without a blank line.
    #[cfg_attr(feature = "serde", serde(rename = "PR001"))]
    PrMissingBlankLineAfterTitle,
    /// `PR002` — the footer block is not separated from the description.
    #[cfg_attr(feature = "serde", serde(rename = "PR002"))]
    PrMissingBlankLineBeforeFooters,
    /// `PR003` — the description carries prose but no `##` section headings
    /// (Description rule 1).
    #[cfg_attr(feature = "serde", serde(rename = "PR003"))]
    PrDescriptionWithoutSections,
    /// `PR101` — the whole title is over [`Options::subject_soft_limit`]
    /// (Title rule 8).
    #[cfg_attr(feature = "serde", serde(rename = "PR101"))]
    PrTitleOverSoftLimit,
    /// `PR102` — the whole title is over [`Options::subject_hard_limit`]
    /// (Title rule 8).
    #[cfg_attr(feature = "serde", serde(rename = "PR102"))]
    PrTitleOverHardLimit,
    /// `PR110` — the title contains an issue tracker key, status marker, or
    /// tag (Title rule 9).
    #[cfg_attr(feature = "serde", serde(rename = "PR110"))]
    PrTitleContainsMarkers,
    /// `PR111` — the title's description ends with a period (Title rule 7).
    #[cfg_attr(feature = "serde", serde(rename = "PR111"))]
    PrTitleEndsWithPeriod,
    /// `PR200` — the pull request has no description (Description rule 1).
    #[cfg_attr(feature = "serde", serde(rename = "PR200"))]
    PrMissingDescription,
    /// `PR201` — the description has no `Summary` section (Description
    /// rule 2).
    #[cfg_attr(feature = "serde", serde(rename = "PR201"))]
    PrMissingSummarySection,
    /// `PR202` — the description has no `Testing` section (Description
    /// rule 3).
    #[cfg_attr(feature = "serde", serde(rename = "PR202"))]
    PrMissingTestingSection,
    /// `PR203` — the title is marked breaking but the description has no
    /// `Breaking Changes` section (Description rule 4).
    #[cfg_attr(feature = "serde", serde(rename = "PR203"))]
    PrMarkerWithoutBreakingSection,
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
        Self::PrMissingBlankLineAfterTitle,
        Self::PrMissingBlankLineBeforeFooters,
        Self::PrDescriptionWithoutSections,
        Self::PrTitleOverSoftLimit,
        Self::PrTitleOverHardLimit,
        Self::PrTitleContainsMarkers,
        Self::PrTitleEndsWithPeriod,
        Self::PrMissingDescription,
        Self::PrMissingSummarySection,
        Self::PrMissingTestingSection,
        Self::PrMarkerWithoutBreakingSection,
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
            | Self::BreakingFooterNotUppercase
            | Self::PrMissingBlankLineAfterTitle
            | Self::PrDescriptionWithoutSections
            | Self::PrTitleOverHardLimit
            | Self::PrTitleContainsMarkers
            | Self::PrTitleEndsWithPeriod
            | Self::PrMissingDescription
            | Self::PrMissingSummarySection
            | Self::PrMarkerWithoutBreakingSection => Severity::Error,
            Self::MissingBlankLineBeforeFooters
            | Self::SubjectTooLong
            | Self::EmptyFooterValue
            | Self::MalformedCoAuthor
            | Self::PrMissingBlankLineBeforeFooters
            | Self::PrTitleOverSoftLimit
            | Self::PrMissingTestingSection => Severity::Warning,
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
            Self::PrMissingBlankLineAfterTitle => "PR001",
            Self::PrMissingBlankLineBeforeFooters => "PR002",
            Self::PrDescriptionWithoutSections => "PR003",
            Self::PrTitleOverSoftLimit => "PR101",
            Self::PrTitleOverHardLimit => "PR102",
            Self::PrTitleContainsMarkers => "PR110",
            Self::PrTitleEndsWithPeriod => "PR111",
            Self::PrMissingDescription => "PR200",
            Self::PrMissingSummarySection => "PR201",
            Self::PrMissingTestingSection => "PR202",
            Self::PrMarkerWithoutBreakingSection => "PR203",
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
/// Locations name a field of [`CommitMessage`] — or of the
/// [`crate::PullRequest`] a pull request diagnostic describes — rather than a
/// span of text: the parser is deliberately tolerant and keeps no offsets,
/// and a diagnostic pointing at a guessed range would be less useful than one
/// naming the field the caller has to fix.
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
    footer_diagnostics(&message.footers, &mut diagnostics);
    coauthor_diagnostics(&message.coauthors, &mut diagnostics);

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

/// The footer shape rules, shared with the pull request validator: a CPR
/// footer is the same trailer shape as a commit footer, so the same codes
/// judge both.
pub(crate) fn footer_diagnostics(footers: &[Footer], diagnostics: &mut Vec<Diagnostic>) {
    for (index, footer) in footers.iter().enumerate() {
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

pub(crate) fn coauthor_diagnostics(coauthors: &[Coauthor], diagnostics: &mut Vec<Diagnostic>) {
    for (index, coauthor) in coauthors.iter().enumerate() {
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

pub(crate) fn report(code: Code, location: Location, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        severity: code.severity(),
        code,
        location,
        message: message.into(),
    }
}

pub(crate) fn trimmed(value: Option<&str>) -> Option<&str> {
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
