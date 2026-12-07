use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}

#[laravel::test]
async fn the_health_probe_reports_the_server_version(app: Application) {
    app.get("/api/health").await.assert_ok().assert_json(json!({
        "status": "ok",
        "name": "ccmcp",
        "version": env!("CARGO_PKG_VERSION"),
    }));
}
