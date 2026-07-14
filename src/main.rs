//! evoclaw-mcp-kb — unified multi-source knowledge-base MCP server.
//!
//! With no subcommand it runs the MCP server over stdio (how EvoClaw spawns
//! it). `setup` is an interactive config wizard; `doctor` health-checks the
//! configured sources.

mod config;
mod doctor;
mod mcp;
mod refresh;
mod setup;
mod sources;

use std::path::PathBuf;
use std::sync::Arc;

use clap::{Parser, Subcommand};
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
    #[command(subcommand)]
    command: Option<Command>,

    /// (server) Path to a TOML config with one or more [[source]] entries.
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    /// (server) Shortcut: index a single Obsidian vault.
    #[arg(long, global = true, env = "EVOCLAW_OBSIDIAN_VAULT")]
    vault: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Interactive wizard: write kb.toml and register with EvoClaw.
    Setup,
    /// Check every configured source is reachable and print fixes.
    Doctor,
}

#[tokio::main]
async fn main() -> eyre::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Some(Command::Setup) => setup::run(),
        Some(Command::Doctor) => doctor::run(cli.config, cli.vault),
        None => run_server(cli.config, cli.vault).await,
    }
}

async fn run_server(config: Option<PathBuf>, vault: Option<PathBuf>) -> eyre::Result<()> {
    // Logs to stderr; stdout is reserved for the MCP JSON-RPC stream.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let config = Config::load(config, vault)?;
    let cache_dir = config.resolve_cache_dir();

    let index = Arc::new(evoclaw_kb_core::KbIndex::open(&cache_dir)?);
    let sources = Arc::new(sources::build_sources(&config)?);
    tracing::info!(
        cache = %cache_dir.display(),
        sources = sources.len(),
        "starting evoclaw-mcp-kb"
    );

    // Always refresh in the background and start serving immediately, so a
    // large source (e.g. a big Feishu wiki crawl) never blocks the MCP
    // handshake. On a cold index `kb_search` sees an empty index until the
    // first refresh completes; subsequent runs serve the persisted index.
    refresh::spawn_background(index.clone(), sources.clone());

    let service = KbService::new(index, (*sources).clone(), config.max_results)
        .serve(stdio())
        .await?;
    service.waiting().await?;
    Ok(())
}
