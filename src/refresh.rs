//! Index refresh runs in the background so session startup never blocks on a
//! large crawl; the server serves the persisted index immediately and
//! hot-updates it when the refresh completes.

use std::sync::Arc;

use evoclaw_kb_core::{DocSource, KbIndex};

type Sources = Arc<Vec<Arc<dyn DocSource>>>;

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
