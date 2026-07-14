//! MCP tool surface: unified `kb_search` and `kb_read` across all sources.

use std::borrow::Cow;
use std::collections::HashMap;
use std::future::Future;
use std::sync::Arc;

use rmcp::{
    handler::server::{router::tool::ToolRouter, tool::Parameters},
    model::{ErrorData as McpError, *},
    schemars, tool, tool_handler, tool_router, ServerHandler,
};
use serde::Deserialize;

use evoclaw_kb_core::{DocSource, KbIndex};

use crate::config::RESULT_HARD_CAP;

#[derive(Clone)]
pub struct KbService {
    index: Arc<KbIndex>,
    sources: Arc<HashMap<String, Arc<dyn DocSource>>>,
    default_limit: usize,
    tool_router: ToolRouter<KbService>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct KbSearchRequest {
    #[schemars(description = "Full-text query across all knowledge sources (BM25 ranked, Chinese word-segmented).")]
    pub query: String,
    #[schemars(description = "Maximum number of results (default from server config).")]
    pub limit: Option<usize>,
    #[schemars(description = "Only return notes tagged with ANY of these tags.")]
    pub tags: Option<Vec<String>>,
    #[schemars(description = "Restrict to one source id, e.g. \"obsidian\" or \"feishu\".")]
    pub source: Option<String>,
    #[schemars(description = "Only return notes whose source-local id starts with this prefix.")]
    pub path_prefix: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct KbReadRequest {
    #[schemars(description = "Source id the note belongs to (from a kb_search hit's \"source\").")]
    pub source: String,
    #[schemars(description = "Source-local id of the note (from a kb_search hit's \"id\").")]
    pub id: String,
    #[schemars(description = "Optional heading text; when set, return only that section.")]
    pub section: Option<String>,
}

#[tool_router]
impl KbService {
    pub fn new(
        index: Arc<KbIndex>,
        sources: Vec<Arc<dyn DocSource>>,
        default_limit: usize,
    ) -> Self {
        let map: HashMap<String, Arc<dyn DocSource>> = sources
            .into_iter()
            .map(|s| (s.source_id().to_string(), s))
            .collect();
        Self {
            index,
            sources: Arc::new(map),
            default_limit,
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Search the knowledge base (Obsidian, Feishu, ...) with unified BM25 ranking. Returns a JSON array of ranked hits, each with source, id, title, score, tags, and a snippet. Use the source+id on a hit to kb_read its full content."
    )]
    async fn kb_search(
        &self,
        Parameters(req): Parameters<KbSearchRequest>,
    ) -> Result<CallToolResult, McpError> {
        if req.query.trim().is_empty() {
            return Err(invalid_params("query must not be empty"));
        }
        let limit = req.limit.unwrap_or(self.default_limit).clamp(1, RESULT_HARD_CAP);
        let index = self.index.clone();
        let KbSearchRequest {
            query,
            tags,
            source,
            path_prefix,
            ..
        } = req;

        // tantivy search is blocking CPU work; keep it off the async runtime.
        let hits = tokio::task::spawn_blocking(move || {
            index.search(
                &query,
                limit,
                tags.as_deref(),
                source.as_deref(),
                path_prefix.as_deref(),
            )
        })
        .await
        .map_err(|e| internal(&format!("search task failed: {e}")))?
        .map_err(|e| internal(&e.to_string()))?;

        let json = serde_json::to_string_pretty(&hits).map_err(|e| internal(&e.to_string()))?;
        Ok(CallToolResult::success(vec![Content::text(json)]))
    }

    #[tool(
        description = "Read a note's full content by its source and id (from a kb_search hit). Optionally return only a named section."
    )]
    async fn kb_read(
        &self,
        Parameters(req): Parameters<KbReadRequest>,
    ) -> Result<CallToolResult, McpError> {
        let src = self
            .sources
            .get(&req.source)
            .cloned()
            .ok_or_else(|| invalid_params(&format!("unknown source: {}", req.source)))?;
        let KbReadRequest { id, section, .. } = req;

        let content = tokio::task::spawn_blocking(move || src.read(&id, section.as_deref()))
            .await
            .map_err(|e| internal(&format!("read task failed: {e}")))?
            .map_err(|e| invalid_params(&e.to_string()))?;
        Ok(CallToolResult::success(vec![Content::text(content)]))
    }
}

#[tool_handler]
impl ServerHandler for KbService {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            protocol_version: ProtocolVersion::V_2024_11_05,
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            server_info: Implementation::from_build_env(),
            instructions: Some(
                "Unified knowledge base over Obsidian and Feishu sources. Use kb_search to \
                 find relevant notes across all sources (results carry source+id), then \
                 kb_read with a hit's source+id to fetch its full content."
                    .to_string(),
            ),
        }
    }
}

fn invalid_params(msg: &str) -> McpError {
    McpError {
        code: ErrorCode(-32602),
        message: Cow::from(msg.to_string()),
        data: None,
    }
}

fn internal(msg: &str) -> McpError {
    McpError {
        code: ErrorCode(-32603),
        message: Cow::from(msg.to_string()),
        data: None,
    }
}
