//! Build the configured data sources.

pub mod feishu;
pub mod obsidian;

use std::sync::Arc;

use eyre::{bail, Context, Result};
use evoclaw_kb_core::DocSource;

use crate::config::{Config, SourceConfig};

/// Instantiate every configured source, assigning unique source ids
/// (`obsidian`, `obsidian-2`, `feishu`, ...) when a kind repeats.
pub fn build_sources(config: &Config) -> Result<Vec<Arc<dyn DocSource>>> {
    let mut out: Vec<Arc<dyn DocSource>> = Vec::new();
    let mut obsidian_n = 0usize;
    let mut feishu_n = 0usize;

    for sc in &config.sources {
        match sc {
            SourceConfig::Obsidian {
                vault,
                include,
                exclude,
            } => {
                obsidian_n += 1;
                let id = unique_id("obsidian", obsidian_n);
                out.push(Arc::new(obsidian::ObsidianSource::new(
                    id, vault, include, exclude,
                )?));
            }
            SourceConfig::Feishu {
                app_id,
                app_secret_env,
                spaces,
                base_url,
            } => {
                if spaces.is_empty() {
                    bail!("feishu source has no `spaces` configured");
                }
                let secret = std::env::var(app_secret_env).wrap_err_with(|| {
                    format!("feishu app secret env `{app_secret_env}` is not set")
                })?;
                let api = Arc::new(feishu::api::RealFeishuApi::new(
                    app_id.clone(),
                    secret,
                    base_url.clone(),
                )?);
                feishu_n += 1;
                let id = unique_id("feishu", feishu_n);
                out.push(Arc::new(feishu::FeishuSource::new(id, api, spaces.clone())));
            }
        }
    }

    if out.is_empty() {
        bail!("no sources configured; add at least one [[source]]");
    }
    Ok(out)
}

fn unique_id(kind: &str, n: usize) -> String {
    if n == 1 {
        kind.to_string()
    } else {
        format!("{kind}-{n}")
    }
}
