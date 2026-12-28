import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  EVENTS,
  type BatchFinishedPayload,
  type BatchRequest,
  type EngineInfo,
  type FileUpdate,
  type InspectResult,
  type JobRequest,
  type PreviewImage,
  type SettingsV2,
  type TrashResult,
  type ZipEntry,
} from "@pare/contracts";
import { t } from "../i18n";

export function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function plain<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

export async function appVersion(): Promise<string> {
  if (!inTauri()) return "0.2.0";
  return getVersion();
}

export async function defaultOutput(): Promise<string> {
  return invoke<string>("default_output");
}

export async function inspectPaths(paths: string[]): Promise<InspectResult> {
  return invoke<InspectResult>("inspect", { paths: plain(paths) });
}

export async function validateOutput(output: string, roots: string[]): Promise<void> {
  await invoke("validate_output", { output, roots: plain(roots) });
}

export async function loadSettings(): Promise<SettingsV2> {
  return invoke<SettingsV2>("load_settings");
}

export async function saveSettings(settings: SettingsV2): Promise<void> {
  await invoke("save_settings", { settings: plain(settings) });
}

export async function engineStatus(): Promise<EngineInfo[]> {
  return invoke<EngineInfo[]>("engine_status");
}

export async function startBatch(request: BatchRequest): Promise<number> {
  return invoke<number>("start_batch", { request: plain(request) });
}

export async function enqueueJobs(batchId: number, jobs: JobRequest[]): Promise<void> {
  await invoke("enqueue_jobs", { batchId, jobs: plain(jobs) });
}

export async function retryJobs(request: BatchRequest): Promise<number> {
  return invoke<number>("retry_jobs", { request: plain(request) });
}

export async function cancelBatch(batchId?: number): Promise<void> {
  await invoke("cancel_batch", { batchId: batchId ?? null });
}

export async function removeWaiting(batchId: number, id: string): Promise<void> {
  await invoke("remove_waiting", { batchId, id });
}

export async function openOutput(path: string): Promise<void> {
  await invoke("open_output", { path });
}

export async function revealPath(path: string): Promise<void> {
  await invoke("reveal_path", { path });
}

export async function saveCopy(source: string, dest: string): Promise<void> {
  await invoke("save_copy", { source, dest });
}

export async function exportZip(dest: string, files: ZipEntry[]): Promise<void> {
  await invoke("export_zip", { dest, files: plain(files) });
}

export async function readPreview(path: string): Promise<PreviewImage> {
  return invoke<PreviewImage>("read_preview", { path });
}

export async function readThumbnail(path: string): Promise<PreviewImage> {
  return invoke<PreviewImage>("read_thumbnail", { path });
}

export async function cleanupZipSessions(sessionIds: string[]): Promise<void> {
  if (!sessionIds.length) return;
  await invoke("cleanup_zip_sessions", { sessionIds: plain(sessionIds) });
}

export async function trashOutputs(outputDir: string, paths: string[]): Promise<TrashResult> {
  return invoke<TrashResult>("trash_outputs", { outputDir, paths: plain(paths) });
}

export async function pickFiles(): Promise<string[]> {
  const selected = await open({
    multiple: true,
    filters: [
      {
        name: t("filesFilter"),
        extensions: ["jpg", "jpeg", "png", "gif", "svg", "webp", "zip"],
      },
    ],
  });
  if (!selected) return [];
  return Array.isArray(selected) ? selected : [selected];
}

export async function pickDirectory(): Promise<string | null> {
  const selected = await open({ directory: true });
  if (!selected || Array.isArray(selected)) return null;
  return selected;
}

export async function pickSave(defaultPath: string, extension: string): Promise<string | null> {
  const selected = await save({
    defaultPath,
    filters: [{ name: extension.toUpperCase(), extensions: [extension] }],
  });
  return selected ?? null;
}

export async function onDragDrop(
  handler: (event: { type: string; paths?: string[] }) => void,
): Promise<UnlistenFn> {
  const webview = getCurrentWebview();
  return webview.onDragDropEvent((event) => {
    handler(event.payload);
  });
}

export function onFileUpdated(handler: (update: FileUpdate) => void): Promise<UnlistenFn> {
  return listen<FileUpdate>(EVENTS.fileUpdated, (event) => handler(event.payload));
}

export function onBatchFinished(handler: (payload: BatchFinishedPayload) => void): Promise<UnlistenFn> {
  return listen<BatchFinishedPayload>(EVENTS.batchFinished, (event) => handler(event.payload));
}
