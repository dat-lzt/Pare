# Pare

在本地把一批图片压小，或一次编码成 WebP、JPEG、PNG。原图不改，结果写到新文件夹；全程离线运行，无账号、无上传、无统计埋点。

应用标识：`app.pare.desktop` · 当前版本：`0.2.0`

## 核心能力（v2.0）

- **输入格式**：JPEG、PNG、GIF（静态/动画）、SVG、WebP（静态/动画探测）、ZIP 压缩包（含数量/体积/Zip Slip 防护）。
- **输出格式**：WebP（默认）、JPEG、PNG，或保持原格式。
- **质量与缩放**：照片 / 截图 / 画质不变（只换格式）三档预设 + 高级自定义质量滑块（`1–100`）+ 等比不放大缩放（限宽 / 限高 / 长边 / 百分比）。
- **原图 / 结果对比预览**：单图、`Space` 瞬时切换、分屏拉杆三种模式，同步缩放平移与背景色切换（棋盘格 / 深色 / 浅色）。
- **批处理与安全**：
  - 换格式或启用缩放时从原图只编码一次；无缩放同格式仅严格更小时替换，否则复制原图并标「未变小」。
  - 每轮批次独立取消令牌，支持运行中追加任务与中断 `cjpeg` 等 stdout 捕获子进程。
  - `.paretmp` 原子写 + 符号链接越界拦截 + 重名 `-2`、`-3` 递增不覆盖 + ZIP 临时目录会话清理。
  - 失败/已取消一键重试、启动引擎健康预检、单行「在访达/资源管理器中定位」、另存为与批量 ZIP 导出。
- **外观与语言**：Obsidian Slate 深色 / Crisp Paper Tool 浅色（默认跟随系统），支持简体中文与英文。

## 仓库结构

```text
apps/desktop/       # Tauri 2 + Vue 3.5 + Rust 桌面应用（前后端严格单向分层）
packages/contracts/ # 共享 IPC 命令名、DTO、错误码枚举与设置 schema
engines/            # 跨平台引擎清单（manifest.json）
scripts/            # stage-engines.py / bench.py / check.sh / make-dmg.sh
.github/workflows/  # ci.yml（质量门闩）与 release.yml（macOS + Windows 打包）
docs/contracts/    # IPC 契约与错误码/文案对照表（随代码同提交演进）
docs/superpowers/   # 研发实施计划
.kb.json            # 知识库联动元信息（不含私有路径）
AGENTS.md           # 研发硬门闩与产品红线
```

## 研发与文档

- 研发硬门闩：[`AGENTS.md`](AGENTS.md)
- IPC 契约：[`docs/contracts/02-ipc-contract.md`](docs/contracts/02-ipc-contract.md)
- 文案与错误码对照表：[`docs/contracts/03-i18n-copy-and-errors.md`](docs/contracts/03-i18n-copy-and-errors.md)
- Stitch 项目：[Pare v2 Desktop](https://stitch.google.com/projects/16851520190268387529)（完整 PRD、`DESIGN.md` 与 Stitch 快照由维护者知识库 `pare` 项目维护）

## 本地开发

环境要求：Node 20+、pnpm 10+、Rust 1.90+。

```bash
pnpm install
python3 scripts/stage-engines.py --source auto --verify
pnpm dev
```

## 质量门闩与基准

```bash
bash scripts/check.sh        # 契约一致性 + i18n 键一致性 + clippy + cargo test + lint + vitest + vite build
python3 scripts/bench.py     # 真实引擎 7 类样图基准测试
```

## GitHub Actions 跨平台打包

- [`.github/workflows/ci.yml`](.github/workflows/ci.yml)：PR / Push `main` 自动检查契约、前端、Rust clippy 与单测。
- [`.github/workflows/release.yml`](.github/workflows/release.yml)：推送 `v*` 标签或手动触发，矩阵构建 **macOS Apple Silicon (`.dmg`)**、**macOS Intel (`.dmg`)** 与 **Windows x64 (NSIS `.exe` / `.msi`)**。未配置签名 Secrets 时自动走 ad-hoc / unsigned 构建；配置对应 Secrets 后自动签名。

## 许可

见 [LICENSE](LICENSE)。个人可非商业使用、复制和修改 Pare 源码，禁止商用；各第三方图像引擎保留其原有许可证。
