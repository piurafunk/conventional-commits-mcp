//! Formatter behaviour: header assembly, body wrapping, trailer blocks, and
//! round-trip fidelity against the parser's fixtures.

use ccmcp_core::{Coauthor, CommitMessage, Footer, Header, format, parse};

fn message(header: Header, body: Option<&str>, footers: Vec<Footer>, coauthors: Vec<Coauthor>) -> CommitMessage {
    CommitMessage {
        header,
        body: body.map(str::to_string),
        footers,
        coauthors,
    }
}

fn header(r#type: &str, scope: Option<&str>, breaking: bool, subject: &str) -> Header {
    Header {
        r#type: Some(r#type.to_string()),
        scope: scope.map(str::to_string),
        breaking,
        subject: subject.to_string(),
    }
}

#[test]
fn assembles_a_header_with_scope_and_marker() {
    let message = message(
        header("feat", Some("api"), true, "drop the legacy route"),
        None,
        vec![],
        vec![],
    );

    assert_eq!(format(&message), "feat(api)!: drop the legacy route");
}

#[test]
fn omits_the_scope_and_marker_when_they_are_absent() {
    let message = message(
        header("fix", None, false, "correct the off-by-one"),
        None,
        vec![],
        vec![],
    );

    assert_eq!(format(&message), "fix: correct the off-by-one");
}

#[test]
fn emits_a_bare_subject_when_there_is_no_type() {
    let message = message(
        Header {
            subject: "just a subject line".to_string(),
            ..Header::default()
        },
        None,
        vec![],
        vec![],
    );

    assert_eq!(format(&message), "just a subject line");
}

#[test]
fn formats_an_empty_message_as_an_empty_string() {
    assert_eq!(format(&CommitMessage::default()), "");
}

#[test]
fn separates_header_body_and_trailers_with_blank_lines() {
    let message = message(
        header("fix", None, false, "x"),
        Some("Why it changed."),
        vec![Footer {
            token: "Refs".to_string(),
            value: "7".to_string(),
        }],
        vec![Coauthor {
            value: "Ada <ada@example.com>".to_string(),
            name: Some("Ada".to_string()),
            email: Some("ada@example.com".to_string()),
        }],
    );

    assert_eq!(
        format(&message),
        "fix: x\n\nWhy it changed.\n\nRefs: 7\nCo-authored-by: Ada <ada@example.com>"
    );
}

#[test]
fn leaves_a_short_body_alone() {
    let message = message(
        header("docs", None, false, "x"),
        Some("One sentence that is already well within the limit."),
        vec![],
        vec![],
    );

    assert_eq!(
        format(&message),
        "docs: x\n\nOne sentence that is already well within the limit."
    );
}

#[test]
fn reflows_prose_wrapped_at_72_columns() {
    let message = message(
        header("docs", None, false, "x"),
        Some(
            "The parser records what it could not resolve as notes instead of \
             failing, because a malformed message still has pieces worth \
             reporting on and callers decide what to do.",
        ),
        vec![],
        vec![],
    );

    let formatted = format(&message);
    let body = formatted.split("\n\n").nth(1).expect("body present");

    assert_eq!(
        body,
        "The parser records what it could not resolve as notes instead of\n\
         failing, because a malformed message still has pieces worth reporting on\n\
         and callers decide what to do."
    );
    assert!(body.lines().all(|line| line.chars().count() <= 72));
}

#[test]
fn joins_sentences_that_arrived_on_one_line() {
    let message = message(
        header("docs", None, false, "x"),
        Some("First sentence here. Second sentence follows on the same line."),
        vec![],
        vec![],
    );

    assert_eq!(
        format(&message),
        "docs: x\n\nFirst sentence here. Second sentence follows on the same line."
    );
}

#[test]
fn keeps_paragraphs_apart() {
    let message = message(
        header("docs", None, false, "x"),
        Some("first paragraph\n\nsecond paragraph"),
        vec![],
        vec![],
    );

    assert_eq!(format(&message), "docs: x\n\nfirst paragraph\n\nsecond paragraph");
}

#[test]
fn preserves_a_bulleted_list() {
    let message = message(
        header("docs", None, false, "x"),
        Some("- first item\n* second item\n1. third item"),
        vec![],
        vec![],
    );

    assert_eq!(
        format(&message),
        "docs: x\n\n- first item\n* second item\n1. third item"
    );
}

#[test]
fn preserves_a_code_fence() {
    let message = message(
        header("docs", None, false, "x"),
        Some("Use it like this:\n\n```shell\ncargo test --workspace\n```"),
        vec![],
        vec![],
    );

    assert_eq!(
        format(&message),
        "docs: x\n\nUse it like this:\n\n```shell\ncargo test --workspace\n```"
    );
}

#[test]
fn preserves_an_indented_block() {
    let message = message(
        header("docs", None, false, "x"),
        Some("    indented text that must not reflow"),
        vec![],
        vec![],
    );

    assert_eq!(format(&message), "docs: x\n\n    indented text that must not reflow");
}

#[test]
fn indents_the_continuation_lines_of_a_multi_line_footer() {
    let message = message(
        header("feat", None, false, "x"),
        None,
        vec![Footer {
            token: "BREAKING CHANGE".to_string(),
            value: "the first line\nthe second line".to_string(),
        }],
        vec![],
    );

    assert_eq!(
        format(&message),
        "feat: x\n\nBREAKING CHANGE: the first line\n  the second line"
    );
}

#[test]
fn rebuilds_a_co_author_from_its_name_and_email() {
    let message = message(
        header("feat", None, false, "x"),
        None,
        vec![],
        vec![
            Coauthor {
                value: "  Ada   <ada@example.com> ".to_string(),
                name: Some("Ada Lovelace".to_string()),
                email: Some("ada@example.com".to_string()),
            },
            Coauthor {
                value: "just a name".to_string(),
                name: None,
                email: None,
            },
        ],
    );

    assert_eq!(
        format(&message),
        "feat: x\n\nCo-authored-by: Ada Lovelace <ada@example.com>\nCo-authored-by: just a name"
    );
}

#[test]
fn round_trips_the_parser_s_fixtures() {
    let inputs = [
        "feat(api)!: drop the legacy route\n\nThe route is replaced by /v2/widgets.\n\n\
         Reviewed-by: Ada <ada@example.com>\nBREAKING CHANGE: /v1/widgets is gone\n\
         Co-authored-by: Grace <grace@example.com>",
        "fix: correct the off-by-one",
        "docs: explain `parse()` — see notes: below",
        "feat: x\n\nbody\n\nCloses: 12\nReviewed-by: Ada",
        "feat: x\n\nfirst paragraph\n\nsecond paragraph",
    ];

    for input in inputs {
        let parsed = parse(input);

        assert_eq!(format(&parsed.message), input, "round trip failed for {input:?}");
    }
}

#[test]
fn documents_where_the_round_trip_cannot_hold() {
    // Soft line breaks inside a paragraph and blank lines inside the footer
    // region are presentation the parser does not retain, so those inputs
    // come back arranged but not byte-identical.
    assert_eq!(
        format(&parse("feat: x\n\nWe discussed: shipping late.\nDecided to wait.").message),
        "feat: x\n\nWe discussed: shipping late. Decided to wait."
    );
    assert_eq!(
        format(&parse("feat: x\n\nBREAKING CHANGE: gone\n\nRefs: 7").message),
        "feat: x\n\nBREAKING CHANGE: gone\nRefs: 7"
    );
}

#[test]
fn keeps_a_reflowed_line_that_looks_like_a_trailer_on_its_own_line() {
    // The wrap pushes `Note:` to the start of the body's last line, where the
    // parser would read it as a footer. Joining it back costs 72 columns and
    // keeps the words in the body.
    let input = "docs: explain the rename\n\n\
        The migration guide keeps the old name documented beside the new one so that nobody \
        has to compare two documents to follow the rename through \
        Note: the alias stops resolving in the next release.";

    let formatted = format(&parse(input).message);

    assert_eq!(
        formatted,
        "docs: explain the rename\n\n\
         The migration guide keeps the old name documented beside the new one so\n\
         that nobody has to compare two documents to follow the rename through Note: the \
         alias stops resolving in the next release."
    );
    assert_eq!(parse(&formatted).message.footers, vec![]);
}

#[test]
fn joins_back_only_the_last_paragraphs_final_line() {
    // An earlier paragraph's last line has body after it, and the scan that
    // finds the footer region stops at the first line that is not a trailer.
    // Only the final paragraph is at risk, so only it is joined.
    let input = "docs: explain the rename\n\n\
        The migration guide keeps the old name documented beside the new one so that nobody \
        has to compare two documents to follow the rename through the whole migration.\n\n\
        The upgrade guide explains the rename beside the old spelling because readers should \
        not have to diff two documents to learn what changed \
        Note: the alias stops resolving in the next release.";

    let formatted = format(&parse(input).message);
    let paragraphs: Vec<&str> = formatted.split("\n\n").collect();

    assert_eq!(paragraphs.len(), 3);
    // The first paragraph still wraps at 72 and is untouched by the join.
    assert_eq!(
        paragraphs[1],
        "The migration guide keeps the old name documented beside the new one so\n\
         that nobody has to compare two documents to follow the rename through\n\
         the whole migration."
    );
    assert_eq!(parse(&formatted).message.footers, vec![]);
}

#[test]
fn leaves_a_body_that_is_only_a_trailer_shaped_line_alone() {
    // There is no line above to join onto. Such a body already parses as a
    // footer, so it was never conforming prose, and inventing a join would be
    // a change with no message to protect.
    let input = "docs: explain the rename\n\nNote: the alias stops resolving in the next release.";

    let formatted = format(&parse(input).message);

    assert_eq!(formatted, input);
    assert_eq!(
        parse(&formatted).message.footers,
        vec![Footer {
            token: "Note".to_string(),
            value: "the alias stops resolving in the next release.".to_string(),
        }]
    );
}

#[test]
fn reflows_ordinary_prose_at_seventy_two_columns_as_before() {
    // The join must not widen the wrap for any paragraph that is not exposed.
    let input = "docs: explain the wrap\n\nThe migration guide keeps the old name documented \
        beside the new one so that nobody has to compare two documents to follow the rename.";

    let formatted = format(&parse(input).message);
    let body = formatted.split("\n\n").nth(1).expect("body present");

    assert!(body.lines().all(|line| line.chars().count() <= 72));
}

#[test]
fn formatting_never_changes_the_message() {
    let message = message(header("feat", None, false, "x"), Some("body"), vec![], vec![]);

    let _ = format(&message);

    assert_eq!(message.header.subject, "x");
    assert_eq!(message.body.as_deref(), Some("body"));
}
