//! A shared corpus of Conventional Pull Requests the formatter is judged against.
//!
//! The commit corpus carries recorded diagnostics as well, because validation
//! is part of that pipeline; Conventional Pull Request validation is a
//! separate concern with its own codes, so this corpus carries only the two
//! answers the formatter owes: the text it must produce, and the request that
//! text describes.
//!
//! Tests that need a request should reach into here rather than invent another
//! string, so that a change in behaviour shows up as one diff in one place.

/// One pull request and the answers the formatter owes it.
pub struct PullRequestBody {
    /// What the fixture exercises, and how it shows up in test output.
    pub name: &'static str,
    /// The request as an author would write it.
    pub input: &'static str,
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
        input: "fix: correct the off-by-one",
        formatted: "fix: correct the off-by-one",
    },
    // A breaking marker on the title, spelled the way commits spell it.
    PullRequestBody {
        name: "breaking_title",
        input: "feat(api)!: drop the legacy search route\n\n## Summary\nGone in 3.0.",
        formatted: "feat(api)!: drop the legacy search route\n\n## Summary\nGone in 3.0.",
    },
    // Drafts carry the prefix platforms without a draft feature use, and
    // the formatter always writes it in the same case.
    PullRequestBody {
        name: "draft_prefix",
        input: "draft: perf(db): batch inserts in the import job",
        formatted: "Draft: perf(db): batch inserts in the import job",
    },
    PullRequestBody {
        name: "draft_prefix_with_a_description",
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
        input: "feat: note the alias\n\nA sentence that forgot its heading.\n\n## Summary\nMoved.",
        formatted: "feat: note the alias\n\nA sentence that forgot its heading.\n\n## Summary\nMoved.",
    },
    // Both footer separators parse, and both come back as the colon form.
    PullRequestBody {
        name: "footers_are_canonicalized_to_the_colon_separator",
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
        input: "docs: note the alias\n\n## Summary\nMoved.\n\nRefs: 7 #related",
        formatted: "docs: note the alias\n\n## Summary\nMoved.\n\nRefs: 7 #related",
    },
    // A multi-line value keeps its indented continuations.
    PullRequestBody {
        name: "multi_line_footer_value",
        input: "fix: patch the parser\n\n## Summary\nOne line.\n\n\
                Reviewed-by: Ada Lovelace\n  with a continuation line",
        formatted: "fix: patch the parser\n\n## Summary\nOne line.\n\n\
                    Reviewed-by: Ada Lovelace\n  with a continuation line",
    },
    // Co-authors keep their own trailer block, after the other footers.
    PullRequestBody {
        name: "coauthor_trailers",
        input: "docs: explain the wrap\n\n## Summary\nMoved.\n\nCo-authored-by: bare@example.com",
        formatted: "docs: explain the wrap\n\n## Summary\nMoved.\n\nCo-authored-by: bare@example.com",
    },
    // Blank lines around and between blocks are separators, not content.
    PullRequestBody {
        name: "surrounding_and_extra_blank_lines",
        input: "\n\nfeat: x\r\n\r\n\r\n## Summary\r\nBody line.\r\n\r\nCloses #1\r\n\r\n",
        formatted: "feat: x\n\n## Summary\nBody line.\n\nCloses: 1",
    },
    // The request the parser calls incomplete still gets arranged rather than
    // dropped: a description with no headings is emitted as it was written.
    PullRequestBody {
        name: "description_without_section_headings",
        input: "feat: x\n\nThe description forgot every heading.",
        formatted: "feat: x\n\nThe description forgot every heading.",
    },
    // A title with no type is not the formatter's to fix.
    PullRequestBody {
        name: "title_without_a_type",
        input: "add fuzzy matching to the product search",
        formatted: "add fuzzy matching to the product search",
    },
];
