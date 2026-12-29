# Pare 代理说明与研发硬性约束（AGENTS.md）

本文件固化 **Pare**（本地跨平台图片压缩与单次转码桌面应用，标识 `app.pare.desktop`）的研发契约、分层实现、测试与发布全流程。**任何新增功能、引擎调整、UI 迭代或打包改动，都必须按以下顺序推进，严禁跳过门闩直接写代码。**

---

## 零、知识库联动协议（可选本地增强）

本仓是 **Pare** 的研发仓，接口契约与代码实现以本仓为准（见 [`.kb.json`](.kb.json) 与 [`docs/contracts/`](docs/contracts/)）。产品 PRD、视觉规范 `DESIGN.md` 与 Stitch 原型快照由维护者知识库（项目 ID：`pare`）统一管理。

- **定位方式**：按 `KB_ROOT` 环境变量 → `~/.config/lzt-kb/config.json` → 同级目录 `../lzt-knowledge` 顺序查找；命中后，涉及产品规则、新页面、交互或视觉改动时，先运行 `kb context pare` 或读取对应 `projects/pare/` 目录。
- **标准流程真源**：跨项目六阶段闭环、Stitch 双向同步铁律与 L0–L3 精细测试标准统一见本地知识库 `ai/sop-dev-and-testing-gates.md`；本文件仅固化 **Pare** 本仓具体命令、分层与产品红线。
- **降级规则**：若当前环境未配置本地知识库，仅依据本仓 [`docs/contracts/`](docs/contracts/)、现有 `apps/desktop/src/styles/tokens.css`、组件与公开文档链接（如有）继续研发，并在交付说明中注明「未读取私有知识库，涉及 PRD/视觉变动请人工核对」。
- **回写闭环**：当已合入的改动变更了需求状态、交互口径或 Stitch 页面且本地存在知识库时，同步更新知识库 `projects/pare/` 中对应文档的 `status` / `updated` 字段（不再在本仓重建 `.stitch/`）。

---

## 一、标准研发流程（不可跳步）

1. **PRD 与设计对齐（知识库 `projects/pare/` + Stitch 双向同步）**
   - 先核对知识库中的 `prd/`、`design/DESIGN.md` 与 `stitch/`（未配置本地知识库时按降级规则先查本仓契约与 `tokens.css`）；**修改 Stitch 前必须先读取最新 `DESIGN.md` 与 `04-screen-state-matrix.md`，避免纯视觉改版与已落地功能脱节**。
   - **压缩引擎 / 编码参数改动强制走基准门闩**：必须用真实夹具样图集合（照片 JPEG、透明 PNG、带字截图 PNG、动画 GIF、静态/动画 WebP、无尺寸 SVG、已最优小 PNG）验证体积变化、像素尺寸、解码正确性与耗时；无收益或破坏画质的改动直接标注「已废弃 / 不开发」。
   - **格式流水线独立成模约束**：每个编码/优化引擎适配必须独立成模块，仅共享纯领域结构、参数校验与可中断进程执行器；严禁跨格式拼装胶水代码（例如先有损压缩再转码）。
2. **契约先行（[`docs/contracts/02-ipc-contract.md`](docs/contracts/02-ipc-contract.md)）**
   - 所有新增/修改 Tauri 命令、事件载荷、设置 schema、结构化错误码 `PareError`，必须同步更新：
     - [`docs/contracts/02-ipc-contract.md`](docs/contracts/02-ipc-contract.md)
     - [`docs/contracts/03-i18n-copy-and-errors.md`](docs/contracts/03-i18n-copy-and-errors.md)
     - `apps/desktop/src-tauri/permissions/app.toml` 与 `packages/contracts/` 共享类型定义
     - （如本地存在知识库且涉及状态流转）同步更新 `projects/pare/prd/core/04-screen-state-matrix.md`
3. **Plan → 分层实现**
   - 较大改动先在 `docs/superpowers/plans/` 写实施计划，评审通过后再按任务分步推进。
   - **Rust 后端（`apps/desktop/src-tauri/src/`）**：严格单向依赖 `commands/ → services/ → domain/ ← infra/`（`domain/` 零 I/O，纯规则与状态机），补齐单元测试与真实引擎集成测试。
   - **Vue 前端（`apps/desktop/src/`）**：`features/ → components/ → composables/ → stores/ → lib/ → i18n/ + styles/`，复用 `tokens.css` 语义变量，`messages/zh-CN.json` 与 `messages/en.json` 同步更新（严禁繁体中文）。
4. **真实引擎联调 + 回归验收**
   - 涉及外部 CLI 引擎、文件 I/O、IPC 载荷或跨平台路径的改动，**必须跑真实引擎夹具测试**，禁止仅靠 mock 或静默跳过断言通过。
   - 提交前必须执行 `bash scripts/check.sh`（涵盖 IPC 命令、`ErrorCode`、双语占位符与繁体字扫描、`cargo test`、`cargo clippy`、`vue-tsc --noEmit`、`eslint`、`vitest`、`vite build`）。
   - 改动 UI 布局、主题、弹窗或交互态后，必须运行 `pnpm ui-smoke`（Playwright 驱动本机 Chrome 校验 `W1 / W1b / W3 / W3b / W4 / W5` × 深浅色 × `1080×720` / `860×580` 无溢出、无裁切、无控制台报错及真实 10 引擎清单），并目视核对截图。
   - 改了窗口可见行为，必须在桌面窗口里实际点一遍（macOS 为 WKWebView，不是 Chromium；Windows 为 WebView2）。

---

## 二、产品红线（绝对禁止）

- **不改原图**：结果只写到输出文件夹，原图一个字节都不修改。
- **不联网上传**：无账号、无云同步、无统计埋点、无自动更新；运行期不下载引擎。
- **不二次有损**：换格式（或启用尺寸缩放）必须从原图只编码一次，禁止先跑 `jpegoptim` / `pngquant` / `gifsicle --lossy` 再转码。
- **同格式不放大**：无缩放时，同格式仅在结果严格更小时替换，否则复制原图并标「未变小」。
- **不覆盖已有输出**：重名使用 `-2`、`-3` 递增；不跟随输出路径里的符号链接写到输出根目录之外。
- **取消不留半截文件**：先写 `.paretmp` 再原子重命名；取消必须立即中断子进程（含 stdout 捕获类引擎如 `cjpeg`）并清理临时目录。
- **不改外部工具**：不要修改、移动或重装 `/Applications/ImageOptim.app`，不要重装 rustup，不要改动仓库之外的无关个人目录。
- **不硬编码中文错误文案进 IPC**：后端一律返回结构化 `PareError { code, engine, detail, retryable }`，前端按 `i18n` 错误码表映射。

---

## 三、目录与层级结构

```text
Pare/
├── apps/
│   └── desktop/                  # Tauri 2 + Vue 3.5 + Rust 桌面端
│       ├── src/                  # features / components / composables / stores / lib / i18n / styles
│       ├── src-tauri/            # commands / services / domain / infra + permissions + icons
│       ├── index.html
│       ├── package.json
│       └── vite.config.ts
├── packages/
│   └── contracts/                # IPC 命令名、DTO、错误码枚举与设置 schema 共享定义
├── engines/
│   └── manifest.json             # 跨平台引擎版本、来源、SHA-256、平台目标映射
├── scripts/
│   ├── stage-engines.py          # 本地 auto / CI 确定性引擎收集与冒烟验证
│   ├── make-dmg.sh               # macOS DMG 生成脚本（CI / 本地兜底）
│   ├── bench.py                  # 真实样图基准测试脚本
│   └── check.sh                  # 一键全量质量门闩
├── .github/
│   └── workflows/
│       ├── ci.yml                # PR / push 质量门闩与真实引擎冒烟
│       └── release.yml           # macOS (arm64 + x64) & Windows (x64) 打包发布
├── docs/
│   ├── contracts/                # IPC 契约与错误码/文案对照表（随代码同提交演进）
│   └── superpowers/plans/        # 研发实施计划
├── .kb.json                      # 知识库联动元信息（不含敏感或本机绝对路径）
├── AGENTS.md
└── README.md
```

---

## 四、跨平台与 WKWebView / WebView2 纪律

- 传给 `invoke` 的数据必须经过 `lib/api.ts` 的 `plain()` 去响应式代理，避免 WKWebView 报 `The object can not be cloned.`。
- 自定义分段按钮、开关与滑杆统一 `-webkit-appearance: none; appearance: none;`，所有 `<button>` 显式声明 `type="button"`。
- 窗口保留 `acceptFirstMouse: true`（macOS 从访达拖入后首次点击即可命中「开始」）。
- 主题采用 `data-theme="light" | "dark"`，未设置时跟随 `prefers-color-scheme`；深浅色都必须满足 `tokens.css` 与设计规范的对比度要求。
- 路径拼接、扩展名大小写与可执行文件后缀（`.exe`）必须兼容 macOS 与 Windows，禁止写死 `/` 分隔符或 Unix 专属系统调用（Unix 专属代码使用 `#[cfg(unix)]`，Windows 使用 `#[cfg(windows)]`）。
- 进程优先级：Unix 用 `setpriority`（nice +10），Windows 用 `BELOW_NORMAL_PRIORITY_CLASS`。

---

## 五、常用命令

```bash
# 本地开发
export PATH="$HOME/.cargo/bin:$PATH"
pnpm --filter @pare/desktop tauri dev

# 一键质量门闩
bash scripts/check.sh

# Playwright UI 视觉与布局回归（先 build）
pnpm --filter @pare/desktop build && pnpm ui-smoke

# 本地引擎收集与样图基准
python3 scripts/stage-engines.py --source auto
python3 scripts/bench.py

# 仅打前端类型与生产包
pnpm --filter @pare/desktop build
```

> 说明：`src-tauri/resources/engines/` 体积大，已被 `.gitignore` 忽略。不要在未要求时提交 git。
