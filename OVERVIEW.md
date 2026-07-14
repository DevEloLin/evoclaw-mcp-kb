# EvoClaw 知识库 + 企业微信方案总览 · Solution Overview

一句话：**让 AI 用你的公司知识库回答问题**，并能在企业微信**内部群**里自动答员工。

> ⚠️ **重要平台限制**：企业微信官方 API **无法在「外部客户群」做可编程自动回复**（智能机器人只认企业成员、进不了客户群；会话存档是 Linux-only 审计 SDK）。所以通道定位为 **内部企业群员工助手**。知识库问答这一半已完整可用；企微 aibot 收发已实现但**待真实租户验证**。

## 四个组件怎么拼

```
┌─ EvoClaw ────────────────────────────────────────────────┐
│  agent runtime + 你配置的 LLM provider (需 API key)         │
│                                                            │
│  ├─ evoclaw-mcp-kb   知识库 MCP server                     │
│  │     └─ evoclaw-kb-core   BM25 引擎 (lib, 被依赖)         │
│  │     ├─ 源: Obsidian 本地 markdown                        │
│  │     └─ 源: 飞书 wiki                                     │
│  │     → agent 得到工具 mcp__kb__kb_search / kb_read        │
│  │                                                         │
│  └─ evoclaw-plugin-wecom   企业微信通道 (骨架)              │
│        → 收群消息 → 交给 EvoClaw 查 KB → 回复群              │
└────────────────────────────────────────────────────────────┘
```

## 安装顺序（重要）

**第 0 步不能跳**：知识库本身不会说话，必须先有一个配好 LLM 的 EvoClaw。

0. **装并配置 EvoClaw**（agent runtime）+ 一个 **LLM provider + API key**。没有这步，后面全是死的。
1. `evoclaw-kb-core` 是**库**，被 kb server 依赖，**无需单独安装**。
2. 装 **evoclaw-mcp-kb**，然后：
   ```bash
   cargo install --path evoclaw-mcp-kb
   evoclaw-mcp-kb setup     # 向导：填 Obsidian vault / 飞书凭证，自动写配置 + 注册
   evoclaw-mcp-kb doctor    # 自检每个源是否可达，给修复提示
   evoclaw mcp test kb      # 确认 EvoClaw 能拉起它
   ```
3. （可选，未完成）**evoclaw-plugin-wecom** —— 企业微信通道，见其 README（真实收发待做）。

## 今天能用什么 vs 还是骨架

| 能力 | 状态 |
|---|---|
| 知识库问答（Obsidian 源） | ✅ 立即可用 |
| 知识库问答（飞书源） | ✅ 代码就绪；需企业自建应用前置（见 SETUP.md） |
| 在 EvoClaw agent 里用 `mcp__kb__kb_search` 回答 | ✅ 可用 |
| 企业微信**内部群**员工助手 | 🟡 aibot 长连接收发已实现；待真实租户验证；可跑 `stdin→KB→stdout` 演示 |
| 企业微信**外部客户群**自动回复 | ❌ 官方 API 做不到（平台限制），非本方案范围 |

## 谁配、谁用

- **部署者**（公司 IT/运维）：照本文档装+配。飞书那步需要**企业管理员审批**——不是管理员的话得找 IT。
- **终端用户**（群里的客户）：只管发消息，**零配置**。

## 最快试一下（Obsidian，无需飞书）

```bash
cargo install --path evoclaw-mcp-kb
evoclaw-mcp-kb setup       # 填你的 vault 路径，其余回车
evoclaw-mcp-kb doctor
```

`kb_search` 返回长这样（agent 会拿到）：

```json
[
  {"source":"obsidian","id":"projects/k8s.md","title":"Kubernetes 部署",
   "score":3.13,"snippet":"用 kubectl apply 部署，滚动更新用 rollout","tags":["devops","k8s"]}
]
```

## 相关文档
- `evoclaw-mcp-kb/README.md` — 知识库 server 细节、工具、CLI
- `evoclaw-mcp-kb/SETUP.md` — 飞书接入图文步骤（含管理员审批）
- `evoclaw-plugin-wecom/README.md` — 企业微信通道现状与设计
- `evoclaw-kb-core` — BM25 引擎库

---

## English summary

**What it is:** make an AI answer from your company knowledge base, and auto-reply
to employees in WeCom (企业微信) **internal** groups.

**Platform limit:** WeCom's official APIs **cannot** run a programmable bot in
**external customer groups** — so the channel targets internal groups. The
knowledge-base half works today (Obsidian instantly; Feishu needs a self-built
app); the WeCom aibot ingest/egress is implemented but unverified without a live
tenant.

**Install order:** (0) install + configure **EvoClaw** with an LLM provider + API
key first — the KB is inert without it; (1) `evoclaw-kb-core` is a library, no
separate install; (2) `cargo install --path evoclaw-mcp-kb` → `evoclaw-mcp-kb
setup` → `doctor` → `evoclaw mcp test kb`; (3) optional, unfinished
`evoclaw-plugin-wecom`.

**Who does what:** the deployer (company IT) installs/configures (Feishu needs an
enterprise admin's approval); the end user (customer in the group) just chats,
zero setup.
