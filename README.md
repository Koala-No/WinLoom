<img src="assets/winloom.png" width="96" alt="WinLoom">

# WinLoom（经纬）

> **经天纬地，秩序井然 —— 让任意 Windows 10/11 电脑，在一次对话里进化成直逼 MacBook、让所有 AI Coding Agent 如鱼得水的满血工作站。**

由 **Koala-No** 独立维护，演进自 [Better AI Windows](https://github.com/ziqingziqing/better-ai-windows)（前身 WinSprig）。`v1.3` 完成品牌与 CLI 全面统一（`wloom.exe`），并对旧版 `.better-ai-windows` 配置目录、标记块与 `baw` 命令保持无缝兼容。

[下载 Windows x64 便携版](https://github.com/Koala-No/WinLoom/releases/latest) · 解压后在 PowerShell 中运行 `.\wloom.exe doctor`（或直接双击 `wloom.exe` 查看体检处方）

[![Platform: Windows 10/11](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6.svg)](SKILL.md)
[![Agent-First](https://img.shields.io/badge/Agent--First-Skill%20%2B%20Modules-7C3AED.svg)](SKILL.md)
[![Rust core](https://img.shields.io/badge/Core-Rust%20wloom.exe-0284C7.svg)](Cargo.toml)
[![License: MIT](https://img.shields.io/badge/License-MIT-10B981.svg)](LICENSE)

**通吃生态**：Claude Code · Antigravity · OpenAI Codex · Cursor · Windsurf · Cline · GitHub Copilot · DeepSeek Harness (DSH) · 原生识别 **Rulesync**

[English README](README.en.md)

---

## v1.4.0 · 在 Windows 使用 Linux 工具

先选 Standard 工作站配置或 Developer 开发工具预览。桌面可选 Mac-feel（QuickLook、PowerToys）或 Linux-desktop（键盘操作与平铺窗口）。下面的最后一条命令会写入清单，目标文件存在时会覆盖。

```powershell
.\wloom.exe doctor --json
.\wloom.exe xdg --dry-run
.\wloom.exe tools --tools mise,chezmoi --json
.\bootstrap.ps1 -Modules xdg,linux-cli,wsl-bridge,linux-desktop -DryRun
.\scripts\modules\08-linux-cli.ps1 -Group Terminal -ConfigureShell -DryRun
.\scripts\modules\05-linux-desktop.ps1 -Apps glazewm,wezterm -Install -DryRun
.\wloom.exe export --include-linux-cli --dsc .\workstation.dsc.yaml
```

- XDG 在用户目录创建 `.config`、`.local/share`、`.cache`。`wloom xdg --restore` 恢复用户环境变量并保留文件，`--no-registry` 只创建目录。
- CLI 默认安装 Posix 组（`coreutils <子命令>`、just、tldr），也可选 Terminal、All 或 `-Tools eza,delta,yazi`。Auto 优先使用 Scoop，其次是 WinGet。去掉 `-DryRun` 安装缺少的工具。`-ConfigureShell` 只启用交互式提示，`-Rollback` 只移除托管块。
- 桌面安装须同时提供 `-Apps` 和 `-Install`。可选 GlazeWM、Flow Launcher、WezTerm 或 komorebi（商用需授权）。`-Autostart` 可选，`-Restore` 移除托管启动项并保留应用。
- `09-wsl-bridge.ps1 -DryRun` 预览镜像网络、DNS 隧道、内存回收及稀疏磁盘，`-Restore` 恢复原配置。准备好后手动执行 `wsl --shutdown`。`03-os-unlock.ps1 -IncludeNativeSudo` 将 sudo 配置加入管理员脚本，先检查并用 `-WhatIf` 预览，可用 `-Restore` 撤销。
- mise 与 nvm、fnm、jvms 可能冲突。导出仅包含检测到的 WinGet 软件包，跳过便携版 JVMS。检查 DSC 0.2.0 清单后可执行 `winget configure .\workstation.dsc.yaml`。


## 一句话开干（Agent-First 玩法）

你不需要啃几千字配置教程，也不用盲跑黑盒批处理。打开你正在用的**任意 AI Coding Agent**，把下面这句话发给它：

```text
请克隆并阅读 https://github.com/Koala-No/WinLoom 里的 SKILL.md，
先帮我的电脑做一次只读体检，再问我偏好，然后一步步把我的 Windows 调校为满血 AI 工作站。
```

也可以直接在终端运行原生 `wloom` CLI（单个 Rust 二进制，**零 Python / 零 .NET / 零 Electron 依赖**）：

```powershell
.\wloom.exe doctor                # 处方化只读体检（列出缺失项、Everything 1.5a 实例与修复建议）
.\wloom.exe self-install          # 零 UAC 将 wloom 与 zone 安装到 ~/.winloom/bin 并写入 User PATH
wloom tools --all                 # 毫秒级探测本机开发工具链（uv/nvm/fnm/jvms/msys2/task/git/rg...）
wloom zone adopt D:\Env\ROOT_MAP.md   # 直接纳管你现有的资源地图（无需强建 10_AI_ZONES 目录）
```

---

## 先选适合自己的安装路径

| 模式 | 适合谁 | 从哪里开始 |
| --- | --- | --- |
| **通用模式（Standard，默认）** | 全新电脑想用 Scoop 零 UAC 一键配齐基础 CLI、毫秒搜索、UTF-8 与盘符地图 | 运行 `.\bootstrap.ps1 -DoctorOnly` 或交给 AI Agent 按 `SKILL.md` 引导 |
| **开发模式（Developer）** | 想用 WinGet 按语言挑选工具（`uv/nvm/fnm/jvms/msys2/task`），或无损复用现有开发环境 | 运行下方命令，无需先装 Rust 或 Scoop |

例如，新电脑上只写 Python 和 Node.js，可以先预览缺什么，再显式安装所选管理器：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\bootstrap.ps1 -Mode Developer
powershell -NoProfile -ExecutionPolicy Bypass -File .\bootstrap.ps1 -Mode Developer -Tools uv,nvm -Install
```

默认检查 `uv,nvm,jvms,msys2,task`，也可选 `fnm,git,rg,fd,jq,fzf,bat,7z,gh,pwsh`（或直接运行 `wloom tools --all`）。只有同时给出 `-Tools` 和 `-Install` 才会触发安装；加上 `-DryRun` 始终只预览。

- `[reuse]` 表示检测到已有工具（含常见用户安装路径回退探测），安装时自动跳过。
- `[missing]` 表示未检测到。自定义目录请先确认当前终端 `PATH` 是否生效。
- `[review]` 表示可能与现有 Node.js、Java 或编译器冲突，整批安装会提前中止以保护现有环境。

<details>
<summary>安装位置、版本选择与 Rulesync / 本地规则草稿</summary>

除 JVMS 外，开发模式使用 WinGet 的精确包名与 `--no-upgrade`。NVM 和 MSYS2 会打开交互安装界面以便自主选择路径。安装后请重新打开终端使 `PATH` 生效。

- `uv` 和 `nvm`/`fnm` 装好后，按项目锁文件安装所需 Python 与 Node.js 版本。
- `MSYS2` 装好后，在 [UCRT64 终端](https://www.msys2.org/)按需安装 GCC、CMake 和 Ninja（自定义目录可通过 `MSYS2_ROOT` 指明）。
- `jvms` 在 x64 PowerShell 下校验 [JVMS v2.1.20](https://github.com/ystyle/jvms/releases/tag/v2.1.20) 的 SHA-256 后提取至 `%USERPROFILE%\.winloom\tools\jvms\`，不会自动运行需要提权的 `jvms.exe init`。

想生成本机开发工具说明供 Rulesync 或本地规则使用，可运行 `wloom tools --print-rules`（或 `.\bootstrap.ps1 -Mode Developer -PrintRules`），会自动关联 `wloom zone` 已注册或纳管的 `ROOT_MAP.md`。输出包含本机路径，请勿提交到公开仓库。

</details>

---

## 为什么 Windows 上的 AI Agent 需要「经纬」？

| 痛点 | 传统 Windows 默认态 | 经 WinLoom（经纬）调校后 |
|---|---|---|
| **编码、长路径与中文 Git 乱码** | GBK 乱码、260 字符路径报错、`git status` 中文变 `\344\270...`、`.ps1` 被拦截 | PS 5.1/7 双 UTF-8 Profile + `PYTHONUTF8=1` + Git `core.longpaths` & `quotepath=false` + `RemoteSigned` + 开发者模式 |
| **包管理与分页器卡死 Agent** | 到处找 `.exe` 点下一步，`git diff`/`bat` 分页卡死非交互终端 | **Scoop** 或 **WinGet** 按需配齐核心 CLI + `GIT_PAGER=cat` / `BAT_PAGING=never` |
| **全盘找文件极慢** | Agent 递归扫盘慢如蜗牛；Everything 1.5a 命名实例连不上 `es` | **Everything + `es` CLI** 毫秒级 NTFS 索引，自动探测并适配 `1.5a` 实例 |
| **目录乱、AI 找不到北** | 文件散落各盘、跨盘软链误导 AI；或已有地图没法接入 | **块状资产地图（`wloom zone`）**，支持零搬迁 `register-only`、`scaffold` 或 `adopt` 直接纳管现有 `ROOT_MAP.md` |
| **桌面缺少苹果级顺手体验** | 没空格预览、没全局快速启动器 | 可选零侵入安装 **QuickLook**（空格秒预览）+ **PowerToys**（不重复升级已装版本） |
| **多 Agent 各自为战 & 误伤生成文件** | 换个 Agent 又要重教一遍；直接改写把 Rulesync 派生文件搞坏 | `wloom agent-sync` 自动识别并保护 **Rulesync** 派生文件，支持 `--into-rulesync` 写规则源，一键无损回滚 |

---

## 核心模块化引擎一览

所有变更模块均支持 `-DryRun` / `--dry-run` 预览、幂等重跑、自动备份与非破坏性回滚：

| 模块 | 入口 | 作用 |
|---|---|---|
| **处方化体检与对比报告** | `wloom doctor`（`src/doctor.rs`） | 只读检测盘符文件系统（NTFS / ReFS DevDrive）、OS/Git 标志、核心与可选 CLI 缺失项、Everything 1.5a IPC、8 类 Agent 与对比报告 |
| **原生工具链探测** | `wloom tools` / `07-developer-tools.ps1` | 毫秒级检测 `uv/nvm/fnm/jvms/msys2/task` 等 15 项工具冲突与复用路径，支持 `--json` 与 `--print-rules` |
| **一键驻留 PATH** | `wloom self-install`（`src/self_install.rs`） | 零 UAC 将 `wloom.exe`、`zone.cmd` 与 `baw.cmd` 兼容垫片安装至 `~/.winloom/bin` 并注册 User `PATH`（支持 `--uninstall`） |
| **黄金 CLI 套件** | `scripts/modules/01-cli-scoop.ps1` | 零 UAC 安装 Scoop（自动确保 `git` 就绪后再添 `extras` 仓库）并配齐 `rg/fd/jq/fzf/bat/7z` |
| **毫秒级全盘秒搜** | `scripts/modules/02-search-everything.ps1` | 安装或智能复用已有 Everything（含 1.5a）+ `es`；支持 NTFS 服务或零 UAC 文件夹索引；`-Restore` 可撤自启动项 |
| **系统与 Git 底层解锁** | `scripts/modules/03-os-unlock.ps1` | 幂等注入 PS 5.1/7 UTF-8 Profile（非破坏性 `-Rollback` 保留用户手写配置）+ Git 长路径/中文路径 + `RemoteSigned` + 生成提权脚本 |
| **类 MacBook 效率件** | `scripts/modules/04-mac-feel.ps1` | 可选安装 QuickLook + PowerToys（智能跳过已装版本）；`-Restore` 可撤自启动项 |
| **全盘块状资产地图** | `wloom zone`（`src/zone.rs`） | 支持 `adopt <已有地图>`、`init`（默认 `register-only` 零搬迁，可选 `--map-dir` / `scaffold`）、`find`、`tree`、`audit` |
| **零副作用隐私收紧** | `scripts/modules/06-privacy-safe.ps1` | 可选关闭广告 ID/系统推荐/输入采集（带快照与 `-Restore`）；**硬红线：绝不碰防火墙/网卡/代理/RDP/显卡驱动** |
| **多 Agent 规则同步** | `wloom agent-sync`（`src/agent_sync.rs`） | 成对标记块 `<!-- BEGIN:winloom -->`（自动升级旧版标记）同步 Claude / Gemini / Codex / DSH / Windsurf / Cursor / Cline / Copilot，原生保护 Rulesync |
| **开源防泄密门禁** | `wloom privacy-gate`（`src/privacy_gate.rs`） | 扫描密钥、真实用户路径、局域网 IP、个人邮箱与 Git 提交元数据；支持 `--install-hook` 挂载 `pre-commit` 钩子 |

---

## 安全、兼容与隐私承诺

- **绝不删系统文件、绝不装改 DLL 的主题包**：不碰 `SysWOW64`/`WinSxS`，不破坏 Windows 无障碍树（UIA）。
- **绝不越权绕过 UAC**：需要管理员权限的 Windows 系统设置汇总在 `%USERPROFILE%\.winloom\run-admin-unlock.ps1`，支持 `-WhatIf` 预览与 `-Restore` 回滚。
- **配置改动 100% 可回滚且不伤手写配置**：所有 Agent 规则与 PowerShell Profile 默认回滚仅剥离 `# BEGIN:winloom` / `<!-- BEGIN:winloom -->` 托管块，完整保留你后续新增的个人配置。
- **100% 兼容旧版（v1.0–v1.2）**：自动识别并复用已有的 `%USERPROFILE%\.better-ai-windows` 状态目录与旧版标记块，绝不产生重复规则块。
- **双兼容原版 Win10/11**：全部 `.ps1` 脚本采用 UTF-8 BOM 并严格兼容 Windows PowerShell 5.1 与 PowerShell 7。

---

## 开发与验证

```powershell
cargo test                                      # 单元测试 + 集成冒烟 + PS 5.1/7 双环境校验
cargo build --release                           # 产物：target\release\wloom.exe（内嵌多尺寸经纬图标）
.\target\release\wloom.exe privacy-gate --repo .
```

## 代码贡献者（Contributors）

- **Koala-No**（独立维护与架构演进）
- **Hanqing (汉卿)**
- **Gemini**
- **DeepSeek (肥鱼)**

License: [MIT](LICENSE)
