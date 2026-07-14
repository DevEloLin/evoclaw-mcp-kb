# evoclaw-mcp-kb

English · [中文](README.zh.md)

A unified, multi-source **knowledge-base MCP server** for the
[EvoClaw](https://github.com/DevEloLin/evoclaw) agent runtime. It indexes
your company knowledge from several sources into **one** BM25 index and gives
the agent a single pair of tools — `kb_search` and `kb_read` — so it searches
across everything at once, with **Chinese word segmentation** (jieba).

Sources today:
- **Obsidian** — a local markdown vault.
- **Feishu / Lark** — wiki spaces, pulled via the Open Platform API.

The BM25 engine lives in the shared crate
[`evoclaw-kb-core`](https://github.com/DevEloLin/evoclaw-kb-core).

> **New here?** Read [`OVERVIEW.md`](OVERVIEW.md) first — how the pieces fit,
> the install order (you need a configured EvoClaw + LLM key **first**), and
> what works today vs. what's still a skeleton. 中文总览也在其中。

## No deployment

This is an **stdio** MCP server. EvoClaw spawns it on demand as a child
process — no port, no HTTPS, no service to run. You install a binary and point
one config file at your sources.

## Install

Prebuilt binaries for **Linux (x86_64/arm64), macOS (arm64/x86_64), and
Windows (x86_64)** are attached to each
[GitHub Release](https://github.com/DevEloLin/evoclaw-mcp-kb/releases) — download,
unpack, and put `evoclaw-mcp-kb` (or `evoclaw-mcp-kb.exe`) on your PATH.

Or build from source (needs a Rust toolchain):

```bash
cd evoclaw-mcp-kb
cargo install --path .
```

## Quick start (recommended)

Let the wizard write and register the config for you, then health-check it:

```bash
evoclaw-mcp-kb setup     # asks a few questions; writes kb.toml + ~/.evoclaw/mcp/kb.toml
evoclaw-mcp-kb doctor    # verifies every source is reachable, with fixes for anything broken
evoclaw mcp test kb      # confirm EvoClaw can spawn it
```

The agent now has `mcp__kb__kb_search` and `mcp__kb__kb_read`. Full details,
including the Feishu admin steps, are in [`SETUP.md`](SETUP.md).

## Manual registration

Prefer to hand-write it? Create a config (see [`examples/kb.toml`](examples/kb.toml))
and register the server:

```toml
# ~/.evoclaw/mcp/kb.toml
id      = "kb"
name    = "Knowledge Base"
command = "evoclaw-mcp-kb"
args    = ["--config", "/Users/you/.evoclaw/kb.toml"]
```

For a single Obsidian vault, skip the config file entirely:

```toml
args = ["--vault", "/absolute/path/to/YourVault"]
```

## Tools

### `kb_search`
Unified BM25 search across all sources. Returns a JSON array of hits, each with
`source`, `id`, `title`, `score`, `tags`, `snippet`.

| arg | type | notes |
|-----|------|-------|
| `query` | string (required) | full-text query; Chinese is word-segmented |
| `limit` | int | default `max_results`, capped at 25 |
| `tags` | string[] | keep notes carrying **any** listed tag |
| `source` | string | restrict to one source (`obsidian`, `feishu`, ...) |
| `path_prefix` | string | keep notes whose id starts with this prefix |

### `kb_read`
Read a note's full content by the `source` + `id` from a `kb_search` hit.
Obsidian supports an optional `section` (heading slice); Obsidian reads are
confined to the vault.

## How indexing works

On first run (empty index) the server builds the index synchronously, then
serves. On later runs it serves the persisted index **immediately** and
refreshes in the **background** — so session startup never blocks on a large
Feishu crawl. Refresh is incremental per source by edit-time, and a source
that is temporarily unavailable is skipped (its slice of the index is left
intact, never wiped).

## Feishu prerequisites

1. Create a 自建应用 (self-built app); note App ID/Secret.
2. Enable scopes: `wiki:wiki:readonly`, `docx:document:readonly`, `drive:drive:readonly`.
3. Publish and get enterprise-admin approval.
4. Add the app as a member of each wiki space you want indexed.
5. Export the secret: `export FEISHU_APP_SECRET=...` (matching `app_secret_env`).

## Development

```bash
cargo test    # unit + MCP protocol e2e (Obsidian); Feishu is mock-tested
```

## License

MIT
