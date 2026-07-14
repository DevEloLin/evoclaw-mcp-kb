# evoclaw-mcp-kb

[English](README.md) · 中文

面向 [EvoClaw](https://github.com/DevEloLin/evoclaw) agent runtime 的**统一多源知识库 MCP server**。它把多个来源的公司知识汇入**同一个** BM25 索引，给 agent 一组工具 —— `kb_search` 和 `kb_read` —— 一次搜遍所有来源，内置**中文分词**（jieba）。

当前支持的来源：
- **Obsidian** —— 本地 markdown vault。
- **飞书 / Lark** —— 知识库（wiki）空间，经开放平台 API 拉取。

BM25 引擎在共享 crate [`evoclaw-kb-core`](https://github.com/DevEloLin/evoclaw-kb-core)。

> **第一次用？** 先读 [`OVERVIEW.md`](OVERVIEW.md)（中文总览）：四个组件怎么拼、安装顺序（**必须先有配好 LLM key 的 EvoClaw**）、今天能用什么 vs 还是骨架。

## 无需部署

这是 **stdio** MCP server。EvoClaw 按需把它作为子进程拉起，走标准输入输出通信 —— **没有端口、没有 HTTPS、没有常驻服务**。你装一个二进制 + 放一个配置文件即可。

## 快速上手（推荐）

让向导替你写好并注册配置，再自检：

```bash
evoclaw-mcp-kb setup     # 问几个问题；写好 kb.toml + ~/.evoclaw/mcp/kb.toml
evoclaw-mcp-kb doctor    # 逐源检查是否可达，对出错项给修复提示
evoclaw mcp test kb      # 确认 EvoClaw 能拉起它
```

之后 agent 就有了 `mcp__kb__kb_search` 和 `mcp__kb__kb_read`。飞书的管理员步骤见 [`SETUP.zh.md`](SETUP.zh.md)。

## 安装

**Linux（x86_64/arm64）、macOS（arm64/x86_64）、Windows（x86_64）** 的预编译二进制挂在每个 [GitHub Release](https://github.com/DevEloLin/evoclaw-mcp-kb/releases)：下载、解压，把 `evoclaw-mcp-kb`（或 `evoclaw-mcp-kb.exe`）放进 PATH。

或从源码构建（需 Rust 工具链）：

```bash
cd evoclaw-mcp-kb
cargo install --path .
```

## 手动注册

想手写也行。建一个配置（见 [`examples/kb.toml`](examples/kb.toml)）并注册：

```toml
# ~/.evoclaw/mcp/kb.toml
id      = "kb"
name    = "Knowledge Base"
command = "evoclaw-mcp-kb"
args    = ["--config", "/Users/you/.evoclaw/kb.toml"]
```

单个 Obsidian vault 可省掉配置文件：

```toml
args = ["--vault", "/绝对路径/你的Vault"]
```

## 工具

### `kb_search`
跨所有来源的 BM25 检索。返回 JSON 数组，每条含 `source`、`id`、`title`、`score`、`tags`、`snippet`。

| 参数 | 类型 | 说明 |
|-----|------|------|
| `query` | string（必填） | 全文查询；中文会分词 |
| `limit` | int | 默认取 `max_results`，上限 25 |
| `tags` | string[] | 只保留带**任一**标签的笔记 |
| `source` | string | 限定某个来源（`obsidian`/`feishu`…） |
| `path_prefix` | string | 只保留 id 以此前缀开头的笔记 |

### `kb_read`
按 `kb_search` 命中里的 `source` + `id` 读取笔记全文。Obsidian 支持可选 `section`（按标题取小节），且读取严格限定在 vault 内。

## 索引机制

启动即用上次持久化的索引开始服务，刷新（爬取）在**后台**跑，因此启动**不会**被大来源（如飞书大知识库爬取）卡住；冷索引时 `kb_search` 在首次刷新完成前返回空。刷新按来源、按 edit-time **增量**；某个来源暂时不可用会被**跳过**（它那部分索引保留，绝不被误删）。

## 飞书前置

1. 建**企业自建应用**，记 App ID/Secret。
2. 开权限 scope：`wiki:wiki:readonly`、`docx:document:readonly`、`drive:drive:readonly`。
3. 发布并获得**企业管理员审批**。
4. 把应用**加为每个知识库空间的成员**。
5. `export FEISHU_APP_SECRET=...`（与 `app_secret_env` 一致）。

详见 [`SETUP.zh.md`](SETUP.zh.md)。

## 开发

```bash
cargo test    # 单元 + MCP 协议 e2e（Obsidian）；飞书走 mock 测
```

## 许可

MIT
