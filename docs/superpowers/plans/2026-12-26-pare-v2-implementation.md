# Pare v2.0 实施计划（Implementation Plan）

> **关联 Spec**：[`docs/superpowers/specs/2026-12-26-pare-v2-refactor-design.md`](../specs/2026-12-26-pare-v2-refactor-design.md)  
> **关联 PRD**：[`docs/prd/README.md`](../../prd/README.md)  
> **设计系统**：[`DESIGN.md`](../../../DESIGN.md)（Stitch 项目 `16851520190268387529`）

---

## 任务分解与验收标准

### Task 1 · Monorepo 迁移与共享契约包（`packages/contracts`）
- 创建 `pnpm-workspace.yaml`（`apps/*`、`packages/*`）
- 用 `git mv` 将 `src/`、`src-tauri/`、`index.html`、`vite.config.ts`、`tsconfig.json` 迁入 `apps/desktop/`
- 更新根 `package.json`、`apps/desktop/package.json`（`@pare/desktop`）、`.gitignore`、`apps/desktop/src-tauri/tauri.conf.json`
- 新增 `packages/contracts/`（`@pare/contracts`）：命令名常量、全部 DTO、枚举、`ErrorCode`、`PareError`、`SettingsV2` 默认值与迁移辅助函数
- 验收：`packages/contracts` 严格对齐 [`02-ipc-contract.md`](../../prd/core/02-ipc-contract.md)

### Task 2 · Rust `domain/` 纯领域层重构
- `domain/error.rs`：`ErrorCode` 与 `PareError`
- `domain/types.rs`：`Kind`（含 `Webp`）、`OutputFormat`、`Preset`、`FileStatus`、`JobRequest`、`FileRecord`、`FileUpdate`、`EngineInfo`、`PreviewImage`
- `domain/settings.rs`：`SettingsV2`、`ResizeConfig`、`QualityOverrides`、v1→v2 平滑反序列化与 `normalized()`
- `domain/resize.rs`：等比不放大纯尺寸计算（`none` / `maxWidth` / `maxHeight` / `maxEdge` / `percent`）
- `domain/quality.rs`：预设参数与自定义质量换算（含 `gifsicle_lossy_level`）
- `domain/planner.rs`：`decide()` 完整决策矩阵（覆盖动画 GIF / 动画 WebP / 缩放重编 / SVG 矢量保留）
- `domain/path_rules.rs`：`safe_join`、`unique_destination`、`output_nested_in_input`、`sibling_output`
- 验收：纯领域单元测试覆盖全部边界分支

### Task 3 · Rust `infra/` 适配层与独立编码模块
- `infra/process.rs`：`spawn()` + 独立读取线程消费 `stdout`/`stderr` + 取消令牌中断 + 超时 kill + 2KB UTF-8 安全截断 + 跨平台低优先级
- `infra/fs_safe.rs`：输出根目录与父目录符号链接越界防护（`canonicalize`）、原子写 `.paretmp`、RAII `TempDir`
- `infra/probe.rs`：JPEG/PNG/GIF/SVG/WebP 宽高、透明通道、动画帧探测
- `infra/raster.rs`：`resvg` 矢量渲染（支持按目标尺寸直渲）、位图解码/Lanczos3 缩放（启用 `image` `"webp"` feature）
- `infra/zip_io.rs`：安全解包（防 Zip Slip、数量/体积上限）与原子 ZIP 打包
- `infra/engines.rs`：跨平台引擎发现（`PARE_ENGINES` → exe 同级 → macOS Resources → ImageOptim → `PATH` → Homebrew）、版本检测与健康预检
- `infra/encoders/{jpeg,png,gif,webp,svg}.rs`：五个相互独立的引擎适配模块
- `infra/logger.rs` & `infra/settings_store.rs`
- 验收：取消 `cjpeg` 子进程测试、符号链接逃逸拦截测试、WebP 静图/动画探测测试、ZIP 解包测试通过

### Task 4 · Rust `services/` + `commands/` + 权限配置
- `services/batch_service.rs`：单调递增 `batchId`、每轮独立 `CancellationToken`、防旧批次误发 `batch-finished`、支持运行中追加与重试
- `services/inspect_service.rs`：文件/目录/ZIP 扫描 + `zipSessionId` 临时目录表与 `cleanup_zip_sessions`
- `services/pipeline_service.rs`：编排同格式优化 / 单次转码 / 缩放重编，严格遵循不放大与不二次有损
- `services/export_service.rs`：`save_copy` / `export_zip`（含符号链接防护与原子写）
- `services/preview_service.rs`：读取预览图（≤25MB，含 WebP）与 96px 缩略图（含 WebP 与 SVG）
- `commands/{batch,files,media,system}.rs` + `lib.rs` 注册全部 18 个命令 + 窗口退出清理 ZIP 会话
- 更新 `apps/desktop/src-tauri/permissions/app.toml` 与 `Cargo.toml`
- 验收：`cargo test`（含真实引擎夹具集成测试）与 `cargo clippy` 通过

### Task 5 · Vue 前端全量重设计（对齐 `DESIGN.md` & Stitch W1–W5）
- `styles/{tokens,base,components}.css`：严格还原 Obsidian Slate 深色 / Crisp Paper Tool 浅色语义 token，统一 `-webkit-appearance: none`
- `i18n/messages/{zh-CN,en}.json` + `i18n/index.ts`：全量中英双语键（零繁体中文）
- `lib/{api,errors,format,platform}.ts`：`plain()` 防 proxy 克隆、`PareError` 映射、`formatBytes/Delta/Dimensions`
- `stores/batch.ts`：显式 `outputMode` 状态机、按 `batchId` 隔离事件、引擎预检、重试、ZIP 会话清理、进度统计
- `composables/{useDragDrop,useThumbnails,usePreviewZoom,useTheme,useShortcuts}.ts`
- `components/{AppIcon,SegmentedControl,ToggleSwitch,RangeSlider,ProgressBar}.vue`
- `features/workbench/{WorkbenchView,DropZone,FileTable,ControlRail,OutputBar,PreflightBanner}.vue`
- `features/preview/{PreviewDialog,CompareStage}.vue`：`single` / `toggle (Space)` / `split` 拉杆 + 同步缩放平移 + 背景切换
- `features/settings/SettingsPanel.vue`：外观/语言/并发/超时/GIF 首帧/引擎分组开关（含可用状态点）/调试日志/恢复默认
- `features/about/AboutPanel.vue`：动态版本（`@tauri-apps/api/app` `getVersion()`）+ 平台架构 + 10 引擎健康表
- 验收：`vue-tsc --noEmit`、`eslint`、`vitest run`、`vite build` 全部通过

### Task 6 · 跨平台引擎分发与 GitHub Actions 打包
- 升级 `engines/manifest.json` 为 v2（目标平台 `aarch64-apple-darwin`、`x86_64-apple-darwin`、`x86_64-pc-windows-msvc`）
- 重写 `scripts/stage-engines.py`：支持 `--source auto`（本机开发）与 `--source ci`（CI 确定性收集/构建/SHA-256 校验），以及 `--verify` 逐引擎冒烟测试
- 更新 `scripts/make-dmg.sh` 指向 `apps/desktop/src-tauri/`
- 新增 `scripts/bench.py`（7 类真实样图基准验证脚本）与 `scripts/check.sh`（一键全量门闩 + 契约与 i18n 键一致性检查）
- 新增 `.github/workflows/ci.yml` 与 `.github/workflows/release.yml`
- 更新根目录 `README.md`

### Task 7 · 全量回归与基准验收
- 运行 `python3 scripts/stage-engines.py --source auto --verify`
- 运行 `python3 scripts/bench.py`
- 运行 `bash scripts/check.sh`
- 汇总全部真实测试、基准结果与后续待人工验证项（如 Windows runner 首次实跑与桌面端 WKWebView 手动点击核查）
