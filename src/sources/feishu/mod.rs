//! Feishu wiki data source (delivery route B: pull + local index).
//!
//! `list` enumerates document nodes across the configured spaces (caching
//! each node's title + edit-time); `load` fetches a document's plain text and
//! builds a [`Document`]; `read` returns full content for `kb_read`.

pub mod api;

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use eyre::Result;
use evoclaw_kb_core::{DocSource, Document};

use api::FeishuApi;

/// Cached node metadata from the last `list`, so `load` can set the title and
/// version without a second network call.
#[derive(Clone, Default)]
struct NodeMeta {
    title: String,
    edit_time: u64,
}

pub struct FeishuSource {
    source_id: String,
    api: Arc<dyn FeishuApi>,
    spaces: Vec<String>,
    meta: RwLock<HashMap<String, NodeMeta>>,
}

impl FeishuSource {
    pub fn new(source_id: String, api: Arc<dyn FeishuApi>, spaces: Vec<String>) -> Self {
        Self {
            source_id,
            api,
            spaces,
            meta: RwLock::new(HashMap::new()),
        }
    }
}

impl DocSource for FeishuSource {
    fn source_id(&self) -> &str {
        &self.source_id
    }

    fn list(&self) -> Result<Vec<(String, u64)>> {
        let mut meta = HashMap::new();
        let mut out = Vec::new();
        for space in &self.spaces {
            for node in self.api.list_space_nodes(space)? {
                meta.insert(
                    node.obj_token.clone(),
                    NodeMeta {
                        title: node.title,
                        edit_time: node.edit_time,
                    },
                );
                out.push((node.obj_token, node.edit_time));
            }
        }
        *self
            .meta
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = meta;
        Ok(out)
    }

    fn load(&self, id: &str) -> Result<Document> {
        let content = self.api.get_doc_raw(id)?;
        let cached = self
            .meta
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(id)
            .cloned()
            .unwrap_or_default();
        let title = if cached.title.is_empty() {
            first_line(&content)
        } else {
            cached.title
        };
        Ok(Document {
            source: self.source_id.clone(),
            id: id.to_string(),
            title,
            body: collapse_ws(&content),
            tags: vec![],
            links: vec![],
            headings: vec![],
            version: cached.edit_time,
        })
    }

    fn read(&self, id: &str, _section: Option<&str>) -> Result<String> {
        // Feishu raw_content is plain text with no reliable heading structure,
        // so section slicing is not supported; return the whole document.
        self.api.get_doc_raw(id)
    }
}

fn first_line(s: &str) -> String {
    s.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("(untitled)")
        .to_string()
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use api::FeishuNode;
    use std::sync::Mutex;

    struct MockApi {
        nodes: HashMap<String, Vec<FeishuNode>>,
        content: HashMap<String, String>,
        calls: Mutex<usize>,
    }

    impl FeishuApi for MockApi {
        fn list_space_nodes(&self, space_id: &str) -> Result<Vec<FeishuNode>> {
            Ok(self.nodes.get(space_id).cloned().unwrap_or_default())
        }
        fn get_doc_raw(&self, obj_token: &str) -> Result<String> {
            *self.calls.lock().unwrap() += 1;
            self.content
                .get(obj_token)
                .cloned()
                .ok_or_else(|| eyre::eyre!("no such doc: {obj_token}"))
        }
    }

    fn source() -> FeishuSource {
        let mut nodes = HashMap::new();
        nodes.insert(
            "space1".to_string(),
            vec![
                FeishuNode {
                    obj_token: "tokA".into(),
                    title: "架构设计".into(),
                    edit_time: 100,
                },
                FeishuNode {
                    obj_token: "tokB".into(),
                    title: "部署手册".into(),
                    edit_time: 200,
                },
            ],
        );
        let mut content = HashMap::new();
        content.insert("tokA".into(), "系统采用微服务架构。".into());
        content.insert("tokB".into(), "用 kubectl 部署，滚动更新。".into());
        let api = Arc::new(MockApi {
            nodes,
            content,
            calls: Mutex::new(0),
        });
        FeishuSource::new("feishu".into(), api, vec!["space1".into()])
    }

    #[test]
    fn lists_nodes_with_edit_time() {
        let s = source();
        let mut listed = s.list().unwrap();
        listed.sort();
        assert_eq!(
            listed,
            vec![("tokA".to_string(), 100), ("tokB".to_string(), 200)]
        );
    }

    #[test]
    fn load_uses_cached_title_and_content() {
        let s = source();
        s.list().unwrap(); // populate title/version cache
        let doc = s.load("tokA").unwrap();
        assert_eq!(doc.source, "feishu");
        assert_eq!(doc.id, "tokA");
        assert_eq!(doc.title, "架构设计");
        assert_eq!(doc.version, 100);
        assert!(doc.body.contains("微服务"));
    }

    #[test]
    fn read_returns_full_content() {
        let s = source();
        assert!(s.read("tokB", None).unwrap().contains("kubectl"));
    }
}
