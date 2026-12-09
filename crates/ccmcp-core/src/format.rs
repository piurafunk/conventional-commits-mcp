//! Formatting a structured message back into spec form.
//!
//! The formatter is the mirror image of [`crate::parse`]: it is pure and
//! total, and it arranges existing content rather than changing it. Only
//! soft-wrapped prose is reflowed — blank-line-separated paragraphs, list
//! items, code fences, and indented blocks are kept exactly as written.

use crate::message::{Coauthor, CommitMessage, Footer, Header};

/// Column convention for wrapped body prose.
const WRAP_WIDTH: usize = 72;

/// Indentation for the continuation lines of a multi-line footer value.
const CONTINUATION: &str = "  ";

/// Token used for co-author trailers, as the spec spells it.
const CO_AUTHOR: &str = "Co-authored-by";

/// Render a [`CommitMessage`] as a Conventional Commits message string.
///
/// The result has no trailing newline; callers that write it to a file or a
/// command argument decide that themselves.
pub fn format(message: &CommitMessage) -> String {
    let mut blocks = Vec::new();

    if let Some(header) = format_header(&message.header) {
        blocks.push(header);
    }
    if let Some(body) = message.body.as_deref().map(format_body)
        && !body.is_empty()
    {
        blocks.push(body);
    }
    if let Some(trailers) = format_trailers(&message.footers, &message.coauthors) {
        blocks.push(trailers);
    }

    blocks.join("\n\n")
}

/// The header line, or `None` when the header carries nothing to say.
///
/// Shared with [`crate::pull_request`], whose title is a commit header with an
/// optional `Draft:` prefix in front of it.
pub(crate) fn format_header(header: &Header) -> Option<String> {
    let r#type = trimmed(header.r#type.as_deref());
    let scope = trimmed(header.scope.as_deref());
    let subject = trimmed(Some(header.subject.as_str())).unwrap_or("");

    let mut prefix = String::new();
    if let Some(r#type) = r#type {
        prefix.push_str(r#type);
        if let Some(scope) = scope {
            prefix.push('(');
            prefix.push_str(scope);
            prefix.push(')');
        }
        if header.breaking {
            prefix.push('!');
        }
    }

    if prefix.is_empty() {
        // Without a type there is nothing to put before the colon, so the
        // subject stands on its own line rather than as `: subject`.
        return (!subject.is_empty()).then(|| subject.to_string());
    }

    Some(format!("{prefix}: {subject}").trim_end().to_string())
}

/// The body, reflowed paragraph by paragraph.
fn format_body(body: &str) -> String {
    let mut paragraphs: Vec<String> = body
        .split("\n\n")
        .map(format_paragraph)
        .filter(|paragraph| !paragraph.is_empty())
        .collect();

    if let Some(last) = paragraphs.last_mut() {
        join_ambiguous_last_line(last);
    }

    paragraphs.join("\n\n")
}

/// Join a paragraph's last line back onto the one above it when reflow left it
/// looking like a trailer.
///
/// The parser reads a trailing run of trailer lines as the footer block, so a
/// body whose final line happens to begin with `Token:` loses that line to the
/// footers — prose becomes a trailer and the message changes meaning. Reflow
/// causes this on its own: a sentence that started mid-line can be pushed to a
/// line start by the wrap. Keeping the line over [`WRAP_WIDTH`] costs a column
/// convention; losing the words costs the message, so the line stays long.
///
/// Only the last paragraph's last line is at risk. An earlier paragraph's last
/// line has more body after it, and the backward scan that finds the footer
/// region stops at the first line that is not a trailer.
fn join_ambiguous_last_line(paragraph: &mut String) {
    let Some(newline) = paragraph.rfind('\n') else {
        // A one-line paragraph has nothing to join onto. Leave it: a body that
        // is only a trailer-shaped line already parses as a footer, so it was
        // never conforming prose to begin with.
        return;
    };

    if !crate::parse::looks_like_trailer(&paragraph[newline + 1..]) {
        return;
    }

    paragraph.replace_range(newline..newline + 1, " ");
}

/// Format one paragraph, keeping structural paragraphs untouched.
fn format_paragraph(paragraph: &str) -> String {
    let lines: Vec<&str> = paragraph.split('\n').map(|line| line.trim_end()).collect();

    if lines.iter().any(|line| is_structural(line)) {
        return lines.join("\n");
    }

    let prose = lines
        .iter()
        .map(|line| line.trim())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");

    wrap(&prose)
}

/// Whether a line carries structure that wrapping would destroy.
fn is_structural(line: &str) -> bool {
    let trimmed = line.trim_start();

    line.starts_with([' ', '\t'])
        || trimmed.starts_with("```")
        || trimmed.starts_with("~~~")
        || trimmed.starts_with(['-', '*', '+', '>'])
        || list_marker(trimmed)
}

/// A bullet marker like `1.` or `12)`, when the line starts with one.
fn list_marker(line: &str) -> bool {
    let digits = line.chars().take_while(|ch| ch.is_ascii_digit()).count();

    digits > 0
        && line[digits..]
            .split_once(['.', ')'])
            .is_some_and(|(_, after)| after.starts_with(char::is_whitespace))
}

/// Greedy word wrap at [`WRAP_WIDTH`] columns.
///
/// Words are never split, so a word longer than the width keeps the whole
/// line to itself rather than being broken mid-word.
fn wrap(text: &str) -> String {
    let mut lines = Vec::new();
    let mut line = String::new();

    for word in text.split_whitespace() {
        if line.is_empty() {
            line.push_str(word);
        } else if line.chars().count() + 1 + word.chars().count() <= WRAP_WIDTH {
            line.push(' ');
            line.push_str(word);
        } else {
            lines.push(std::mem::take(&mut line));
            line.push_str(word);
        }
    }

    if !line.is_empty() {
        lines.push(line);
    }

    lines.join("\n")
}

/// The trailer block, or `None` when there are no trailers to emit.
///
/// Shared with [`crate::pull_request`], whose footers and co-authors are the
/// same trailer shapes.
pub(crate) fn format_trailers(footers: &[Footer], coauthors: &[Coauthor]) -> Option<String> {
    let lines = footers
        .iter()
        .map(|footer| trailer(&footer.token, &footer.value))
        .chain(coauthors.iter().map(trailer_for_coauthor))
        .collect::<Vec<_>>();

    if lines.is_empty() {
        return None;
    }

    Some(lines.join("\n"))
}

fn trailer_for_coauthor(coauthor: &Coauthor) -> String {
    match (&coauthor.name, &coauthor.email) {
        (Some(name), Some(email)) => trailer(CO_AUTHOR, &format!("{name} <{email}>")),
        _ => trailer(CO_AUTHOR, &coauthor.value),
    }
}

/// One trailer line, plus indented continuations for a multi-line value.
fn trailer(token: &str, value: &str) -> String {
    let mut lines = value.split('\n');
    let Some(first) = lines.next() else {
        return token.to_string();
    };

    let mut trailer = format!("{token}: {}", first.trim());
    for line in lines {
        trailer.push_str(&format!("\n{CONTINUATION}{}", line.trim()));
    }

    trailer.trim_end().to_string()
}

fn trimmed(value: Option<&str>) -> Option<&str> {
    value.map(|value| value.trim()).filter(|value| !value.is_empty())
}
