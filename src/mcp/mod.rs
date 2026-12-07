//! The STDIO MCP transport: a thin adapter from JSON-RPC frames to the
//! shared core service.
//!
//! The protocol logic in [`handler`] is pure — one frame in, at most one
//! response frame out — so it is tested without a live client. [`stdio`]
//! is the only part that touches the process streams, and it keeps stdout
//! reserved for MCP frames alone; everything else goes to stderr.

pub mod config;
mod handler;
mod stdio;
mod tool;

pub use stdio::{serve, serve_process};
