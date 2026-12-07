use laravel::console::{Console, command};

use crate::mcp;

/// Serve the CCMCP MCP server over STDIO.
#[command("mcp:stdio", long_running)]
pub async fn mcp_stdio(console: &mut Console) -> laravel::Result<()> {
    console.info("CCMCP STDIO server listening; stdout carries MCP frames only.");

    let config = mcp::config::Config::from_env();

    mcp::serve_process(&config)?;

    Ok(())
}
