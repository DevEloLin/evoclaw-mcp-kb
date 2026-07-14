//! Pure markdown parsing for the Obsidian source: split frontmatter, extract
//! structure (title, tags, wikilinks, headings) and a plain-text body.

use std::sync::LazyLock;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser as MdParser, Tag, TagEnd};
use regex::Regex;

static TAG_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|\s)#([A-Za-z0-9_][A-Za-z0-9_/-]*)").unwrap());
static WIKILINK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[\[([^\]|#]+)").unwrap());

/// Structured result of parsing one note.
#[derive(Debug, Default)]
pub struct Parsed {
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
    pub links: Vec<String>,
    pub headings: Vec<String>,
}

/// Parse raw note `content`. `rel_path` is used only for the title fallback.
pub fn parse(rel_path: &str, content: &str) -> Parsed {
    let (frontmatter, body_md) = split_frontmatter(content);
    let fm = frontmatter
        .as_deref()
        .and_then(|f| serde_yaml::from_str::<serde_yaml::Value>(f).ok());

    let mut tags = frontmatter_tags(&fm);
    for cap in TAG_RE.captures_iter(&body_md) {
        tags.push(cap[1].to_string());
    }
    dedupe(&mut tags);

    let mut links: Vec<String> = WIKILINK_RE
        .captures_iter(&body_md)
        .map(|c| c[1].trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    dedupe(&mut links);

    let (body, headings, first_h1) = render_plain_and_headings(&body_md);
    let title = fm_title(&fm)
        .or(first_h1)
        .unwrap_or_else(|| filename_stem(rel_path));

    Parsed {
        title,
        body,
        tags,
        links,
        headings,
    }
}

/// Read a note's full text, or one section, from raw `content`.
/// Returns `None` if a requested section heading is not found.
pub fn section_slice(content: &str, section: &str) -> Option<String> {
    let want = section.trim().to_lowercase();
    if want.is_empty() {
        return None;
    }
    let lines: Vec<&str> = content.lines().collect();
    let headings: Vec<(usize, usize, String)> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| heading(line).map(|(lvl, t)| (i, lvl, t.to_lowercase())))
        .collect();
    // Prefer an exact heading match; fall back to substring so "a" doesn't
    // silently hijack "Alpha" when an exact "a" exists.
    let (start, level) = headings
        .iter()
        .find(|(_, _, t)| *t == want)
        .or_else(|| headings.iter().find(|(_, _, t)| t.contains(&want)))
        .map(|(i, lvl, _)| (*i, *lvl))?;
    let end = lines
        .iter()
        .enumerate()
        .skip(start + 1)
        .find_map(|(j, line)| heading(line).filter(|(lvl, _)| *lvl <= level).map(|_| j))
        .unwrap_or(lines.len());
    Some(lines[start..end].join("\n"))
}

fn split_frontmatter(content: &str) -> (Option<String>, String) {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let after_open = if let Some(r) = content.strip_prefix("---\n") {
        r
    } else if let Some(r) = content.strip_prefix("---\r\n") {
        r
    } else {
        return (None, content.to_string());
    };
    let mut idx = 0usize;
    for line in after_open.split_inclusive('\n') {
        if line.trim_end_matches(['\r', '\n']) == "---" {
            let fm = after_open[..idx].to_string();
            let body = after_open.get(idx + line.len()..).unwrap_or("").to_string();
            return (Some(fm), body);
        }
        idx += line.len();
    }
    (None, content.to_string())
}

fn render_plain_and_headings(md: &str) -> (String, Vec<String>, Option<String>) {
    let mut plain = String::new();
    let mut headings = Vec::new();
    let mut first_h1: Option<String> = None;
    let mut in_heading = false;
    let mut cur_heading = String::new();
    let mut cur_level: Option<HeadingLevel> = None;

    for ev in MdParser::new_ext(md, Options::empty()) {
        match ev {
            Event::Start(Tag::Heading { level, .. }) => {
                in_heading = true;
                cur_level = Some(level);
                cur_heading.clear();
            }
            Event::End(TagEnd::Heading(_)) => {
                in_heading = false;
                let h = cur_heading.trim().to_string();
                if !h.is_empty() {
                    if first_h1.is_none() && cur_level == Some(HeadingLevel::H1) {
                        first_h1 = Some(h.clone());
                    }
                    headings.push(h);
                }
            }
            Event::Text(t) | Event::Code(t) => {
                if in_heading {
                    cur_heading.push_str(&t);
                }
                plain.push_str(&t);
                plain.push(' ');
            }
            Event::SoftBreak | Event::HardBreak => plain.push(' '),
            _ => {}
        }
    }
    let body = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    (body, headings, first_h1)
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let t = line.trim_start();
    let hashes = t.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && t.as_bytes().get(hashes) == Some(&b' ') {
        Some((hashes, t[hashes..].trim()))
    } else {
        None
    }
}

fn fm_title(fm: &Option<serde_yaml::Value>) -> Option<String> {
    let s = fm.as_ref()?.get("title")?.as_str()?.trim();
    (!s.is_empty()).then(|| s.to_string())
}

fn frontmatter_tags(fm: &Option<serde_yaml::Value>) -> Vec<String> {
    let mut out = Vec::new();
    let Some(v) = fm.as_ref().and_then(|v| v.get("tags")) else {
        return out;
    };
    match v {
        serde_yaml::Value::String(s) => {
            for part in s.split([',', ' ']) {
                push_tag(&mut out, part);
            }
        }
        serde_yaml::Value::Sequence(seq) => {
            for item in seq {
                if let Some(s) = item.as_str() {
                    push_tag(&mut out, s);
                }
            }
        }
        _ => {}
    }
    out
}

fn push_tag(out: &mut Vec<String>, raw: &str) {
    let t = raw.trim().trim_start_matches('#');
    if !t.is_empty() {
        out.push(t.to_string());
    }
}

fn filename_stem(rel_path: &str) -> String {
    let name = rel_path.rsplit('/').next().unwrap_or(rel_path);
    name.strip_suffix(".md").unwrap_or(name).to_string()
}

fn dedupe(v: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    v.retain(|x| seen.insert(x.clone()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmatter_title_tags_and_clean_body() {
        let md = "---\ntitle: My Note\ntags:\n  - alpha\n  - beta\n---\n# H1\nbody text #inline\n";
        let p = parse("n.md", md);
        assert_eq!(p.title, "My Note");
        assert!(p.tags.contains(&"alpha".to_string()));
        assert!(p.tags.contains(&"inline".to_string()));
        assert!(p.body.contains("body text"));
        // Frontmatter must not leak into the indexed body; the H1 marker is
        // stripped. (An inline #inline tag stays — it is body content.)
        assert!(!p.body.contains("title"));
        assert!(!p.body.contains("# H1"));
    }

    #[test]
    fn wikilinks_and_title_fallback() {
        let p = parse("dir/My File.md", "see [[Target|alias]] and [[Other#sec]]\n");
        assert_eq!(p.links, vec!["Target", "Other"]);
        assert_eq!(p.title, "My File");
    }

    #[test]
    fn section_slice_stops_at_next_heading() {
        let md = "# Top\nintro\n## Alpha\naaa\n## Beta\nbbb\n";
        let s = section_slice(md, "Alpha").unwrap();
        assert!(s.contains("aaa") && !s.contains("bbb"));
        assert!(section_slice(md, "Missing").is_none());
    }

    #[test]
    fn section_slice_empty_is_none_and_prefers_exact() {
        assert!(section_slice("# H\nx\n", "").is_none());
        assert!(section_slice("# H\nx\n", "   ").is_none());

        // Exact "A" wins over substring match into "Alpha".
        let md = "# Alpha\naaa\n# A\nbbb\n";
        let s = section_slice(md, "A").unwrap();
        assert!(s.contains("bbb") && !s.contains("aaa"));
    }
}
