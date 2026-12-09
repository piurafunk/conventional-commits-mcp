//! The published diagnostics reference must not drift from the validator.
//!
//! `docs/diagnostics.md` is the contract's published form: consumers read the
//! `CCnnn`/`PRnnn` tables there to learn which codes exist and how loudly
//! each one speaks. Two comparisons close the loop from a new `Code` variant to the
//! published table, and neither is byte-for-byte — the doc may reflow,
//! re-word, or re-order freely:
//!
//! 1. the exhaustive match below against `Code::ALL`, which catches a variant
//!    that never made it into the constant;
//! 2. `Code::ALL` and its severities against the doc's table, which catches a
//!    code the doc has not followed.

use std::collections::BTreeMap;

use app::ccmcp_spec::{Code, Severity};

/// Names the `Code` variants once, for both checks below.
///
/// The list and the exhaustive `match` come from the same invocation, so
/// they cannot drift apart, and the match has no wildcard arm: a variant
/// added to `Code` fails to compile here until it is named. That is what
/// makes the list complete — without it, a variant missing from `Code::ALL`
/// would leave both sides of the doc comparison short by the same code and
/// CI would stay green.
macro_rules! code_variants {
    ($($variant:ident),+ $(,)?) => {
        /// Every `Code` variant, in the order the doc lists them.
        const VARIANTS: &[Code] = &[ $(Code::$variant),+ ];

        /// The variant itself, reached through the exhaustive match.
        fn variant(code: Code) -> Code {
            match code {
                $(Code::$variant => code,)+
            }
        }
    };
}

code_variants! {
    MissingBlankLineAfterHeader,
    MissingBlankLineBeforeFooters,
    MissingType,
    MissingSubject,
    SubjectTooLong,
    SubjectOverHardLimit,
    MarkerWithoutFooter,
    FooterWithoutMarker,
    MalformedFooterToken,
    BreakingFooterNotUppercase,
    EmptyFooterValue,
    MalformedCoAuthor,
    PrMissingBlankLineAfterTitle,
    PrMissingBlankLineBeforeFooters,
    PrDescriptionWithoutSections,
    PrTitleOverSoftLimit,
    PrTitleOverHardLimit,
    PrTitleContainsMarkers,
    PrTitleEndsWithPeriod,
    PrMissingDescription,
    PrMissingSummarySection,
    PrMissingTestingSection,
    PrMarkerWithoutBreakingSection,
}

/// Splits a markdown pipe-table row into its cells, or `None` for any other
/// line. Backticks are stripped so `` `CC001` `` and `CC001` read the same.
fn cells(line: &str) -> Option<Vec<String>> {
    let trimmed = line.trim();
    let inner = trimmed.strip_prefix('|')?.strip_suffix('|')?;

    Some(
        inner
            .split('|')
            .map(|cell| cell.trim().trim_matches('`').to_string())
            .collect(),
    )
}

/// Whether a row is the `|---|---|` rule under a header.
fn is_rule(row: &[String]) -> bool {
    !row.is_empty()
        && row
            .iter()
            .all(|cell| !cell.is_empty() && cell.chars().all(|c| c == '-' || c == ':'))
}

/// Is this the published code cell — `CC` or `PR`, and exactly three digits?
fn is_code(cell: &str) -> bool {
    let Some(digits) = cell.strip_prefix("CC").or_else(|| cell.strip_prefix("PR")) else {
        return false;
    };
    digits.len() == 3 && digits.chars().all(|c| c.is_ascii_digit())
}

/// The code-to-severity table published in `docs/diagnostics.md`.
fn documented_codes() -> BTreeMap<String, Severity> {
    let doc = include_str!("../docs/diagnostics.md");
    let mut documented = BTreeMap::new();

    for line in doc.lines() {
        let Some(row) = cells(line).filter(|row| !is_rule(row)) else {
            continue;
        };
        let (Some(code), Some(severity)) = (row.first(), row.get(1)) else {
            continue;
        };
        if !is_code(code) {
            continue;
        }

        let severity = match severity.to_ascii_lowercase().as_str() {
            "error" => Severity::Error,
            "warning" => Severity::Warning,
            "info" => Severity::Info,
            other => panic!(
                "docs/diagnostics.md gives {code} the severity {other:?}, which is not one of error, warning, info"
            ),
        };

        let existing = documented.insert(code.to_string(), severity);
        assert!(existing.is_none(), "docs/diagnostics.md lists {code} twice");
    }

    assert!(!documented.is_empty(), "docs/diagnostics.md publishes no code table");
    documented
}

#[test]
fn code_all_names_every_variant() {
    let listed: Vec<Code> = VARIANTS.iter().copied().map(variant).collect();

    for code in &listed {
        assert!(
            Code::ALL.contains(code),
            "{code} is a Code variant that Code::ALL does not name; add it there, or the \
             doc comparison below cannot see it"
        );
    }

    assert_eq!(
        Code::ALL.len(),
        listed.len(),
        "Code::ALL names more codes than exist: {:?}",
        Code::ALL
    );
}

#[test]
fn the_published_codes_table_matches_the_validator() {
    let documented = documented_codes();
    let published: BTreeMap<&str, Severity> = Code::ALL.iter().map(|code| (code.as_str(), code.severity())).collect();

    for (code, severity) in &published {
        match documented.get(*code) {
            None => panic!(
                "{code} is a published code but docs/diagnostics.md does not list it; \
                 add a row to its code table"
            ),
            Some(documented) => assert_eq!(
                documented, severity,
                "docs/diagnostics.md gives {code} a different severity than Code::severity()"
            ),
        }
    }

    for code in documented.keys() {
        assert!(
            published.contains_key(code.as_str()),
            "docs/diagnostics.md lists {code}, which is no longer a Code variant"
        );
    }
}
