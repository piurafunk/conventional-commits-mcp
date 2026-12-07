mod app;
pub mod config;
mod console;
pub mod events;
pub mod http;
pub mod listeners;
pub mod mcp;
pub mod models;
pub mod routes;
#[path = "../database/seeders/mod.rs"]
pub mod seeders;
pub mod testing;

pub use app::{configure, create};
// The CC spec core is exposed to the app as `app::ccmcp_spec`.
pub use ccmcp_core as ccmcp_spec;
