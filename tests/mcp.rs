use laravel::testing::prelude::*;
use serde_json::Value;

/// The JSON block in `docs/mcp-tool.md` that documents the named tool: the
/// first fenced `json` block whose `name` matches.
fn documented_tool_schema(name: &str) -> Value {
    let doc = include_str!("../docs/mcp-tool.md");

    let mut rest = doc;
    loop {
        let Some(start) = rest.find("```json") else {
            panic!("docs/mcp-tool.md has no fenced json block");
        };
        let after = &rest[start + "```json".len()..];
        let Some(end) = after.find("```") else {
            panic!("docs/mcp-tool.md has an unterminated json block");
        };

        if let Ok(candidate) = serde_json::from_str::<Value>(&after[..end])
            && candidate["name"] == name
        {
            return candidate;
        }

        rest = &after[end + 3..];
    }
}

#[laravel::test]
async fn a_malformed_json_body_gets_a_parse_error(app: Application) {
    app.post("/api/mcp")
        .header("content-type", "application/json")
        .body("{not json")
        .await
        .assert_status(400)
        .assert_json(json!({
            "jsonrpc": "2.0",
            "id": serde_json::Value::Null,
            "error": { "code": -32700 },
        }));
}

#[laravel::test]
async fn initialize_negotiates_the_protocol_version(app: Application) {
    app.post("/api/mcp")
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-03-26" },
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "result": {
                "protocolVersion": "2025-03-26",
                "serverInfo": { "name": "ccmcp" },
            },
        }));
}

#[laravel::test]
async fn tools_list_advertises_the_tools(app: Application) {
    app.post("/api/mcp")
        .json(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
        .await
        .assert_ok()
        .assert_json(json!({
            "jsonrpc": "2.0",
            "id": 2,
            "result": {
                "tools": [
                    { "name": "format_and_validate" },
                    { "name": "format_and_validate_pull_request" },
                ]
            },
        }));
}

#[laravel::test]
async fn tools_call_formats_and_validates_the_message(app: Application) {
    let response = app
        .post("/api/mcp")
        .json(json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "format_and_validate",
                "arguments": { "message": "feat(api)!: drop the legacy route" },
            },
        }))
        .await;
    response.assert_ok();

    let text = response.json()["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let payload: serde_json::Value = serde_json::from_str(&text).unwrap();

    assert_eq!(payload["formatted"], json!("feat(api)!: drop the legacy route"));
    assert_eq!(payload["parsed"]["header"]["type"], json!("feat"));
}

#[laravel::test]
async fn schema_bad_arguments_come_back_as_an_is_error_result(app: Application) {
    app.post("/api/mcp")
        .json(json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "format_and_validate",
                "arguments": { "nonsense": true },
            },
        }))
        .await
        .assert_ok()
        .assert_json(json!({
            "jsonrpc": "2.0",
            "id": 4,
            "result": { "isError": true },
        }));
}

#[laravel::test]
async fn tools_call_formats_and_validates_a_pull_request(app: Application) {
    let response = app
        .post("/api/mcp")
        .json(json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": {
                "name": "format_and_validate_pull_request",
                "arguments": {
                    "pull_request": "feat(api): drop the legacy route\n\n## Summary\nThe route is gone.\n\n## Testing\n`cargo test`\n\nCloses: #123",
                },
            },
        }))
        .await;
    response.assert_ok();

    let text = response.json()["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let payload: serde_json::Value = serde_json::from_str(&text).unwrap();

    assert_eq!(payload["parsed"]["header"]["type"], json!("feat"));
    assert_eq!(
        payload["formatted"],
        json!(
            "feat(api): drop the legacy route\n\n## Summary\nThe route is gone.\n\n## Testing\n`cargo test`\n\nCloses: #123"
        )
    );
}

#[laravel::test]
async fn a_json_that_is_not_a_request_object_is_an_invalid_request(app: Application) {
    app.post("/api/mcp")
        .json(json!([{ "jsonrpc": "2.0", "id": 5, "method": "ping" }]))
        .await
        .assert_ok()
        .assert_json(json!({
            "jsonrpc": "2.0",
            "id": serde_json::Value::Null,
            "error": { "code": -32600 },
        }));
}

#[laravel::test]
async fn a_bare_notification_gets_an_accepted_reply(app: Application) {
    app.post("/api/mcp")
        .json(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .await
        .assert_accepted();
}

#[laravel::test]
async fn a_foreign_content_type_is_refused(app: Application) {
    app.post("/api/mcp")
        .header("content-type", "text/plain")
        .body(r#"{"jsonrpc":"2.0","id":6,"method":"ping"}"#)
        .await
        .assert_status(415);
}

#[laravel::test]
async fn get_on_the_endpoint_is_not_allowed(app: Application) {
    app.get("/api/mcp").await.assert_status(405);
}

#[laravel::test]
async fn the_http_tools_list_matches_the_documented_contract(app: Application) {
    // Structural comparison, not byte-for-byte, mirroring the STDIO-side
    // drift test: the endpoint may not advertise a schema that has
    // drifted from docs/mcp-tool.md.
    let response = app
        .post("/api/mcp")
        .json(json!({ "jsonrpc": "2.0", "id": 7, "method": "tools/list" }))
        .await;
    response.assert_ok();

    let body = response.json();
    let tools = body["result"]["tools"].as_array().unwrap();

    let advertised: Vec<_> = tools
        .iter()
        .map(|tool| tool["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(
        advertised,
        ["format_and_validate", "format_and_validate_pull_request"],
        "the endpoint advertises both tools, in order"
    );

    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        assert_eq!(
            *tool,
            documented_tool_schema(name),
            "the advertised tool `{name}` drifted from docs/mcp-tool.md"
        );
    }
}
