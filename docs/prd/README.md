# Pare PRD 总索引（v2.0）

> **产品**：Pare（标识 `app.pare.desktop`）  
> **定位**：本地、离线、非破坏性的跨平台图片压缩与单次转码桌面应用  
> **目标平台**：macOS（Apple Silicon `aarch64-apple-darwin` + Intel `x86_64-apple-darwin`）、Windows（x64 `x86_64-pc-windows-msvc`）  
> **文档状态**：v2.0 重构基线（直接替代 2026-10-20 旧版三份说明）

---

## 一、阅读顺序与门闩

新成员或 AI 代理接手任何需求前，请按以下顺序阅读：

1. 根目录 [`AGENTS.md`](../../AGENTS.md) — 研发硬门闩与产品红线
2. 根目录 [`DESIGN.md`](../../DESIGN.md) — 视觉规范与深/浅双主题语义 token
3. 本文档及对应域 PRD（见下表）
4. [`core/02-ipc-contract.md`](./core/02-ipc-contract.md) — Tauri IPC 单一事实源契约

---

## 二、PRD 目录清单

| 文档 | 域 | 核心内容 |
| :--- | :--- | :--- |
| [`core/01-product-and-architecture.md`](./core/01-product-and-architecture.md) | `core` | 产品定位、v2.0 范围与明确不做项、Monorepo 目录、`apps/desktop` 前后端单向分层 |
| [`core/02-ipc-contract.md`](./core/02-ipc-contract.md) | `core` | 全部 Tauri 命令、事件载荷、`SettingsV2` schema、v1 设置迁移、结构化 `PareError` |
| [`core/03-i18n-copy-and-errors.md`](./core/03-i18n-copy-and-errors.md) | `core` | 简体中文 / 英文全量文案键、状态词、错误码映射、引擎人话说明 |
| [`core/04-screen-state-matrix.md`](./core/04-screen-state-matrix.md) | `core` | 主工作台、对比预览、设置、关于各界面 × 状态矩阵与键盘快捷键 |
| [`pipeline/01-optimization-and-transcode.md`](./pipeline/01-optimization-and-transcode.md) | `pipeline` | 五种输入（含 WebP）× 四种输出决策矩阵、三档预设 + 自定义质量滑块、基础缩放、路径与符号链接安全、超时与样图基准门闩 |
| [`pipeline/02-preview-and-batch-ux.md`](./pipeline/02-preview-and-batch-ux.md) | `pipeline` | 输出目录状态机、并发与取消令牌、失败重试、引擎预检、定位输出文件、进度条、原图/结果对比预览 |
| [`release/01-cross-platform-ci-and-packaging.md`](./release/01-cross-platform-ci-and-packaging.md) | `release` | `engines/manifest.json` 跨平台规范、本地/CI 双模式引擎收集与冒烟、GitHub Actions `ci.yml` 与 `release.yml` |

---

## 三、能力覆盖矩阵（v2.0）

| 输入格式 | 保持原格式 | 转 WebP | 转 JPEG | 转 PNG | 动画保留 | 透明保留 | 缩放支持 |
| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: |
| **JPEG** (`.jpg`/`.jpeg`) | 支持 | 支持 | 支持（同格式规则） | 支持（提示可能变大） | — | — | 等比不放大 |
| **PNG** (`.png`) | 支持 | 支持 | 支持（铺白底并警告） | 支持（同格式规则） | — | WebP/PNG 保留 | 等比不放大 |
| **GIF** 静图 (`.gif`) | 支持 | 支持 | 支持（铺白底并警告） | 支持 | — | WebP/PNG 保留 | 等比不放大 |
| **GIF** 动画 (`.gif`) | 支持 | 支持（`gif2webp`） | 默认拒绝；开「只用第一帧」可转 | 默认拒绝；开「只用第一帧」可转 | 原格式 / WebP | 原格式 / WebP | `gifsicle` 或首帧缩放 |
| **SVG** (`.svg`) | 支持（清理） | 支持（`resvg`） | 支持（铺白底并警告） | 支持（`resvg`） | — | WebP/PNG/原格式 | 矢量按目标尺寸直渲 |
| **WebP** 静图 (`.webp`) | 支持 | 支持（同格式规则） | 支持（铺白底并警告） | 支持 | — | WebP/PNG/原格式 | 等比不放大 |
| **WebP** 动画 (`.webp`) | 仅原样复制并提示暂不支持重压 | 仅原样复制并提示 | 默认拒绝；开「只用第一帧」取首帧 | 默认拒绝；开「只用第一帧」取首帧 | 保留原动画 | 保留原透明 | 动画 WebP 不缩放并提示 |
| **ZIP** (`.zip`) | 自动解包其中的支持图片并保持相对路径（含数量/体积/Zip Slip 防护） | 同左 | 同左 | 同左 | 同左 | 同左 | 同左 |
| **其他扩展名** | 留在列表并标「不支持」 | 同左 | 同左 | 同左 | — | — | — |

---

## 四、全局基础业务规则

1. **非破坏与零上传**：原图绝不修改；所有处理在本机离线完成，不设账号、统计或自动更新。
2. **文件大小与百分比格式**：
   - 使用十进制或二进制统一规则：**1024 进制**（`B` / `KB` / `MB` / `GB`），`≥ 10 KB` 保留 1 位小数，`0–1023 B` 取整数。
   - 变化百分比：`(output - input) / input * 100`，变小为负（如 `-64%`），变大为正（如 `+18%`），相等为 `0%`，空值为 `—`。
   - 所有数字列、百分比、尺寸、进度计数统一使用 `tabular-nums`。
3. **汇总口径**：
   - 顶部/底部汇总明确区分「已省下（仅统计结果严格更小的完成项）」与「变大项数量（不从省下中扣除，也不误导用户）」。
4. **语言与术语**：
   - 支持 `system`（跟随系统）、`zh-CN`（简体中文）、`en`（English），严禁繁体中文。
   - 质量三档统一称呼：
     - `photo`：照片 / Photo
     - `ui`：截图 / UI & Text
     - `lossless`：同格式时「画质不变 / Lossless」，换格式时「只换格式 / Max Quality」（JPEG Q100 明确提示「最高质量，非像素级无损」）
5. **命名与覆盖**：
   - 仅修改目标格式对应的扩展名（JPEG 统一 `.jpg`，WebP `.webp`，PNG `.png`），保留主文件名原样大小写。
   - 重名自动递增 `-2`、`-3`……绝不覆盖。
   - 忽略隐藏文件（`.` 开头）、`.DS_Store`、`Thumbs.db`、`__MACOSX`。

---

## 五、相对旧版文档的核心优化记录

| 旧版痛点 / 冲突 | v2.0 修正方案 |
| :--- | :--- |
| 旧文档写「无损禁 JPEG」，代码已放开 Q100 | 统一放开并正名为「只换格式 / Max Quality」，界面明确提示 JPEG Q100 非数学无损 |
| 旧文档无预览、无主题/语言开关、无 ZIP 导入导出、无单张运行 | 全部正式纳入 PRD，并进一步升级为**原图/结果对比预览** |
| 不支持 WebP 输入、不能自定义质量、不能等比缩放 | 按用户确认范围纳入 v2.0（默认关闭缩放、默认三档预设，保持零心智负担） |
| 取消共享 `AtomicBool` 竞态、`cjpeg` 阻塞无法中断、开始按钮双触发 | 每轮批次独立 `CancellationToken`、全部子进程支持中断、`start` 仅监听 `click` 并加幂等锁 |
| 默认输出已预填导致 `outputHint` 永不触发 | 建立显式 `outputMode: "default" \| "autoSibling" \| "manual"` 状态机 |
| 仅 `zopflipng` 有超时；未实现符号链接防越界；ZIP 临时目录不清理 | 统一每步超时与 2KB stderr 截断；严格校验符号链接真实路径；session 级 RAII 清理 ZIP 解压目录 |
| 后端硬编码中文错误文案 + 前端字符串猜测翻译 | 引入结构化 `PareError { code, engine, detail, retryable }` + 全量中英映射表 |
| `stage-engines.py` 只认本机 ImageOptim，无法 CI 打多端包 | 建立 `engines/manifest.json` v2 + `--source ci` + GitHub Actions macOS/Windows 矩阵打包 |
| `svgcleaner` 上游已归档未维护 | 保留兼容并在路线图记录 `oxvg` 评估（必须先过样图基准门闩） |
