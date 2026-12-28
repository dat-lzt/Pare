# 02 · IPC 命令、事件与数据结构契约（v2.0）

本文件是 Pare 前后端通信的**单一事实源**（对应 Fairline 的 `openapi.yaml`）。所有类型同步定义在 `packages/contracts/` 与 `apps/desktop/src-tauri/src/domain/`。

---

## 一、统一错误模型（`PareError`）

后端所有可能失败的命令**禁止返回裸中文字符串**，统一返回以下 JSON 结构：

```ts
export type ErrorCode =
  | "OUTPUT_DIR_EMPTY"
  | "OUTPUT_NESTED_IN_INPUT"
  | "OUTPUT_PATH_ESCAPE"
  | "NO_PROCESSABLE_JOBS"
  | "BATCH_ALREADY_RUNNING"
  | "BATCH_NOT_RUNNING"
  | "FILE_NOT_FOUND"
  | "PERMISSION_DENIED"
  | "DISK_FULL"
  | "TEMP_DIR_FAILED"
  | "IMAGE_UNREADABLE"
  | "UNSUPPORTED_FORMAT"
  | "ANIMATED_TO_STATIC_BLOCKED"
  | "ANIMATED_WEBP_UNSUPPORTED"
  | "ENGINE_MISSING"
  | "ENGINE_FAILED"
  | "ENGINE_TIMEOUT"
  | "ENCODE_INVALID_OUTPUT"
  | "ZIP_OPEN_FAILED"
  | "ZIP_TOO_LARGE"
  | "ZIP_PATH_UNSAFE"
  | "ZIP_EMPTY"
  | "ZIP_CREATE_FAILED"
  | "PREVIEW_UNSUPPORTED"
  | "PREVIEW_TOO_LARGE"
  | "OPEN_PATH_FAILED"
  | "TRASH_FAILED"
  | "INVALID_PATH"
  | "IO_ERROR";

export interface PareError {
  code: ErrorCode;
  engine?: string;     // 关联引擎名，如 "cwebp" / "oxipng"
  detail?: string;     // 截断后的 stderr / 扩展名 / 系统短原因（≤ 2048 字节）
  retryable: boolean;  // 前端据此决定是否提示重试
}
```

> 单文件状态事件 `FileUpdate` 的失败字段同样使用 `error: PareError | null`，不再把错误文案混写进 `note`。

---

## 二、核心枚举与设置 Schema（`SettingsV2`）

```ts
export type OutputFormat = "original" | "webp" | "jpeg" | "png";
export type Preset = "photo" | "ui" | "lossless";
export type Kind = "jpeg" | "png" | "gif" | "svg" | "webp" | "other";
export type Appearance = "system" | "light" | "dark";
export type Language = "system" | "zh-CN" | "en";
export type ResizeMode = "none" | "maxWidth" | "maxHeight" | "maxEdge" | "percent";
export type ControlMode = "smart" | "pro";
export type SmartGoal = "smaller" | "original" | "compatible";
export type SmartStrength = "compact" | "balanced" | "high";

export interface FlipConfig {
  horizontal: boolean; // 左右镜像
  vertical: boolean;   // 上下镜像
}

export interface SmartConfig {
  goal: SmartGoal;         // 默认 "smaller" (WebP)
  strength: SmartStrength; // 默认 "balanced"
}

export interface ResizeConfig {
  mode: ResizeMode;
  value: number; // px（1–16384）或 percent（10–100）；绝不放大原图
}

export interface QualityOverrides {
  enabled: boolean;        // 默认 false，关闭时完全由 preset 决定
  value: number;           // 1–100，默认 85（lossy 模式下亦作质量上限）
}

export interface EngineToggles {
  oxipng: boolean;
  pngquant: boolean;
  zopflipng: boolean;
  jpegtran: boolean;
  jpegoptim: boolean;
  gifsicle: boolean;
  svgcleaner: boolean;
}

export interface SettingsV2 {
  schemaVersion: 2;
  controlMode: ControlMode;         // 默认 "smart"
  smart: SmartConfig;               // 智能模式目标与强度
  outputFormat: OutputFormat;       // 默认 "webp"（自定义模式使用）
  preset: Preset;                   // 默认 "photo"（自定义模式使用）
  lossy: boolean;                   // 默认 false；仅 original 且非 lossless 时生效
  quality: QualityOverrides;        // 默认 { enabled: false, value: 85 }
  resize: ResizeConfig;             // 默认 { mode: "none", value: 1920 }
  flip: FlipConfig;                 // 默认 { horizontal: false, vertical: false }
  engines: EngineToggles;           // 除 zopflipng 默认 false 外其余全 true
  concurrency: number;              // 1–8，默认 4
  timeoutSecs: number;              // 单引擎超时秒数 10–300，默认 60（zopflipng 默认 60）
  gifFirstFrame: boolean;           // 默认 false
  debugLog: boolean;                // 默认 false
  appearance: Appearance;           // 默认 "system"
  language: Language;               // 默认 "system"
}
```

### v1 → v2 设置迁移规则

`settings_store.rs` 读取 `settings.json` 时使用 `#[serde(default)]` 并补齐新增字段：
- 缺 `schemaVersion` 视为 v1，自动填充 `quality: { enabled: false, value: 85 }`、`resize: { mode: "none", value: 1920 }`、`timeoutSecs: 60`、`schemaVersion: 2`。
- 若 `preset === "lossless"`，归一化强制 `lossy = false` 与 `quality.enabled = false`。
- `concurrency` clamp 至 `[1, 8]`；`timeoutSecs` clamp 至 `[10, 300]`；`quality.value` clamp 至 `[1, 100]`。

---

## 三、数据模型 DTO

```ts
export type FileStatus =
  | "waiting"
  | "running"
  | "done"
  | "unchanged"
  | "first-frame"
  | "unsupported"
  | "failed"
  | "cancelled";

export interface FileRecord {
  inputPath: string;
  relativePath: string;
  inputBytes: number;
  kind: Kind;
  width: number | null;
  height: number | null;
  animated: boolean;
  hasAlpha: boolean;
  zipSessionId: string | null; // 来自解压 ZIP 时绑定会话 ID，便于统一清理
  warningCode: "ANIMATED_WEBP_PASSTHROUGH" | "JPEG_TO_PNG_LARGER" | "SVG_VECTOR_KEPT" | "RESIZE_REENCODE" | "TRANSFORM_REENCODE" | null;
  error: PareError | null;
}

export interface InspectResult {
  files: FileRecord[];
  roots: string[];
  suggestedOutput: string | null; // 仅当本次只传入一个文件夹或单个 zip 时返回
  zipSessionIds: string[];
}

export interface JobRequest {
  id: string;
  inputPath: string;
  relativePath: string;
  kind: Kind;
  animated: boolean;
  hasAlpha: boolean;
  width: number | null;
  height: number | null;
  inputBytes: number;
}

export interface BatchRequest {
  jobs: JobRequest[];
  settings: SettingsV2;
  outputDir: string;
  roots: string[];
}

export interface FileUpdate {
  batchId: number;
  id: string;
  status: FileStatus;
  outputBytes: number | null;
  outputWidth: number | null;
  outputHeight: number | null;
  deltaRatio: number | null;
  engine: string | null;       // 最后实际采用结果或转码使用的引擎名，如 "cwebp" / "oxipng"
  warningCode: string | null;
  error: PareError | null;
  outputPath: string | null;
  elapsedMs: number | null;
}

export interface EngineInfo {
  name: string;
  version: string | null;
  path: string | null;
  available: boolean;
  requiredFor: OutputFormat[];
}

export interface PreviewImage {
  mime: string;
  base64: string;
  width: number | null;
  height: number | null;
  bytes: number;
}

export interface TrashFailure {
  path: string;
  error: PareError;
}

export interface TrashResult {
  trashed: string[];
  missing: string[];
  failed: TrashFailure[];
}
```

---

## 四、Tauri 命令清单（必须同步写入 `permissions/app.toml`）

共 19 个命令（相对 v1 移除了 `engine_versions`，新增 `engine_status`、`retry_jobs`、`reveal_path`、`cleanup_zip_sessions`、`trash_outputs`）：

| 命令名 | 参数 | 返回值 | 说明 |
| :--- | :--- | :--- | :--- |
| `default_output` | 无 | `string` | 返回默认输出目录（`Documents/Pare`） |
| `inspect` | `{ paths: string[] }` | `InspectResult` | 扫描文件/目录/ZIP，返回尺寸、透明、动画标记 |
| `validate_output` | `{ output: string; roots: string[] }` | `void` / `PareError` | 校验非空、未嵌套在输入目录内、非符号链接逃逸 |
| `load_settings` | 无 | `SettingsV2` | 读取并迁移本机设置 |
| `save_settings` | `{ settings: SettingsV2 }` | `void` / `PareError` | 归一化并原子写入 `settings.json` |
| `engine_status` | 无 | `EngineInfo[]` | 启动预检与关于页使用，返回 10 个 CLI 引擎可用状态与版本 |
| `start_batch` | `{ request: BatchRequest }` | `number` (`batchId`) / `PareError` | 创建新批次、独立 `CancellationToken`，启动工作池 |
| `enqueue_jobs` | `{ batchId: number; jobs: JobRequest[] }` | `void` / `PareError` | 仅向匹配的运行中批次追加任务 |
| `retry_jobs` | `{ request: BatchRequest }` | `number` (`batchId`) / `PareError` | 等价于用失败/取消任务开新批次（命令语义清晰，便于统计与日志） |
| `cancel_batch` | `{ batchId?: number }` | `void` | 标记对应批次 `CancellationToken` 为取消，中断所有子进程并清队列 |
| `remove_waiting` | `{ batchId: number; id: string }` | `void` | 从运行中批次移除等待项 |
| `open_output` | `{ path: string }` | `void` / `PareError` | 不存在则创建目录，并用系统文件管理器打开 |
| `reveal_path` | `{ path: string }` | `void` / `PareError` | 在访达 / 资源管理器中高亮定位单个输出文件 |
| `save_copy` | `{ source: string; dest: string }` | `void` / `PareError` | 原子复制单个输出文件到指定位置 |
| `export_zip` | `{ dest: string; files: { path: string; name: string }[] }` | `void` / `PareError` | 打包所选输出为 ZIP（防重名、原子写入） |
| `read_preview` | `{ path: string }` | `PreviewImage` / `PareError` | 读取预览图（≤ 25 MB，支持 jpg/png/gif/svg/webp） |
| `read_thumbnail` | `{ path: string }` | `PreviewImage` / `PareError` | 生成 96px 缩略图 PNG（支持 jpg/png/gif/svg/webp） |
| `cleanup_zip_sessions` | `{ sessionIds: string[] }` | `void` | 清理不再引用的 ZIP 解压临时目录 |
| `trash_outputs` | `{ outputDir: string; paths: string[] }` | `TrashResult` / `PareError` | 校验路径严格位于输出根目录内（拦截符号链接与目录）后将本次输出移至系统废纸篓 / 回收站，绝不碰原图 |

---

## 五、事件清单

| 事件名 | 载荷 | 触发时机 |
| :--- | :--- | :--- |
| `file-updated` | `FileUpdate` | 任务进入 `running` 及终态（`done` / `unchanged` / `first-frame` / `failed` / `cancelled` / `unsupported`） |
| `batch-finished` | `{ batchId: number; cancelled: boolean }` | 该 `batchId` 队列清空且活跃 worker 归零时**仅发一次**（严禁旧批次污染新批次） |

> 前端严格对比 `event.batchId === activeBatchId`（终态更新与收尾事件均按 `batchId` 隔离）。
