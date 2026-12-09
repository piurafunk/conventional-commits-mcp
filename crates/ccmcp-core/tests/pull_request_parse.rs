//! Parser behaviour against Conventional Pull Requests.
//!
//! Parsing is total and extraction-only: every case here asserts what was
//! recovered, and that anything unclear came back as a note rather than an
//! error or a silent guess.

use ccmcp_core::{Coauthor, Description, Footer, Header, PullRequest, PullRequestNote, Section, parse_pull_request};

fn header(r#type: &str, scope: Option<&str>, breaking: bool, subject: &str) -> Header {
    Header {
        r#type: Some(r#type.to_string()),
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

fn coauthor(value: &str, name: Option<&str>, email: Option<&str>) -> Coauthor {
    Coauthor {
        value: value.to_string(),
        name: name.map(str::to_string),
        email: email.map(str::to_string),
    }
}

fn pull_request(
    header: Header,
    draft: bool,
    description: Option<Description>,
    footers: Vec<Footer>,
    coauthors: Vec<Coauthor>,
) -> PullRequest {
    PullRequest {
        header,
        draft,
        description,
        footers,
        coauthors,
    }
}

#[test]
fn extracts_a_fully_spec_compliant_pull_request() {
    let input = "feat(search): add fuzzy matching to the product search\n\n\
        ## Summary\n\
        Customers frequently misspell product names and get zero results.\n\
        Trigram-based matching is the fallback when an exact search finds\n\
        nothing.\n\n\
        ## Testing\n\
        - Added unit tests for the trigram scorer\n\
        - Ran the search benchmark: p95 latency 41 ms → 44 ms\n\n\
        Closes #482\n\
        Refs: 4f2a9c1\n\
        Co-authored-by: Sam Rivera <sam@example.com>";

    let parsed = parse_pull_request(input);

    assert_eq!(
        parsed.pull_request,
        pull_request(
            header(
                "feat",
                Some("search"),
                false,
                "add fuzzy matching to the product search"
            ),
            false,
            Some(Description {
                preamble: None,
                sections: vec![
                    section(
                        "Summary",
                        "Customers frequently misspell product names and get zero results.\n\
                         Trigram-based matching is the fallback when an exact search finds\n\
                         nothing.",
                    ),
                    section(
                        "Testing",
                        "- Added unit tests for the trigram scorer\n\
                         - Ran the search benchmark: p95 latency 41 ms → 44 ms",
                    ),
                ],
            }),
            vec![footer("Closes", "482"), footer("Refs", "4f2a9c1")],
            vec![coauthor(
                "Sam Rivera <sam@example.com>",
                Some("Sam Rivera"),
                Some("sam@example.com"),
            )],
        )
    );
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn sets_the_draft_prefix_aside_and_keeps_the_title_clean() {
    let parsed = parse_pull_request("Draft: perf(db): batch inserts in the import job");

    assert!(parsed.pull_request.draft);
    assert_eq!(
        parsed.pull_request.header,
        header("perf", Some("db"), false, "batch inserts in the import job")
    );
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn ignores_the_case_of_the_draft_prefix() {
    // The spec forbids case-sensitive treatment of the units, and GitLab's
    // prefix arrives in whichever case the platform writes it.
    let parsed = parse_pull_request("draft: fix: correct the off-by-one");

    assert!(parsed.pull_request.draft);
    assert_eq!(
        parsed.pull_request.header,
        header("fix", None, false, "correct the off-by-one")
    );
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn treats_a_title_that_only_looks_like_a_draft_prefix_as_a_header() {
    // `Drafts:` is not the prefix, so it stays in the title as written.
    let parsed = parse_pull_request("Drafts: keep the old aliases working");

    assert!(!parsed.pull_request.draft);
    assert_eq!(parsed.pull_request.header.r#type.as_deref(), Some("Drafts"));
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn splits_sections_regardless_of_heading_case() {
    let parsed = parse_pull_request(
        "fix(checkout): keep the pay button visible\n\n\
         ## summary\n\
         The sticky footer covered the pay button.\n\n\
         ## NOTES FOR REVIEWERS\n\
         The change is one CSS rule.\n\n\
         ## Testing\n\
         Checked at 320 px wide.",
    );

    let description = parsed.pull_request.description.as_ref().expect("description");
    let headings: Vec<&str> = description.sections.iter().map(|s| s.heading.as_str()).collect();
    assert_eq!(headings, vec!["summary", "NOTES FOR REVIEWERS", "Testing"]);
    assert_eq!(description.sections[1].content, "The change is one CSS rule.");
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn nests_deeper_headings_inside_the_section_above() {
    let parsed = parse_pull_request(
        "docs: explain the wrap\n\n\
         ## Notes\n\
         Top-level note.\n\n\
         ### Detail\n\
         A deeper level-three heading is content, not a section.",
    );

    let description = parsed.pull_request.description.as_ref().expect("description");
    assert_eq!(description.sections.len(), 1);
    assert_eq!(
        description.sections[0].content,
        "Top-level note.\n\n### Detail\nA deeper level-three heading is content, not a section."
    );
}

#[test]
fn keeps_description_content_verbatim() {
    // Blank lines inside a section are content, tables and fences survive,
    // and nothing is reflowed — a formatter must be able to re-emit the
    // same meaning.
    let parsed = parse_pull_request(
        "fix(ui): align the toolbar\n\n\
         ## Screenshots\n\
         | Before | After |\n\
         | ------ | ----- |\n\
         | ![b](b.png) | ![a](a.png) |\n\n\
         ## Testing\n\
         ```shell\n\
         npm run build\n\
         ```",
    );

    let description = parsed.pull_request.description.as_ref().expect("description");
    assert_eq!(
        description.sections[0].content,
        "| Before | After |\n| ------ | ----- |\n| ![b](b.png) | ![a](a.png) |"
    );
    assert_eq!(description.sections[1].content, "```shell\nnpm run build\n```");
}

#[test]
fn reads_both_footer_separators_and_the_coauthor_trailer() {
    let parsed = parse_pull_request(
        "refactor(billing): split invoice generation out of the order service\n\n\
         ## Summary\n\
         No behavior change; invoice generation moves to `billing/invoices`.\n\n\
         Refs #301\n\
         Refs: 4f2a9c1\n\
         Fixes #77\n\
         Co-authored-by: bare@example.com",
    );

    assert_eq!(
        parsed.pull_request.footers,
        vec![footer("Refs", "301"), footer("Refs", "4f2a9c1"), footer("Fixes", "77"),]
    );
    assert_eq!(
        parsed.pull_request.coauthors,
        vec![coauthor("bare@example.com", None, Some("bare@example.com"))]
    );
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn prefers_the_colon_separator_when_a_value_contains_a_hash() {
    let parsed = parse_pull_request("docs: note the alias\n\n## Summary\nMoved.\n\nRefs: 7 #related");

    assert_eq!(parsed.pull_request.footers, vec![footer("Refs", "7 #related")]);
}

#[test]
fn leaves_hash_mentions_in_prose_out_of_the_footer_set() {
    let parsed = parse_pull_request(
        "feat: note the fix\n\n## Summary\nThe fix #12 landed last week, so this only documents it.",
    );

    assert_eq!(parsed.pull_request.footers, Vec::new());
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn keeps_prose_before_the_first_heading_as_the_preamble() {
    let parsed = parse_pull_request("feat: x\n\nA sentence that forgot its heading.\n\n## Summary\nContent.");

    let description = parsed.pull_request.description.as_ref().expect("description");
    assert_eq!(
        description.preamble.as_deref(),
        Some("A sentence that forgot its heading.")
    );
    assert_eq!(description.sections.len(), 1);
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn records_a_description_with_no_section_headings() {
    let parsed = parse_pull_request("feat: x\n\nThe description forgot every heading.");

    assert_eq!(
        parsed
            .pull_request
            .description
            .as_ref()
            .and_then(|d| d.preamble.as_deref()),
        Some("The description forgot every heading.")
    );
    assert!(
        parsed
            .pull_request
            .description
            .as_ref()
            .expect("description")
            .sections
            .is_empty()
    );
    assert_eq!(parsed.notes, vec![PullRequestNote::MissingSectionHeadings]);
}

#[test]
fn records_a_title_that_carries_no_type() {
    let parsed = parse_pull_request("add fuzzy matching to the product search");

    assert_eq!(parsed.pull_request.header.r#type, None);
    assert_eq!(
        parsed.pull_request.header.subject,
        "add fuzzy matching to the product search"
    );
    assert_eq!(parsed.notes, vec![PullRequestNote::MissingType]);
}

#[test]
fn records_a_description_glued_to_the_title() {
    let parsed = parse_pull_request("feat: x\n## Summary\nContent.");

    assert!(parsed.pull_request.description.is_some());
    assert_eq!(parsed.notes, vec![PullRequestNote::MissingBlankLineAfterTitle]);
}

#[test]
fn records_footers_that_are_not_separated_from_the_description() {
    let parsed = parse_pull_request("feat: x\n\n## Summary\nContent.\nCloses #482");

    assert_eq!(parsed.pull_request.footers, vec![footer("Closes", "482")]);
    assert_eq!(parsed.notes, vec![PullRequestNote::MissingBlankLineBeforeFooters]);
}

#[test]
fn parses_an_empty_request_without_failing() {
    let parsed = parse_pull_request("");

    assert_eq!(parsed.pull_request, PullRequest::default());
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn parses_a_title_only_request_without_failing() {
    let parsed = parse_pull_request("fix: correct the off-by-one");

    assert_eq!(
        parsed.pull_request,
        pull_request(
            header("fix", None, false, "correct the off-by-one"),
            false,
            None,
            vec![],
            vec![]
        )
    );
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn folds_crlf_line_endings_and_trailing_blanks() {
    let parsed = parse_pull_request("feat: x\r\n\r\n## Summary\r\nBody line.\r\n\r\nCloses #1\r\n\r\n");

    assert_eq!(parsed.pull_request.header.subject, "x");
    assert_eq!(
        parsed.pull_request.description.as_ref().map(|d| d.sections.len()),
        Some(1)
    );
    assert_eq!(parsed.pull_request.footers, vec![footer("Closes", "1")]);
    assert_eq!(parsed.notes, Vec::new());
}

#[test]
fn parsing_never_changes_the_input() {
    let input = "Draft: feat(api)!: x\r\n\r\n## Summary\r\nbody\r\n\r\nCloses #1\r\n";
    let owned = input.to_string();

    let _ = parse_pull_request(&owned);

    assert_eq!(owned, input);
}
