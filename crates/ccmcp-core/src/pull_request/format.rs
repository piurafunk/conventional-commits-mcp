//! Formatting a Conventional Pull Request back into spec form.
//!
//! This is the pull request mirror of [`crate::format`]: pure, total, and
//! arranging only. The difference is the description — a commit body is prose
//! the formatter may reflow, while CPR description content is Markdown that
//! the parser deliberately keeps lossless. Section content is therefore
//! re-emitted verbatim: rewrapping it could break a code fence, a list, or a
//! table, and no column convention is worth that.

use crate::format::{format_header, format_trailers};
use crate::pull_request::{Description, PullRequest, Section};

/// The draft title prefix, spelled the way platforms write it.
const DRAFT_PREFIX: &str = "Draft:";

/// Render a [`PullRequest`] as Conventional Pull Request text.
///
/// The blocks appear in the order the spec prescribes — the title line, the
/// description's sections, then the footer block — each separated by one blank
/// line. The result has no trailing newline; callers writing it to a file or a
/// platform API decide that themselves.
///
/// Footers are emitted with the `Token: value` separator even when they were
/// parsed from the `Token #value` form, because the model does not record
/// which separator an author used and one canonical shape keeps formatting a
/// fixed point. Co-authors follow the footers as their own trailer block, as
/// in [`crate::format`].
pub fn format_pull_request(pull_request: &PullRequest) -> String {
    let mut blocks: Vec<String> = Vec::new();

    if let Some(title) = format_title(pull_request) {
        blocks.push(title);
    }
    if let Some(description) = pull_request.description.as_ref() {
        blocks.extend(format_description(description));
    }
    if let Some(trailers) = format_trailers(&pull_request.footers, &pull_request.coauthors) {
        blocks.push(trailers);
    }

    blocks.join("\n\n")
}

/// The title line, carrying the `Draft:` prefix when the request is a draft.
fn format_title(pull_request: &PullRequest) -> Option<String> {
    let header = format_header(&pull_request.header)?;

    Some(if pull_request.draft {
        format!("{DRAFT_PREFIX} {header}")
    } else {
        header
    })
}

/// The description as one block per piece: the preamble, then each section.
fn format_description(description: &Description) -> Vec<String> {
    let mut blocks: Vec<String> = Vec::new();

    if let Some(preamble) = description.preamble.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        blocks.push(preamble.to_string());
    }
    blocks.extend(description.sections.iter().map(format_section));

    blocks
}

/// One `##` section: the heading, then its content exactly as stored.
fn format_section(section: &Section) -> String {
    let heading = section.heading.trim();
    let content = section.content.trim();

    if content.is_empty() {
        format!("## {heading}")
    } else {
        format!("## {heading}\n{content}")
    }
}
