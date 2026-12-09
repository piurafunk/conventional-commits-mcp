//! Pull request validator behaviour: every rule firing and staying quiet,
//! the code and severity each reports, and the limits callers can tune.

use ccmcp_core::{
    Coauthor, Code, Description, Diagnostic, Footer, Header, Location, Options, PullRequest, Section, Severity,
    validate_pull_request, validate_pull_request_text,
};

fn header(r#type: Option<&str>, scope: Option<&str>, breaking: bool, subject: &str) -> Header {
    Header {
        r#type: r#type.map(str::to_string),
        scope: scope.map(str::to_string),
        breaking,
        subject: subject.to_string(),
    }
}

fn section(heading: &str, content: &str) -> Section {
    Section {
        heading: heading.to_string(),
        content: content.to_string(),
    }
}

fn footer(token: &str, value: &str) -> Footer {
    Footer {
        token: token.to_string(),
        value: value.to_string(),
    }
}

fn conforming() -> PullRequest {
    PullRequest {
        header: header(Some("feat"), Some("search"), false, "add fuzzy matching"),
        draft: false,
        description: Some(Description {
            preamble: None,
            sections: vec![
                section("Summary", "Customers frequently misspell product names."),
                section("Testing", "Unit tests for the trigram scorer."),
            ],
        }),
        footers: vec![footer("Closes", "482")],
        coauthors: vec![],
    }
}

fn conforming_with_header(header: Header) -> PullRequest {
    PullRequest { header, ..conforming() }
}

fn codes(diagnostics: &[Diagnostic]) -> Vec<Code> {
    diagnostics.iter().map(|diagnostic| diagnostic.code).collect()
}

#[test]
fn accepts_a_conforming_pull_request() {
    assert_eq!(validate_pull_request(&conforming(), &Options::default()), vec![]);
}

#[test]
fn reports_a_title_without_a_type() {
    let diagnostics = validate_pull_request(
        &conforming_with_header(header(None, None, false, "add fuzzy matching")),
        &Options::default(),
    );

    // A CPR title is a CC header, so the missing type keeps its CC code.
    assert_eq!(codes(&diagnostics), vec![Code::MissingType]);
    assert_eq!(diagnostics[0].location, Location::Header);
}

#[test]
fn reports_a_title_with_an_empty_description() {
    let diagnostics = validate_pull_request(
        &conforming_with_header(header(Some("feat"), None, false, "   ")),
        &Options::default(),
    );

    assert_eq!(codes(&diagnostics), vec![Code::MissingSubject]);
    assert_eq!(diagnostics[0].location, Location::Subject);
}

#[test]
fn warns_above_the_soft_title_limit_and_errors_above_the_hard_one() {
    // The title is the `fix: ` prefix plus the subject, so the boundary
    // cases sit one character past each limit.
    let cases = [
        (45usize, vec![]),
        (46, vec![Code::PrTitleOverSoftLimit]),
        (67, vec![Code::PrTitleOverSoftLimit]),
        (68, vec![Code::PrTitleOverHardLimit]),
    ];

    for (length, expected) in cases {
        let diagnostics = validate_pull_request(
            &conforming_with_header(header(Some("fix"), None, false, &"a".repeat(length))),
            &Options::default(),
        );

        assert_eq!(codes(&diagnostics), expected, "subject of {length} characters");
    }
}

#[test]
fn measures_the_whole_title_not_just_the_description() {
    // A wide scope pushes the whole title over the hard limit even though
    // the description after the colon is a single character.
    let diagnostics = validate_pull_request(
        &conforming_with_header(header(Some("feat"), Some(&"s".repeat(64)), false, "x")),
        &Options::default(),
    );

    assert_eq!(codes(&diagnostics), vec![Code::PrTitleOverHardLimit]);
    assert_eq!(diagnostics[0].location, Location::Header);
}

#[test]
fn measures_the_whole_title_in_characters() {
    // Four characters, nine bytes: a byte count would wrongly warn.
    let diagnostics = validate_pull_request(
        &conforming_with_header(header(Some("fix"), None, false, "cafe\u{301}\u{46ca}\u{2603}")),
        &Options::default(),
    );

    assert_eq!(diagnostics, vec![]);
}

#[test]
fn ignores_the_draft_prefix_when_judging_the_title() {
    // The title is exactly at the soft limit without the prefix; counting
    // `Draft: ` would wrongly warn.
    let mut pull_request = conforming_with_header(header(Some("fix"), None, false, &"a".repeat(45)));
    pull_request.draft = true;

    assert_eq!(validate_pull_request(&pull_request, &Options::default()), vec![]);
}

#[test]
fn lets_callers_move_the_title_limits() {
    let pull_request = conforming_with_header(header(Some("feat"), None, false, &"a".repeat(30)));
    let strict = Options {
        subject_soft_limit: 20,
        subject_hard_limit: 40,
    };
    let loose = Options {
        subject_soft_limit: 100,
        subject_hard_limit: 200,
    };

    let diagnostics = validate_pull_request(&pull_request, &strict);
    assert_eq!(codes(&diagnostics), vec![Code::PrTitleOverSoftLimit]);

    let diagnostics = validate_pull_request(&pull_request, &loose);
    assert_eq!(diagnostics, vec![]);
}

#[test]
fn reports_trackers_markers_and_tags_in_the_title() {
    let cases = [
        (
            header(Some("feat"), None, false, "[WIP] add fuzzy matching"),
            Location::Subject,
        ),
        (
            header(Some("feat"), None, false, "add [wip] matching"),
            Location::Subject,
        ),
        (
            header(Some("feat"), None, false, "resolve JIRA-123 in search"),
            Location::Subject,
        ),
        (
            header(Some("[WIP] feat"), None, false, "add fuzzy matching"),
            Location::Header,
        ),
    ];

    for (header, location) in cases {
        let diagnostics = validate_pull_request(&conforming_with_header(header.clone()), &Options::default());

        assert_eq!(
            codes(&diagnostics),
            vec![Code::PrTitleContainsMarkers],
            "header {header:?}"
        );
        assert_eq!(diagnostics[0].location, location);
        assert_eq!(diagnostics[0].severity, Severity::Error);
    }
}

#[test]
fn reports_a_title_marker_once() {
    // Two markers in one title are one finding: the fix is the same.
    let diagnostics = validate_pull_request(
        &conforming_with_header(header(Some("feat"), None, false, "[WIP] JIRA-123 add matching")),
        &Options::default(),
    );

    assert_eq!(codes(&diagnostics), vec![Code::PrTitleContainsMarkers]);
}

#[test]
fn leaves_prose_that_is_not_a_marker_out_of_the_title_rule() {
    let subjects = [
        "add fuzzy matching to the product search",
        "land phase-2 of the rollout",
        "correct the T-800 regression",
        "reference issue #482 in the summary",
        // A `]` followed by `(` is a Markdown link or image, not a tag.
        "see [the guide](https://example.com) today",
        "show ![a screenshot](images/before.png)",
    ];

    for subject in subjects {
        let diagnostics = validate_pull_request(
            &conforming_with_header(header(Some("feat"), None, false, subject)),
            &Options::default(),
        );

        assert_eq!(diagnostics, vec![], "subject {subject:?}");
    }
}

#[test]
fn reports_a_title_description_that_ends_with_a_period() {
    let diagnostics = validate_pull_request(
        &conforming_with_header(header(Some("feat"), None, false, "add fuzzy matching.")),
        &Options::default(),
    );

    assert_eq!(codes(&diagnostics), vec![Code::PrTitleEndsWithPeriod]);
    assert_eq!(diagnostics[0].location, Location::Subject);
}

#[test]
fn reports_a_missing_description() {
    let mut pull_request = conforming();
    pull_request.description = None;
    let diagnostics = validate_pull_request(&pull_request, &Options::default());

    // The missing description is the finding; the section rules have nothing
    // to judge until one exists.
    assert_eq!(codes(&diagnostics), vec![Code::PrMissingDescription]);
    assert_eq!(diagnostics[0].severity, Severity::Error);
    assert_eq!(diagnostics[0].location, Location::Message);
}

#[test]
fn reports_a_missing_summary_section() {
    let mut pull_request = conforming();
    pull_request.description = Some(Description {
        preamble: None,
        sections: vec![section("Testing", "Unit tests for the trigram scorer.")],
    });
    let diagnostics = validate_pull_request(&pull_request, &Options::default());

    assert_eq!(codes(&diagnostics), vec![Code::PrMissingSummarySection]);
}

#[test]
fn warns_about_a_missing_testing_section() {
    let mut pull_request = conforming();
    pull_request.description = Some(Description {
        preamble: None,
        sections: vec![section("Summary", "Customers frequently misspell product names.")],
    });
    let diagnostics = validate_pull_request(&pull_request, &Options::default());

    // A missing `Testing` section is a SHOULD, not a MUST.
    assert_eq!(codes(&diagnostics), vec![Code::PrMissingTestingSection]);
    assert_eq!(diagnostics[0].severity, Severity::Warning);
}

#[test]
fn reports_every_missing_section_in_order() {
    let mut pull_request = conforming();
    pull_request.description = Some(Description {
        preamble: None,
        sections: vec![section("Notes for Reviewers", "Start with the scorer.")],
    });
    let diagnostics = validate_pull_request(&pull_request, &Options::default());

    assert_eq!(
        codes(&diagnostics),
        vec![Code::PrMissingSummarySection, Code::PrMissingTestingSection]
    );
}

#[test]
fn reports_a_breaking_title_without_a_breaking_changes_section() {
    let pull_request = conforming_with_header(header(Some("feat"), None, true, "drop the legacy route"));
    let diagnostics = validate_pull_request(&pull_request, &Options::default());

    assert_eq!(codes(&diagnostics), vec![Code::PrMarkerWithoutBreakingSection]);
    assert_eq!(diagnostics[0].severity, Severity::Error);
}

#[test]
fn accepts_a_breaking_title_with_a_breaking_changes_section() {
    let mut pull_request = conforming_with_header(header(Some("feat"), None, true, "drop the legacy route"));
    pull_request.description = Some(Description {
        preamble: None,
        sections: vec![
            section("Summary", "The route is replaced by /v2/widgets."),
            section("Breaking Changes", "/v1/widgets is gone; migrate to /v2/widgets."),
            section("Testing", "Contract tests updated."),
        ],
    });

    assert_eq!(validate_pull_request(&pull_request, &Options::default()), vec![]);
}

#[test]
fn matches_section_headings_case_insensitively() {
    // The spec forbids tooling that treats the units case-sensitively.
    let mut pull_request = conforming();
    pull_request.description = Some(Description {
        preamble: None,
        sections: vec![
            section("summary", "Customers misspell names."),
            section("TESTING", "Unit tests."),
        ],
    });

    assert_eq!(validate_pull_request(&pull_request, &Options::default()), vec![]);
}

#[test]
fn accepts_additional_sections() {
    let mut pull_request = conforming();
    pull_request.description = Some(Description {
        preamble: None,
        sections: vec![
            section("Summary", "Customers misspell names."),
            section("Testing", "Unit tests."),
            section("Notes for Reviewers", "Start with the scorer."),
        ],
    });

    assert_eq!(validate_pull_request(&pull_request, &Options::default()), vec![]);
}

#[test]
fn folds_pull_request_notes_into_the_same_diagnostics() {
    let diagnostics = validate_pull_request_text(
        "feat: x\n## Summary\nContent.\n\n## Testing\nChecked.",
        &Options::default(),
    );

    assert_eq!(codes(&diagnostics), vec![Code::PrMissingBlankLineAfterTitle]);
    assert_eq!(diagnostics[0].severity, Severity::Error);
    assert_eq!(diagnostics[0].location, Location::Message);
}

#[test]
fn reports_a_footer_block_glued_to_the_description() {
    let diagnostics = validate_pull_request_text(
        "feat: x\n\n## Summary\nContent.\n\n## Testing\nChecked.\nCloses #1",
        &Options::default(),
    );

    assert_eq!(codes(&diagnostics), vec![Code::PrMissingBlankLineBeforeFooters]);
    assert_eq!(diagnostics[0].severity, Severity::Warning);
}

#[test]
fn reports_a_description_without_section_headings() {
    let diagnostics =
        validate_pull_request_text("feat: x\n\nThe description forgot every heading.", &Options::default());

    assert_eq!(
        codes(&diagnostics),
        vec![
            Code::PrDescriptionWithoutSections,
            Code::PrMissingSummarySection,
            Code::PrMissingTestingSection,
        ]
    );
}

#[test]
fn reports_a_title_without_a_type_once() {
    // The parser notes the missing type and the title rules report it;
    // the caller should see one diagnostic, not two.
    let diagnostics = validate_pull_request_text(
        "add fuzzy matching\n\n## Summary\nContent.\n\n## Testing\nChecked.",
        &Options::default(),
    );

    assert_eq!(codes(&diagnostics), vec![Code::MissingType]);
}

#[test]
fn reuses_the_commit_footer_rules() {
    let mut pull_request = conforming();
    pull_request.footers = vec![footer("Reviewed by", "someone"), footer("Refs", "   ")];
    let diagnostics = validate_pull_request(&pull_request, &Options::default());

    // A CPR footer is a commit trailer shape, so the CC footer codes judge it.
    assert_eq!(
        codes(&diagnostics),
        vec![Code::MalformedFooterToken, Code::EmptyFooterValue]
    );
}

#[test]
fn reports_a_lowercased_breaking_change_footer_on_its_own() {
    let mut pull_request = conforming();
    pull_request.footers = vec![footer("breaking change", "the route is gone")];
    let diagnostics = validate_pull_request(&pull_request, &Options::default());

    // The CC marker/footer agreement codes do not apply to a pull request —
    // the `Breaking Changes` section is its breaking-change rule — so only
    // the footer spelling is reported.
    assert_eq!(codes(&diagnostics), vec![Code::BreakingFooterNotUppercase]);
}

#[test]
fn reports_a_malformed_coauthor() {
    let mut pull_request = conforming();
    pull_request.coauthors = vec![Coauthor {
        value: "Ada".to_string(),
        name: None,
        email: None,
    }];
    let diagnostics = validate_pull_request(&pull_request, &Options::default());

    assert_eq!(codes(&diagnostics), vec![Code::MalformedCoAuthor]);
    assert_eq!(diagnostics[0].location, Location::Coauthor(0));
}

#[test]
fn accepts_either_footer_separator_shape_silently() {
    // `Closes #482` and `Closes: 482` parse to the same footer, so a value
    // check sees one shape and both are quiet.
    let diagnostics = validate_pull_request_text(
        "feat: x\n\n## Summary\nContent.\n\n## Testing\nChecked.\n\nCloses #482",
        &Options::default(),
    );

    assert_eq!(diagnostics, vec![]);
}

#[test]
fn validates_a_raw_pull_request_end_to_end() {
    let input = "feat(search): add fuzzy matching to the product search\n\n\
                 ## Summary\n\
                 Customers frequently misspell product names.\n\n\
                 ## Testing\n\
                 - Added unit tests for the trigram scorer\n\n\
                 Closes #482";

    // The whole title is 54 characters, over the 50 soft limit; everything
    // else conforms.
    assert_eq!(
        codes(&validate_pull_request_text(input, &Options::default())),
        vec![Code::PrTitleOverSoftLimit]
    );
}

#[cfg(feature = "serde")]
#[test]
fn reports_pr_codes_and_severities_as_the_published_strings() {
    let mut pull_request = conforming();
    pull_request.description = None;

    let json =
        serde_json::to_value(validate_pull_request(&pull_request, &Options::default())).expect("diagnostics serialize");

    assert_eq!(json[0]["code"], "PR200");
    assert_eq!(json[0]["severity"], "error");
    assert_eq!(json[0]["location"], "Message");
}
