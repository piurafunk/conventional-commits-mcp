//! Validation with structured diagnostics.
//!
//! Validation reads a message and reports what does not conform to
//! [Conventional Commits v1.0.0](https://www.conventionalcommits.org/en/v1.0.0/).
//! It never rewrites the message and never decides how a caller should
//! react: every finding is data — a code, a severity, an explanation, and a
//! location — and the caller chooses whether an error blocks a merge, a
//! warning is printed, or nothing happens at all.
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
/// Locations name a field of [`crate::message::CommitMessage`] rather than a span of text:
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
    /// One footer, by index into [`crate::message::CommitMessage::footers`].
    Footer(usize),
    /// One `Co-authored-by:` trailer, by index into [`crate::message::CommitMessage::coauthors`].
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
