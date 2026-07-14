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
                SourceConfig::Obsidian {
                    vault,
                    include,
                    exclude,
                } => {
                    "obsidian".hash(&mut h);
                    vault.hash(&mut h);
                    include.hash(&mut h);
                    exclude.hash(&mut h);
                }
                SourceConfig::Feishu {
                    app_id,
                    spaces,
                    base_url,
                    ..
                } => {
                    "feishu".hash(&mut h);
                    app_id.hash(&mut h);
                    spaces.hash(&mut h);
                    // base_url distinguishes Feishu (国内) from Lark so the two
                    // tenants never share an index cache.
                    base_url.hash(&mut h);
                }
            }
        }
        format!("{:016x}", h.finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feishu(base: Option<&str>) -> Config {
        Config {
            cache_dir: None,
            max_results: 8,
            sources: vec![SourceConfig::Feishu {
                app_id: "cli".into(),
                app_secret_env: "S".into(),
                spaces: vec!["sp".into()],
                base_url: base.map(String::from),
            }],
        }
    }

    #[test]
    fn feishu_and_lark_use_different_cache_dirs() {
        let feishu_dir = feishu(None).resolve_cache_dir();
        let lark_dir = feishu(Some("https://open.larksuite.com")).resolve_cache_dir();
        assert_ne!(feishu_dir, lark_dir, "distinct tenants must not share an index");
    }

    #[test]
    fn obsidian_exclude_globs_change_cache_dir() {
        let mk = |exclude: Vec<&str>| {
            Config {
                cache_dir: None,
                max_results: 8,
                sources: vec![SourceConfig::Obsidian {
                    vault: PathBuf::from("/v"),
                    include: vec![],
                    exclude: exclude.into_iter().map(String::from).collect(),
                }],
            }
            .resolve_cache_dir()
        };
        assert_ne!(mk(vec![]), mk(vec!["private/**"]));
    }
}
