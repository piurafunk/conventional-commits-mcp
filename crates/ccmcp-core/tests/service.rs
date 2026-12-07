//! The service layer: one entry point both transports funnel into.

use ccmcp_core::{Code, ServiceRequest, format_and_validate};

fn request() -> ServiceRequest {
    ServiceRequest::default()
}

#[test]
fn formats_a_structured_request() {
    let request = ServiceRequest {
        r#type: Some("feat".to_string()),
        scope: Some("api".to_string()),
        subject: Some("drop the legacy route".to_string()),
        body: Some("The route is replaced by /v2/widgets.".to_string()),
        ..request()
    };

    let response = format_and_validate(&request);

    assert_eq!(
        response.formatted.as_deref(),
        Some("feat(api): drop the legacy route\n\nThe route is replaced by /v2/widgets.")
    );
    assert!(response.diagnostics.is_empty());
    assert_eq!(response.parsed.header.r#type.as_deref(), Some("feat"));
}

#[test]
fn formats_a_raw_message_request() {
    let request = ServiceRequest {
        message: Some(
            "fix: patch the parser\n\nThe parser dropped scoped headers.\n\nReviewed-by: Ada <ada@example.com>"
                .to_string(),
        ),
        ..request()
    };

    let response = format_and_validate(&request);

    assert_eq!(
        response.formatted.as_deref(),
        Some(
            "fix: patch the parser\n\nThe parser dropped scoped headers.\n\nReviewed-by: Ada \
             <ada@example.com>"
        )
    );
    assert!(response.diagnostics.is_empty());
}

#[test]
fn supplied_fields_replace_the_parsed_message() {
    let request = ServiceRequest {
        message: Some("feat(old): drop the legacy route".to_string()),
        r#type: Some("fix".to_string()),
        subject: Some("keep the legacy route".to_string()),
        ..request()
    };

    let response = format_and_validate(&request);

    // The parsed scope survives; the supplied fields replace theirs.
    assert_eq!(response.formatted.as_deref(), Some("fix(old): keep the legacy route"));
    assert_eq!(response.parsed.header.scope.as_deref(), Some("old"));
}

#[test]
fn validate_only_skips_formatting() {
    let request = ServiceRequest {
        r#type: Some("chore".to_string()),
        subject: Some("tidy the README".to_string()),
        validate_only: true,
        ..request()
    };

    let response = format_and_validate(&request);

    assert_eq!(response.formatted, None);
    assert_eq!(response.parsed.header.subject, "tidy the README");
}

#[test]
fn reports_diagnostics_for_a_malformed_request() {
    let request = ServiceRequest {
        message: Some("just some words\nno blank line body".to_string()),
        ..request()
    };

    let response = format_and_validate(&request);

    let codes: Vec<&Code> = response.diagnostics.iter().map(|d| &d.code).collect();
    // CC001 for the glued body, CC100 for the missing type.
    assert!(codes.contains(&&Code::MissingBlankLineAfterHeader));
    assert!(codes.contains(&&Code::MissingType));
}

#[test]
fn an_empty_request_is_diagnosed_not_rejected() {
    let response = format_and_validate(&request());

    let codes: Vec<&Code> = response.diagnostics.iter().map(|d| &d.code).collect();
    assert!(codes.contains(&&Code::MissingType));
    assert!(codes.contains(&&Code::MissingSubject));
    assert_eq!(response.formatted.as_deref(), Some(""));
}

#[cfg(feature = "serde")]
#[test]
fn round_trips_the_request_and_response_through_json() {
    let request = ServiceRequest {
        message: Some("feat!: drop the legacy route".to_string()),
        scope: Some("api".to_string()),
        footers: Some(vec![ccmcp_core::Footer {
            token: "BREAKING CHANGE".to_string(),
            value: "/v1/widgets is gone".to_string(),
        }]),
        ..request()
    };

    let json = serde_json::to_string(&request).expect("request serializes");
    let back: ServiceRequest = serde_json::from_str(&json).expect("request deserializes");
    assert_eq!(back, request);

    let response = format_and_validate(&back);
    let json = serde_json::to_value(&response).expect("response serializes");
    let back: ccmcp_core::ServiceResponse = serde_json::from_value(json).expect("response deserializes");
    assert_eq!(back, response);
    assert_eq!(
        back.formatted.as_deref(),
        Some("feat(api)!: drop the legacy route\n\nBREAKING CHANGE: /v1/widgets is gone")
    );
}

#[cfg(feature = "serde")]
#[test]
fn serializes_codes_and_locations_the_way_the_tool_documents_them() {
    let response = format_and_validate(&ServiceRequest {
        message: Some("oops\nbody glued to the header".to_string()),
        ..request()
    });

    let json = serde_json::to_value(&response).expect("response serializes");
    let first = &json["diagnostics"][0];

    assert_eq!(first["code"], "CC001");
    assert_eq!(first["severity"], "error");
    assert_eq!(first["location"], "Message");
    assert_eq!(first["message"].as_str().expect("explanation"), {
        "The body starts on the line after the header; the specification requires one blank \
         line between them."
    });
}
