//! The model's JSON shape, which the MCP tool schema (#9) will expose.

#![cfg(feature = "serde")]

use ccmcp_core::{Coauthor, CommitMessage, Footer, Header};

fn full() -> CommitMessage {
    CommitMessage {
        header: Header {
            r#type: Some("feat".to_string()),
            scope: Some("api".to_string()),
            breaking: true,
            subject: "drop the legacy route".to_string(),
        },
        body: Some("The route is replaced by /v2/widgets.".to_string()),
        footers: vec![Footer {
            token: "BREAKING CHANGE".to_string(),
            value: "/v1/widgets is gone".to_string(),
        }],
        coauthors: vec![Coauthor {
            value: "Ada <ada@example.com>".to_string(),
            name: Some("Ada".to_string()),
            email: Some("ada@example.com".to_string()),
        }],
    }
}

#[test]
fn round_trips_through_json() {
    let message = full();
    let json = serde_json::to_string(&message).expect("model serializes");
    let back: CommitMessage = serde_json::from_str(&json).expect("model deserializes");

    assert_eq!(back, message);
}

#[test]
fn names_the_type_as_the_spec_does() {
    let message = CommitMessage {
        header: Header {
            r#type: Some("fix".to_string()),
            ..Header::default()
        },
        ..CommitMessage::default()
    };

    let json = serde_json::to_value(&message).expect("model serializes");

    assert_eq!(json["header"]["type"], "fix");
}

#[test]
fn omits_pieces_that_are_not_present() {
    let message = CommitMessage {
        header: Header {
            r#type: Some("fix".to_string()),
            subject: "correct it".to_string(),
            ..Header::default()
        },
        ..CommitMessage::default()
    };

    let json = serde_json::to_value(&message).expect("model serializes");

    assert_eq!(
        json,
        serde_json::json!({
            "header": { "type": "fix", "subject": "correct it" },
        })
    );
}

#[test]
fn reads_a_caller_payload() {
    let message: CommitMessage = serde_json::from_str(
        r#"{
            "header": { "type": "feat", "scope": "api", "breaking": true, "subject": "x" },
            "body": "why",
            "footers": [{ "token": "BREAKING CHANGE", "value": "gone" }],
            "coauthors": [{ "value": "Ada <ada@example.com>", "name": "Ada", "email": "ada@example.com" }]
        }"#,
    )
    .expect("payload deserializes");

    assert_eq!(message.header.r#type.as_deref(), Some("feat"));
    assert!(message.header.breaking);
    assert_eq!(message.footers[0].token, "BREAKING CHANGE");
    assert_eq!(message.coauthors[0].email.as_deref(), Some("ada@example.com"));
}
