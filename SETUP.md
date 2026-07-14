# Setup guide

English · [中文](SETUP.zh.md)

The fastest path: run the wizard, then the doctor.

```bash
evoclaw-mcp-kb setup     # answer a few questions; it writes kb.toml + registers with EvoClaw
evoclaw-mcp-kb doctor    # checks every source is reachable, tells you what to fix
evoclaw mcp test kb      # confirm EvoClaw can spawn it
```

`setup` never asks for your Feishu secret — it stores the *name* of an
environment variable. Export the secret yourself before running the server:

```bash
export FEISHU_APP_SECRET=<your app secret>
```

---

## Obsidian source

Nothing to configure beyond the vault path. The wizard asks for it, or use the
shortcut without a config file:

```bash
evoclaw-mcp-kb --vault /absolute/path/to/YourVault
```

## Feishu / Lark source (the part that needs an admin)

Getting a self-built app that can read your wiki is enterprise-developer work.
Budget 15-30 minutes, and note that step 4 needs an **enterprise admin** — if
that is not you, this is the point to loop in IT.

### 1. Create a self-built app
- Go to the Feishu Open Platform developer console
  (open.feishu.cn → 开发者后台, or open.larksuite.com for Lark).
- 创建企业自建应用. Give it a name. Copy the **App ID** (`cli_...`) and
  **App Secret**.

### 2. Grant permission scopes
In the app's 权限管理 (permissions), add:
- `wiki:wiki:readonly`
- `docx:document:readonly`
- `drive:drive:readonly`

### 3. Publish and get it approved
- 版本管理与发布 → create a version → submit for release.
- An **enterprise admin** must approve it. Until approved, the API returns
  permission errors.

### 4. Add the app to each wiki space (easy to forget)
Reading docs requires the app to be a **member of the space**, not just to
hold the scopes.
- Open the 知识库(Wiki) space → 成员管理 (space settings).
- Add the app. (The common trick: put the app's bot into a group, then add
  that group as a space member.)
- Do this for every space you list in `spaces`.

### 5. Find your space id
- Open the wiki space in a browser. The URL contains the space id
  (a long number). Put it in `spaces = ["..."]`.

### 6. Export the secret and verify
```bash
export FEISHU_APP_SECRET=<your app secret>
evoclaw-mcp-kb doctor
```
`doctor` will tell you exactly which of the above is still missing (auth
failing → App ID/Secret; a space unreadable → not a member, or wrong id).

---

## What the config looks like

`setup` generates this for you; you can also hand-write it (see
[`examples/kb.toml`](examples/kb.toml)):

```toml
max_results = 8

[[source]]
kind  = "obsidian"
vault = "/absolute/path/to/YourVault"

[[source]]
kind           = "feishu"
app_id         = "cli_xxxxxxxx"
app_secret_env = "FEISHU_APP_SECRET"
spaces         = ["7xxxxxxxxxxxx"]
# base_url = "https://open.larksuite.com"   # Lark international only
```
