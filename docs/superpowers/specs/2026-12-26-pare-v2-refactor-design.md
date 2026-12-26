# Pare v2.0 全量重构设计说明（Spec）

> **日期**：2026-12-26  
> **分支**：`refactor/v2-architecture`  
> **对应 PRD**：[`docs/prd/README.md`](../../prd/README.md) 及全部 `core/`、`pipeline/`、`release/` 子文档  
> **状态**：待评审（Gate 1 文档与 Spec 已完成，Gate 2 `DESIGN.md` + Stitch 紧随其后）

---

## 一、重构目标与范围总览

按照 Fairline 研发门闩流程，将 Pare v1（单包、5.3k 行、旧文档与实现脱节、仅支持 macOS 本机引擎）全量重构为 **Pare v2.0**：

1. **仓库结构**：升级为 pnpm workspace Monorepo（`apps/desktop` + `packages/contracts`），预留未来 `apps/cli` 等扩展位。
2. **需求升级**：
   - 修复全部 5 项已知缺陷（`onStart` 双触发、取消竞态、`cjpeg` 阻塞中断、`outputHint` 死代码、ZIP 临时目录泄漏），并补上符号链接防逃逸、全引擎超时与 2KB stderr 截断。
   - 新增能力：WebP 输入（含动画探测）、可选等比不放大缩放、高级质量滑块、原图/结果对比预览（单图 / `Space` 切换 / 分屏拉杆）、失败与取消重试、启动引擎预检、单文件定位、进度条、动态版本号、结构化 `PareError` IPC。
3. **视觉与交互重设计**：制定根目录 `DESIGN.md`（精致暗色精密工具风，默认跟随系统，深/浅双主题），创建全新 Stitch 项目完成设计稿与 `.stitch/` 归档，再重写 Vue 界面。
4. **跨平台工程**：建立 `engines/manifest.json` v2、双模式 `scripts/stage-engines.py` 与 GitHub Actions（`ci.yml` + `release.yml`），产出 macOS（`aarch64` + `x86_64` `.dmg`）与 Windows（`x64` NSIS `.exe` + `.msi`）。

---

## 二、总体架构图

```mermaid
flowchart TD
    subgraph UI["apps/desktop/src (Vue 3.5 + Pinia + TS)"]
        F["features/ (workbench / preview / settings / about)"]
        C["components/ & composables/"]
        S["stores/batch.ts"]
        L["lib/ (api.ts + errors.ts + format.ts)"]
        I["i18n/ (zh-CN.json / en.json) & styles/tokens.css"]
        F --> C --> S --> L --> I
    end

    CTR["packages/contracts (DTO / Command Names / ErrorCode / SettingsV2)"]

    subgraph RS["apps/desktop/src-tauri/src (Rust / Tauri 2)"]
        CMD["commands/ (薄入口 + 校验 + PareError)"]
        SVC["services/ (batch / inspect / pipeline / export / preview)"]
        DOM["domain/ (planner / quality / resize / path_rules / settings / error)"]
        INF["infra/ (engines / process / fs_safe / zip_io / probe / raster / encoders/*)"]
        CMD --> SVC --> DOM
        SVC --> INF
        INF --> DOM
    end

    EXT["engines/ (10 CLI binaries, staged per target)"]

    UI <-->|"Tauri IPC (plain DTO / PareError / events with batchId)"| CMD
    CTR -.->|"单一事实源"| UI
    CTR -.->|"契约校验"| CMD
    INF -->|"spawn + timeout + cancel + nice"| EXT
```

---

## 三、核心技术决策与权衡

| 决策 | 选择 | 备选与权衡 |
| :--- | :--- | :--- |
| Monorepo 布局 | `pnpm-workspace.yaml` 仅纳入 `apps/desktop` 与 `packages/contracts` | 轻量零 Turborepo 复杂度，方便日后加 `apps/cli` |
| IPC 错误处理 | 全量结构化 `PareError { code, engine, detail, retryable }` | 彻底消灭后端硬编码中文与前端脆弱正则翻译 |
| 取消模型 | 每轮 `batchId` + 独立 `Arc<AtomicBool>`，所有引擎走 `spawn()` + 读取线程消费管道 + 轮询 `try_wait()` | 避免 `command.output()` 阻塞与大 stdout 管道死锁，保证 `cjpeg` 500ms 内中断 |
| WebP 输入 | `image` crate 开启 `"webp"` feature + 自写轻量 RIFF/VP8X 探测 | 零新增重型 C 依赖，准确区分静图/动画与透明通道 |
| 缩放实现 | 静图走 `image::imageops::Lanczos3` 后单次编码；SVG 直接按目标尺寸 `resvg` 栅格化；动画 GIF 走 `gifsicle --resize-fit` | 严守一次编码原则；SVG 缩放不模糊 |
| 跨平台 `stage-engines.py` | 统一支持 `--source auto`（开发机）与 `--source ci`（GitHub Actions 固定来源/缓存/SHA-256 + 逐个冒烟） | 本地零摩擦沿用现有环境，CI 端跨 macOS/Windows 可复现 |
| 符号链接安全 | 写入前对目标父目录链执行 `canonicalize()` 并校验 `starts_with(root_canon)` | 防止输出目录内符号链接逃逸到原图目录或系统路径 |
| 前端样式 | 纯 CSS 变量（`styles/tokens.css`）+ 原子组件样式，继续零 Tailwind | 保持体积小、WKWebView/WebView2 可控，不引入额外构建依赖 |

---

## 四、迁移与风险控制

1. **分步迁移**：使用 `git mv` 将 `src/`、`src-tauri/`、`index.html`、`vite.config.ts`、`tsconfig.json`、`package.json` 迁入 `apps/desktop/`，保持 git 历史可追溯。
2. **避免 `Cargo.toml` / `tauri.conf.json` 路径失效**：同步调整 `frontendDist`、`beforeDevCommand`、`beforeBuildCommand`、`resources` 与 `.cargo/config.toml`（确认 workspace/root 下 rsproxy 源仍生效）。
3. **测试与基准保护**：
   - 在 `fixtures/` 或 Rust 临时夹具里覆盖全部 7 类样图，编写真实引擎回归测试。
   - **明确禁止**在 CI 或验收中静默跳过缺失引擎；开发机单测若明确缺某引擎，需在报告中打印缺失名单。
4. **已知平台限制**：
   - 动画 WebP 的重压与缩放：v2.0 保守采用原样复制并给出明确警告码 `ANIMATED_WEBP_PASSTHROUGH`，待后续有 `webpmux` 方案后再开启。
   - `svgcleaner` 上游已归档：v2.0 保留现有功能，后续通过基准对比评估 `oxvg`。

---

## 五、分阶段实施路线（后续 Plan 依据）

1. **Gate 1（本步完成）**：分支 `refactor/v2-architecture` + 新 `AGENTS.md` + `docs/prd/` 全集（替代旧三份文档）+ 本文 Spec。
2. **Gate 2**：创建 `DESIGN.md` + **新建 Stitch 项目** → 生成全套核心界面设计稿 → 导出/归档到 `.stitch/` 与 `docs/stitch/` → 用户审阅。
3. **Gate 3**：写入 `docs/superpowers/plans/2026-12-26-pare-v2-implementation.md`，按任务完成：
   - 迁移到 `apps/desktop/` + 建立 `packages/contracts/`
   - 实现 Rust `domain/` → `infra/` → `services/` → `commands/` + 权限与单测
   - 实现 Vue `styles/` → `i18n/` → `lib/` → `stores/` → `composables/` → `components/` → `features/` + Vitest
   - 落实 `scripts/check.sh`、`scripts/bench.py` 与桌面真实联调
4. **Gate 4**：升级 `engines/manifest.json` + `scripts/stage-engines.py`（macOS + Windows）+ `.github/workflows/{ci,release}.yml` + 契约与多端文档核对。

---

## 六、Spec 自检清单

- **占位符检查**：无 TBD / TODO / 空章节。
- **一致性检查**：`02-ipc-contract.md` 已统一为 18 个命令，并与 `01-product-and-architecture.md` 的 `commands/` 模块清单完全对应；`PareError` 错误码与 `03-i18n-copy-and-errors.md` 逐项一致。
- **范围检查**：涵盖完整 v2 重构目标，未夹带账号/云同步/AVIF/裁切/Linux 等排除项。
- **歧义检查**：已明确 JPEG Q100 非数学无损、动画 WebP 保守复制并警告、SVG 在 `original` 下保持矢量不缩放、`save_copy` / `publish` 均走符号链接防护。
