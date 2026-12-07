//! Validator behaviour: every rule firing and staying quiet, the code and
//! severity each reports, and the limits callers can tune.

use ccmcp_core::{
    Coauthor, Code, CommitMessage, Diagnostic, Footer, Header, Location, Options, Severity, parse, validate,
    validate_text,
};

fn message(header: Header, body: Option<&str>, footers: Vec<Footer>, coauthors: Vec<Coauthor>) -> CommitMessage {
    CommitMessage {
        header,
        body: body.map(str::to_string),
        footers,
        coauthors,
    }
}

fn header(r#type: Option<&str>, breaking: bool, subject: &str) -> Header {
    Header {
        r#type: r#type.map(str::to_string),
        scope: None,
        breaking,
        subject: subject.to_string(),
    }
}

fn footer(token: &str, value: &str) -> Footer {
    Footer {
        token: token.to_string(),
        value: value.to_string(),
    }
}

fn conforming() -> CommitMessage {
    message(
        header(Some("feat"), true, "drop the legacy route"),
        Some("The route is replaced by /v2/widgets."),
        vec![
            footer("Reviewed-by", "Z"),
            footer("BREAKING CHANGE", "/v1/widgets is gone"),
        ],
        vec![Coauthor {
            value: "Ada <ada@example.com>".to_string(),
            name: Some("Ada".to_string()),
            email: Some("ada@example.com".to_string()),
        }],
    )
}

fn codes(diagnostics: &[Diagnostic]) -> Vec<Code> {
    diagnostics.iter().map(|diagnostic| diagnostic.code).collect()
}

fn subject_of_length(length: usize) -> String {
    "a".repeat(length)
}

#[test]
fn accepts_a_conforming_message() {
    assert_eq!(validate(&conforming(), &Options::default()), vec![]);
}

#[test]
fn reports_a_missing_type_and_an_empty_subject() {
    let diagnostics = validate(
        &message(header(None, false, ""), None, vec![], vec![]),
        &Options::default(),
    );

    assert_eq!(codes(&diagnostics), vec![Code::MissingType, Code::MissingSubject]);
    assert_eq!(diagnostics[0].location, Location::Header);
    assert_eq!(diagnostics[1].location, Location::Subject);
}

#[test]
fn treats_a_blank_type_as_no_type() {
    let diagnostics = validate(
        &message(header(Some("   "), false, "keep the subject"), None, vec![], vec![]),
        &Options::default(),
    );

    assert_eq!(codes(&diagnostics), vec![Code::MissingType]);
}

#[test]
fn warns_above_the_soft_subject_limit_and_errors_above_the_hard_one() {
    let cases = [
        (50usize, vec![]),
        (51, vec![Code::SubjectTooLong]),
        (72, vec![Code::SubjectTooLong]),
        (73, vec![Code::SubjectOverHardLimit]),
    ];

    for (length, expected) in cases {
        let diagnostics = validate(
            &message(
                header(Some("feat"), false, &subject_of_length(length)),
                None,
                vec![],
                vec![],
            ),
            &Options::default(),
        );

        assert_eq!(codes(&diagnostics), expected, "subject of {length} characters");
    }
}

#[test]
fn measures_the_subject_in_characters() {
    // Four characters, nine bytes: a byte count would wrongly warn.
    let diagnostics = validate(
        &message(
            header(Some("feat"), false, "cafe\u{301}\u{46ca}\u{2603}"),
            None,
            vec![],
            vec![],
        ),
        &Options::default(),
    );

    assert_eq!(diagnostics, vec![]);
}

#[test]
fn lets_callers_move_the_subject_limits() {
    let subject = subject_of_length(60);
    let strict = Options {
        subject_soft_limit: 20,
        subject_hard_limit: 40,
    };
    let loose = Options {
        subject_soft_limit: 100,
        subject_hard_limit: 200,
    };

    let diagnostics = validate(
        &message(header(Some("feat"), false, &subject), None, vec![], vec![]),
        &strict,
    );
    assert_eq!(codes(&diagnostics), vec![Code::SubjectOverHardLimit]);

    let diagnostics = validate(
        &message(header(Some("feat"), false, &subject), None, vec![], vec![]),
        &loose,
    );
    assert_eq!(diagnostics, vec![]);
}

#[test]
fn reports_a_breaking_marker_and_footer_that_do_not_agree() {
    let marker_only = validate(
        &message(
            header(Some("feat"), true, "drop the legacy route"),
            None,
            vec![],
            vec![],
        ),
        &Options::default(),
    );
    assert_eq!(codes(&marker_only), vec![Code::MarkerWithoutFooter]);
    assert_eq!(marker_only[0].severity, Severity::Info);

    let footer_only = validate(
        &message(
            header(Some("feat"), false, "drop the legacy route"),
            None,
            vec![footer("BREAKING CHANGE", "/v1/widgets is gone")],
            vec![],
        ),
        &Options::default(),
    );
    assert_eq!(codes(&footer_only), vec![Code::FooterWithoutMarker]);
    assert_eq!(footer_only[0].severity, Severity::Info);
    assert_eq!(footer_only[0].location, Location::Footer(0));
}

#[test]
fn accepts_either_or_both_breaking_notations() {
    let both = validate(&conforming(), &Options::default());
    assert_eq!(both, vec![]);

    let hyphenated = message(
        header(Some("feat"), false, "drop the legacy route"),
        None,
        vec![footer("BREAKING-CHANGE", "/v1/widgets is gone")],
        vec![],
    );
    assert_eq!(
        codes(&validate(&hyphenated, &Options::default())),
        vec![Code::FooterWithoutMarker]
    );
}

#[test]
fn reports_footer_tokens_that_are_not_one_word() {
    let cases = [
        ("Reviewed by", vec![Code::MalformedFooterToken]),
        ("", vec![Code::MalformedFooterToken]),
        ("Reviewed-by", vec![]),
    ];

    for (token, expected) in cases {
        let diagnostics = validate(
            &message(
                header(Some("feat"), false, "drop the legacy route"),
                None,
                vec![footer(token, "someone")],
                vec![],
            ),
            &Options::default(),
        );

        assert_eq!(codes(&diagnostics), expected, "token {token:?}");
    }
}

#[test]
fn requires_the_breaking_change_footer_to_be_uppercase() {
    let diagnostics = validate(
        &message(
            header(Some("feat"), true, "drop the legacy route"),
            None,
            vec![footer("breaking change", "the route is gone")],
            vec![],
        ),
        &Options::default(),
    );

    // The misspelling is the defect, and it also leaves the `!` without a
    // footer that explains it, so both are reported.
    assert_eq!(
        codes(&diagnostics),
        vec![Code::MarkerWithoutFooter, Code::BreakingFooterNotUppercase]
    );
    assert_eq!(diagnostics[1].severity, Severity::Error);
}

#[test]
fn reports_a_footer_with_no_value() {
    let diagnostics = validate(
        &message(
            header(Some("feat"), false, "drop the legacy route"),
            None,
            vec![footer("Refs", "   ")],
            vec![],
        ),
        &Options::default(),
    );

    assert_eq!(codes(&diagnostics), vec![Code::EmptyFooterValue]);
    assert_eq!(diagnostics[0].severity, Severity::Warning);
    assert_eq!(diagnostics[0].location, Location::Footer(0));
}

#[test]
fn reports_co_authors_that_are_neither_a_name_and_email_nor_an_email() {
    let accepted = [
        "Ada <ada@example.com>",
        "ada@example.com",
        "Ada Lovelace <ada@example.com>",
    ];
    let rejected = ["", "Ada", "Ada <>", "<ada@example.com>", "ada example com"];

    for value in accepted {
        let diagnostics = validate(&conforming_with_coauthor(value), &Options::default());

        assert_eq!(diagnostics, vec![], "co-author {value:?}");
    }

    for value in rejected {
        let diagnostics = validate(&conforming_with_coauthor(value), &Options::default());

        assert_eq!(
            codes(&diagnostics),
            vec![Code::MalformedCoAuthor],
            "co-author {value:?}"
        );
        assert_eq!(diagnostics[0].severity, Severity::Warning);
        assert_eq!(diagnostics[0].location, Location::Coauthor(0));
    }
}

fn conforming_with_coauthor(value: &str) -> CommitMessage {
    message(
        header(Some("feat"), false, "drop the legacy route"),
        None,
        vec![],
        vec![Coauthor {
            value: value.to_string(),
            name: None,
            email: None,
        }],
    )
}

#[test]
fn folds_parse_notes_into_the_same_diagnostics() {
    let diagnostics = validate_text("feat: drop the legacy route\nThe route is gone.", &Options::default());

    assert_eq!(codes(&diagnostics), vec![Code::MissingBlankLineAfterHeader]);
    assert_eq!(diagnostics[0].severity, Severity::Error);
    assert_eq!(diagnostics[0].location, Location::Message);
}

#[test]
fn reports_a_footer_block_glued_to_the_body() {
    let diagnostics = validate_text(
        "feat: drop the legacy route\n\nThe route is gone.\nRefs: #123",
        &Options::default(),
    );

    assert_eq!(codes(&diagnostics), vec![Code::MissingBlankLineBeforeFooters]);
    assert_eq!(diagnostics[0].severity, Severity::Warning);
}

#[test]
fn reports_a_header_without_a_type_once() {
    // The parser notes the missing type and the structured rules report it;
    // the caller should see one diagnostic, not two.
    let diagnostics = validate_text("drop the legacy route", &Options::default());

    assert_eq!(codes(&diagnostics), vec![Code::MissingType]);
}

#[test]
fn validates_a_raw_message_end_to_end() {
    let input = "feat(api): drop the legacy route\n\nThe route is replaced by /v2/widgets.\n\nRefs: #123";
    let parsed = parse(input);

    assert_eq!(validate_text(input, &Options::default()), vec![]);
    assert_eq!(validate(&parsed.message, &Options::default()), vec![]);
}

#[cfg(feature = "serde")]
#[test]
fn reports_codes_and_severities_as_the_published_strings() {
    let diagnostics = validate(
        &message(header(None, false, "drop the legacy route"), None, vec![], vec![]),
        &Options::default(),
    );

    let json = serde_json::to_value(&diagnostics).expect("diagnostics serialize");

    assert_eq!(json[0]["code"], "CC100");
    assert_eq!(json[0]["severity"], "error");
    assert_eq!(json[0]["location"], "Header");
}
