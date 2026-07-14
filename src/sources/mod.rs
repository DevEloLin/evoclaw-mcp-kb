//! Build the configured data sources.

pub mod feishu;
pub mod obsidian;

use std::sync::Arc;

use eyre::{bail, Context, Result};
use evoclaw_kb_core::DocSource;

use crate::config::{Config, SourceConfig};

/// Assign a unique source id to each configured source (`obsidian`,
/// `obsidian-2`, `feishu`, ...). Shared by the server and `doctor` so ids
/// match across both.
pub fn assign_ids(config: &Config) -> Vec<(String, &SourceConfig)> {
    let mut obsidian_n = 0usize;
    let mut feishu_n = 0usize;
    config
        .sources
        .iter()
        .map(|sc| {
            let id = match sc {
                SourceConfig::Obsidian { .. } => {
                    obsidian_n += 1;
                    unique_id("obsidian", obsidian_n)
                }
                SourceConfig::Feishu { .. } => {
                    feishu_n += 1;
                    unique_id("feishu", feishu_n)
                }
            };
            (id, sc)
        })
        .collect()
}

/// Build one source. Fails with a user-facing message when its prerequisites
/// are missing (vault not found, feishu secret env unset, ...).
pub fn build_one(id: String, sc: &SourceConfig) -> Result<Arc<dyn DocSource>> {
    match sc {
        SourceConfig::Obsidian {
            vault,
            include,
            exclude,
        } => Ok(Arc::new(obsidian::ObsidianSource::new(
            id, vault, include, exclude,
        )?)),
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
            Ok(Arc::new(feishu::FeishuSource::new(id, api, spaces.clone())))
        }
    }
}

/// Instantiate every configured source.
pub fn build_sources(config: &Config) -> Result<Vec<Arc<dyn DocSource>>> {
    let out: Vec<Arc<dyn DocSource>> = assign_ids(config)
        .into_iter()
        .map(|(id, sc)| build_one(id, sc))
        .collect::<Result<_>>()?;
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
