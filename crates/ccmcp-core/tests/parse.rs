//! Parser behaviour against full commit messages.
//!
//! Parsing is total and extraction-only: every case here asserts what was
//! recovered, and that anything unclear came back as a note rather than an
//! error or a silent guess.

use ccmcp_core::{Coauthor, CommitMessage, Footer, Header, ParseNote, parse};

fn header(r#type: &str, scope: Option<&str>, breaking: bool, subject: &str) -> Header {
    Header {
        r#type: Some(r#type.to_string()),
        scope: scope.map(str::to_string),
        breaking,
        subject: subject.to_string(),
    }
}

fn coauthor(value: &str, name: Option<&str>, email: Option<&str>) -> Coauthor {
    Coauthor {
        value: value.to_string(),
        name: name.map(str::to_string),
        email: email.map(str::to_string),
    }
}

fn footer(token: &str, value: &str) -> Footer {
    Footer {
        token: token.to_string(),
        value: value.to_string(),
    }
}

fn message(header: Header, body: Option<&str>, footers: Vec<Footer>, coauthors: Vec<Coauthor>) -> CommitMessage {
    CommitMessage {
        header,
        body: body.map(str::to_string),
        footers,
        coauthors,
    }
}

#[test]
fn extracts_a_fully_spec_compliant_message() {
    let input = "feat(api)!: drop the legacy route\n\n\
        The route is replaced by /v2/widgets.\n\n\
        Reviewed-by: Ada <ada@example.com>\n\
        BREAKING CHANGE: /v1/widgets is gone\n\
        Co-authored-by: Grace <grace@example.com>";

    let parsed = parse(input);

    assert_eq!(
        parsed.message,
        message(
            header("feat", Some("api"), true, "drop the legacy route"),
            Some("The route is replaced by /v2/widgets."),
            vec![
                footer("Reviewed-by", "Ada <ada@example.com>"),
                footer("BREAKING CHANGE", "/v1/widgets is gone"),
            ],
            vec![coauthor(
                "Grace <grace@example.com>",
                Some("Grace"),
                Some("grace@example.com"),
            )],
        )
    );
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn keeps_a_minimal_header_minimal() {
    let parsed = parse("fix: correct the off-by-one");

    assert_eq!(
        parsed.message,
        message(
            header("fix", None, false, "correct the off-by-one"),
            None,
            vec![],
            vec![]
        )
    );
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn preserves_subject_punctuation_and_inner_colons() {
    let parsed = parse("docs: explain `parse()` — see notes: below");

    assert_eq!(parsed.message.header.r#type.as_deref(), Some("docs"));
    assert_eq!(parsed.message.header.subject, "explain `parse()` — see notes: below");
}

#[test]
fn ignores_colons_inside_a_scope() {
    let parsed = parse(r"fix(http:/\/x): tighten the matcher");

    assert_eq!(parsed.message.header.r#type.as_deref(), Some("fix"));
    assert_eq!(parsed.message.header.scope.as_deref(), Some("http:/\\/x"));
    assert_eq!(parsed.message.header.subject, "tighten the matcher");
}

#[test]
fn treats_a_breaking_marker_without_a_footer_as_plain_state() {
    // Whether `!` and a `BREAKING CHANGE` footer agree is a validation
    // concern; parsing reports both sides exactly as written.
    let parsed = parse("feat!: drop it\n\nBREAKING: not the footer token");

    assert!(parsed.message.header.breaking);
    assert_eq!(parsed.message.footers, vec![footer("BREAKING", "not the footer token")]);
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn keeps_a_breaking_change_footer_without_a_marker() {
    let parsed = parse("fix: narrow the match\n\nBREAKING CHANGE: behaviour changed");

    assert!(!parsed.message.header.breaking);
    assert_eq!(
        parsed.message.footers,
        vec![footer("BREAKING CHANGE", "behaviour changed")]
    );
}

#[test]
fn records_a_header_that_carries_no_type() {
    let parsed = parse("just a subject line");

    assert_eq!(parsed.message.header.r#type, None);
    assert_eq!(parsed.message.header.subject, "just a subject line");
    assert_eq!(parsed.notes, vec![ParseNote::MissingType]);
}

#[test]
fn records_a_missing_blank_line_after_the_header() {
    let parsed = parse("feat: x\nthe body follows immediately");

    assert_eq!(parsed.message.body.as_deref(), Some("the body follows immediately"));
    assert_eq!(parsed.notes, vec![ParseNote::MissingBlankLineAfterHeader]);
}

#[test]
fn records_footers_that_are_not_separated_from_the_body() {
    let parsed = parse("feat: x\n\nbody text\nReviewed-by: Ada");

    assert_eq!(parsed.message.body.as_deref(), Some("body text"));
    assert_eq!(parsed.message.footers, vec![footer("Reviewed-by", "Ada")]);
    assert_eq!(parsed.notes, vec![ParseNote::MissingBlankLineBeforeFooters]);
}

#[test]
fn stays_quiet_about_footers_when_there_are_none() {
    // A body with no footer block has nothing to separate, so the note is
    // about the missing footers, not about the blank line above them.
    let parsed = parse("feat: x\n\nbody text\n\nand a second paragraph");

    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn reads_several_footers_without_complaining() {
    let parsed = parse("feat: x\n\nbody\n\nCloses: 12\nReviewed-by: Ada");

    assert_eq!(parsed.notes, Vec::new());
    assert_eq!(
        parsed.message.footers,
        vec![footer("Closes", "12"), footer("Reviewed-by", "Ada")]
    );
}

#[test]
fn does_not_pull_interior_prose_out_of_the_body() {
    let parsed = parse("feat: x\n\nWe discussed: shipping late.\nDecided to wait.");

    assert_eq!(parsed.message.footers, Vec::new());
    assert_eq!(
        parsed.message.body.as_deref(),
        Some("We discussed: shipping late.\nDecided to wait.")
    );
}

#[test]
fn joins_indented_footer_continuations() {
    let parsed = parse("feat: x\n\nBREAKING CHANGE: the first line\n  the second line\n\nRefs: 7");

    assert_eq!(
        parsed.message.footers,
        vec![
            footer("BREAKING CHANGE", "the first line\nthe second line"),
            footer("Refs", "7"),
        ]
    );
}

#[test]
fn splits_co_author_trailers_out_of_the_footer_list() {
    let parsed = parse(
        "feat: x\n\nRefs: 7\nCo-authored-by: Ada <ada@example.com>\nCloses: 12\n\
         co-authored-by: bare@example.com",
    );

    assert_eq!(
        parsed.message.footers,
        vec![footer("Refs", "7"), footer("Closes", "12")]
    );
    assert_eq!(
        parsed.message.coauthors,
        vec![
            coauthor("Ada <ada@example.com>", Some("Ada"), Some("ada@example.com")),
            coauthor("bare@example.com", None, Some("bare@example.com")),
        ]
    );
}

#[test]
fn keeps_an_unparseable_co_author_verbatim() {
    let parsed = parse("feat: x\n\nCo-authored-by: just a name");

    assert_eq!(parsed.message.coauthors, vec![coauthor("just a name", None, None)]);
}

#[test]
fn folds_crlf_line_endings() {
    let parsed = parse("feat: x\r\n\r\nbody line\r\n\r\nRefs: 7\r\n");

    assert_eq!(parsed.message.header.subject, "x");
    assert_eq!(parsed.message.body.as_deref(), Some("body line"));
    assert_eq!(parsed.message.footers, vec![footer("Refs", "7")]);
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn trims_surrounding_blank_lines_but_keeps_inner_ones() {
    let parsed = parse("\n\nfeat: x\n\n\nfirst paragraph\n\nsecond paragraph\n\n\n");

    assert_eq!(
        parsed.message.body.as_deref(),
        Some("first paragraph\n\nsecond paragraph")
    );
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn parses_an_empty_message_without_failing() {
    let parsed = parse("");

    assert_eq!(parsed.message, CommitMessage::default());
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn parsing_never_changes_the_input() {
    let input = "feat(api)!: x\r\n\r\nbody\r\n\r\nRefs: 7\r\n";
    let owned = input.to_string();

    let _ = parse(&owned);

    assert_eq!(owned, input);
}
