//! The service layer both MCP transports funnel into, for pull requests.
//!
//! [`format_and_validate_pull_request`] is the Conventional Pull Request
//! mirror of [`crate::format_and_validate`]: it takes a
//! [`PullRequestServiceRequest`] — structured fields, raw pull request text,
//! or both — and returns a [`PullRequestServiceResponse`] carrying the
//! formatted text (when one was produced), the parsed model, and the
//! diagnostics. It is pure spec logic: no HTTP, MCP, or CLI types appear
//! here, so the HTTP and STDIO transports stay thin adapters over this one
//! function.
//!
//! ## Input precedence
//!
//! A request may carry a raw `pull_request`, discrete fields (`type`,
//! `scope`, `breaking`, `subject`, `draft`, `description`, `footers`,
//! `coauthors`), or both. The rule is per-field precedence, exactly as in
//! [`crate::service`]: the raw text is parsed as the base, and each field
//! the request supplies replaces its counterpart in the parsed model.
//! Fields the request leaves as `None` keep whatever the parsed text
//! provided (or stay empty when no text was given). A full title goes
//! through the raw text field — there is no separate `title` field, so one
//! input shape keeps the precedence rules predictable.
//!
//! `draft` mirrors `breaking`: supplying it sets or overrides the draft
//! flag, where the parser would otherwise read it from the `Draft:` title
//! prefix, and the formatter carries the merged flag back into the prefix.
//!
//! Diagnostics follow the same split: structural notes
//! ([`PullRequestNote`]) come from the raw text as sent, and the field
//! rules run against the merged model. A diagnostic therefore always
//! describes something the caller actually supplied.
//!
//! ## `validate_only`
//!
//! When set, formatting is skipped entirely and the response's `formatted`
//! field is `None`. The parsed model and diagnostics are always produced,
//! so a validate-only caller still sees what CCMCP understood.

use crate::message::{Coauthor, Footer};
use crate::pull_request::format::format_pull_request;
use crate::pull_request::parse::{ParsedPullRequest, parse_pull_request};
use crate::pull_request::validate::{diagnostic_for_pr_note, validate_pull_request};
use crate::pull_request::{Description, PullRequest};
use crate::validate::{Diagnostic, Options};

/// One service call: what the caller sent, and how strictly to judge it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct PullRequestServiceRequest {
    /// The full, raw pull request text, parsed as the base of the model.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub pull_request: Option<String>,
    /// Change type, e.g. `feat`. Replaces the parsed type when supplied.
    #[cfg_attr(
        feature = "serde",
        serde(default, rename = "type", skip_serializing_if = "Option::is_none")
    )]
    pub r#type: Option<String>,
    /// Scope without parentheses. Replaces the parsed scope when supplied.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub scope: Option<String>,
    /// Whether the title is marked breaking (`!`). Replaces the parsed
    /// marker when supplied.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub breaking: Option<bool>,
    /// Title description. Replaces the parsed subject when supplied.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub subject: Option<String>,
    /// Whether the pull request is a draft. Replaces the `Draft:` prefix
    /// the parser read from the raw text when supplied.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub draft: Option<bool>,
    /// The Markdown description. Replaces the parsed description when
    /// supplied.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub description: Option<Description>,
    /// Footer trailers. Replaces the parsed footers when supplied.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub footers: Option<Vec<Footer>>,
    /// `Co-authored-by:` trailers. Replaces the parsed co-authors when supplied.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub coauthors: Option<Vec<Coauthor>>,
    /// Skip formatting; `formatted` comes back `None`.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub validate_only: bool,
    /// Whole-title length limits for validation. Defaults to 50/72.
    #[cfg_attr(feature = "serde", serde(default))]
    pub options: Options,
}

/// What one service call produced.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct PullRequestServiceResponse {
    /// The formatted pull request, or `None` when the request was
    /// [`PullRequestServiceRequest::validate_only`].
    #[cfg_attr(feature = "serde", serde(default))]
    pub formatted: Option<String>,
    /// The parsed model after the request's fields were applied. Always
    /// present, even for a pull request with nothing recognizable in it.
    pub parsed: PullRequest,
    /// Structural notes and field-rule findings, in report order.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub diagnostics: Vec<Diagnostic>,
}

/// Format and validate a pull request in one call.
///
/// Total: an empty or malformed request yields diagnostics rather than an
/// error, mirroring [`crate::format_and_validate`].
#[must_use]
pub fn format_and_validate_pull_request(request: &PullRequestServiceRequest) -> PullRequestServiceResponse {
    let parsed: Option<ParsedPullRequest> = request.pull_request.as_deref().map(parse_pull_request);
    let merged = merge(parsed.as_ref(), request);

    let mut diagnostics = Vec::new();
    if let Some(parsed) = &parsed {
        diagnostics.extend(parsed.notes.iter().filter_map(diagnostic_for_pr_note));
    }
    diagnostics.extend(validate_pull_request(&merged, &request.options));

    PullRequestServiceResponse {
        formatted: (!request.validate_only).then(|| format_pull_request(&merged)),
        parsed: merged,
        diagnostics,
    }
}

/// The parsed pull request with the request's supplied fields applied on top.
fn merge(parsed: Option<&ParsedPullRequest>, request: &PullRequestServiceRequest) -> PullRequest {
    let mut pull_request = parsed.map_or_else(PullRequest::default, |parsed| parsed.pull_request.clone());
    let header = &mut pull_request.header;

    if let Some(r#type) = &request.r#type {
        header.r#type = Some(r#type.clone());
    }
    if let Some(scope) = &request.scope {
        header.scope = Some(scope.clone());
    }
    if let Some(breaking) = request.breaking {
        header.breaking = breaking;
    }
    if let Some(subject) = &request.subject {
        header.subject = subject.clone();
    }
    if let Some(draft) = request.draft {
        pull_request.draft = draft;
    }
    if let Some(description) = &request.description {
        pull_request.description = Some(description.clone());
    }
    if let Some(footers) = &request.footers {
        pull_request.footers = footers.clone();
    }
    if let Some(coauthors) = &request.coauthors {
        pull_request.coauthors = coauthors.clone();
    }

    pull_request
}

#[cfg(feature = "serde")]
fn is_false(value: &bool) -> bool {
    !*value
}
