//! Index refresh: synchronous on an empty (first-run) index so the first
//! serve has data; background otherwise so session startup never blocks on a
//! large crawl.

use std::sync::Arc;

use evoclaw_kb_core::{DocSource, KbIndex};

type Sources = Arc<Vec<Arc<dyn DocSource>>>;

/// Refresh once, synchronously (used on first run when the index is empty).
pub async fn sync_now(index: Arc<KbIndex>, sources: Sources) -> eyre::Result<()> {
    let stats = tokio::task::spawn_blocking(move || index.sync(&sources)).await??;
    tracing::info!(
        upserted = stats.upserted,
        removed = stats.removed,
        failed = stats.failed,
        degraded = stats.degraded,
        "initial index build complete"
    );
    Ok(())
}

/// Refresh in the background: serve the (persisted) index immediately and
/// hot-update it when the crawl finishes.
pub fn spawn_background(index: Arc<KbIndex>, sources: Sources) {
    tokio::task::spawn_blocking(move || match index.sync(&sources) {
        Ok(stats) => tracing::info!(
            upserted = stats.upserted,
            removed = stats.removed,
            failed = stats.failed,
            degraded = stats.degraded,
            "background index refresh complete"
        ),
        Err(e) => tracing::error!(error = %e, "background index refresh failed"),
    });
}
