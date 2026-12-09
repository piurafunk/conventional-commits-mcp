//! A shared corpus of Conventional Pull Requests the spec core is judged
//! against.
//!
//! Each fixture carries the answers that have to hold together: the
//! diagnostics `validate_pull_request_text` must report for the request as
//! written, and the exact text the formatter must produce for it.
//!
//! Tests that need a request should reach into here rather than invent another
//! string, so that a change in behaviour shows up as one diff in one place.

use ccmcp_core::Code;

/// One pull request and the answers the pipeline owes it.
pub struct PullRequestBody {
    /// What the fixture exercises, and how it shows up in test output.
    pub name: &'static str,
    /// The request as an author would write it.
    pub input: &'static str,
    /// The codes `validate_pull_request_text` must report for `input`, in
    /// report order.
    pub codes: &'static [Code],
    /// The exact text `format_pull_request` must produce from
    /// `parse_pull_request(input)`.
    pub formatted: &'static str,
}

/// Every fixture, in the order a reader meets the spec: conforming shapes
/// first, then the ways a request can be written loosely.
pub const CASES: &[PullRequestBody] = &[
    // --- Conforming shapes ------------------------------------------------
    //
    // The whole spec in one request: a scoped title, sections, both footer
    // separator forms, and a co-author trailer.
    PullRequestBody {
        name: "fully_spec_compliant",
        codes: &[Code::PrTitleOverSoftLimit],
        input: "feat(search): add fuzzy matching to the product search\n\n\
                ## Summary\n\
                Customers frequently misspell product names and get zero results.\n\n\
                ## Testing\n\
                - Added unit tests for the trigram scorer\n\n\
                Closes #482\n\
                Refs: 4f2a9c1\n\
                Co-authored-by: Sam Rivera <sam@example.com>",
        // The `Closes #482` form is emitted as the canonical `Closes: 482`.
        formatted: "feat(search): add fuzzy matching to the product search\n\n\
                    ## Summary\n\
                    Customers frequently misspell product names and get zero results.\n\n\
                    ## Testing\n\
                    - Added unit tests for the trigram scorer\n\n\
                    Closes: 482\n\
                    Refs: 4f2a9c1\n\
                    Co-authored-by: Sam Rivera <sam@example.com>",
    },
    // The smallest request the specification allows.
    PullRequestBody {
        name: "title_only",
        codes: &[Code::PrMissingDescription],
        input: "fix: correct the off-by-one",
        formatted: "fix: correct the off-by-one",
    },
    // A breaking marker on the title, spelled the way commits spell it.
    PullRequestBody {
        name: "breaking_title",
        codes: &[Code::PrMissingTestingSection, Code::PrMarkerWithoutBreakingSection],
        input: "feat(api)!: drop the legacy search route\n\n## Summary\nGone in 3.0.",
        formatted: "feat(api)!: drop the legacy search route\n\n## Summary\nGone in 3.0.",
    },
    // Drafts carry the prefix platforms without a draft feature use, and
    // the formatter always writes it in the same case.
    PullRequestBody {
        name: "draft_prefix",
        codes: &[Code::PrMissingDescription],
        input: "draft: perf(db): batch inserts in the import job",
        formatted: "Draft: perf(db): batch inserts in the import job",
    },
    PullRequestBody {
        name: "draft_prefix_with_a_description",
        codes: &[Code::PrMissingTestingSection],
        input: "Draft: fix(checkout): keep the pay button visible\n\n\
                ## Summary\n\
                The sticky footer covered the pay button.",
        formatted: "Draft: fix(checkout): keep the pay button visible\n\n\
                    ## Summary\n\
                    The sticky footer covered the pay button.",
    },
    // --- Markdown that must survive verbatim ------------------------------
    //
    // Tables, images, and blank lines inside a section are content: the
    // formatter arranges the blocks around them and touches nothing inside.
    PullRequestBody {
        name: "markdown_structure_is_reemitted_verbatim",
        codes: &[Code::PrMissingSummarySection],
        input: "fix(ui): align the toolbar\n\n\
                ## Screenshots\n\
                | Before | After |\n\
                | ------ | ----- |\n\
                | ![b](b.png) | ![a](a.png) |\n\n\
                ## Testing\n\
                ```shell\n\
                npm run build\n\
                ```",
        formatted: "fix(ui): align the toolbar\n\n\
                    ## Screenshots\n\
                    | Before | After |\n\
                    | ------ | ----- |\n\
                    | ![b](b.png) | ![a](a.png) |\n\n\
                    ## Testing\n\
                    ```shell\n\
                    npm run build\n\
                    ```",
    },
    // A level-three heading is content of the section above it.
    PullRequestBody {
        name: "nested_headings_stay_content",
        codes: &[Code::PrMissingSummarySection, Code::PrMissingTestingSection],
        input: "docs: explain the wrap\n\n\
                ## Notes\n\
                Top-level note.\n\n\
                ### Detail\n\
                A deeper heading is content, not a section.",
        formatted: "docs: explain the wrap\n\n\
                    ## Notes\n\
                    Top-level note.\n\n\
                    ### Detail\n\
                    A deeper heading is content, not a section.",
    },
    // Heading text is not case-folded, because the spec forbids treating the
    // units case-sensitively.
    PullRequestBody {
        name: "headings_keep_their_case",
        codes: &[Code::PrMissingTestingSection],
        input: "fix(checkout): keep the pay button visible\n\n\
                ## summary\n\
                The sticky footer covered the pay button.\n\n\
                ## NOTES FOR REVIEWERS\n\
                The change is one CSS rule.",
        formatted: "fix(checkout): keep the pay button visible\n\n\
                    ## summary\n\
                    The sticky footer covered the pay button.\n\n\
                    ## NOTES FOR REVIEWERS\n\
                    The change is one CSS rule.",
    },
    // --- Loose ways of writing the same request ---------------------------
    //
    // Prose before the first heading has nowhere to go but in front of the
    // sections, still separated by a blank line.
    PullRequestBody {
        name: "preamble_before_the_first_heading",
        codes: &[Code::PrMissingTestingSection],
        input: "feat: note the alias\n\nA sentence that forgot its heading.\n\n## Summary\nMoved.",
        formatted: "feat: note the alias\n\nA sentence that forgot its heading.\n\n## Summary\nMoved.",
    },
    // Both footer separators parse, and both come back as the colon form.
    PullRequestBody {
        name: "footers_are_canonicalized_to_the_colon_separator",
        codes: &[Code::PrTitleOverSoftLimit, Code::PrMissingTestingSection],
        input: "refactor(billing): split invoice generation out of the order service\n\n\
                ## Summary\n\
                No behavior change; invoice generation moves to `billing/invoices`.\n\n\
                Refs #301\n\
                Fixes #77",
        formatted: "refactor(billing): split invoice generation out of the order service\n\n\
                    ## Summary\n\
                    No behavior change; invoice generation moves to `billing/invoices`.\n\n\
                    Refs: 301\n\
                    Fixes: 77",
    },
    // A value that itself contains ` #` stays whole: the colon form is what
    // makes that unambiguous on the way back out.
    PullRequestBody {
        name: "footer_value_containing_a_hash",
        codes: &[Code::PrMissingTestingSection],
        input: "docs: note the alias\n\n## Summary\nMoved.\n\nRefs: 7 #related",
        formatted: "docs: note the alias\n\n## Summary\nMoved.\n\nRefs: 7 #related",
    },
    // A multi-line value keeps its indented continuations.
    PullRequestBody {
        name: "multi_line_footer_value",
        codes: &[Code::PrMissingTestingSection],
        input: "fix: patch the parser\n\n## Summary\nOne line.\n\n\
                Reviewed-by: Ada Lovelace\n  with a continuation line",
        formatted: "fix: patch the parser\n\n## Summary\nOne line.\n\n\
                    Reviewed-by: Ada Lovelace\n  with a continuation line",
    },
    // Co-authors keep their own trailer block, after the other footers.
    PullRequestBody {
        name: "coauthor_trailers",
        codes: &[Code::PrMissingTestingSection],
        input: "docs: explain the wrap\n\n## Summary\nMoved.\n\nCo-authored-by: bare@example.com",
        formatted: "docs: explain the wrap\n\n## Summary\nMoved.\n\nCo-authored-by: bare@example.com",
    },
    // Blank lines around and between blocks are separators, not content.
    PullRequestBody {
        name: "surrounding_and_extra_blank_lines",
        codes: &[Code::PrMissingTestingSection],
        input: "\n\nfeat: x\r\n\r\n\r\n## Summary\r\nBody line.\r\n\r\nCloses #1\r\n\r\n",
        formatted: "feat: x\n\n## Summary\nBody line.\n\nCloses: 1",
    },
    // The request the parser calls incomplete still gets arranged rather than
    // dropped: a description with no headings is emitted as it was written.
    PullRequestBody {
        name: "description_without_section_headings",
        codes: &[
            Code::PrDescriptionWithoutSections,
            Code::PrMissingSummarySection,
            Code::PrMissingTestingSection,
        ],
        input: "feat: x\n\nThe description forgot every heading.",
        formatted: "feat: x\n\nThe description forgot every heading.",
    },
    // A title with no type is not the formatter's to fix.
    PullRequestBody {
        name: "title_without_a_type",
        codes: &[Code::MissingType, Code::PrMissingDescription],
        input: "add fuzzy matching to the product search",
        formatted: "add fuzzy matching to the product search",
    },
    // --- Ways a request can fail to conform --------------------------------
    //
    // Each fixture isolates one finding, so the corpus pins every `PRnnn`
    // code end to end alongside the formatter's answers.
    PullRequestBody {
        name: "description_glued_to_the_title",
        codes: &[Code::PrMissingBlankLineAfterTitle],
        input: "fix: align the toolbar\n## Summary\nMoves the toolbar down.\n\n## Testing\nChecked at 320 px.",
        formatted: "fix: align the toolbar\n\n## Summary\nMoves the toolbar down.\n\n## Testing\nChecked at 320 px.",
    },
    PullRequestBody {
        name: "footers_glued_to_the_description",
        codes: &[Code::PrMissingBlankLineBeforeFooters],
        input: "fix: align the toolbar\n\n## Summary\nMoves the toolbar down.\n\n## Testing\nChecked at 320 px.\nCloses #1",
        formatted: "fix: align the toolbar\n\n## Summary\nMoves the toolbar down.\n\n## Testing\nChecked at 320 px.\n\nCloses: 1",
    },
    PullRequestBody {
        name: "title_over_the_hard_limit",
        codes: &[Code::PrTitleOverHardLimit],
        input: "feat(search): add fuzzy matching with trigram scoring and a learned reranker to the product search\n\n## Summary\nExact search misses misspelled queries; fuzzy matching is the fallback.\n\n## Testing\nRan the search benchmark: p95 latency 41 ms → 44 ms.",
        formatted: "feat(search): add fuzzy matching with trigram scoring and a learned reranker to the product search\n\n## Summary\nExact search misses misspelled queries; fuzzy matching is the fallback.\n\n## Testing\nRan the search benchmark: p95 latency 41 ms → 44 ms.",
    },
    PullRequestBody {
        name: "title_with_a_wip_tag",
        codes: &[Code::PrTitleContainsMarkers],
        input: "feat: [WIP] add fuzzy matching\n\n## Summary\nThe trigram scorer is wired into the search endpoint.\n\n## Testing\nUnit tests for the trigram scorer.",
        formatted: "feat: [WIP] add fuzzy matching\n\n## Summary\nThe trigram scorer is wired into the search endpoint.\n\n## Testing\nUnit tests for the trigram scorer.",
    },
    PullRequestBody {
        name: "title_ending_in_a_period",
        codes: &[Code::PrTitleEndsWithPeriod],
        input: "fix: correct the retry example in the README.\n\n## Summary\nThe example passed milliseconds to `retry()`, which takes seconds.\n\n## Testing\nRendered the README and checked the example output.",
        formatted: "fix: correct the retry example in the README.\n\n## Summary\nThe example passed milliseconds to `retry()`, which takes seconds.\n\n## Testing\nRendered the README and checked the example output.",
    },
];
