# 安装配置指南

[English](SETUP.md) · 中文

最快路径：跑向导，再跑体检。

```bash
evoclaw-mcp-kb setup     # 回答几个问题；写好 kb.toml + 注册到 EvoClaw
evoclaw-mcp-kb doctor    # 逐源检查可达性，告诉你哪里要修
evoclaw mcp test kb      # 确认 EvoClaw 能拉起它
```

`setup` **不会**问你飞书密钥 —— 它只存环境变量**名**。启动前你自己导出密钥：

```bash
export FEISHU_APP_SECRET=<你的 app secret>
```

---

## Obsidian 来源

除了 vault 路径没别的要配。向导会问，或直接用快捷方式（免配置文件）：

```bash
evoclaw-mcp-kb --vault /绝对路径/你的Vault
```

## 飞书 / Lark 来源（这步需要管理员）

让一个能读知识库的自建应用跑起来，是企业开发者的活。预留 15–30 分钟，注意**第 3 步需要企业管理员** —— 如果你不是管理员，这里就要拉上 IT。

### 1. 创建企业自建应用
- 进飞书开放平台开发者后台（open.feishu.cn；Lark 用 open.larksuite.com）。
- 创建企业自建应用，起个名。记下 **App ID**（`cli_...`）和 **App Secret**。

### 2. 开权限 scope
在应用的「权限管理」里加：
- `wiki:wiki:readonly`
- `docx:document:readonly`
- `drive:drive:readonly`

### 3. 发布并获批
- 「版本管理与发布」→ 创建版本 → 提交发布。
- 需**企业管理员审批**。未过审前 API 一律返回权限错误。

### 4. 把应用加进每个知识库空间（容易漏）
读文档要求应用是**空间成员**，光有 scope 不够。
- 打开知识库（Wiki）空间 →「成员管理」（空间设置）。
- 把应用加进去。（常用技巧：把应用的机器人拉进一个群，再把该群加为空间成员。）
- `spaces` 里列的每个空间都要做。

### 5. 找到 space id
- 浏览器打开知识库空间，URL 里那串长数字就是 space id。填进 `spaces = ["..."]`。

### 6. 导出密钥并验证
```bash
export FEISHU_APP_SECRET=<你的 app secret>
evoclaw-mcp-kb doctor
```
`doctor` 会精确告诉你还差哪步（认证失败 → App ID/Secret；某空间读不到 → 没加成成员，或 id 错）。

---

## 配置文件长什么样

`setup` 会替你生成；也可手写（见 [`examples/kb.toml`](examples/kb.toml)）：

```toml
max_results = 8

[[source]]
kind  = "obsidian"
vault = "/绝对路径/你的Vault"

[[source]]
kind           = "feishu"
app_id         = "cli_xxxxxxxx"
app_secret_env = "FEISHU_APP_SECRET"
spaces         = ["7xxxxxxxxxxxx"]
# base_url = "https://open.larksuite.com"   # 仅 Lark 国际版
```
