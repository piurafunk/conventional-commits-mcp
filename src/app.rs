use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};
use tracing_subscriber::Layer;
use tracing_subscriber::filter::LevelFilter;

use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
        .with_logging(|logging, _| {
            // Forward the framework's own error-level log lines — handler
            // failures, boot failures, render failures — to Sentry, and no
            // others. Only CCMCP's failures travel; request payloads (commit
            // messages included) are never logged at the error level, so
            // they never reach Sentry. With no `SENTRY_DSN` set the client
            // stays disabled and this layer sends nothing.
            logging.layer(sentry::integrations::tracing::ErrorLayer::new().with_filter(LevelFilter::ERROR));
        })
        .with_services(|app| {
            // Initialize Sentry once, after `.env` is loaded. The init guard
            // lives in the container so Sentry flushes pending events before
            // the process exits.
            app.singleton(|_| async { Ok(sentry::init(sentry::ClientOptions::new())) });
        })
        .booted(|app| async move { app.resolve::<sentry::ClientInitGuard>().await.map(drop) })
}

pub fn create() -> Application {
    configure().create()
}
