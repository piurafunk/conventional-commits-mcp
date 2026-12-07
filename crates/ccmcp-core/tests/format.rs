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
fn formatting_never_changes_the_message() {
    let message = message(header("feat", None, false, "x"), Some("body"), vec![], vec![]);

    let _ = format(&message);

    assert_eq!(message.header.subject, "x");
    assert_eq!(message.body.as_deref(), Some("body"));
}
