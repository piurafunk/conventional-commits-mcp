//! The service layer both MCP transports funnel into.
//!
//! [`format_and_validate`] is the single entry point for the product: it
//! takes a [`ServiceRequest`] — structured fields, a raw message, or both —
//! and returns a [`ServiceResponse`] carrying the formatted message (when
//! one was produced), the parsed model, and the diagnostics. It is pure
//! spec logic: no HTTP, MCP, or CLI types appear here, so the HTTP and
//! STDIO transports stay thin adapters over this one function.
//!
//! ## Input precedence
//!
//! A request may carry a raw `message`, discrete fields (`type`, `scope`,
//! `subject`, `breaking`, `body`, `footers`, `coauthors`), or both. The
//! rule is per-field precedence: the raw message is parsed as the base,
//! and each field the request supplies replaces its counterpart in the
//! parsed model. Fields the request leaves as `None` keep whatever the
//! parsed message provided (or stay empty when no message was given).
//!
//! This keeps both input shapes first-class: a caller with pieces sends
//! only fields, a caller with a blob sends only `message`, and a caller
//! doing both (e.g. correcting the type of a pasted message) gets the
//! fields applied on top without having to restate the whole message.
//!
//! Diagnostics follow the same split: structural notes ([`ParseNote`])
//! come from the raw text as sent, and the field rules run against the
//! merged model. A diagnostic therefore always describes something the
//! caller actually supplied.
//!
//! ## `validate_only`
//!
//! When set, formatting is skipped entirely and the response's `formatted`
//! field is `None`. The parsed model and diagnostics are always produced,
//! so a validate-only caller still sees what CCMCP understood.

use crate::format::format;
use crate::message::{Coauthor, CommitMessage, Footer};
use crate::parse::{ParsedMessage, parse};
use crate::validate::{Diagnostic, Options, diagnostic_for_note, validate};

/// One service call: what the caller sent, and how strictly to judge it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct ServiceRequest {
    /// The full, raw commit message, parsed as the base of the model.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub message: Option<String>,
    /// Change type, e.g. `feat`. Replaces the parsed type when supplied.
    #[cfg_attr(
        feature = "serde",
        serde(default, rename = "type", skip_serializing_if = "Option::is_none")
    )]
    pub r#type: Option<String>,
    /// Scope without parentheses. Replaces the parsed scope when supplied.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub scope: Option<String>,
    /// Whether the change is marked breaking (`!`). Replaces the parsed
    /// marker when supplied.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub breaking: Option<bool>,
    /// Imperative summary. Replaces the parsed subject when supplied.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub subject: Option<String>,
    /// Free-form description. Replaces the parsed body when supplied.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub body: Option<String>,
    /// Footer trailers. Replaces the parsed footers when supplied.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub footers: Option<Vec<Footer>>,
    /// `Co-authored-by:` trailers. Replaces the parsed co-authors when supplied.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub coauthors: Option<Vec<Coauthor>>,
    /// Skip formatting; `formatted` comes back `None`.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_false"))]
    pub validate_only: bool,
    /// Subject length limits for validation. Defaults to 50/72.
    #[cfg_attr(feature = "serde", serde(default))]
    pub options: Options,
}

/// What one service call produced.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ServiceResponse {
    /// The formatted message, or `None` when the request was
    /// [`ServiceRequest::validate_only`].
    #[cfg_attr(feature = "serde", serde(default))]
    pub formatted: Option<String>,
    /// The parsed model after the request's fields were applied. Always
    /// present, even for a message with nothing recognizable in it.
    pub parsed: CommitMessage,
    /// Structural notes and field-rule findings, in report order.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub diagnostics: Vec<Diagnostic>,
}

/// Format and validate a commit message in one call.
///
/// Total: an empty or malformed request yields diagnostics rather than an
/// error, mirroring the rest of the crate.
#[must_use]
pub fn format_and_validate(request: &ServiceRequest) -> ServiceResponse {
    let parsed: Option<ParsedMessage> = request.message.as_deref().map(parse);
    let merged = merge(parsed.as_ref(), request);

    let mut diagnostics = Vec::new();
    if let Some(parsed) = &parsed {
        diagnostics.extend(parsed.notes.iter().filter_map(diagnostic_for_note));
    }
    diagnostics.extend(validate(&merged, &request.options));

    ServiceResponse {
        formatted: (!request.validate_only).then(|| format(&merged)),
        parsed: merged,
        diagnostics,
    }
}

/// The parsed message with the request's supplied fields applied on top.
fn merge(parsed: Option<&ParsedMessage>, request: &ServiceRequest) -> CommitMessage {
    let mut message = parsed.map_or_else(CommitMessage::default, |parsed| parsed.message.clone());
    let header = &mut message.header;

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
    if let Some(body) = &request.body {
        message.body = Some(body.clone());
    }
    if let Some(footers) = &request.footers {
        message.footers = footers.clone();
    }
    if let Some(coauthors) = &request.coauthors {
        message.coauthors = coauthors.clone();
    }

    message
}

#[cfg(feature = "serde")]
fn is_false(value: &bool) -> bool {
    !*value
}
