//! The Conventional Pull Request corpus run end to end: parse, format,
//! validate, parse.
//!
//! The per-module test files each check one rule in isolation. This file
//! checks the properties that only hold *across* the modules — that the
//! formatter and the parser agree about a request, that formatting settles
//! instead of drifting, that Markdown content comes back byte for byte, and
//! that the diagnostics a fixture promises are exactly the diagnostics it
//! gets.

mod pull_request_fixtures;

use ccmcp_core::{Code, Options, Section, format_pull_request, parse_pull_request, validate_pull_request_text};
use pull_request_fixtures::CASES;

fn codes(input: &str) -> Vec<Code> {
    validate_pull_request_text(input, &Options::default())
        .iter()
        .map(|diagnostic| diagnostic.code)
        .collect()
}

#[test]
fn reports_the_diagnostics_each_fixture_promises() {
    for fixture in CASES {
        assert_eq!(codes(fixture.input), fixture.codes, "diagnostics for {}", fixture.name);
    }
}

#[test]
fn the_corpus_covers_every_pr_code() {
    // A code with no fixture is a rule nobody checks end to end.
    let covered: Vec<Code> = CASES.iter().flat_map(|fixture| fixture.codes.iter().copied()).collect();

    for code in [
        Code::PrMissingBlankLineAfterTitle,
        Code::PrMissingBlankLineBeforeFooters,
        Code::PrDescriptionWithoutSections,
        Code::PrTitleOverSoftLimit,
        Code::PrTitleOverHardLimit,
        Code::PrTitleContainsMarkers,
        Code::PrTitleEndsWithPeriod,
        Code::PrMissingDescription,
        Code::PrMissingSummarySection,
        Code::PrMissingTestingSection,
        Code::PrMarkerWithoutBreakingSection,
    ] {
        assert!(covered.contains(&code), "no fixture exercises {code}");
    }
}

#[test]
fn formats_every_fixture_to_its_recorded_text() {
    for fixture in CASES {
        let formatted = format_pull_request(&parse_pull_request(fixture.input).pull_request);

        assert_eq!(formatted, fixture.formatted, "formatter output for {}", fixture.name);
    }
}

#[test]
fn formatting_settles_rather_than_drifting() {
    // Formatting is a fixed point: the recorded output formats to itself.
    // Without this, a caller could format twice and get two different requests.
    for fixture in CASES {
        let again = format_pull_request(&parse_pull_request(fixture.formatted).pull_request);

        assert_eq!(again, fixture.formatted, "formatting {} twice moved it", fixture.name);
    }
}

#[test]
fn the_formatted_text_parses_back_to_the_same_model() {
    // Round trip: whatever the formatter arranged, the parser reads back as
    // the request it started from.
    for fixture in CASES {
        let before = parse_pull_request(fixture.input).pull_request;
        let after = parse_pull_request(fixture.formatted).pull_request;

        assert_eq!(after, before, "model changed while formatting {}", fixture.name);
    }
}

#[test]
fn description_markdown_is_reemitted_verbatim() {
    // Unlike a commit body, description content is never reflowed: the
    // preamble and every section come back byte for byte, fences, tables,
    // lists and all, under the heading they were parsed with.
    for fixture in CASES {
        let parsed = parse_pull_request(fixture.input);
        let Some(description) = parsed.pull_request.description.as_ref() else {
            continue;
        };

        if let Some(preamble) = description.preamble.as_deref() {
            assert!(
                fixture.formatted.contains(preamble),
                "{} moved its preamble",
                fixture.name
            );
        }
        for section in &description.sections {
            let expected = heading_block(section);
            assert!(
                fixture.formatted.contains(&expected),
                "{} moved {}",
                fixture.name,
                expected
            );
        }
    }
}

#[test]
fn blocks_are_separated_by_exactly_one_blank_line() {
    // The spec's shape, and the reason formatting is idempotent: a run of two
    // or more blank lines would be collapsed on the next pass.
    for fixture in CASES {
        assert!(
            !fixture.formatted.starts_with('\n'),
            "{} starts with a blank line",
            fixture.name
        );
        assert!(
            !fixture.formatted.ends_with('\n'),
            "{} ends with a blank line",
            fixture.name
        );
        assert!(
            !fixture.formatted.contains("\n\n\n"),
            "{} has a blank-line run",
            fixture.name
        );
    }
}

#[test]
fn the_draft_prefix_is_emitted_once_and_in_one_case() {
    for fixture in CASES {
        let pull_request = parse_pull_request(fixture.input).pull_request;
        let title = fixture.formatted.lines().next().unwrap_or("");

        if pull_request.draft {
            assert!(title.starts_with("Draft: "), "{} lost the draft prefix", fixture.name);
        } else {
            assert!(
                !title.to_ascii_lowercase().starts_with("draft:"),
                "{} invented a draft",
                fixture.name
            );
        }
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

/// A section as the formatter must emit it: the heading, then its content.
fn heading_block(section: &Section) -> String {
    let heading = format!("## {}", section.heading);

    if section.content.is_empty() {
        heading
    } else {
        format!("{heading}\n{}", section.content)
    }
}
