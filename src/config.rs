//! Server configuration: a list of sources plus index settings, from a TOML
//! file or a `--vault` shortcut.

use std::path::PathBuf;

use eyre::{bail, Context, Result};
use serde::Deserialize;

const DEFAULT_MAX_RESULTS: usize = 8;
pub const RESULT_HARD_CAP: usize = 25;

#[derive(Debug, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub cache_dir: Option<PathBuf>,
    #[serde(default = "default_max_results")]
    pub max_results: usize,
    #[serde(default, rename = "source")]
    pub sources: Vec<SourceConfig>,
}

fn default_max_results() -> usize {
    DEFAULT_MAX_RESULTS
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SourceConfig {
    Obsidian {
        vault: PathBuf,
        #[serde(default)]
        include: Vec<String>,
        #[serde(default)]
        exclude: Vec<String>,
    },
    Feishu {
        app_id: String,
        /// Env var holding the app secret (never store the secret in the file).
        #[serde(default = "default_feishu_secret_env")]
        app_secret_env: String,
        /// Wiki space ids to index.
        #[serde(default)]
        spaces: Vec<String>,
        /// API base; defaults to Feishu. Set to open.larksuite.com for Lark.
        #[serde(default)]
        base_url: Option<String>,
    },
}

fn default_feishu_secret_env() -> String {
    "FEISHU_APP_SECRET".to_string()
}

impl Config {
    /// Load from a TOML config file, or synthesize a single-Obsidian config
    /// from a `--vault` path. Exactly one must be provided.
    pub fn load(config_path: Option<PathBuf>, vault: Option<PathBuf>) -> Result<Config> {
        match (config_path, vault) {
            (Some(path), _) => {
                let text = std::fs::read_to_string(&path)
                    .wrap_err_with(|| format!("reading config: {}", path.display()))?;
                let cfg: Config = toml::from_str(&text)
                    .wrap_err_with(|| format!("parsing config: {}", path.display()))?;
                if cfg.sources.is_empty() {
                    bail!("config has no [[source]] entries: {}", path.display());
                }
                Ok(cfg)
            }
            (None, Some(vault)) => Ok(Config {
                cache_dir: None,
                max_results: DEFAULT_MAX_RESULTS,
                sources: vec![SourceConfig::Obsidian {
                    vault,
                    include: vec![],
                    exclude: vec![],
                }],
            }),
            (None, None) => bail!("provide --config <file> or --vault <dir>"),
        }
    }

    /// Resolve the index cache directory, namespaced per source-set so
    /// distinct configs never share an index.
    pub fn resolve_cache_dir(&self) -> PathBuf {
        if let Some(dir) = &self.cache_dir {
            return dir.clone();
        }
        let base = directories::ProjectDirs::from("com", "evoclaw", "evoclaw-mcp-kb")
            .map(|d| d.cache_dir().to_path_buf())
            .unwrap_or_else(|| std::env::temp_dir().join("evoclaw-mcp-kb"));
        base.join(self.source_set_key())
    }

    fn source_set_key(&self) -> String {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for s in &self.sources {
            match s {
                SourceConfig::Obsidian { vault, .. } => {
                    "obsidian".hash(&mut h);
                    vault.hash(&mut h);
                }
                SourceConfig::Feishu { app_id, spaces, .. } => {
                    "feishu".hash(&mut h);
                    app_id.hash(&mut h);
                    spaces.hash(&mut h);
                }
            }
        }
        format!("{:016x}", h.finish())
    }
}
