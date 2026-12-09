//! Conventional Commits spec logic for CCMCP.
//!
//! This crate holds the parser, formatter, and validator that make up the CC
//! spec core, plus the Conventional Pull Request model, its parser, its
//! formatter, its validator, and the service entry point both transports
//! funnel into. It stays free of transport dependencies (HTTP, MCP, CLI) so
//! the spec logic can be reused by any front end.
//!
//! Serialization support is opt-in via the `serde` feature, so consumers that
//! only need the model without JSON pull in no dependencies at all.

pub mod format;
pub mod message;
pub mod parse;
pub mod pull_request;
pub mod service;
pub mod validate;

pub use format::format;
pub use message::{Coauthor, CommitMessage, Footer, Header};
pub use parse::{ParseNote, ParsedMessage, parse};
pub use pull_request::{
    Description, ParsedPullRequest, PullRequest, PullRequestNote, PullRequestServiceRequest,
    PullRequestServiceResponse, Section, format_and_validate_pull_request, format_pull_request, parse_pull_request,
    validate_pull_request, validate_pull_request_text,
};
pub use service::{ServiceRequest, ServiceResponse, format_and_validate};
pub use validate::{Code, Diagnostic, Location, Options, Severity, validate, validate_text};
