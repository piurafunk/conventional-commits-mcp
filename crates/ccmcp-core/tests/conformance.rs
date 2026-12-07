//! The corpus run end to end: parse, format, and validate over every fixture.
//!
//! The per-module test files each check one rule in isolation. This file checks
//! the properties that only hold *across* the modules — that the formatter and
//! the parser agree about a message, that formatting settles instead of
//! drifting, and that the diagnostics a fixture promises are exactly the
//! diagnostics it gets.

mod fixtures;

use ccmcp_core::{Code, Options, ServiceRequest, format, format_and_validate, parse, validate_text};
use fixtures::CASES;

fn codes(input: &str) -> Vec<Code> {
    validate_text(input, &Options::default())
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect()
}

/// Fold a body's line breaks so two renderings can be compared on words.
fn words(body: Option<&str>) -> Vec<&str> {
    body.map_or_else(Vec::new, |body| body.split_whitespace().collect())
}

#[test]
fn reports_the_diagnostics_each_fixture_promises() {
    for fixture in CASES {
        assert_eq!(codes(fixture.input), fixture.codes, "diagnostics for {}", fixture.name);
    }
}

#[test]
fn formats_every_fixture_to_its_recorded_text() {
    for fixture in CASES {
        let formatted = format(&parse(fixture.input).message);

        assert_eq!(formatted, fixture.formatted, "formatter output for {}", fixture.name);
    }
}

#[test]
fn every_conforming_fixture_stays_undiagnosed() {
    // The guarantee a caller cares about most: a message that already conforms
    // is never told it does not, and formatting cannot make one conform.
    for fixture in CASES.iter().filter(|fixture| fixture.codes.is_empty()) {
        assert_eq!(
            codes(fixture.formatted),
            vec![],
            "formatted {} is not clean",
            fixture.name
        );
    }
}

#[test]
fn formatting_settles_rather_than_drifting() {
    // Formatting is a fixed point: the recorded output parses back to itself.
    // Without this, a caller could format twice and get two different messages.
    for fixture in CASES {
        let again = format(&parse(fixture.formatted).message);

        assert_eq!(again, fixture.formatted, "formatting {} twice moved it", fixture.name);
    }
}

#[test]
fn formatting_preserves_the_words_it_was_given() {
    // The formatter arranges; it never rewrites. Line breaks may move, so the
    // body is compared on words, and the header must come back untouched.
    for fixture in CASES {
        let before = parse(fixture.input);
        let after = parse(fixture.formatted);

        assert_eq!(
            after.message.header, before.message.header,
            "header changed in {}",
            fixture.name
        );
        assert_eq!(
            words(after.message.body.as_deref()),
            words(before.message.body.as_deref()),
            "body changed in {}",
            fixture.name
        );
        assert_eq!(
            after.message.footers, before.message.footers,
            "footers changed in {}",
            fixture.name
        );
        assert_eq!(
            after.message.coauthors, before.message.coauthors,
            "co-authors changed in {}",
            fixture.name
        );
    }
}

#[test]
fn the_service_layer_agrees_with_the_pipeline() {
    // Both transports funnel into `format_and_validate`, so a message that
    // parses and formats one way must come back the same way through the
    // service. This is the contract the HTTP and STDIO adapters inherit.
    for fixture in CASES {
        let response = format_and_validate(&ServiceRequest {
            message: Some(fixture.input.to_string()),
            ..ServiceRequest::default()
        });

        assert_eq!(
            response.formatted.as_deref(),
            Some(fixture.formatted),
            "service formatting of {}",
            fixture.name
        );

        let reported: Vec<Code> = response.diagnostics.iter().map(|diagnostic| diagnostic.code).collect();
        assert_eq!(reported, fixture.codes, "service diagnostics for {}", fixture.name);
    }
}

#[test]
fn formatting_never_turns_body_prose_into_a_footer() {
    // The regression behind the formatter's column exception. Reflow can leave
    // a body's last line looking like a trailer, and the parser reads a
    // trailing run of those as the footer block — so those words would leave
    // the body, changing the message and inventing a diagnostic nobody wrote.
    for fixture in CASES {
        let before = parse(fixture.input);
        let formatted = format(&before.message);
        let after = parse(&formatted);

        assert_eq!(
            after.message.footers, before.message.footers,
            "formatting {} moved body prose into a footer",
            fixture.name
        );
        assert!(
            !codes(&formatted).contains(&Code::MissingBlankLineBeforeFooters),
            "formatting {} invented CC002",
            fixture.name
        );
    }
}

#[test]
fn every_fixture_name_is_unique() {
    // Names are how a failure points at a case, so duplicates would hide one.
    let mut names: Vec<&str> = CASES.iter().map(|fixture| fixture.name).collect();
    let count = names.len();
    names.sort_unstable();
    names.dedup();

    assert_eq!(names.len(), count, "fixture names are not unique");
}

#[test]
fn the_corpus_covers_every_diagnostic_code() {
    // A code with no fixture is a rule nobody checks end to end.
    let covered: Vec<Code> = CASES.iter().flat_map(|fixture| fixture.codes.iter().copied()).collect();

    for code in [
        Code::MissingBlankLineAfterHeader,
        Code::MissingBlankLineBeforeFooters,
        Code::MissingType,
        Code::MissingSubject,
        Code::SubjectTooLong,
        Code::SubjectOverHardLimit,
        Code::MarkerWithoutFooter,
        Code::FooterWithoutMarker,
        Code::BreakingFooterNotUppercase,
        Code::EmptyFooterValue,
        Code::MalformedCoAuthor,
    ] {
        assert!(covered.contains(&code), "no fixture exercises {code}");
    }
}
