//! The structured Conventional Commits message model.
//!
//! These types describe the pieces of a commit message: the header
//! (`type(scope)!: subject`), the optional body, footers, and the
//! `Co-authored-by:` trailers. They are pure data — parsing produces them,
//! the formatter consumes them, and the validator reports on them.

/// A whole commit message, split into its Conventional Commits pieces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CommitMessage {
    /// The first line: type, optional scope, optional breaking marker, subject.
    pub header: Header,
    /// Free-form description. `None` when the message has no body.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub body: Option<String>,
    /// Trailer `token: value` pairs, in the order they appeared.
    ///
    /// `BREAKING CHANGE` is an ordinary footer here; whether it agrees with
    /// the header's breaking marker is a validation concern.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub footers: Vec<Footer>,
    /// `Co-authored-by:` trailers, kept apart from [`Footer`]s because they
    /// carry a name/email shape the validator checks and the formatter
    /// re-emits as a trailer block of its own.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub coauthors: Vec<Coauthor>,
}

/// The header line of a commit message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Header {
    /// Change type, e.g. `feat`. Captured verbatim, so a malformed header
    /// still carries whatever the author wrote.
    #[cfg_attr(
        feature = "serde",
        serde(default, rename = "type", skip_serializing_if = "Option::is_none")
    )]
    pub r#type: Option<String>,
    /// Optional `(scope)`, without the parentheses.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub scope: Option<String>,
    /// Whether the header carried the `!` breaking-change marker.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub breaking: bool,
    /// The imperative summary.
    pub subject: String,
}

/// A footer trailer: `token: value`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Footer {
    /// Footer token, e.g. `Reviewed-by` or `BREAKING CHANGE`.
    pub token: String,
    /// Value after the colon, with continuation lines joined by newlines.
    pub value: String,
}

/// A `Co-authored-by:` trailer.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Coauthor {
    /// Trailer value as written, e.g. `Ada Lovelace <ada@example.com>`.
    pub value: String,
    /// Display name, when the value carried one.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub name: Option<String>,
    /// Email address, when the value carried one.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub email: Option<String>,
}

#[cfg(feature = "serde")]
fn is_false(value: &bool) -> bool {
    !*value
}
