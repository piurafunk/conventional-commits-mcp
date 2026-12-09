//! Tolerant parser for full commit messages.
//!
//! Parsing extracts what is clearly present and records ambiguity as
//! [`ParseNote`]s for the validator to report on. It never fails and never
//! rewrites the input: the message string is only read, and the pieces it
//! yields are substrings of it.

use crate::message::{Coauthor, CommitMessage, Footer, Header};

/// A parsed message plus notes about what the parser had to guess at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ParsedMessage {
    /// The extracted pieces. Always present, even for a malformed message.
    pub message: CommitMessage,
    /// Ambiguities and structural gaps, in the order they were found.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub notes: Vec<ParseNote>,
}

/// Something the parser could not resolve cleanly.
///
/// These are inputs to validation, not errors: parsing always succeeds.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ParseNote {
    /// The header line had no `type: subject` structure.
    MissingType,
    /// Content followed the header without a blank line.
    MissingBlankLineAfterHeader,
    /// A footer block was not separated from the body by a blank line.
    MissingBlankLineBeforeFooters,
}

const CO_AUTHOR: &str = "co-authored-by";
const BREAKING_CHANGE: &str = "BREAKING CHANGE";

/// Extract a [`CommitMessage`] from a full commit message.
pub fn parse(input: &str) -> ParsedMessage {
    // Trailing whitespace per line is not content, and this also folds CRLF.
    let lines: Vec<&str> = input.split('\n').map(str::trim_end).collect();

    let Some(header_index) = lines.iter().position(|line| !line.is_empty()) else {
        return ParsedMessage::default();
    };

    let mut notes = Vec::new();
    let header = parse_header(lines[header_index], &mut notes);
    let rest = &lines[header_index + 1..];

    if rest.first().is_some_and(|line| !line.is_empty()) {
        notes.push(ParseNote::MissingBlankLineAfterHeader);
    }

    let footer_start = footer_region_start(rest, &looks_like_trailer);
    let (footers, coauthors) = parse_trailers(&rest[footer_start..], split_trailer);

    // Footer block glued straight to the body. Index 0 is the "no blank line
    // after the header" case, which is already noted above, and a message with
    // no footer region at all has nothing to separate.
    if footer_start >= 2 && footer_start < rest.len() && !rest[footer_start - 1].is_empty() {
        notes.push(ParseNote::MissingBlankLineBeforeFooters);
    }

    ParsedMessage {
        message: CommitMessage {
            header,
            body: body_of(&rest[..footer_start]),
            footers,
            coauthors,
        },
        notes,
    }
}

/// Split `type(scope)!: subject` into its parts.
fn parse_header(line: &str, notes: &mut Vec<ParseNote>) -> Header {
    let (header, has_colon) = header_parts(line);
    if !has_colon {
        notes.push(ParseNote::MissingType);
    }
    header
}

/// Split a `type(scope)!: subject` header line into its parts.
///
/// The flag reports whether the line carried the header's colon at all;
/// without it, the whole line becomes the subject. Whether a missing colon
/// (or any other gap) is a note is the calling parser's concern, so this
/// stays a pure split — [`crate::pull_request`] shares it for PR titles,
/// which are the same CC header.
pub(crate) fn header_parts(line: &str) -> (Header, bool) {
    let Some(colon) = header_colon(line) else {
        return (
            Header {
                subject: line.to_string(),
                ..Header::default()
            },
            false,
        );
    };

    let mut prefix = line[..colon].trim_end();
    let subject = line[colon + 1..].trim_start().to_string();

    let breaking = prefix.ends_with('!');
    if breaking {
        prefix = prefix[..prefix.len() - 1].trim_end();
    }

    let (open, close) = (prefix.find('('), prefix.rfind(')'));
    let (r#type, scope) = match (open, close) {
        (Some(open), Some(close)) if close > open => {
            (prefix[..open].to_string(), Some(prefix[open + 1..close].to_string()))
        }
        _ => (prefix.to_string(), None),
    };

    (
        Header {
            r#type: non_empty(&r#type),
            scope: scope.as_deref().and_then(non_empty),
            breaking,
            subject,
        },
        true,
    )
}

/// Index of the `:` that ends the header, ignoring colons inside `(scope)`.
fn header_colon(line: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (index, ch) in line.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => return Some(index),
            _ => {}
        }
    }
    None
}

/// First line of the trailing footer region, or `rest.len()` when there is none.
///
/// The region is the maximal trailing run of trailer lines, plus the indented
/// continuation lines hanging off the trailer above each of them. Blank lines
/// are skipped rather than claimed, and any other line ends the run, so prose
/// in the body is never mistaken for footers.
///
/// `is_trailer` decides which lines count as trailers: commits take the
/// `Token: value` shape, while [`crate::pull_request`] also allows
/// `Token #value`.
pub(crate) fn footer_region_start(rest: &[&str], is_trailer: &dyn Fn(&str) -> bool) -> usize {
    let mut start = rest.len();
    let mut index = rest.len();

    while index > 0 {
        index -= 1;
        let line = rest[index];
        let continues_trailer = index > 0 && is_continuation(line) && is_trailer(rest[index - 1]);

        if is_trailer(line) || continues_trailer {
            start = index;
        } else if !line.is_empty() {
            break;
        }
    }

    if rest.get(start).is_some_and(|line| is_trailer(line)) {
        start
    } else {
        rest.len()
    }
}

fn body_of(lines: &[&str]) -> Option<String> {
    let first = lines.iter().position(|line| !line.is_empty())?;
    let last = lines.iter().rposition(|line| !line.is_empty())?;
    Some(lines[first..=last].join("\n"))
}

/// Split a trailer run into footers and co-author trailers.
///
/// `split` recognizes trailer lines; commits pass [`split_trailer`], while
/// [`crate::pull_request`] passes its own rule that also accepts the
/// `Token #value` separator.
pub(crate) fn parse_trailers(lines: &[&str], split: fn(&str) -> Option<(&str, &str)>) -> (Vec<Footer>, Vec<Coauthor>) {
    let mut footers = Vec::new();
    let mut coauthors = Vec::new();
    // Which trailer an indented continuation line would extend.
    let mut last: Option<Last> = None;

    for line in lines.iter().copied().filter(|line| !line.is_empty()) {
        match split(line) {
            Some((token, value)) if token.eq_ignore_ascii_case(CO_AUTHOR) => {
                coauthors.push(parse_coauthor(value));
                last = Some(Last::Coauthor(coauthors.len() - 1));
            }
            Some((token, value)) => {
                footers.push(Footer {
                    token: token.to_string(),
                    value: value.to_string(),
                });
                last = Some(Last::Footer(footers.len() - 1));
            }
            // An indented line continues the trailer above it.
            _ => match last {
                Some(Last::Footer(index)) => {
                    footers[index].value.push('\n');
                    footers[index].value.push_str(line.trim_start());
                }
                Some(Last::Coauthor(index)) => {
                    coauthors[index].value.push('\n');
                    coauthors[index].value.push_str(line.trim_start());
                }
                None => {}
            },
        }
    }

    (footers, coauthors)
}

enum Last {
    Footer(usize),
    Coauthor(usize),
}

pub(crate) fn parse_coauthor(value: &str) -> Coauthor {
    let mut coauthor = Coauthor {
        value: value.to_string(),
        name: None,
        email: None,
    };

    if let (Some(open), Some(close)) = (value.find('<'), value.rfind('>'))
        && close > open
    {
        coauthor.name = non_empty(&value[..open]);
        coauthor.email = non_empty(&value[open + 1..close]);
        return coauthor;
    }

    if !value.contains(char::is_whitespace) && value.contains('@') {
        coauthor.email = Some(value.to_string());
    }

    coauthor
}

/// Whether a line has the shape of a trailer, and would be read as one in a
/// message's trailing lines.
///
/// [`crate::format`] consults this so it never emits a body line that a later
/// parse would mistake for a footer. Sharing the parser's own rule rather than
/// restating it is what keeps the two from drifting apart.
pub(crate) fn looks_like_trailer(line: &str) -> bool {
    split_trailer(line).is_some()
}

/// Split a `token: value` trailer line, or `None` when the line is not one.
pub(crate) fn split_trailer(line: &str) -> Option<(&str, &str)> {
    let (token, value) = line.split_once(':')?;
    let token = token.trim_end();

    if !is_footer_token(token) {
        return None;
    }

    Some((token, value.trim()))
}

pub(crate) fn is_footer_token(token: &str) -> bool {
    if token == BREAKING_CHANGE {
        return true;
    }

    !token.is_empty()
        && token
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '/' | '.'))
}

/// Indented lines carry a multi-line trailer value.
fn is_continuation(line: &str) -> bool {
    line.starts_with([' ', '\t'])
}

fn non_empty(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}
