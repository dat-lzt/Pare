# 01 · 产品定位与系统架构（v2.0）

## 一、背景与问题

Pare 是一套面向设计师、前端开发者与内容创作者的本地批量压图与转码桌面工具。v1 已经跑通 macOS 核心压图链路，但存在四个结构性问题：

1. **文档与实现脱节**：旧版三份文档与现有代码在 JPEG 最高质量、预览、主题/语言开关、ZIP、单条处理和 IPC 事件名上多处不一致。
2. **职责耦合与并发缺陷**：后端命令、业务决策、进程调度与缩略图逻辑混在少量大文件中；取消令牌共享导致竞态，阻塞式 `command.output()` 无法中断 `cjpeg`，IPC 错误依赖中文硬编码字符串。
3. **跨平台工程缺失**：仅依赖本机 `/Applications/ImageOptim.app` 与 Homebrew，无法在 GitHub Actions 中稳定产出 macOS（Apple Silicon + Intel）与 Windows（x64）安装包。
4. **能力短板**：不支持 WebP 输入、缺乏基础等比缩放、不能微调质量数值、预览无法原图/结果对比、失败项无法一键重试、无引擎启动预检。

## 二、v2.0 目标与明确不做项

### 本期目标（做）

- 在不破坏离线、非破坏、单次转码红线的前提下，将仓库重构为可扩展的 Monorepo（`apps/desktop` + `packages/contracts`）。
- 完整重设计 `DESIGN.md` 与 Stitch 设计稿（新建专属 Stitch 项目），重写 Vue 前端为精密暗色/浅色双主题工具界面。
- 按单向分层重构 Rust 后端与 Vue 前端，修复全部已知缺陷，落实符号链接防护、统一超时、ZIP 临时目录清理与结构化错误码。
- 新增 **WebP 输入**、**可选等比缩放（不放大）**、**高级质量滑块**、**原图/结果对比预览（切换 + 分屏拉杆）**、**失败/取消重试**、**启动引擎预检**、**定位输出文件**、**批次进度条**、**动态版本号**。
- 接入 **GitHub Actions CI 与跨平台 Release 工作流**，支持产出 macOS（`aarch64` + `x86_64` `.dmg`）与 Windows（`x64` NSIS `.exe` + `.msi`）。

### 明确不做项（不做）

- 账号、登录、云同步、图片上传、使用统计、自动更新。
- 裁切、旋转、加水印、滤镜、批量重命名模板。
- 访达 / 资源管理器右键菜单、系统分享菜单、AppleScript。
- 命令行独立包（`apps/cli` 仅预留架构位置，本期不开发）。
- Linux 安装包（本期聚焦 macOS + Windows，后续按需扩展）。
- AVIF、JPEG XL、HEIC、TIFF、BMP、PDF 输入或输出。
- 保留全部 EXIF / GPS / XMP 元数据开关（仅保留 ICC 色彩配置）。
- 修改、移动或内嵌 `/Applications/ImageOptim.app`。

## 三、Monorepo 目录设计

```text
Pare/
├── apps/
│   └── desktop/                  # 唯一本期可运行端：Tauri 2 + Vue 3.5 + Rust
│       ├── package.json          # @pare/desktop
│       ├── index.html
│       ├── tsconfig.json
│       ├── vite.config.ts
│       ├── eslint.config.js
│       ├── vitest.config.ts
│       ├── src/                  # 前端源码（详见 §四）
│       └── src-tauri/            # Rust 与 Tauri 配置（详见 §五）
├── packages/
│   └── contracts/                # @pare/contracts：TS IPC 契约类型、命令常量、错误码、默认设置
├── engines/
│   └── manifest.json             # 跨平台引擎清单（版本 / URL / SHA-256 / 平台映射）
├── fixtures/                     # 回归与基准测试夹具生成器/小样图
├── scripts/
│   ├── stage-engines.py          # 本地 auto / CI 确定性引擎收集与冒烟验证
│   ├── make-dmg.sh               # macOS DMG 生成脚本
│   ├── bench.py                  # 样图体积/画质/耗时基准报告
│   └── check.sh                  # 一键质量门闩
├── .github/workflows/
│   ├── ci.yml
│   └── release.yml
├── docs/
│   ├── prd/
│   ├── stitch/
│   └── superpowers/
├── .stitch/
├── package.json                  # pnpm workspace root
├── pnpm-workspace.yaml
├── AGENTS.md
├── DESIGN.md
└── README.md
```

## 四、前端单向分层（`apps/desktop/src/`）

```text
src/
├── main.ts                       # 挂载 App、Pinia 与 i18n
├── App.vue                       # 应用壳：顶栏 + 工作区 + 底栏 + 弹窗挂载
├── features/                     # 业务视图模块（按领域拆开）
│   ├── workbench/                # DropZone / FileTable / ControlRail / OutputBar / PreflightBanner
│   ├── preview/                  # PreviewDialog / CompareStage（single | toggle | split）
│   ├── settings/                 # SettingsPanel（通用 / 处理 / 缩放 / 引擎 / 调试）
│   └── about/                    # AboutPanel（动态版本 + 引擎健康表）
├── components/                   # 无业务副作用原子控件：Icon / Segmented / Toggle / Slider / ProgressBar / DialogSheet
├── composables/                  # useDragDrop / useThumbnails / usePreviewZoom / useTheme / useShortcuts
├── stores/
│   └── batch.ts                  # 队列状态、输出目录状态机、设置持久化、事件绑定
├── lib/
│   ├── api.ts                    # Tauri invoke/listen 封装 + plain()
│   ├── format.ts                 # 字节数 / 百分比 / 耗时 / 尺寸格式化
│   ├── errors.ts                 # PareError → i18n 错误文案映射
│   └── platform.ts               # 路径 basename / 平台判定 / 浏览器降级检测
├── i18n/
│   ├── index.ts                  # 语言解析、t() 与参数插值
│   └── messages/
│       ├── zh-CN.json            # 简体中文单一词典
│       └── en.json               # 英文单一词典
├── styles/
│   ├── tokens.css                # 严格映射 DESIGN.md 的深/浅色 CSS 变量
│   ├── base.css                  # Reset、滚动条、tabular-nums、focus ring
│   └── components.css            # 通用原子控件样式（含 WKWebView -webkit-appearance 重置）
└── assets/
    └── mark.png
```

## 五、Rust 后端单向分层（`apps/desktop/src-tauri/src/`）

```text
src/
├── main.rs                       # 二进制入口
├── lib.rs                        # Tauri Builder、状态注入、命令注册、macOS dock 图标
├── commands/                     # 薄入口层：参数校验 + 调用 service + 返回 Result<T, PareError>
│   ├── mod.rs
│   ├── batch.rs                  # start_batch / enqueue_jobs / retry_jobs / cancel_batch / remove_waiting
│   ├── files.rs                  # default_output / inspect / validate_output / open_output / reveal_path / save_copy / export_zip / cleanup_session
│   ├── media.rs                  # read_preview / read_thumbnail
│   └── system.rs                 # load_settings / save_settings / engine_status
├── services/                     # 用例编排层：并发、取消令牌、会话临时目录、日志、导出、预检
│   ├── mod.rs
│   ├── batch_service.rs          # 每轮独立 CancellationToken + generation ID
│   ├── inspect_service.rs        # 文件/目录/ZIP 扫描与解压生命周期管理
│   ├── pipeline_service.rs       # 调度单张优化或单次转码并保证原子写
│   ├── export_service.rs         # save_copy / export_zip
│   └── preview_service.rs        # 预览与缩略图读取/生成（含 WebP 与 SVG）
├── domain/                       # 纯领域层：零外部 I/O（除纯内存编码），可独立单测
│   ├── mod.rs
│   ├── error.rs                  # ErrorCode 枚举 + PareError 结构
│   ├── settings.rs               # SettingsV2 / ResizeConfig / QualityOverrides / v1 兼容反序列化
│   ├── types.rs                  # Kind / OutputFormat / Preset / JobRequest / FileUpdate / FileRecord
│   ├── planner.rs                # decide() 纯决策矩阵（输入格式 × 动画 × 输出格式 × 缩放 × 设置）
│   ├── quality.rs                # 预设参数与自定义质量换算（含 gifsicle lossy 公式）
│   ├── resize.rs                 # 等比不放大目标尺寸计算纯函数
│   └── path_rules.rs             # safe_join / unique_destination / output_nested_in_input / sibling_output
└── infra/                        # 外部依赖与 I/O 适配层
    ├── mod.rs
    ├── engines.rs                # 跨平台引擎发现、版本检测、健康预检
    ├── process.rs                # 可中断子进程执行器（含 stdout 捕获 + 超时 + 优先级 + 2KB stderr 截断）
    ├── fs_safe.rs                # 原子写 .paretmp、符号链接越界防护、RAII 临时目录
    ├── zip_io.rs                 # 安全解包（防 Zip Slip / 数量与体积限制）与打包
    ├── probe.rs                  # 文件头探测：宽/高、PNG/WebP/GIF 透明与动画帧计数
    ├── raster.rs                 # resvg 矢量光栅化 + 位图解码缩放（含 WebP）
    ├── encoders/                 # 独立引擎适配模块（禁互相胶水拼装）
    │   ├── mod.rs
    │   ├── jpeg.rs               # jpegtran / jpegoptim / cjpeg
    │   ├── png.rs                # oxipng / pngquant / zopflipng
    │   ├── gif.rs                # gifsicle
    │   ├── webp.rs               # cwebp / gif2webp
    │   └── svg.rs                # svgcleaner
    ├── logger.rs                 # 可选调试日志
    └── settings_store.rs         # JSON 持久化与 v1→v2 平滑迁移
```

### 依赖方向红线

- `commands` 只依赖 `services` 和 `domain`。
- `services` 依赖 `domain` 和 `infra`。
- `domain` **不依赖** `commands`、`services`、`infra` 或 `tauri`。
- `infra/encoders/*` 各文件互不调用；组合策略统一由 `services/pipeline_service.rs` 依据 `domain/planner.rs` 决策结果调度。
