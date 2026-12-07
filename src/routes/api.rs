use laravel::prelude::*;
use serde_json::json;

use crate::mcp;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.post("/mcp", mcp::http::frame).middleware(mcp::http::json_body);

    // A static probe for deployment health checks: no database, session,
    // or other I/O, so it answers even while backing services are down.
    route.get("/health", async || {
        Json(json!({
            "status": "ok",
            "name": "ccmcp",
            "version": env!("CARGO_PKG_VERSION"),
        }))
    });

    route.fallback(async || laravel::abort(404));
}
