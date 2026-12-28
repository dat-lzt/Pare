export const COMMANDS = [
  "default_output",
  "inspect",
  "validate_output",
  "load_settings",
  "save_settings",
  "engine_status",
  "start_batch",
  "enqueue_jobs",
  "retry_jobs",
  "cancel_batch",
  "remove_waiting",
  "open_output",
  "reveal_path",
  "save_copy",
  "export_zip",
  "read_preview",
  "read_thumbnail",
  "cleanup_zip_sessions",
  "trash_outputs",
] as const;

export type CommandName = (typeof COMMANDS)[number];

export const EVENTS = {
  fileUpdated: "file-updated",
  batchFinished: "batch-finished",
} as const;

export type OutputFormat = "original" | "webp" | "jpeg" | "png";
export type Preset = "photo" | "ui" | "lossless";
export type Kind = "jpeg" | "png" | "gif" | "svg" | "webp" | "other";
export type Appearance = "system" | "light" | "dark";
export type Language = "system" | "zh-CN" | "en";
export type ResizeMode = "none" | "maxWidth" | "maxHeight" | "maxEdge" | "percent";
export type ControlMode = "smart" | "pro";
export type SmartGoal = "smaller" | "original" | "compatible";
export type SmartStrength = "compact" | "balanced" | "high";

export type FileStatus =
  | "waiting"
  | "running"
  | "done"
  | "unchanged"
  | "first-frame"
  | "unsupported"
  | "failed"
  | "cancelled";

export type WarningCode =
  | "ANIMATED_WEBP_PASSTHROUGH"
  | "JPEG_TO_PNG_LARGER"
  | "SVG_VECTOR_KEPT"
  | "RESIZE_REENCODE"
  | "TRANSFORM_REENCODE";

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
  engine?: string | null;
  detail?: string | null;
  retryable: boolean;
}

export interface FlipConfig {
  horizontal: boolean;
  vertical: boolean;
}

export interface SmartConfig {
  goal: SmartGoal;
  strength: SmartStrength;
}

export interface ResizeConfig {
  mode: ResizeMode;
  value: number;
}

export interface QualityOverrides {
  enabled: boolean;
  value: number;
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

export type EngineKey = keyof EngineToggles;

export interface SettingsV2 {
  schemaVersion: 2;
  controlMode: ControlMode;
  smart: SmartConfig;
  outputFormat: OutputFormat;
  preset: Preset;
  lossy: boolean;
  quality: QualityOverrides;
  resize: ResizeConfig;
  flip: FlipConfig;
  engines: EngineToggles;
  concurrency: number;
  timeoutSecs: number;
  gifFirstFrame: boolean;
  debugLog: boolean;
  appearance: Appearance;
  language: Language;
}

export interface FileRecord {
  inputPath: string;
  relativePath: string;
  inputBytes: number;
  kind: Kind;
  width: number | null;
  height: number | null;
  animated: boolean;
  hasAlpha: boolean;
  zipSessionId: string | null;
  warningCode: WarningCode | null;
  error: PareError | null;
}

export interface InspectResult {
  files: FileRecord[];
  roots: string[];
  suggestedOutput: string | null;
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
  engine: string | null;
  warningCode: WarningCode | null;
  error: PareError | null;
  outputPath: string | null;
  elapsedMs: number | null;
}

export interface BatchFinishedPayload {
  batchId: number;
  cancelled: boolean;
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

export interface ZipEntry {
  path: string;
  name: string;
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

export type OutputMode = "default" | "autoSibling" | "manual";

export function defaultSettings(): SettingsV2 {
  return {
    schemaVersion: 2,
    controlMode: "smart",
    smart: { goal: "smaller", strength: "balanced" },
    outputFormat: "webp",
    preset: "photo",
    lossy: false,
    quality: { enabled: false, value: 85 },
    resize: { mode: "none", value: 1920 },
    flip: { horizontal: false, vertical: false },
    engines: {
      oxipng: true,
      pngquant: true,
      zopflipng: false,
      jpegtran: true,
      jpegoptim: true,
      gifsicle: true,
      svgcleaner: true,
    },
    concurrency: 4,
    timeoutSecs: 60,
    gifFirstFrame: false,
    debugLog: false,
    appearance: "system",
    language: "system",
  };
}

export function normalizeSettings(raw: Partial<SettingsV2> | null | undefined): SettingsV2 {
  const base = defaultSettings();
  const next: SettingsV2 = {
    ...base,
    ...raw,
    schemaVersion: 2,
    smart: {
      ...base.smart,
      ...(raw?.smart ?? {}),
    },
    quality: {
      ...base.quality,
      ...(raw?.quality ?? {}),
    },
    resize: {
      ...base.resize,
      ...(raw?.resize ?? {}),
    },
    flip: {
      ...base.flip,
      ...(raw?.flip ?? {}),
    },
    engines: {
      ...base.engines,
      ...(raw?.engines ?? {}),
    },
  };
  next.concurrency = Math.min(8, Math.max(1, Math.round(next.concurrency || 4)));
  next.timeoutSecs = Math.min(300, Math.max(10, Math.round(next.timeoutSecs || 60)));
  next.quality.value = Math.min(100, Math.max(1, Math.round(next.quality.value || 85)));
  if (next.resize.mode === "percent") {
    next.resize.value = Math.min(100, Math.max(10, Math.round(next.resize.value || 100)));
  } else {
    next.resize.value = Math.min(16384, Math.max(1, Math.round(next.resize.value || 1920)));
  }
  if (next.preset === "lossless") {
    next.lossy = false;
    next.quality.enabled = false;
  }
  return next;
}

export function isPareError(value: unknown): value is PareError {
  return (
    typeof value === "object" &&
    value !== null &&
    "code" in value &&
    typeof (value as { code: unknown }).code === "string"
  );
}
