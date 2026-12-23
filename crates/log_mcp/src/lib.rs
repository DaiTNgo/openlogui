//! The Standalone MCP Server (ADR-0051): reads log files under the `--root`
//! folders, over stdio, on `log_core`. It writes no file: the Log Formats are
//! only loaded and the Index Cache is never turned on.

mod follow;
mod logs;
mod patterns;
mod query;
mod roots;
mod tools;

pub use roots::Roots;

/// Serves over stdin and stdout until the client closes them.
pub async fn serve(roots: Roots) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    use rmcp::ServiceExt;
    let tools = tools::Tools::new(roots);
    let logs = tools.logs();
    let service = tools.serve(rmcp::transport::stdio()).await?;
    let ended = service.waiting().await;
    logs.stop_following();
    ended?;
    Ok(())
}
