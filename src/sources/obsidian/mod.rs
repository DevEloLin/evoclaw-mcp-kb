//! Obsidian vault data source: local markdown files, path-confined reads.

pub mod parse;

use std::path::{Component, Path, PathBuf};

use eyre::{bail, Context, Result};
use globset::{Glob, GlobSet, GlobSetBuilder};
use walkdir::WalkDir;

use evoclaw_kb_core::{DocSource, Document};

const DEFAULT_INCLUDE: &str = "**/*.md";

pub struct ObsidianSource {
    source_id: String,
    /// Canonicalized vault root.
    vault: PathBuf,
    include: GlobSet,
    exclude: Option<GlobSet>,
}

impl ObsidianSource {
    pub fn new(
        source_id: String,
        vault: &Path,
        include: &[String],
        exclude: &[String],
    ) -> Result<Self> {
        let vault = vault
            .canonicalize()
            .wrap_err_with(|| format!("obsidian vault not found: {}", vault.display()))?;
        if !vault.is_dir() {
            bail!("obsidian vault is not a directory: {}", vault.display());
        }
        let default_include = [DEFAULT_INCLUDE.to_string()];
        let include = build_globset(if include.is_empty() {
            &default_include
        } else {
            include
        })?;
        let exclude = if exclude.is_empty() {
            None
        } else {
            Some(build_globset(exclude)?)
        };
        Ok(Self {
            source_id,
            vault,
            include,
            exclude,
        })
    }

    /// Resolve a vault-relative id to an absolute path proven to be inside the
    /// vault (rejects absolute paths, `..`, and symlink escapes).
    fn resolve(&self, id: &str) -> Result<PathBuf> {
        let rel = Path::new(id.trim());
        if rel.is_absolute() || rel.components().any(|c| matches!(c, Component::ParentDir)) {
            bail!("path escapes the vault root: {id}");
        }
        let canon = self
            .vault
            .join(rel)
            .canonicalize()
            .wrap_err_with(|| format!("note not found: {id}"))?;
        if !canon.starts_with(&self.vault) {
            bail!("path escapes the vault root: {id}");
        }
        Ok(canon)
    }
}

impl DocSource for ObsidianSource {
    fn source_id(&self) -> &str {
        &self.source_id
    }

    fn list(&self) -> Result<Vec<(String, u64)>> {
        let mut out = Vec::new();
        for entry in WalkDir::new(&self.vault)
            .follow_links(false)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let Ok(rel) = entry.path().strip_prefix(&self.vault) else {
                continue;
            };
            let rel_path = rel.to_string_lossy().replace('\\', "/");
            if !self.include.is_match(&rel_path) {
                continue;
            }
            if self.exclude.as_ref().is_some_and(|ex| ex.is_match(&rel_path)) {
                continue;
            }
            out.push((rel_path, mtime(entry.path())));
        }
        Ok(out)
    }

    fn load(&self, id: &str) -> Result<Document> {
        let path = self.resolve(id)?;
        let content = std::fs::read_to_string(&path)?;
        let p = parse::parse(id, &content);
        Ok(Document {
            source: self.source_id.clone(),
            id: id.to_string(),
            title: p.title,
            body: p.body,
            tags: p.tags,
            links: p.links,
            headings: p.headings,
            version: mtime(&path),
        })
    }

    fn read(&self, id: &str, section: Option<&str>) -> Result<String> {
        let path = self.resolve(id)?;
        let content = std::fs::read_to_string(&path)?;
        // Treat a blank section as "no section" → return the whole note.
        match section.map(str::trim).filter(|s| !s.is_empty()) {
            Some(s) => parse::section_slice(&content, s)
                .ok_or_else(|| eyre::eyre!("section not found: {id}#{s}")),
            None => Ok(content),
        }
    }
}

fn build_globset(patterns: &[String]) -> Result<GlobSet> {
    let mut b = GlobSetBuilder::new();
    for p in patterns {
        b.add(Glob::new(p).wrap_err_with(|| format!("invalid glob: {p}"))?);
    }
    Ok(b.build()?)
}

fn mtime(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn src(vault: &Path) -> ObsidianSource {
        ObsidianSource::new("obsidian".into(), vault, &[], &[]).unwrap()
    }

    #[test]
    fn lists_loads_and_confines() {
        let dir = tempfile::tempdir().unwrap();
        let vault = dir.path().canonicalize().unwrap();
        fs::create_dir_all(vault.join("sub")).unwrap();
        fs::write(vault.join("a.md"), "# A\nhello #tag\n").unwrap();
        fs::write(vault.join("sub/b.md"), "# B\nworld\n").unwrap();

        let s = src(&vault);
        let mut ids: Vec<_> = s.list().unwrap().into_iter().map(|(id, _)| id).collect();
        ids.sort();
        assert_eq!(ids, vec!["a.md", "sub/b.md"]);

        let doc = s.load("a.md").unwrap();
        assert_eq!(doc.source, "obsidian");
        assert_eq!(doc.title, "A");
        assert!(doc.tags.contains(&"tag".to_string()));

        assert!(s.read("../../etc/passwd", None).is_err());
        assert!(s.read("a.md", None).unwrap().contains("hello"));
    }
}
