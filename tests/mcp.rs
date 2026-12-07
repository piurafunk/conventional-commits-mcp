use laravel::testing::prelude::*;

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
