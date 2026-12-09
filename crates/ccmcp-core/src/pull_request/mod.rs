//! The Conventional Pull Request model.
//!
//! A CPR extends Conventional Commits from the commit to the unit of work
//! that gets reviewed: the title is a plain CC header, the description is
//! Markdown organized into `##`-headed sections, and the trailing footers
//! use the same trailer shapes as commit messages. These types are pure
//! data — [`parse`] produces them, [`format_pull_request`] arranges them,
//! and [`validate_pull_request`] reports on them.

pub mod format;
pub mod parse;
pub mod service;
pub mod validate;

use crate::message::{Coauthor, Footer, Header};

pub use format::format_pull_request;
pub use parse::{ParsedPullRequest, PullRequestNote, parse_pull_request};
pub use service::{PullRequestServiceRequest, PullRequestServiceResponse, format_and_validate_pull_request};
pub use validate::{validate_pull_request, validate_pull_request_text};

/// A whole pull request, split into its Conventional Pull Request pieces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PullRequest {
    /// The title, which must be a valid Conventional Commits 1.0.0 header.
    /// Captured verbatim, so a malformed title still carries whatever the
    /// author wrote; the `Draft:` prefix is set aside in [`Self::draft`].
    pub header: Header,
    /// Whether the title carried the `Draft:` prefix platforms without a
    /// draft feature use. The prefix is not part of the header, because
    /// tooling ignores it when validating the title.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub draft: bool,
    /// The Markdown description, organized into sections. `None` when the
    /// pull request has no description at all.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub description: Option<Description>,
    /// Trailer `token: value` and `token #value` pairs, in the order they
    /// appeared. Closing keywords (`Closes`, `Fixes`, `Resolves`) and `Refs`
    /// are ordinary footers here; which keywords apply to which issues is a
    /// validation concern.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub footers: Vec<Footer>,
    /// `Co-authored-by:` trailers, kept apart from [`Footer`]s for the same
    /// reason as in the commit model: they carry a name/email shape the
    /// validator checks and a formatter re-emits as a trailer block.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub coauthors: Vec<Coauthor>,
}

/// The description of a pull request: Markdown organized into `##` sections.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Description {
    /// Prose before the first section heading, kept so the parser stays
    /// lossless. `None` when the description opens with a section.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub preamble: Option<String>,
    /// The `##`-headed sections, in the order they appeared. Heading text
    /// is stored as written; the spec forbids treating headings as
    /// case-sensitive, which is a validator concern.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub sections: Vec<Section>,
}

/// One `##`-headed section of a description.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Section {
    /// The heading text after the `##` markers, trimmed — e.g. `Summary`.
    pub heading: String,
    /// The section body, verbatim: blank lines inside are content, and the
    /// parser never rewraps or reflows Markdown.
    pub content: String,
}

#[cfg(feature = "serde")]
fn is_false(value: &bool) -> bool {
    !*value
}
