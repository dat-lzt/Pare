# Pare v3.0 UI 视觉与交互升级实施计划（Implementation Plan）

> **设计系统真源**：[`lzt-knowledge/projects/pare/design/DESIGN.md`](../../../../lzt-knowledge/projects/pare/design/DESIGN.md)（v3.0，Stitch 项目 `16851520190268387529`）  
> **状态矩阵**：[`lzt-knowledge/projects/pare/prd/core/04-screen-state-matrix.md`](../../../../lzt-knowledge/projects/pare/prd/core/04-screen-state-matrix.md)  
> **IPC / 文案契约**：[`docs/contracts/02-ipc-contract.md`](../../contracts/02-ipc-contract.md)、[`docs/contracts/03-i18n-copy-and-errors.md`](../../contracts/03-i18n-copy-and-errors.md)

本计划仅覆盖 **前端视觉系统、窗口标题栏、交互态补齐与图标切换**，**零后端压缩引擎与 IPC 契约破坏性变更**（严格保留全部既有功能：`智能 | 自定义`、`镜像翻转`、`允许有损`、6 类上下文警示卡、`撤销 / 重跑`、4 模式预览、7 项可开关引擎、10 项内置引擎健康表与 `SettingsV2` 默认 `zopflipng: false`）。

---

## 任务分解与验收标准

### Task 1 · 视觉 Token 与 V2 品牌图标资源
- **Token 升级**（`apps/desktop/src/styles/tokens.css`）：
  - 深色主题切换为 **Midnight Vibrancy**：对角渐变底色（`--bg-top: #121726`、`--bg-mid: #14131e`、`--bg-bottom: #0c0e16`）、表面 `#191d2b` / `#151824` / `#0a0c14`、胶囊 `--pill: #1e2334`、反色激活胶囊 `--active: #f4f5f8` / `--on-active: #0c0e16`。
  - 浅色主题切换为 **Crisp Paper Pill**：底色 `#f5f6fa`、卡片 `#ffffff`、胶囊 `--pill: #eef0f6`、反色激活胶囊 `--active: #101319` / `--on-active: #ffffff`。
  - 靛蓝 `--accent`（`#5e6ad2` / `#4f46e5`）收敛到开关、复选框、滑杆、焦点环和拖拽高亮框。
  - 顶栏高度拆分：`--titlebar-strip-h: 32px`（仅 macOS Overlay 模式）、`--topbar-h: 56px`、`--actionbar-h: 56px`、`--rail-w: 304px`。
- **V2 Logo 资产**：
  - 将定稿 `pare-logo-v2-opt2.jpg` 裁切去黑边并导出透明/圆角规范尺寸至 `apps/desktop/src/assets/mark.png`（后续按需再同步生成 `src-tauri/icons/*` 桌面端打包图标）。
- **验收**：深/浅两套色板对比度满足 WCAG AA；无硬编码散落色值。

### Task 2 · 契约与双语 i18n 增补（零繁体）
- 更新 `docs/contracts/03-i18n-copy-and-errors.md` 与 `apps/desktop/src/i18n/messages/{zh-CN,en}.json`：
  - 新增队列筛选胶囊键：`filterAll`、`filterDone`、`filterFailed`（及可选 `filterUnchanged` / `filterCancelled` 计数兜底）。
  - 新增拖放规则预览键（`W1b`）：`dropReleaseTitle`、`dropRulePreview`（如「将按当前规则处理：{rule}」）。
  - 新增导出完成轻提示键（`W3b`）：平台区分 `exportToastDone`、`revealInFinder` / `revealInExplorer`、`openedInFinder` / `openedInExplorer`、`zipExportedCount`。
  - 预览缩放按钮：`previewActualShort`（`1:1`），与左侧比例读数 `100%` 区分。
- 新增轻量平台工具 `apps/desktop/src/lib/platform.ts`：识别 macOS / Windows，控制 macOS Overlay 拖拽区留白与 `Finder` / `资源管理器` 文案切换。
- **验收**：`zh-CN.json` 与 `en.json` 键集合 100% 一致，零繁体中文。

### Task 3 · 双行透明 macOS Overlay 标题栏与外壳（`App.vue` + `tauri.conf.json`）
- **macOS 窗口配置**：在 `apps/desktop/src-tauri/tauri.conf.json` 保持 `acceptFirstMouse: true`、`width: 1080`、`height: 720`、`minWidth: 860`、`minHeight: 580`；按平台方案评估启用 `titleBarStyle: "Overlay"` + `hiddenTitle: true`（Windows 保持原生窗口控制按钮，不渲染红黄绿占位）。
  - 若使用 `Overlay` 模式，同步确认 Tauri 窗口拖拽区域权限（`core:window:allow-start-dragging`）与 `data-tauri-drag-region`。
- **双行顶栏（`App.vue`）**：
  - Row 1（macOS only，`32px` 透明拖拽带）：仅留给系统红黄绿交通灯，无底色无分割线。
  - Row 2（`56px` 透明导航栏）：左侧 `Pare` Logo + 标题，居中三入口悬浮胶囊（`工作台 | 设置 | 关于`，`设置` 和 `关于` 继续打开弹窗），右侧 `● 本地 · 离线` 状态胶囊。
  - 渐变背景从 `y = 0` 贯通整窗。
- **验收**：macOS WKWebView 中拖窗口、双击缩放、首击按钮无误触；`860×580` 最小尺寸下导航胶囊不重叠。

### Task 4 · 主工作台（W1 / W1b / W2 / W3 / W3b）
- **空态与拖入悬停态（`DropZone.vue`）**：
  - `W1`：无边框透底中心画布，沿用几何图标、`把图片拖到这里`、支持格式说明与反色胶囊按钮（`选择文件` / `选择文件夹`）。
  - `W1b`：拖拽悬停时点亮虚线靛蓝框与淡靛蓝底色，显示「松开鼠标，立即加入队列」与当前规则预览胶囊（动态读取 `store.settings`：智能或自定义目标/格式、质量、缩放、镜像状态）。注：WebKit/Tauri 拖入前若无法获知确切文件数，徽标按能力渐进显示（有数量才显示 `+N 项`）。
- **扁平卡片队列与筛选胶囊（`FileTable.vue` + `stores/batch.ts`）**：
  - 新增本地前端筛选状态 `queueFilter: "all" | "done" | "failed"`（不改变任务与汇总统计语义；`done` 包含 `done/unchanged/first-frame`，`failed` 包含 `failed/cancelled/unsupported`）。
  - 顶部子工具栏：`全部 N | 完成 N | 失败 N` 胶囊、`已省下 X MB`、`变大 N 张`、`撤销 (N)`、`重跑 (N)`、`重试失败/取消 (N)` 与紧凑 `+ 继续添加`。
  - 处理中保留细进度条。
  - 列表项改为无分割线圆角卡片：缩略图 + 路径/元信息 + 行操作（`运行` / `重试` / `对比` / `重跑` / `撤销` + 图标 `定位 / 另存 / 移除`）+ 体积变化胶囊 + 右侧复选框。
  - **排版保护**：在 `1080×720` 下保证尺寸变化（如 `2400×1600 → 1600×1067`）不被行操作挤截（行操作次要图标/按钮可在非 hover 态降低视觉重量或收进紧凑分组，且保持可键盘聚焦与触达）。
- **导出完成轻提示（`OutputBar.vue` + 轻提示组件）**：
  - `export_zip` 成功后弹出底部悬浮反色胶囊轻提示（显示导出张数、ZIP 文件名、省下体积与 `在 Finder 中显示` / `在资源管理器中显示`），点击直接调用现有 `reveal_path` 命令；可手动关闭或自动淡出。
  - 底栏保留 `默认 / 自动 / 自定义` 徽章、路径、`恢复默认`、`更改`、`打开`、`导出 ZIP (N)`、`清空`，及状态化主按钮（`开始处理 (N)` / `取消` / `重新运行 (N)`）。
- **右栏（`ControlRail.vue`）**：
  - **功能完整保留**：`智能 | 自定义`、顶部运行锁定提示与镜像翻转琥珀条、输出格式、质量预设、自定义质量开关+滑杆、尺寸缩放、镜像翻转、允许有损、只读上下文警告卡（含 `透明区域会铺成白底。`）、7 项真实可开关引擎分组（默认 `zopflipng: false`）。
  - 视觉统一为 v3.0 胶囊分段与反色高亮，并校准 `720px` 与 `580px` 高度下的纵向滚动。

### Task 5 · 对比预览与设置/关于弹窗（W4 / W5）
- **`PreviewDialog.vue`（W4）**：
  - 保留全部 **4 种模式**（`单图 | 切换 | 分屏 | 并排`）与 `Space / C / 0 / 1 / +/- / ← / → / Esc` 快捷键。
  - 标签统一为干净文案（`原图`、`结果`），底部缩放读数 `100%` 与重置按钮 `适应` / `1:1` 区分清晰，背景切换改为 `棋盘格 | 深色底 | 浅色底` 胶囊。
- **`SettingsPanel.vue` & `AboutPanel.vue`（W5）**：
  - 对齐 v3.0 卡片圆角、间距、反色胶囊分段与 Indigo 开关/滑杆；**保持真实 7 项设置引擎开关与 10 项关于页健康表**。

### Task 6 · 全量检查与桌面端实窗验收
- 运行 `bash scripts/check.sh`（覆盖 `cargo test`、`cargo clippy`、`vue-tsc --noEmit`、`eslint`、`vitest`、`vite build`）。
- macOS WKWebView 桌面实窗逐项点检：
  1. `1080×720` 与 `860×580` 下的深色 / 浅色完整视觉与滚动；
  2. 双行透明顶栏拖拽、红黄绿按钮避让、从访达拖入首击「开始处理」；
  3. `W1b` 拖拽悬停规则胶囊、`W3` 筛选胶囊与行操作（`对比 / 重跑 / 撤销 / 定位 / 另存 / 移除`）、`W3b` 导出 ZIP 轻提示与定位；
  4. `W4` 4 模式对比与 `W5` 真实引擎列表；
  5. 确认无繁体中文、无回归、无半截文件。
- 完成后同步回写 `lzt-knowledge/projects/pare/` 对应文档状态与日期。

---

## 待确认项（开工前拍板）
1. **macOS 标题栏**：是否确认在 `tauri.conf.json` 启用 `titleBarStyle: "Overlay"` + `hiddenTitle: true`（Windows 保持原生标题栏）？
2. **V2 图标范围**：本轮仅替换界面内的 `apps/desktop/src/assets/mark.png`，还是一并重生成 `src-tauri/icons/*`（`icns` / `ico` / `png`）？
3. **行操作密度**：`W3` 队列行在 `1080×720` 下同时常驻 `对比 + 重跑 + 撤销 + 3 个图标` 会挤占尺寸文字空间，是否接受「常驻 `对比` + 悬停/聚焦显露其余操作」？
