//! Feishu Open Platform client. `FeishuApi` is the seam we mock in tests;
//! `RealFeishuApi` is the reqwest-backed implementation.

use std::sync::RwLock;
use std::time::{Duration, Instant};

use eyre::{bail, Result};
use serde::Deserialize;

/// A wiki node that points at a readable document.
#[derive(Debug, Clone)]
pub struct FeishuNode {
    /// Document token (docx document_id) — the source-local id we index by.
    pub obj_token: String,
    pub title: String,
    /// Last-edit time, Unix seconds. Drives incremental refresh.
    pub edit_time: u64,
}

/// The Feishu operations the knowledge base needs. Mocked in tests.
pub trait FeishuApi: Send + Sync {
    /// All document nodes under a wiki space (already paginated + filtered).
    fn list_space_nodes(&self, space_id: &str) -> Result<Vec<FeishuNode>>;
    /// A document's plain-text content.
    fn get_doc_raw(&self, obj_token: &str) -> Result<String>;
}

const DEFAULT_BASE: &str = "https://open.feishu.cn";
const TOKEN_MARGIN: Duration = Duration::from_secs(60);
const MAX_RETRIES: usize = 3;
/// Feishu rate-limit error code (retry with backoff).
const RATE_LIMITED: i64 = 99991400;

pub struct RealFeishuApi {
    client: reqwest::blocking::Client,
    base: String,
    app_id: String,
    app_secret: String,
    token: RwLock<Option<(String, Instant)>>,
}

impl RealFeishuApi {
    pub fn new(app_id: String, app_secret: String, base: Option<String>) -> Result<Self> {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self {
            client,
            base: base.unwrap_or_else(|| DEFAULT_BASE.to_string()),
            app_id,
            app_secret,
            token: RwLock::new(None),
        })
    }

    /// Cached tenant_access_token, refreshed shortly before expiry.
    fn token(&self) -> Result<String> {
        if let Some((t, exp)) = self
            .token
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
        {
            if Instant::now() < *exp {
                return Ok(t.clone());
            }
        }
        #[derive(Deserialize)]
        struct Resp {
            code: i64,
            msg: String,
            tenant_access_token: Option<String>,
            expire: Option<u64>,
        }
        let resp: Resp = self
            .client
            .post(format!("{}/open-apis/auth/v3/tenant_access_token/internal", self.base))
            .json(&serde_json::json!({ "app_id": self.app_id, "app_secret": self.app_secret }))
            .send()?
            .json()?;
        if resp.code != 0 {
            bail!("feishu auth failed: code={} msg={}", resp.code, resp.msg);
        }
        let token = resp
            .tenant_access_token
            .ok_or_else(|| eyre::eyre!("no tenant_access_token in auth response"))?;
        let ttl = Duration::from_secs(resp.expire.unwrap_or(7200));
        let exp = Instant::now() + ttl.saturating_sub(TOKEN_MARGIN);
        *self
            .token
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((token.clone(), exp));
        Ok(token)
    }

    /// GET a Feishu API path, retrying on rate-limit with linear backoff.
    fn get_json(&self, path: &str, query: &[(&str, &str)]) -> Result<serde_json::Value> {
        for attempt in 0..MAX_RETRIES {
            let token = self.token()?;
            let v: serde_json::Value = self
                .client
                .get(format!("{}{}", self.base, path))
                .bearer_auth(&token)
                .query(query)
                .send()?
                .json()?;
            let code = v.get("code").and_then(|c| c.as_i64()).unwrap_or(-1);
            if code == 0 {
                return Ok(v);
            }
            if code == RATE_LIMITED && attempt + 1 < MAX_RETRIES {
                std::thread::sleep(Duration::from_secs((attempt + 1) as u64));
                continue;
            }
            let msg = v.get("msg").and_then(|m| m.as_str()).unwrap_or("");
            bail!("feishu API {path} failed: code={code} msg={msg}");
        }
        bail!("feishu API {path} exhausted retries")
    }
}

impl FeishuApi for RealFeishuApi {
    fn list_space_nodes(&self, space_id: &str) -> Result<Vec<FeishuNode>> {
        const MAX_PAGES: usize = 1000;
        let mut out = Vec::new();
        let mut page_token = String::new();
        let mut pages = 0usize;
        loop {
            pages += 1;
            if pages > MAX_PAGES {
                bail!("wiki {space_id}: exceeded {MAX_PAGES} pages, aborting to avoid a loop");
            }
            let path = format!("/open-apis/wiki/v2/spaces/{space_id}/nodes");
            let mut query: Vec<(&str, &str)> = vec![("page_size", "50")];
            if !page_token.is_empty() {
                query.push(("page_token", &page_token));
            }
            let v = self.get_json(&path, &query)?;
            let data = &v["data"];
            for item in data["items"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
                let obj_type = item["obj_type"].as_str().unwrap_or("");
                // Only plain documents expose raw_content.
                if obj_type != "docx" && obj_type != "doc" {
                    continue;
                }
                let Some(obj_token) = item["obj_token"].as_str() else {
                    continue;
                };
                out.push(FeishuNode {
                    obj_token: obj_token.to_string(),
                    title: item["title"].as_str().unwrap_or("").to_string(),
                    edit_time: parse_time(&item["obj_edit_time"]),
                });
            }
            if !data["has_more"].as_bool().unwrap_or(false) {
                break;
            }
            let next = data["page_token"].as_str().unwrap_or("").to_string();
            // Stop if the cursor is empty or fails to advance (guards a loop).
            if next.is_empty() || next == page_token {
                break;
            }
            page_token = next;
        }
        Ok(out)
    }

    fn get_doc_raw(&self, obj_token: &str) -> Result<String> {
        let path = format!("/open-apis/docx/v1/documents/{obj_token}/raw_content");
        let v = self.get_json(&path, &[])?;
        // Error (not empty string) when content is absent, so sync leaves the
        // doc un-indexed and retries it instead of caching an empty document.
        v["data"]["content"]
            .as_str()
            .map(|s| s.to_string())
            .ok_or_else(|| eyre::eyre!("doc {obj_token}: response had no data.content"))
    }
}

/// Feishu returns time as a Unix-seconds string (sometimes a number).
fn parse_time(v: &serde_json::Value) -> u64 {
    v.as_u64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0)
}
