//! evoclaw-mcp-kb — unified multi-source knowledge-base MCP server.
//! Speaks MCP over stdio; spawned on demand by the EvoClaw MCP client.

mod config;
mod mcp;
mod refresh;
mod sources;

use std::path::PathBuf;
use std::sync::Arc;

use clap::Parser;
use rmcp::{transport::stdio, ServiceExt};

use crate::config::Config;
use crate::mcp::KbService;

#[derive(Debug, Parser)]
#[command(
    name = "evoclaw-mcp-kb",
    version,
    about = "Unified multi-source knowledge-base MCP server (Obsidian + Feishu)"
)]
struct Cli {
    /// Path to a TOML config with one or more [[source]] entries.
    #[arg(long)]
    config: Option<PathBuf>,

    /// Shortcut: index a single Obsidian vault (mutually exclusive with --config).
    #[arg(long, env = "EVOCLAW_OBSIDIAN_VAULT")]
    vault: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> eyre::Result<()> {
    // Logs to stderr; stdout is reserved for the MCP JSON-RPC stream.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let cli = Cli::parse();
    let config = Config::load(cli.config, cli.vault)?;
    let cache_dir = config.resolve_cache_dir();

    let index = Arc::new(evoclaw_kb_core::KbIndex::open(&cache_dir)?);
    let sources = Arc::new(sources::build_sources(&config)?);
    tracing::info!(
        cache = %cache_dir.display(),
        sources = sources.len(),
        "starting evoclaw-mcp-kb"
    );

    // First run (empty index): build synchronously so the first serve has data.
    // Otherwise serve the persisted index immediately and refresh in background.
    if index.num_docs() == 0 {
        refresh::sync_now(index.clone(), sources.clone()).await?;
    } else {
        refresh::spawn_background(index.clone(), sources.clone());
    }

    let service = KbService::new(index, (*sources).clone(), config.max_results)
        .serve(stdio())
        .await?;
    service.waiting().await?;
    Ok(())
}
