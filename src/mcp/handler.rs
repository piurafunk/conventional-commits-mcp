//! MCP JSON-RPC frame handling for the STDIO transport.
//!
//! One frame in, at most one frame out: [`handle_frame`] takes a single
//! JSON-RPC message and returns the response to send, or `None` when the
//! frame was a notification and owes no reply. The function is pure with
//! respect to the streams — it never touches stdin or stdout — so the whole
//! protocol surface is testable without spawning a client.
//!
//! ## Scope
//!
//! Implemented: `initialize`, `notifications/initialized`, `ping`,
//! `tools/list`, and `tools/call`. Everything else is refused with
//! `-32601 Method not found`. Resources, prompts, sampling, roots, and
//! completions are deliberately absent: CCMCP exposes two tools and
//! declares no other capability, so there is nothing for those methods to
//! serve. Batch requests are not supported — the MCP specification dropped
//! them — and an array frame is rejected as an invalid request.
//!
//! ## Errors
//!
//! Protocol-level failures are JSON-RPC errors: malformed frames, unknown
//! methods, and calls that name no tool or an unknown tool. Failures *of a
//! tool* — arguments that do not fit the schema — are `isError: true`
//! results instead, because the tool ran and is reporting a bad input back
//! to the model, which is exactly what the MCP result channel is for.
//! Spec diagnostics from the core are never errors at all: they are the
//! payload.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::ccmcp_spec::{
    Coauthor, Description, Footer, Options,
    pull_request::service::{PullRequestServiceRequest, format_and_validate_pull_request},
    service::{ServiceRequest, format_and_validate},
};

use super::config::Config;
use super::tool::tool_definitions;

/// The protocol version this server speaks when the client does not name
/// one we support.
const PROTOCOL_VERSION: &str = "2025-06-18";
/// Protocol versions this server understands, newest first.
const SUPPORTED_PROTOCOL_VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

pub(crate) const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const INTERNAL_ERROR: i64 = -32603;

/// Handle one JSON-RPC frame, returning the response frame to send.
///
/// `None` means the frame was a notification (or an unknown notification),
/// which owes no reply.
#[must_use]
pub fn handle_frame(frame: &str, config: &Config) -> Option<Value> {
    let parsed: Value = match serde_json::from_str(frame) {
        Ok(value) => value,
        Err(error) => {
            return Some(error_response(
                Value::Null,
                PARSE_ERROR,
                format!("Parse error: {error}"),
            ));
        }
    };

    let object = match parsed.as_object() {
        Some(object) => object,
        None => {
            return Some(error_response(
                Value::Null,
                INVALID_REQUEST,
                "Invalid Request: expected a JSON object.".into(),
            ));
        }
    };

    if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(error_response(
            id_of(object),
            INVALID_REQUEST,
            "Invalid Request: missing or unsupported jsonrpc version.".into(),
        ));
    }

    let id = id_of(object);
    let is_request = object.get("id").is_some();
    let method = match object.get("method").and_then(Value::as_str) {
        Some(method) => method,
        None => {
            return reject(is_request, id, INVALID_REQUEST, "Invalid Request: missing method.");
        }
    };
    let params = object.get("params").cloned().unwrap_or_else(|| json!({}));

    match method {
        "initialize" => match initialize(&params) {
            Ok(result) => Some(success_response(id, result)),
            Err((code, message)) => Some(error_response(id, code, message)),
        },
        "ping" => Some(success_response(id, json!({}))),
        "tools/list" => Some(success_response(id, json!({ "tools": tool_definitions() }))),
        "tools/call" => match call_tool(&params, config) {
            Ok(result) => Some(success_response(id, result)),
            Err((code, message)) => Some(error_response(id, code, message)),
        },
        // Known notifications never draw a reply, request or not.
        "notifications/initialized" | "notifications/cancelled" => None,
        _ => reject(is_request, id, METHOD_NOT_FOUND, format!("Method not found: {method}.")),
    }
}

/// Refuse a frame: answer with a JSON-RPC error when it was a request,
/// stay silent when it was a notification.
fn reject(is_request: bool, id: Value, code: i64, detail: impl Into<String>) -> Option<Value> {
    if is_request {
        Some(error_response(id, code, detail.into()))
    } else {
        None
    }
}

/// Answer `initialize`, negotiating the protocol version.
///
/// A client version we support is echoed back; anything else gets our
/// latest, which the client can reject or downgrade from.
fn initialize(params: &Value) -> Result<Value, (i64, String)> {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    let version = match requested {
        Some(version) if SUPPORTED_PROTOCOL_VERSIONS.contains(&version) => version,
        _ => PROTOCOL_VERSION,
    };

    Ok(json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": "ccmcp", "version": env!("CARGO_PKG_VERSION") },
    }))
}

/// Run one `tools/call`, dispatching on the tool name.
///
/// Both tools share the shape of a call — arguments in, a serialized service
/// response out — so the only thing that differs per name is which arguments
/// struct to deserialize and which service entry point to run.
fn call_tool(params: &Value, config: &Config) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| (INVALID_PARAMS, "tools/call requires a tool name.".to_string()))?;
    let arguments = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

    match name {
        "format_and_validate" => {
            let request = match serde_json::from_value::<ToolArguments>(arguments) {
                Ok(arguments) => arguments,
                Err(error) => return Ok(tool_error(&format!("Invalid arguments: {error}."))),
            };
            let request = match request.to_service_request(config) {
                Ok(request) => request,
                Err(message) => return Ok(tool_error(&message)),
            };

            service_result(&format_and_validate(&request))
        }
        "format_and_validate_pull_request" => {
            let request = match serde_json::from_value::<PullRequestToolArguments>(arguments) {
                Ok(arguments) => arguments,
                Err(error) => return Ok(tool_error(&format!("Invalid arguments: {error}."))),
            };
            let request = match request.to_service_request(config) {
                Ok(request) => request,
                Err(message) => return Ok(tool_error(&message)),
            };

            service_result(&format_and_validate_pull_request(&request))
        }
        other => Err((
            INVALID_PARAMS,
            format!(
                "Unknown tool: {other}. This server exposes `format_and_validate` and \
                 `format_and_validate_pull_request`."
            ),
        )),
    }
}

/// Wrap a serialized service response as a tool result.
fn service_result<T: serde::Serialize>(response: &T) -> Result<Value, (i64, String)> {
    let text = serde_json::to_string(response)
        .map_err(|error| (INTERNAL_ERROR, format!("Could not serialize the response: {error}")))?;

    Ok(json!({ "content": [{ "type": "text", "text": text }] }))
}

/// The `format_and_validate` arguments, mirroring the tool schema in
/// `docs/mcp-tool.md` field for field.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ToolArguments {
    #[serde(default)]
    message: Option<String>,
    #[serde(default, rename = "type")]
    r#type: Option<String>,
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    breaking: Option<bool>,
    #[serde(default)]
    subject: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    footers: Option<Vec<Footer>>,
    #[serde(default)]
    coauthors: Option<Vec<Coauthor>>,
    #[serde(default)]
    validate_only: bool,
    #[serde(default)]
    options: ToolOptions,
}

/// Resolve the limits one call will be judged by: the per-call overrides win,
/// and every absent field falls back to the server configuration.
fn limits(overrides: &ToolOptions, config: &Config) -> Result<Options, String> {
    let options = Options {
        subject_soft_limit: overrides
            .subject_soft_limit
            .unwrap_or(config.options.subject_soft_limit),
        subject_hard_limit: overrides
            .subject_hard_limit
            .unwrap_or(config.options.subject_hard_limit),
    };

    if options.subject_soft_limit == 0 || options.subject_hard_limit == 0 {
        return Err("Subject limits must be greater than zero.".into());
    }

    Ok(options)
}

/// Per-call limit overrides; every field falls back to the server config.
///
/// Both tools share this shape, though what it measures differs: the commit
/// tool judges the subject, the pull request tool the whole title.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct ToolOptions {
    #[serde(default)]
    subject_soft_limit: Option<usize>,
    #[serde(default)]
    subject_hard_limit: Option<usize>,
}

impl ToolArguments {
    /// Turn the arguments into a service request, filling absent limits
    /// from the server configuration.
    fn to_service_request(&self, config: &Config) -> Result<ServiceRequest, String> {
        let options = limits(&self.options, config)?;

        Ok(ServiceRequest {
            message: self.message.clone(),
            r#type: self.r#type.clone(),
            scope: self.scope.clone(),
            breaking: self.breaking,
            subject: self.subject.clone(),
            body: self.body.clone(),
            footers: self.footers.clone(),
            coauthors: self.coauthors.clone(),
            validate_only: self.validate_only,
            options,
        })
    }
}

/// The `format_and_validate_pull_request` arguments, mirroring that tool
/// schema in `docs/mcp-tool.md` field for field.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PullRequestToolArguments {
    #[serde(default)]
    pull_request: Option<String>,
    #[serde(default, rename = "type")]
    r#type: Option<String>,
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    breaking: Option<bool>,
    #[serde(default)]
    subject: Option<String>,
    #[serde(default)]
    draft: Option<bool>,
    #[serde(default)]
    description: Option<Description>,
    #[serde(default)]
    footers: Option<Vec<Footer>>,
    #[serde(default)]
    coauthors: Option<Vec<Coauthor>>,
    #[serde(default)]
    validate_only: bool,
    #[serde(default)]
    options: ToolOptions,
}

impl PullRequestToolArguments {
    /// Turn the arguments into a pull request service request, filling
    /// absent limits from the server configuration.
    fn to_service_request(&self, config: &Config) -> Result<PullRequestServiceRequest, String> {
        let options = limits(&self.options, config)?;

        Ok(PullRequestServiceRequest {
            pull_request: self.pull_request.clone(),
            r#type: self.r#type.clone(),
            scope: self.scope.clone(),
            breaking: self.breaking,
            subject: self.subject.clone(),
            draft: self.draft,
            description: self.description.clone(),
            footers: self.footers.clone(),
            coauthors: self.coauthors.clone(),
            validate_only: self.validate_only,
            options,
        })
    }
}

/// A tool-level failure, reported through the result channel.
fn tool_error(message: &str) -> Value {
    json!({
        "content": [{ "type": "text", "text": message }],
        "isError": true,
    })
}

fn success_response(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error_response(id: Value, code: i64, message: String) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message },
    })
}

fn id_of(object: &serde_json::Map<String, Value>) -> Value {
    object.get("id").cloned().unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::{Config, handle_frame};
    use crate::ccmcp_spec::Options;
    use serde_json::{Value, json};

    fn config() -> Config {
        Config {
            options: Options::default(),
        }
    }

    fn request(id: Value, method: &str, params: serde_json::Value) -> String {
        serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        }))
        .unwrap()
    }

    /// The service response a successful `tools/call` carried.
    fn tool_payload(response: &Value) -> Value {
        let text = response["result"]["content"][0]["text"].as_str().unwrap();
        serde_json::from_str(text).unwrap()
    }

    fn diagnostic_codes(payload: &Value) -> Vec<String> {
        payload["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["code"].as_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn initialize_echoes_a_supported_protocol_version() {
        let frame = request(json!(1), "initialize", json!({ "protocolVersion": "2025-03-26" }));

        let response = handle_frame(&frame, &config()).unwrap();

        assert_eq!(response["id"], json!(1));
        assert_eq!(response["result"]["protocolVersion"], json!("2025-03-26"));
        assert_eq!(
            response["result"]["capabilities"]["tools"],
            json!({ "listChanged": false })
        );
        assert_eq!(response["result"]["serverInfo"]["name"], json!("ccmcp"));
    }

    #[test]
    fn initialize_falls_back_to_the_latest_version_for_unknown_clients() {
        let frame = request(json!("a"), "initialize", json!({ "protocolVersion": "1999-01-01" }));

        let response = handle_frame(&frame, &config()).unwrap();

        assert_eq!(response["result"]["protocolVersion"], json!("2025-06-18"));
    }

    #[test]
    fn the_initialized_notification_owes_no_reply() {
        let frame = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized",
        }))
        .unwrap();

        assert!(handle_frame(&frame, &config()).is_none());
    }

    #[test]
    fn tools_list_advertises_both_tools_in_a_stable_order() {
        let frame = request(json!(2), "tools/list", json!({}));

        let response = handle_frame(&frame, &config()).unwrap();
        let tools = response["result"]["tools"].as_array().unwrap();

        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0]["name"], json!("format_and_validate"));
        assert_eq!(tools[1]["name"], json!("format_and_validate_pull_request"));
    }

    #[test]
    fn tools_call_formats_and_validates_the_message() {
        let frame = request(
            json!(3),
            "tools/call",
            json!({
                "name": "format_and_validate",
                "arguments": { "message": "feat(api)!: drop the legacy route" },
            }),
        );

        let response = handle_frame(&frame, &config()).unwrap();
        let text = response["result"]["content"][0]["text"].as_str().unwrap();
        let payload: serde_json::Value = serde_json::from_str(text).unwrap();

        assert_eq!(payload["formatted"], json!("feat(api)!: drop the legacy route"));
        assert_eq!(payload["parsed"]["header"]["type"], json!("feat"));
        assert!(response["result"].get("isError").is_none());
    }

    #[test]
    fn tools_call_applies_configured_limits_when_options_are_absent() {
        let config = Config {
            options: Options {
                subject_soft_limit: 10,
                subject_hard_limit: 20,
            },
        };
        let subject = "x".repeat(15);
        let frame = request(
            json!(4),
            "tools/call",
            json!({ "name": "format_and_validate", "arguments": { "subject": subject } }),
        );

        let response = handle_frame(&frame, &config).unwrap();
        let text = response["result"]["content"][0]["text"].as_str().unwrap();
        let payload: serde_json::Value = serde_json::from_str(text).unwrap();
        let codes: Vec<_> = payload["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["code"].as_str().unwrap().to_owned())
            .collect();

        assert!(codes.contains(&"CC102".to_owned()));
        assert!(!codes.contains(&"CC103".to_owned()));
    }

    #[test]
    fn per_call_options_override_the_configuration() {
        let config = Config {
            options: Options {
                subject_soft_limit: 10,
                subject_hard_limit: 20,
            },
        };
        let subject = "x".repeat(60);
        let frame = request(
            json!(5),
            "tools/call",
            json!({
                "name": "format_and_validate",
                "arguments": {
                    "subject": subject,
                    "options": { "subject_soft_limit": 50, "subject_hard_limit": 72 },
                },
            }),
        );

        let response = handle_frame(&frame, &config).unwrap();
        let text = response["result"]["content"][0]["text"].as_str().unwrap();
        let payload: serde_json::Value = serde_json::from_str(text).unwrap();
        let codes: Vec<_> = payload["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["code"].as_str().unwrap().to_owned())
            .collect();

        // The subject is 60 characters: over the per-call soft limit of 50,
        // but well under its hard limit of 72. Without the override the
        // configured hard limit of 20 would have reported CC103.
        assert!(codes.contains(&"CC102".to_owned()));
        assert!(!codes.contains(&"CC103".to_owned()));
    }

    #[test]
    fn tools_call_reports_bad_arguments_as_an_is_error_result() {
        let frame = request(
            json!(6),
            "tools/call",
            json!({ "name": "format_and_validate", "arguments": { "nonsense": true } }),
        );

        let response = handle_frame(&frame, &config()).unwrap();

        assert_eq!(response["result"]["isError"], json!(true));
        let text = response["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("nonsense"), "unexpected message: {text}");
    }

    #[test]
    fn tools_call_formats_and_validates_a_structured_pull_request() {
        let frame = request(
            json!(10),
            "tools/call",
            json!({
                "name": "format_and_validate_pull_request",
                "arguments": {
                    "type": "feat",
                    "scope": "api",
                    "subject": "drop the legacy route",
                    "description": {
                        "sections": [
                            { "heading": "Summary", "content": "The route is gone." },
                            { "heading": "Testing", "content": "`cargo test`" },
                        ]
                    },
                    "footers": [{ "token": "Closes", "value": "#123" }],
                },
            }),
        );

        let response = handle_frame(&frame, &config()).unwrap();
        let payload = tool_payload(&response);

        assert_eq!(
            payload["formatted"],
            json!(
                "feat(api): drop the legacy route\n\n\
                 ## Summary\nThe route is gone.\n\n\
                 ## Testing\n`cargo test`\n\n\
                 Closes: #123"
            )
        );
        assert!(response["result"].get("isError").is_none());
    }

    #[test]
    fn tools_call_formats_and_validates_raw_pull_request_text() {
        let raw = "feat(api): drop the legacy route\n\n\
                   ## Summary\nThe route is gone.\n\n\
                   ## Testing\n`cargo test`\n\n\
                   Closes: #123";
        let frame = request(
            json!(11),
            "tools/call",
            json!({
                "name": "format_and_validate_pull_request",
                "arguments": { "pull_request": raw },
            }),
        );

        let response = handle_frame(&frame, &config()).unwrap();
        let payload = tool_payload(&response);

        assert_eq!(payload["formatted"], json!(raw));
        assert_eq!(payload["parsed"]["draft"], serde_json::Value::Null);
        assert!(response["result"].get("isError").is_none());
    }

    #[test]
    fn a_structured_pull_request_field_overrides_the_raw_text() {
        let raw = "Draft: feat(api): drop the legacy route\n\n\
                   ## Summary\n\nThe route is gone.\n\n\
                   ## Testing\n\n`cargo test`";
        let frame = request(
            json!(12),
            "tools/call",
            json!({
                "name": "format_and_validate_pull_request",
                "arguments": { "pull_request": raw, "draft": false },
            }),
        );

        let response = handle_frame(&frame, &config()).unwrap();

        assert_eq!(
            tool_payload(&response)["formatted"],
            json!(
                "feat(api): drop the legacy route\n\n\
                   ## Summary\nThe route is gone.\n\n\
                   ## Testing\n`cargo test`"
            )
        );
    }

    #[test]
    fn the_pull_request_tool_applies_configured_title_limits() {
        let config = Config {
            options: Options {
                subject_soft_limit: 10,
                subject_hard_limit: 20,
            },
        };
        let frame = request(
            json!(13),
            "tools/call",
            json!({
                "name": "format_and_validate_pull_request",
                "arguments": {
                    "type": "feat",
                    "subject": "x".repeat(15),
                    "description": {
                        "sections": [{ "heading": "Summary", "content": "Something." }]
                    },
                },
            }),
        );

        let response = handle_frame(&frame, &config).unwrap();
        let codes = diagnostic_codes(&tool_payload(&response));

        // The whole title is 21 characters: over the configured hard limit
        // of 20, which suppresses the soft-limit warning.
        assert!(codes.contains(&"PR102".to_owned()));
        assert!(!codes.contains(&"PR101".to_owned()));
    }

    #[test]
    fn per_call_title_limits_override_the_configuration() {
        let config = Config {
            options: Options {
                subject_soft_limit: 10,
                subject_hard_limit: 20,
            },
        };
        let frame = request(
            json!(14),
            "tools/call",
            json!({
                "name": "format_and_validate_pull_request",
                "arguments": {
                    "type": "feat",
                    "subject": "x".repeat(60),
                    "description": {
                        "sections": [{ "heading": "Summary", "content": "Something." }]
                    },
                    "options": { "subject_soft_limit": 50, "subject_hard_limit": 72 },
                },
            }),
        );

        let response = handle_frame(&frame, &config).unwrap();
        let codes = diagnostic_codes(&tool_payload(&response));

        // The title is 66 characters: over the per-call soft limit of 50,
        // but under its hard limit of 72.
        assert!(codes.contains(&"PR101".to_owned()));
        assert!(!codes.contains(&"PR102".to_owned()));
    }

    #[test]
    fn the_pull_request_tool_reports_bad_arguments_as_an_is_error_result() {
        let frame = request(
            json!(15),
            "tools/call",
            json!({
                "name": "format_and_validate_pull_request",
                "arguments": { "nonsense": true },
            }),
        );

        let response = handle_frame(&frame, &config()).unwrap();

        assert_eq!(response["result"]["isError"], json!(true));
        let text = response["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("nonsense"), "unexpected message: {text}");
    }

    #[test]
    fn tools_call_rejects_unknown_tools_as_protocol_errors() {
        let frame = request(json!(7), "tools/call", json!({ "name": "nope" }));

        let response = handle_frame(&frame, &config()).unwrap();

        assert_eq!(response["error"]["code"], json!(-32602));
        let message = response["error"]["message"].as_str().unwrap();
        assert!(
            message.contains("format_and_validate") && message.contains("format_and_validate_pull_request"),
            "the error should name both tools: {message}"
        );
    }

    #[test]
    fn unknown_methods_are_refused_only_for_requests() {
        let frame = request(json!(8), "resources/list", json!({}));
        assert_eq!(handle_frame(&frame, &config()).unwrap()["error"]["code"], json!(-32601));

        let notification = serde_json::to_string(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/some/unknown",
        }))
        .unwrap();
        assert!(handle_frame(&notification, &config()).is_none());
    }

    #[test]
    fn malformed_frames_get_a_parse_error_with_a_null_id() {
        let response = handle_frame("{not json", &config()).unwrap();

        assert_eq!(response["error"]["code"], json!(-32700));
        assert_eq!(response["id"], serde_json::Value::Null);
    }

    #[test]
    fn array_frames_are_rejected_as_invalid_requests() {
        let response = handle_frame("[{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}]", &config()).unwrap();

        assert_eq!(response["error"]["code"], json!(-32600));
    }

    #[test]
    fn ping_answers_with_an_empty_result() {
        let frame = request(json!(9), "ping", json!({}));

        let response = handle_frame(&frame, &config()).unwrap();

        assert_eq!(response["result"], json!({}));
    }
}
