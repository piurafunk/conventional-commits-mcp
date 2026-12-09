//! The Conventional Pull Request service layer: one entry point both
//! transports funnel into.

use ccmcp_core::{
    Code, Description, Footer, Options, PullRequestServiceRequest, Section, format_and_validate_pull_request,
};

fn request() -> PullRequestServiceRequest {
    PullRequestServiceRequest::default()
}

fn section(heading: &str, content: &str) -> Section {
    Section {
        heading: heading.to_string(),
        content: content.to_string(),
    }
}

fn description() -> Description {
    Description {
        preamble: None,
        sections: vec![
            section("Summary", "Customers frequently misspell product names."),
            section("Testing", "cargo test -p ccmcp-core"),
        ],
    }
}

#[test]
fn formats_a_structured_request() {
    let request = PullRequestServiceRequest {
        r#type: Some("feat".to_string()),
        scope: Some("search".to_string()),
        subject: Some("add fuzzy matching to search".to_string()),
        description: Some(description()),
        ..request()
    };

    let response = format_and_validate_pull_request(&request);

    assert_eq!(
        response.formatted.as_deref(),
        Some(
            "feat(search): add fuzzy matching to search\n\n## Summary\nCustomers frequently \
             misspell product names.\n\n## Testing\ncargo test -p ccmcp-core"
        )
    );
    assert!(response.diagnostics.is_empty());
    assert_eq!(response.parsed.header.r#type.as_deref(), Some("feat"));
}

#[test]
fn formats_a_raw_text_request() {
    let raw = "feat(search): add fuzzy matching to search\n\n\
               ## Summary\n\
               Customers frequently misspell product names.\n\n\
               ## Testing\n\
               cargo test -p ccmcp-core\n\n\
               Reviewed-by: Ada <ada@example.com>";
    let request = PullRequestServiceRequest {
        pull_request: Some(raw.to_string()),
        ..request()
    };

    let response = format_and_validate_pull_request(&request);

    // Formatting a compliant request is a fixed point.
    assert_eq!(response.formatted.as_deref(), Some(raw));
    assert!(response.diagnostics.is_empty());
    assert_eq!(response.parsed.footers.len(), 1);
}

#[test]
fn supplied_fields_replace_the_parsed_pull_request() {
    let request = PullRequestServiceRequest {
        pull_request: Some(
            "feat(old): drop the legacy route\n\n## Summary\nReplace it.\n\n## Testing\nNone.".to_string(),
        ),
        r#type: Some("fix".to_string()),
        subject: Some("keep the legacy route".to_string()),
        ..request()
    };

    let response = format_and_validate_pull_request(&request);

    // The parsed scope survives; the supplied fields replace theirs.
    assert_eq!(
        response.formatted.as_deref(),
        Some("fix(old): keep the legacy route\n\n## Summary\nReplace it.\n\n## Testing\nNone.")
    );
    assert_eq!(response.parsed.header.scope.as_deref(), Some("old"));
}

#[test]
fn the_draft_field_overrides_the_parsed_prefix() {
    let response = format_and_validate_pull_request(&PullRequestServiceRequest {
        pull_request: Some(
            "Draft: feat(search): add fuzzy matching to search\n\n\
             ## Summary\n\
             Customers frequently misspell product names.\n\n\
             ## Testing\n\
             cargo test -p ccmcp-core"
                .to_string(),
        ),
        draft: Some(false),
        ..request()
    });

    assert!(!response.parsed.draft);
    assert!(
        response
            .formatted
            .as_deref()
            .is_some_and(|text| !text.starts_with("Draft:"))
    );

    let response = format_and_validate_pull_request(&PullRequestServiceRequest {
        pull_request: Some(
            "feat(search): add fuzzy matching to search\n\n\
             ## Summary\n\
             Customers frequently misspell product names.\n\n\
             ## Testing\n\
             cargo test -p ccmcp-core"
                .to_string(),
        ),
        draft: Some(true),
        ..request()
    });

    assert!(response.parsed.draft);
    assert!(
        response
            .formatted
            .as_deref()
            .is_some_and(|text| text.starts_with("Draft: "))
    );
}

#[test]
fn validate_only_skips_formatting() {
    let request = PullRequestServiceRequest {
        r#type: Some("chore".to_string()),
        subject: Some("tidy the README".to_string()),
        validate_only: true,
        ..request()
    };

    let response = format_and_validate_pull_request(&request);

    assert_eq!(response.formatted, None);
    assert_eq!(response.parsed.header.subject, "tidy the README");
}

#[test]
fn options_move_the_title_limits() {
    let request = PullRequestServiceRequest {
        r#type: Some("feat".to_string()),
        scope: Some("search".to_string()),
        subject: Some("add fuzzy matching to the product search".to_string()),
        description: Some(description()),
        ..request()
    };

    // The 54-character title is over the 50-character soft limit...
    let response = format_and_validate_pull_request(&request);
    let codes: Vec<&Code> = response.diagnostics.iter().map(|d| &d.code).collect();
    assert!(codes.contains(&&Code::PrTitleOverSoftLimit));

    // ...until the request's options move the limits.
    let response = format_and_validate_pull_request(&PullRequestServiceRequest {
        options: Options {
            subject_soft_limit: 60,
            subject_hard_limit: 80,
        },
        ..request.clone()
    });
    assert!(response.diagnostics.is_empty());
}

#[test]
fn an_empty_request_is_diagnosed_not_rejected() {
    let response = format_and_validate_pull_request(&request());

    let codes: Vec<&Code> = response.diagnostics.iter().map(|d| &d.code).collect();
    assert!(codes.contains(&&Code::MissingType));
    assert!(codes.contains(&&Code::MissingSubject));
    assert!(codes.contains(&&Code::PrMissingDescription));
    assert_eq!(response.formatted.as_deref(), Some(""));
}

#[test]
fn folds_parse_notes_into_the_diagnostics() {
    let request = PullRequestServiceRequest {
        pull_request: Some("feat: patch the parser\n## Summary\nGlued.\n\n## Testing\nNone.".to_string()),
        ..request()
    };

    let response = format_and_validate_pull_request(&request);

    // The note from the raw text leads; field rules follow.
    let codes: Vec<&Code> = response.diagnostics.iter().map(|d| &d.code).collect();
    assert_eq!(codes.first(), Some(&&Code::PrMissingBlankLineAfterTitle));
    assert!(!codes.contains(&&Code::PrMissingSummarySection));
}

#[cfg(feature = "serde")]
#[test]
fn round_trips_the_request_and_response_through_json() {
    let request = PullRequestServiceRequest {
        pull_request: Some("feat!: drop the legacy route".to_string()),
        scope: Some("api".to_string()),
        draft: Some(true),
        description: Some(description()),
        footers: Some(vec![Footer {
            token: "BREAKING CHANGE".to_string(),
            value: "/v1/widgets is gone".to_string(),
        }]),
        ..request()
    };

    let json = serde_json::to_string(&request).expect("request serializes");
    let back: PullRequestServiceRequest = serde_json::from_str(&json).expect("request deserializes");
    assert_eq!(back, request);

    let response = format_and_validate_pull_request(&back);
    let json = serde_json::to_value(&response).expect("response serializes");
    let back: ccmcp_core::PullRequestServiceResponse = serde_json::from_value(json).expect("response deserializes");
    assert_eq!(back, response);
    assert!(
        back.formatted
            .as_deref()
            .is_some_and(|text| text.starts_with("Draft: feat(api)!: drop the legacy route"))
    );
}
