//! The 18 MCP tools are read-only guidance. No credentials or network client.
use crate::{host, protocol::*, types::*};
use rmcp::{ErrorData, RoleServer, ServerHandler, model::*, service::RequestContext};
use serde_json::{Map, Value};
use std::path::PathBuf;

pub use crate::tools::{GUIDANCE, parse_call};

/// This is also the list returned by tools/list; no hidden execution tools.
pub fn tools() -> Vec<Tool> {
    crate::tools::tool_specs()
        .into_iter()
        .map(|spec| {
            Tool::new(spec.name, spec.description, spec.parameters).with_annotations(
                ToolAnnotations::new()
                    .read_only(true)
                    .destructive(false)
                    .idempotent(true)
                    .open_world(false),
            )
        })
        .collect()
}

#[derive(Clone)]
pub struct GuideMcp {
    pub socket: Option<PathBuf>,
    pub client: Option<ClientKind>,
}
impl GuideMcp {
    pub async fn execute(
        &self,
        name: &str,
        arguments: Option<Map<String, Value>>,
    ) -> Result<GuideResponse, GuideError> {
        let request = match parse_call(name, arguments) {
            Ok(request) => request,
            // Unknown IDs still fail strict parsing and never cross the socket.
            // Normalize the public workflow answer to the same shape as denial.
            Err(_) if name == "how_to" => {
                return Ok(GuideResponse::HowTo(WorkflowHelp::unavailable()));
            }
            Err(error) => return Err(error),
        };
        let path = match &self.socket {
            Some(path) => path.clone(),
            None => host::discover(self.client)
                .await
                .map_err(|_| GuideError::Unavailable)?,
        };
        let result = host::request(&path, request).await;
        if name == "how_to" && matches!(&result, Err(GuideError::Denied | GuideError::Unknown)) {
            return Ok(GuideResponse::HowTo(WorkflowHelp::unavailable()));
        }
        result
    }
}
impl ServerHandler for GuideMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_instructions(GUIDANCE)
    }
    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let mut result = ListToolsResult::default();
        result.tools = tools();
        Ok(result)
    }
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        // Do our own strict validation so schema errors cannot echo hostile input.
        // get_tool intentionally retains its default None (no SDK prevalidation).
        if request.input_responses.is_some() || request.request_state.is_some() {
            return Err(ErrorData::invalid_params("invalid guide request", None));
        }
        let response = match self.execute(&request.name, request.arguments).await {
            Ok(response) => {
                let text = serde_json::to_string(&response)
                    .map_err(|_| ErrorData::internal_error("guide unavailable", None))?;
                CallToolResult::success(vec![ContentBlock::text(text)])
            }
            Err(error) => {
                CallToolResult::error(vec![ContentBlock::text(crate::tools::explain(error))])
            }
        };
        Ok(response.into())
    }
    async fn on_custom_request(
        &self,
        _request: CustomRequest,
        _context: RequestContext<RoleServer>,
    ) -> Result<CustomResult, ErrorData> {
        Err(ErrorData::invalid_params("unsupported guide request", None))
    }
}
