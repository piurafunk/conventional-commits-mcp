//! A shared corpus of commit messages the whole spec core is judged against.
//!
//! Each module in this crate has its own tests for its own rules. This corpus
//! answers a different question: given a message a real contributor might
//! write, does the pipeline as a whole — parse, then format, then validate —
//! agree with itself? Every fixture therefore carries the answers that have to
//! hold together: the diagnostics for the message as written, and the exact
//! text the formatter must produce for it.
//!
//! Tests that need a message should reach into here rather than invent another
//! string, so that a change in behaviour shows up as one diff in one place
//! instead of drifting across every test file.

use ccmcp_core::Code;

/// One commit message and the answers the pipeline owes it.
pub struct Fixture {
    /// What the fixture exercises, and how it shows up in test output.
    pub name: &'static str,
    /// The message as a contributor would write it.
    pub input: &'static str,
    /// The codes `validate_text` must report for `input`, in report order.
    pub codes: &'static [Code],
    /// The exact text `format` must produce from `parse(input)`.
    pub formatted: &'static str,
}

/// Every fixture, in the order a reader meets the spec: conforming shapes
/// first, then each way a message can fail to conform.
pub const CASES: &[Fixture] = &[
    // --- Conforming shapes ------------------------------------------------
    //
    // The smallest message the specification allows, and the baseline the rest
    // of the corpus is measured against.
    Fixture {
        name: "minimal_header",
        input: "fix: correct the off-by-one",
        codes: &[],
        formatted: "fix: correct the off-by-one",
    },
    // A scope on the header, which the parser must keep out of the subject.
    Fixture {
        name: "scoped_header",
        input: "feat(api): drop the legacy route",
        codes: &[],
        formatted: "feat(api): drop the legacy route",
    },
    // A colon inside the scope. The header split has to skip colons between
    // parentheses, or the subject is cut in half.
    Fixture {
        name: "scope_containing_a_colon",
        input: r"fix(http:/\/x): tighten the matcher",
        codes: &[],
        formatted: r"fix(http:/\/x): tighten the matcher",
    },
    // Colons in the subject are prose, not structure.
    Fixture {
        name: "colons_in_the_subject",
        input: "docs: explain `parse()` — see notes: below",
        codes: &[],
        formatted: "docs: explain `parse()` — see notes: below",
    },
    // A body and no footers — the most common shape in a real history, and the
    // one that must stay completely quiet.
    Fixture {
        name: "body_without_footers",
        input: "fix: patch the parser\n\nThe parser dropped scoped headers.",
        codes: &[],
        formatted: "fix: patch the parser\n\nThe parser dropped scoped headers.",
    },
    // Several paragraphs. Blank lines inside the body are content, not
    // separators between sections.
    Fixture {
        name: "multi_paragraph_body",
        input: "docs: explain the wrap\n\nFirst paragraph explains the change.\n\nSecond paragraph explains the trade-off.",
        codes: &[],
        formatted: "docs: explain the wrap\n\nFirst paragraph explains the change.\n\nSecond paragraph explains the trade-off.",
    },
    // Lists survive formatting; reflowing them would destroy the list.
    Fixture {
        name: "bulleted_body",
        input: "docs: list the rules\n\n- first rule\n* second rule\n1. third rule",
        codes: &[],
        formatted: "docs: list the rules\n\n- first rule\n* second rule\n1. third rule",
    },
    // Fenced blocks survive formatting for the same reason.
    Fixture {
        name: "code_fence_body",
        input: "docs: show the invocation\n\n```shell\ncargo test -p ccmcp-core\n```",
        codes: &[],
        formatted: "docs: show the invocation\n\n```shell\ncargo test -p ccmcp-core\n```",
    },
    // Prose wrapped at some other width comes back at CCMCP's 72 columns. The
    // words are preserved; only the line breaks move.
    Fixture {
        name: "soft_wrapped_body",
        input: "docs: reflow the body\n\nThe formatter reflows prose only, so a paragraph that was soft-wrapped at some other width comes back at the width CCMCP uses.",
        codes: &[],
        formatted: "docs: reflow the body\n\nThe formatter reflows prose only, so a paragraph that was soft-wrapped\nat some other width comes back at the width CCMCP uses.",
    },
    // A `Token:` shape inside a body is prose. Only a trailing run of trailer
    // lines is a footer block.
    Fixture {
        name: "prose_that_looks_like_a_footer",
        input: "feat: note the decision\n\nWe discussed: shipping late.\nDecided to wait.",
        codes: &[],
        formatted: "feat: note the decision\n\nWe discussed: shipping late. Decided to wait.",
    },
    // Reflowing the body can move a `Token:`-shaped word to the start of a
    // line. Mid-body that is still prose, because only a *trailing* run of
    // trailer lines is a footer block, so nothing here may be extracted.
    Fixture {
        name: "token_shaped_word_reflowed_to_a_line_start",
        input: "docs: explain the rename\n\nThe migration guide keeps the old name documented beside the new one so that nobody has to compare two documents to follow the rename through Note: the alias stops resolving in the next release and callers on the old spelling should move now",
        codes: &[],
        formatted: "docs: explain the rename\n\nThe migration guide keeps the old name documented beside the new one so\nthat nobody has to compare two documents to follow the rename through\nNote: the alias stops resolving in the next release and callers on the\nold spelling should move now",
    },
    // Reflow can also leave a `Token:`-shaped line as the body's *last* line,
    // which the parser would read as a footer and steal those words out of the
    // body. The formatter joins that line back onto the one above it, so the
    // result runs past 72 columns rather than changing meaning.
    Fixture {
        name: "trailing_token_shaped_line_stays_in_the_body",
        input: "docs: explain the rename\n\nThe migration guide keeps the old name documented beside the new one so that nobody has to compare two documents to follow the rename through Note: the alias stops resolving in the next release.",
        codes: &[],
        formatted: "docs: explain the rename\n\nThe migration guide keeps the old name documented beside the new one so\nthat nobody has to compare two documents to follow the rename through Note: the alias stops resolving in the next release.",
    },
    // Only the last paragraph is constrained: the first one reflows at 72
    // columns exactly as it always did, and the join happens in the last.
    Fixture {
        name: "only_the_last_paragraph_is_joined_back",
        input: "docs: explain the rename\n\nThe migration guide keeps the old name documented beside the new one so that nobody has to compare two documents to follow the rename through the whole migration.\n\nThe upgrade guide explains the rename beside the old spelling because readers should not have to diff two documents to learn what changed Note: the alias stops resolving in the next release.",
        codes: &[],
        formatted: "docs: explain the rename\n\nThe migration guide keeps the old name documented beside the new one so\nthat nobody has to compare two documents to follow the rename through\nthe whole migration.\n\nThe upgrade guide explains the rename beside the old spelling because\nreaders should not have to diff two documents to learn what changed Note: the alias stops resolving in the next release.",
    },
    // Every piece at once: scope, `!`, body, footers, and a co-author.
    Fixture {
        name: "fully_spec_compliant",
        input: "feat(api)!: drop the legacy route\n\nThe route is replaced by /v2/widgets.\n\nReviewed-by: Ada <ada@example.com>\nBREAKING CHANGE: /v1/widgets is gone\nCo-authored-by: Grace <grace@example.com>",
        codes: &[],
        formatted: "feat(api)!: drop the legacy route\n\nThe route is replaced by /v2/widgets.\n\nReviewed-by: Ada <ada@example.com>\nBREAKING CHANGE: /v1/widgets is gone\nCo-authored-by: Grace <grace@example.com>",
    },
    // The hyphenated spelling of the breaking footer is as valid as the spaced
    // one, and the parser has to accept both tokens.
    Fixture {
        name: "hyphenated_breaking_footer",
        input: "feat!: drop the legacy route\n\nBREAKING-CHANGE: /v1/widgets is gone",
        codes: &[],
        formatted: "feat!: drop the legacy route\n\nBREAKING-CHANGE: /v1/widgets is gone",
    },
    // An indented line continues the footer above it. The formatter has to
    // re-indent it, or the value stops being one value.
    Fixture {
        name: "multi_line_footer_value",
        input: "feat!: drop the legacy route\n\nBREAKING CHANGE: the first line\n  the second line",
        codes: &[],
        formatted: "feat!: drop the legacy route\n\nBREAKING CHANGE: the first line\n  the second line",
    },
    // Both co-author shapes the validator accepts, `Name <email>` and a bare
    // address. Neither may be diagnosed.
    Fixture {
        name: "coauthor_trailers",
        input: "feat: credit the pair\n\nCo-authored-by: Ada Lovelace <ada@example.com>\nCo-authored-by: bare@example.com",
        codes: &[],
        formatted: "feat: credit the pair\n\nCo-authored-by: Ada Lovelace <ada@example.com>\nCo-authored-by: bare@example.com",
    },
    // Windows line endings and a trailing newline. Both are presentation, so
    // both fold away and the message comes back on LF.
    Fixture {
        name: "crlf_line_endings",
        input: "feat: fold the line endings\r\n\r\nThe body arrives with CRLF.\r\n\r\nRefs: 7\r\n",
        codes: &[],
        formatted: "feat: fold the line endings\n\nThe body arrives with CRLF.\n\nRefs: 7",
    },
    // Blank lines around the message are not part of it.
    Fixture {
        name: "surrounding_blank_lines",
        input: "\n\nfeat: tidy the header\n\n\nfirst paragraph\n\nsecond paragraph\n\n\n",
        codes: &[],
        formatted: "feat: tidy the header\n\nfirst paragraph\n\nsecond paragraph",
    },
    // --- Messages that do not conform -------------------------------------
    //
    // No `type:` at all — the shape an ordinary git commit has.
    Fixture {
        name: "no_type",
        input: "drop the legacy route",
        codes: &[Code::MissingType],
        formatted: "drop the legacy route",
    },
    // Nothing at all. Both header rules fire, and the formatter has nothing to
    // say.
    Fixture {
        name: "empty_message",
        input: "",
        codes: &[Code::MissingType, Code::MissingSubject],
        formatted: "",
    },
    // A type with no description after the colon.
    Fixture {
        name: "empty_subject",
        input: "feat:",
        codes: &[Code::MissingSubject],
        formatted: "feat:",
    },
    // Over the 50-character soft limit but inside the hard one: a warning.
    Fixture {
        name: "subject_over_the_soft_limit",
        input: "perf: refactor the matcher so it reads top to bottom without backtracking",
        codes: &[Code::SubjectTooLong],
        formatted: "perf: refactor the matcher so it reads top to bottom without backtracking",
    },
    // Over the 72-character hard limit: an error, and not a warning as well.
    Fixture {
        name: "subject_over_the_hard_limit",
        input: "perf: rewrite the matcher to avoid the backtracking blowup on pathological input patterns",
        codes: &[Code::SubjectOverHardLimit],
        formatted: "perf: rewrite the matcher to avoid the backtracking blowup on pathological input patterns",
    },
    // The `!` marker with no footer to explain it. Conformant, but a reader
    // who only reads the footers misses the break.
    Fixture {
        name: "breaking_marker_without_footer",
        input: "feat!: drop the legacy route",
        codes: &[Code::MarkerWithoutFooter],
        formatted: "feat!: drop the legacy route",
    },
    // The footer with no marker — the mirror case.
    Fixture {
        name: "breaking_footer_without_marker",
        input: "feat: drop the legacy route\n\nBREAKING CHANGE: /v1/widgets is gone",
        codes: &[Code::FooterWithoutMarker],
        formatted: "feat: drop the legacy route\n\nBREAKING CHANGE: /v1/widgets is gone",
    },
    // Rules 12 and 16: a lowercased breaking footer is misspelled, and because
    // it is not a marker either, the `!` is left unexplained as well.
    Fixture {
        name: "lowercase_breaking_footer",
        input: "feat!: drop the legacy route\n\nbreaking-change: the route is gone",
        codes: &[Code::MarkerWithoutFooter, Code::BreakingFooterNotUppercase],
        formatted: "feat!: drop the legacy route\n\nbreaking-change: the route is gone",
    },
    // Content on the line after the header. The validator reports the blank
    // line that was missing; the formatter supplies it.
    Fixture {
        name: "body_glued_to_the_header",
        input: "feat: tidy the header\nthe body follows immediately",
        codes: &[Code::MissingBlankLineAfterHeader],
        formatted: "feat: tidy the header\n\nthe body follows immediately",
    },
    // The footer block glued to the body. The same division of labour.
    Fixture {
        name: "footers_glued_to_the_body",
        input: "feat: tidy the header\n\nbody text\nRefs: 7",
        codes: &[Code::MissingBlankLineBeforeFooters],
        formatted: "feat: tidy the header\n\nbody text\n\nRefs: 7",
    },
    // A footer token with no value. The colon stays; the formatter does not
    // invent a value.
    Fixture {
        name: "empty_footer_value",
        input: "feat: tidy the footer block\n\nRefs:",
        codes: &[Code::EmptyFooterValue],
        formatted: "feat: tidy the footer block\n\nRefs:",
    },
    // A co-author that is neither `Name <email>` nor an address.
    Fixture {
        name: "malformed_coauthor",
        input: "feat: credit someone\n\nCo-authored-by: just a name",
        codes: &[Code::MalformedCoAuthor],
        formatted: "feat: credit someone\n\nCo-authored-by: just a name",
    },
];
