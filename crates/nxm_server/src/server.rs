//! The MCP server and its simulated `echo` tool.

use rmcp::handler::server::{router::tool::ToolRouter, wrapper::Parameters};
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ServerHandler, tool, tool_handler, tool_router};

/// Maximum length of the `echo` message, in characters.
pub const MAX_MESSAGE_CHARS: usize = 1024;

/// Error text for an invalid message. It never repeats the input (SEC-09).
const INVALID_MESSAGE: &str =
    "invalid message: expected 1 to 1024 characters without control characters";

/// Arguments of the `echo` tool.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
pub struct EchoArgs {
    /// Text to echo: 1 to 1024 characters, no control characters except tab and newline.
    pub message: String,
}

/// The MCP server: one simulated tool, `echo`, used to prove the whole chain works.
///
/// ```
/// use nxm_server::StdServer;
///
/// let _server = StdServer::new();
/// ```
#[derive(Debug, Clone)]
pub struct StdServer {
    tool_router: ToolRouter<Self>,
}

impl StdServer {
    /// Creates the server with its tool router.
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }
}

impl Default for StdServer {
    fn default() -> Self {
        Self::new()
    }
}

#[tool_router]
impl StdServer {
    #[tool(
        description = "Echo the message back. Simulated tool used to check that the server works."
    )]
    async fn echo(&self, Parameters(EchoArgs { message }): Parameters<EchoArgs>) -> CallToolResult {
        let valid = is_valid_message(&message);
        tracing::debug!(target: "nxm_server::echo", chars = message.chars().count(), valid, "echo called");
        if valid {
            CallToolResult::success(vec![ContentBlock::text(message)])
        } else {
            CallToolResult::error(vec![ContentBlock::text(INVALID_MESSAGE)])
        }
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for StdServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(
            Implementation::new(nxm_config::PRODUCT_NAME, env!("CARGO_PKG_VERSION")),
        )
    }
}

/// 1..=1024 characters (not bytes), no control characters except tab and newline.
fn is_valid_message(message: &str) -> bool {
    let chars = message.chars().count();
    (1..=MAX_MESSAGE_CHARS).contains(&chars)
        && message
            .chars()
            .all(|c| !c.is_control() || c == '\t' || c == '\n')
}
