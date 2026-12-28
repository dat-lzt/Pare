# Pare

在本地把一批图片压小，或一次编码成 WebP、JPEG、PNG。原图不改，结果写到新文件夹；全程离线运行，无账号、无上传、无统计埋点。

应用标识：`app.pare.desktop` · 当前版本：`0.2.0`

## 核心能力

- **输入格式**：JPEG、PNG、GIF（静态 / 动画；静态 GIF 转 WebP 会先解码再编码）、SVG、WebP（静态 / 动画探测）、ZIP 压缩包（含数量 / 体积 / Zip Slip 防护）。
- **输出格式**：保持原格式、WebP、JPEG、PNG。
- **智能 / 自定义双模式**（默认「智能」，底层配置字段保留 `controlMode: "pro"`）：
  - **智能模式**：只需选输出目标（更小 WebP / 原格式 / 兼容 JPEG）和压缩强度（更小 / 均衡 / 高画质），纯本地自动识别照片、透明图、截图与动画并匹配参数。
  - **自定义模式**：提供「照片 / 截图 / 画质不变（只换格式）」三档预设、自定义质量滑块（`1–100`）、仅原格式可见的「允许有损」开关，以及按格式分组的引擎开关。
- **设置与关于**：支持外观（跟随系统 / 深色 / 浅色）、语言（跟随系统 / 简体中文 / English）、并发数（`1–8`）、单引擎超时（`10–300s`）、动画 GIF「只用第一帧」、引擎开关（与自定义模式同步）、仅记录路径/状态/耗时/错误码的调试日志、恢复默认设置，以及动态版本号与 10 个引擎的实时健康状态表。
- **等比缩放与镜像翻转**：
  - 缩放支持关闭 / 限宽 / 限高 / 长边 / 百分比，严格保持宽高比、绝不放大原图。
  - 镜像翻转支持水平 / 垂直（同时开启等于旋转 180°）：JPEG 原格式无缩放无有损时优先走 `jpegtran -perfect` 无损翻转；SVG 原格式保持矢量变换；动画 GIF 保留全部帧；动画 WebP 安全拦截。由于翻转设置会持久化到 `settings.json`，开启时右侧栏顶部会显示黄色提醒条与一键「关闭」。
- **原图 / 结果对比预览**：点击缩略图、文件名或行内「对比」按钮打开（预览上限 `25 MB`），支持 **单图 / `Space` 瞬时切换 / 对齐分屏拉杆 / 并排对比** 四种模式，同步缩放平移（5%–800%）与背景切换（棋盘格 / 深色 / 浅色）；重跑生成新结果后自动刷新。
- **批处理、重跑、撤销与安全**：
  - 默认输出目录为 `Documents/Pare`（macOS 为 `~/Documents/Pare`，Windows 为 `<用户目录>\Documents\Pare`）；未手动指定且本次仅拖入单个文件夹或单个 ZIP 时自动设为旁边的 `名称-pare` 并提示「恢复默认」。
  - 换格式、缩放或翻转时从原图只编码一次；无缩放/翻转同格式仅严格更小时替换，否则复制原图并标「未变小」。
  - **EXIF Orientation 保护**：探测 JPEG / PNG / WebP 时按 EXIF 方向交换宽高；转码前自动应用像素方向；JPEG 原格式优先用 `jpegtran -perfect` 无损摆正再剥离 EXIF/GPS，奇数尺寸非 MCU 对齐时保留原图方向而不误剥离。
  - **跳过码与性能策略**：`pngquant` 返回 `98`/`99`、`svgcleaner` 提示 `bigger than original` 时正常标为「未变小」；`cwebp -lossless` 使用 `-z 6`（画质完全无损且明显快于 `-z 9`）；`zopflipng` 默认关闭（智能模式自动跳过，自定义模式按需手动开启）。
  - **重跑与撤销**：支持单行与汇总栏「重跑」（改参数后直接从原图再生成，遵循 `-2`/`-3` 递增不覆盖旧文件）及「撤销」（严格校验输出位于当轮 `outputRoot` 内并拦截符号链接后移至系统废纸篓 / 回收站，任务退回等待态，绝不修改原图）。
  - 每轮批次独立取消令牌，支持运行中追加任务、中断 `cjpeg` 等 stdout 捕获子进程、`.paretmp` 原子写、符号链接越界拦截、ZIP 临时目录会话清理、失败/取消重试、启动引擎健康预检、文件定位、另存为与批量 ZIP 导出。
- **外观与语言**：Obsidian Slate 深色 / Crisp Paper Tool 浅色（默认跟随系统），支持简体中文与 English。

## 常用快捷键

| 范围 | 快捷键 | 行为 |
| :--- | :--- | :--- |
| 主工作台 | `⌘O` / `Ctrl+O` | 选择文件 |
| 主工作台 | `⌘⇧O` / `Ctrl+Shift+O` | 选择文件夹 |
| 主工作台 | `⌘Enter` / `Ctrl+Enter` | 开始处理 |
| 预览对比 | `Space` | 瞬时切换原图 / 结果 |
| 预览对比 | `C` | 循环切换 单图 / 切换 / 分屏 / 并排 |
| 预览对比 | `←` / `→` | 上一张 / 下一张 |
| 预览对比 | `0` / `1` | 适应窗口 / 100% 实际像素 |
| 预览对比 | `+` / `-` | 放大 / 缩小 |
| 弹窗通用 | `Esc` | 关闭当前弹窗 |

## 内置 CLI 引擎

共调度 10 个外部 CLI 引擎（清单与许可证见 [`engines/manifest.json`](engines/manifest.json)）：

| 格式 | 引擎 | 用途 |
| :--- | :--- | :--- |
| PNG | `oxipng`、`pngquant`、`zopflipng` | 多线程无损重构、有损减色（仅允许有损时）、深度压缩（默认关闭） |
| JPEG | `jpegtran`、`jpegoptim`、`cjpeg` | 无损整理与 `-perfect` 翻转/摆正、有损压小（仅允许有损时）、MozJPEG 编码 |
| WebP | `cwebp`、`gif2webp` | 静态 WebP 编码（无损 `-z 6`）、动画 GIF 转动画 WebP |
| GIF / SVG | `gifsicle`、`svgcleaner` | GIF 优化/缩放/翻转（保留帧数）、SVG 冗余清理（`svgcleaner` 上游已归档） |

## 仓库结构

```text
apps/desktop/       # Tauri 2 + Vue 3.5 + Rust 桌面应用（前后端严格单向分层；resources/engines/ 已忽略）
packages/contracts/ # 共享 IPC 命令名、DTO、错误码枚举与设置 schema
engines/            # 跨平台引擎清单（manifest.json）
scripts/            # stage-engines.py / bench.py / check.sh / make-dmg.sh / ci-fetch-windows-engines.ps1
.github/workflows/  # ci.yml（质量门闩）与 release.yml（macOS + Windows 打包）
docs/contracts/     # IPC 契约与错误码/文案对照表（随代码同提交演进）
docs/superpowers/   # 研发实施计划
.kb.json            # 知识库联动元信息（不含私有路径）
AGENTS.md           # 研发硬门闩与产品红线
```

## 研发与文档

- 研发硬门闩：[`AGENTS.md`](AGENTS.md)
- IPC 契约：[`docs/contracts/02-ipc-contract.md`](docs/contracts/02-ipc-contract.md)
- 文案与错误码对照表：[`docs/contracts/03-i18n-copy-and-errors.md`](docs/contracts/03-i18n-copy-and-errors.md)
- v2 实施计划：[`docs/superpowers/plans/2026-12-26-pare-v2-implementation.md`](docs/superpowers/plans/2026-12-26-pare-v2-implementation.md)
- Stitch 项目：[Pare v2 Desktop](https://stitch.google.com/projects/16851520190268387529)（完整 PRD、`DESIGN.md` 与 Stitch 快照由维护者知识库 `pare` 项目维护）

## 本地开发与打包

环境要求：Node 20+、pnpm 10+、Rust 1.90+（macOS 开发/打包可选 Homebrew 提供基础引擎）。

```bash
pnpm install
pnpm stage-engines     # 等价于 python3 scripts/stage-engines.py --source auto --verify
pnpm dev               # 启动桌面开发窗口（tauri dev）
```

本地生成 macOS `.dmg`（推荐走 `hdiutil`，避免 Finder 自动化权限弹窗）：

```bash
pnpm --filter @pare/desktop tauri build --bundles app
bash scripts/make-dmg.sh
```

产物位于 `apps/desktop/src-tauri/target/release/bundle/dmg/Pare_<version>_<arch>.dmg`。

## 质量门闩与基准

```bash
bash scripts/check.sh        # 契约与 i18n 键一致性 + cargo clippy + cargo test + typecheck + eslint + vitest + vite build
python3 scripts/bench.py     # 真实引擎 14 项样图基准验证
```

## GitHub Actions 跨平台打包

- [`.github/workflows/ci.yml`](.github/workflows/ci.yml)：PR / Push `main` 自动检查契约与 i18n 一致性、前端 typecheck / lint / 单测 / 构建，以及 macOS 与 Windows 的 Rust `clippy` 和 `cargo test`。
- [`.github/workflows/release.yml`](.github/workflows/release.yml)：推送 `v*` 标签或手动触发，矩阵构建 **macOS Apple Silicon (`.dmg`)**、**macOS Intel (`.dmg`)** 与 **Windows x64 (NSIS `.exe` / `.msi`)** 并生成 `SHA256SUMS.txt`。未配置签名 Secrets 时自动走 ad-hoc / unsigned 构建；配置对应 Secrets 后自动签名。

## 许可

见 [LICENSE](LICENSE)。个人可非商业使用、复制和修改 Pare 源码，禁止商用；各第三方图像引擎保留其原有许可证。
