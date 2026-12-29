import { defineStore } from "pinia";
import { computed, ref } from "vue";
import {
  defaultSettings,
  normalizeSettings,
  type EngineInfo,
  type FileRecord,
  type FileStatus,
  type FileUpdate,
  type JobRequest,
  type OutputMode,
  type PareError,
  type SettingsV2,
} from "@pare/contracts";
import * as api from "../lib/api";
import { formatPareError } from "../lib/errors";
import { formatBytes, fileBaseName } from "../lib/format";

export type QueueFilter = "all" | "done" | "failed";

export interface ExportToast {
  count: number;
  path: string;
  fileName: string;
  savedBytes: number;
  savedLabel: string;
}

export interface FileRow extends FileRecord {
  id: string;
  status: FileStatus;
  outputBytes: number | null;
  outputWidth: number | null;
  outputHeight: number | null;
  deltaRatio: number | null;
  outputPath: string | null;
  outputRoot: string | null;
  engine: string | null;
  elapsedMs: number | null;
}

export const useBatchStore = defineStore("batch", () => {
  const files = ref<FileRow[]>([]);
  const roots = ref<string[]>([]);
  const settings = ref<SettingsV2>(defaultSettings());
  const defaultOutputDir = ref("");
  const outputDir = ref("");
  const outputMode = ref<OutputMode>("default");
  const outputError = ref<PareError | null>(null);
  const outputErrorText = ref("");
  const running = ref(false);
  const activeBatchId = ref<number | null>(null);
  const batchOutputDirs = new Map<number, string>();
  const dragging = ref(false);
  const settingsOpen = ref(false);
  const aboutOpen = ref(false);
  const preflightDismissed = ref(false);
  const engines = ref<EngineInfo[]>([]);
  const version = ref("0.2.0");
  const desktop = ref(api.inTauri());
  const selected = ref<string[]>([]);
  const zipSessions = ref<string[]>([]);
  const queueFilter = ref<QueueFilter>("all");
  const exportToast = ref<ExportToast | null>(null);
  const lastExportedCount = ref<number | null>(null);
  const folderOpenedHint = ref(false);
  let exportToastTimer: ReturnType<typeof setTimeout> | undefined;

  const filterCounts = computed(() => {
    let done = 0;
    let failed = 0;
    for (const file of files.value) {
      if (file.status === "done" || file.status === "unchanged" || file.status === "first-frame") {
        done += 1;
      } else if (file.status === "failed" || file.status === "cancelled" || file.status === "unsupported") {
        failed += 1;
      }
    }
    return { all: files.value.length, done, failed };
  });

  const filteredFiles = computed(() => {
    if (queueFilter.value === "done") {
      return files.value.filter(
        (file) => file.status === "done" || file.status === "unchanged" || file.status === "first-frame",
      );
    }
    if (queueFilter.value === "failed") {
      return files.value.filter(
        (file) => file.status === "failed" || file.status === "cancelled" || file.status === "unsupported",
      );
    }
    return files.value;
  });

  function clearExportFeedback() {
    exportToast.value = null;
    lastExportedCount.value = null;
    folderOpenedHint.value = false;
    if (exportToastTimer) {
      clearTimeout(exportToastTimer);
      exportToastTimer = undefined;
    }
  }

  const missingEngines = computed(() => engines.value.filter((item) => !item.available));
  const engineMap = computed(() => {
    const map: Record<string, EngineInfo> = {};
    for (const info of engines.value) map[info.name] = info;
    return map;
  });

  const waitingJobs = computed(() =>
    files.value.filter((file) => file.status === "waiting" && file.kind !== "other"),
  );
  const retryableJobs = computed(() =>
    files.value.filter((file) => file.status === "failed" || file.status === "cancelled"),
  );
  const rerunnableJobs = computed(() =>
    files.value.filter(
      (file) =>
        file.kind !== "other" &&
        (file.status === "done" ||
          file.status === "unchanged" ||
          file.status === "first-frame" ||
          file.status === "failed" ||
          file.status === "cancelled"),
    ),
  );
  const hasCompletedRerunnable = computed(() =>
    rerunnableJobs.value.some(
      (file) => file.status === "done" || file.status === "unchanged" || file.status === "first-frame",
    ),
  );
  const undoableJobs = computed(() =>
    files.value.filter((file) => !!file.outputPath && file.status !== "running"),
  );
  const canStart = computed(
    () =>
      waitingJobs.value.length > 0 &&
      outputDir.value.trim() !== "" &&
      !outputError.value &&
      !running.value,
  );

  const autoHintName = computed(() =>
    outputMode.value === "autoSibling" && outputDir.value ? fileBaseName(outputDir.value) : "",
  );

  const effectiveOutputFormat = computed(() => {
    if (settings.value.controlMode === "smart") {
      if (settings.value.smart.goal === "original") return "original";
      if (settings.value.smart.goal === "compatible") return "jpeg";
      return "webp";
    }
    return settings.value.outputFormat;
  });

  const showLossy = computed(
    () => settings.value.controlMode === "pro" && settings.value.outputFormat === "original",
  );
  const jpegAlphaWarn = computed(
    () =>
      effectiveOutputFormat.value === "jpeg" &&
      files.value.some((file) => file.hasAlpha || file.kind === "svg"),
  );
  const pngFromJpegWarn = computed(
    () => effectiveOutputFormat.value === "png" && files.value.some((file) => file.kind === "jpeg"),
  );
  const animatedWebpWarn = computed(() => files.value.some((f) => f.kind === "webp" && f.animated));
  const animatedWebpFlipWarn = computed(
    () =>
      (settings.value.flip.horizontal || settings.value.flip.vertical) &&
      files.value.some((f) => f.kind === "webp" && f.animated),
  );
  const resizeOriginalWarn = computed(
    () =>
      effectiveOutputFormat.value === "original" &&
      settings.value.resize.mode !== "none" &&
      files.value.some((f) => f.kind !== "svg" && f.kind !== "other"),
  );
  const svgVectorKeptWarn = computed(
    () =>
      effectiveOutputFormat.value === "original" &&
      settings.value.resize.mode !== "none" &&
      !(settings.value.flip.horizontal || settings.value.flip.vertical) &&
      files.value.some((f) => f.kind === "svg"),
  );

  const summary = computed(() => {
    let inputTotal = 0;
    let saved = 0;
    let done = 0;
    let unchanged = 0;
    let failed = 0;
    let cancelled = 0;
    let waiting = 0;
    let larger = 0;
    let finished = 0;
    for (const file of files.value) {
      inputTotal += file.inputBytes;
      if (file.status === "done" || file.status === "first-frame") {
        done += 1;
        finished += 1;
        if (file.deltaRatio != null && file.deltaRatio < 0 && file.outputBytes != null) {
          saved += file.inputBytes - file.outputBytes;
        } else if (file.deltaRatio != null && file.deltaRatio > 0) {
          larger += 1;
        }
      } else if (file.status === "unchanged") {
        unchanged += 1;
        finished += 1;
      } else if (file.status === "failed") {
        failed += 1;
        finished += 1;
      } else if (file.status === "cancelled") {
        cancelled += 1;
        finished += 1;
      } else if (file.status === "waiting" && file.kind !== "other") {
        waiting += 1;
      }
    }
    const processableTotal = files.value.filter((f) => f.kind !== "other").length;
    const progressPct = processableTotal > 0 ? Math.round((finished / processableTotal) * 100) : 0;
    return {
      total: files.value.length,
      processableTotal,
      inputTotal,
      done,
      unchanged,
      failed,
      cancelled,
      waiting,
      larger,
      saved,
      finished,
      progressPct,
    };
  });

  function snapshotSettings(): SettingsV2 {
    return normalizeSettings(JSON.parse(JSON.stringify(settings.value)) as SettingsV2);
  }

  function toJob(file: FileRow): JobRequest {
    return {
      id: file.id,
      inputPath: file.inputPath,
      relativePath: file.relativePath,
      kind: file.kind,
      animated: file.animated,
      hasAlpha: file.hasAlpha,
      width: file.width,
      height: file.height,
      inputBytes: file.inputBytes,
    };
  }

  function setError(error: unknown) {
    if (error && typeof error === "object" && "code" in error) {
      outputError.value = error as PareError;
      outputErrorText.value = formatPareError(error);
    } else {
      outputError.value = null;
      outputErrorText.value = error ? formatPareError(error) : "";
    }
  }

  async function refreshValidation() {
    if (!desktop.value) return;
    if (!outputDir.value.trim()) {
      outputError.value = { code: "OUTPUT_DIR_EMPTY", retryable: false };
      outputErrorText.value = formatPareError(outputError.value);
      return;
    }
    try {
      await api.validateOutput(outputDir.value, roots.value);
      outputError.value = null;
      outputErrorText.value = "";
    } catch (error) {
      setError(error);
    }
  }

  async function refreshEngines() {
    if (!desktop.value) return;
    engines.value = await api.engineStatus();
  }

  async function addPaths(paths: string[]) {
    if (!desktop.value || !paths.length) return;
    const inspected = await api.inspectPaths(paths);
    const known = new Set(files.value.map((f) => f.inputPath));
    const addedForRunning: JobRequest[] = [];

    for (const file of inspected.files) {
      if (known.has(file.inputPath)) continue;
      const row: FileRow = {
        ...file,
        id: crypto.randomUUID(),
        status: file.kind === "other" ? "unsupported" : "waiting",
        outputBytes: null,
        outputWidth: null,
        outputHeight: null,
        deltaRatio: null,
        outputPath: null,
        outputRoot: null,
        engine: null,
        elapsedMs: null,
      };
      files.value.push(row);
      known.add(file.inputPath);
      if (running.value && activeBatchId.value != null && row.status === "waiting") {
        addedForRunning.push(toJob(row));
      }
    }

    if (addedForRunning.length && activeBatchId.value != null) {
      await api.enqueueJobs(activeBatchId.value, addedForRunning).catch(() => undefined);
    }

    roots.value = Array.from(new Set([...roots.value, ...inspected.roots]));
    zipSessions.value = Array.from(new Set([...zipSessions.value, ...inspected.zipSessionIds]));

    if (outputMode.value === "default" && inspected.suggestedOutput) {
      outputDir.value = inspected.suggestedOutput;
      outputMode.value = "autoSibling";
    }
    await refreshValidation();
  }

  function resetRowToWaiting(row: FileRow) {
    row.status = "waiting";
    row.outputBytes = null;
    row.outputWidth = null;
    row.outputHeight = null;
    row.deltaRatio = null;
    row.outputPath = null;
    row.outputRoot = null;
    row.engine = null;
    row.warningCode = row.kind === "webp" && row.animated ? "ANIMATED_WEBP_PASSTHROUGH" : null;
    row.error = null;
    row.elapsedMs = null;
    selected.value = selected.value.filter((item) => item !== row.id);
  }

  function applyUpdate(update: FileUpdate) {
    if (activeBatchId.value != null && update.batchId !== activeBatchId.value) return;
    const row = files.value.find((file) => file.id === update.id);
    if (!row) return;
    row.status = update.status;
    row.outputBytes = update.outputBytes;
    row.outputWidth = update.outputWidth;
    row.outputHeight = update.outputHeight;
    row.deltaRatio = update.deltaRatio;
    row.outputPath = update.outputPath;
    row.outputRoot = update.outputPath ? (batchOutputDirs.get(update.batchId) ?? outputDir.value) : null;
    row.engine = update.engine;
    row.warningCode = update.warningCode;
    row.error = update.error;
    row.elapsedMs = update.elapsedMs;
  }

  async function start(onlyId?: string) {
    if (running.value) return;
    const jobs = files.value
      .filter((file) => file.status === "waiting" && file.kind !== "other" && (!onlyId || file.id === onlyId))
      .map(toJob);
    if (!outputDir.value.trim()) {
      setError({ code: "OUTPUT_DIR_EMPTY", retryable: false });
      return;
    }
    if (!jobs.length) {
      setError({ code: "NO_PROCESSABLE_JOBS", retryable: false });
      return;
    }
    setError(null);
    clearExportFeedback();
    running.value = true;
    const targetOut = outputDir.value;
    try {
      const batchId = await api.startBatch({
        jobs,
        settings: snapshotSettings(),
        outputDir: targetOut,
        roots: roots.value,
      });
      batchOutputDirs.set(batchId, targetOut);
      activeBatchId.value = batchId;
    } catch (error) {
      running.value = false;
      activeBatchId.value = null;
      setError(error);
    }
  }

  async function rerun(onlyId?: string) {
    if (running.value) return;
    const targets = files.value.filter(
      (file) =>
        file.kind !== "other" &&
        file.status !== "running" &&
        (onlyId ? file.id === onlyId : file.status !== "waiting"),
    );
    if (!targets.length) return;
    if (!outputDir.value.trim()) {
      setError({ code: "OUTPUT_DIR_EMPTY", retryable: false });
      return;
    }
    const snapshots = targets.map((row) => ({ row, copy: { ...row } }));
    const prevSelected = [...selected.value];
    for (const row of targets) {
      resetRowToWaiting(row);
    }
    setError(null);
    clearExportFeedback();
    running.value = true;
    const targetOut = outputDir.value;
    try {
      const batchId = await api.startBatch({
        jobs: targets.map(toJob),
        settings: snapshotSettings(),
        outputDir: targetOut,
        roots: roots.value,
      });
      batchOutputDirs.set(batchId, targetOut);
      activeBatchId.value = batchId;
    } catch (error) {
      for (const { row, copy } of snapshots) {
        Object.assign(row, copy);
      }
      selected.value = prevSelected;
      running.value = false;
      activeBatchId.value = null;
      setError(error);
    }
  }

  async function undoOutputs(onlyId?: string) {
    if (running.value || !desktop.value) return;
    const targets = files.value.filter(
      (file) => !!file.outputPath && file.status !== "running" && (!onlyId || file.id === onlyId),
    );
    if (!targets.length) return;

    const groups = new Map<string, FileRow[]>();
    for (const row of targets) {
      const root = (row.outputRoot || outputDir.value).trim();
      const list = groups.get(root) ?? [];
      list.push(row);
      groups.set(root, list);
    }

    let firstFailure: PareError | null = null;
    for (const [root, rows] of groups) {
      try {
        const paths = rows.map((row) => row.outputPath as string);
        const res = await api.trashOutputs(root, paths);
        const cleared = new Set([...res.trashed, ...res.missing]);
        for (const row of rows) {
          if (row.outputPath && cleared.has(row.outputPath)) {
            resetRowToWaiting(row);
          }
        }
        if (!firstFailure && res.failed.length > 0) {
          firstFailure = res.failed[0].error;
        }
      } catch (error) {
        if (!firstFailure) {
          firstFailure =
            error && typeof error === "object" && "code" in error
              ? (error as PareError)
              : { code: "TRASH_FAILED", retryable: true };
        }
      }
    }
    setError(firstFailure);
  }

  async function retry(onlyId?: string) {
    if (running.value) return;
    const targets = files.value.filter(
      (file) =>
        (file.status === "failed" || file.status === "cancelled") &&
        (!onlyId || file.id === onlyId),
    );
    if (!targets.length) return;
    for (const row of targets) {
      row.status = "waiting";
      row.error = null;
    }
    setError(null);
    running.value = true;
    const targetOut = outputDir.value;
    try {
      const batchId = await api.retryJobs({
        jobs: targets.map(toJob),
        settings: snapshotSettings(),
        outputDir: targetOut,
        roots: roots.value,
      });
      batchOutputDirs.set(batchId, targetOut);
      activeBatchId.value = batchId;
    } catch (error) {
      running.value = false;
      activeBatchId.value = null;
      setError(error);
    }
  }

  async function cancel() {
    await api.cancelBatch(activeBatchId.value ?? undefined);
  }

  async function remove(id: string) {
    const row = files.value.find((file) => file.id === id);
    if (!row || row.status === "running") return;
    if (row.status === "waiting" && activeBatchId.value != null) {
      await api.removeWaiting(activeBatchId.value, id).catch(() => undefined);
    }
    const removedZip = row.zipSessionId;
    files.value = files.value.filter((file) => file.id !== id);
    selected.value = selected.value.filter((item) => item !== id);
    if (removedZip && !files.value.some((f) => f.zipSessionId === removedZip)) {
      zipSessions.value = zipSessions.value.filter((s) => s !== removedZip);
      await api.cleanupZipSessions([removedZip]).catch(() => undefined);
    }
  }

  async function clear() {
    if (running.value) return;
    const toClean = [...zipSessions.value];
    files.value = [];
    roots.value = [];
    selected.value = [];
    zipSessions.value = [];
    queueFilter.value = "all";
    clearExportFeedback();
    if (outputMode.value === "autoSibling") {
      outputDir.value = defaultOutputDir.value;
      outputMode.value = "default";
    }
    setError(null);
    if (desktop.value && toClean.length) {
      await api.cleanupZipSessions(toClean).catch(() => undefined);
    }
  }

  async function chooseOutput() {
    const picked = await api.pickDirectory();
    if (!picked) return;
    outputDir.value = picked;
    outputMode.value = "manual";
    await refreshValidation();
  }

  async function resetOutput() {
    outputDir.value = defaultOutputDir.value;
    outputMode.value = "default";
    await refreshValidation();
  }

  async function openOutputDir() {
    if (!outputDir.value) return;
    try {
      await api.openOutput(outputDir.value);
    } catch (error) {
      setError(error);
    }
  }

  async function revealOutputFile(id: string) {
    const row = files.value.find((f) => f.id === id);
    if (!row?.outputPath) return;
    try {
      await api.revealPath(row.outputPath);
    } catch (error) {
      setError(error);
    }
  }

  function toggleSelected(id: string, on: boolean) {
    lastExportedCount.value = null;
    selected.value = on
      ? Array.from(new Set([...selected.value, id]))
      : selected.value.filter((item) => item !== id);
  }

  function toggleAllDownloadable(on: boolean) {
    lastExportedCount.value = null;
    selected.value = on ? files.value.filter((f) => f.outputPath).map((f) => f.id) : [];
  }

  async function revealExportedZip() {
    if (!exportToast.value?.path) return;
    try {
      await api.revealPath(exportToast.value.path);
      folderOpenedHint.value = true;
    } catch (error) {
      setError(error);
    }
  }

  function dismissExportToast() {
    exportToast.value = null;
    if (exportToastTimer) {
      clearTimeout(exportToastTimer);
      exportToastTimer = undefined;
    }
  }

  async function downloadOne(id: string) {
    const file = files.value.find((item) => item.id === id);
    if (!file?.outputPath) return;
    const name = fileBaseName(file.outputPath || file.relativePath);
    const ext = name.split(".").pop() || "bin";
    const dest = await api.pickSave(name, ext);
    if (!dest) return;
    try {
      await api.saveCopy(file.outputPath, dest);
    } catch (error) {
      setError(error);
    }
  }

  async function downloadZip() {
    const chosen = files.value.filter((file) => selected.value.includes(file.id) && file.outputPath);
    if (!chosen.length) return;
    const dest = await api.pickSave("Pare.zip", "zip");
    if (!dest) return;
    try {
      await api.exportZip(
        dest,
        chosen.map((file) => ({
          path: file.outputPath as string,
          name: file.relativePath.replace(/\.[^/.]+$/, "") + "." + (file.outputPath!.split(".").pop() || "bin"),
        })),
      );
      let savedBytes = 0;
      for (const file of chosen) {
        if (file.deltaRatio != null && file.deltaRatio < 0 && file.outputBytes != null) {
          savedBytes += file.inputBytes - file.outputBytes;
        }
      }
      lastExportedCount.value = chosen.length;
      folderOpenedHint.value = false;
      exportToast.value = {
        count: chosen.length,
        path: dest,
        fileName: fileBaseName(dest),
        savedBytes,
        savedLabel: formatBytes(savedBytes),
      };
      if (exportToastTimer) clearTimeout(exportToastTimer);
      exportToastTimer = setTimeout(() => {
        exportToast.value = null;
        exportToastTimer = undefined;
      }, 9000);
    } catch (error) {
      setError(error);
    }
  }

  async function persist() {
    settings.value = snapshotSettings();
    if (!desktop.value) return;
    await api.saveSettings(settings.value).catch(() => undefined);
  }

  async function resetSettings() {
    settings.value = defaultSettings();
    await persist();
  }

  async function init() {
    desktop.value = api.inTauri();
    if (!desktop.value) {
      defaultOutputDir.value = "~/Documents/Pare";
      outputDir.value = defaultOutputDir.value;
      return;
    }
    const [loaded, defaultOut, ver, engs] = await Promise.all([
      api.loadSettings(),
      api.defaultOutput(),
      api.appVersion(),
      api.engineStatus(),
    ]);
    settings.value = normalizeSettings(loaded);
    defaultOutputDir.value = defaultOut;
    outputDir.value = defaultOut;
    outputMode.value = "default";
    version.value = ver;
    engines.value = engs;

    await api.onFileUpdated(applyUpdate);
    await api.onBatchFinished((payload) => {
      if (activeBatchId.value == null || payload.batchId === activeBatchId.value) {
        running.value = false;
      }
    });
    await api.onDragDrop((event) => {
      dragging.value = event.type === "over";
      if (event.type === "drop" && event.paths) void addPaths(event.paths);
      if (event.type === "leave") dragging.value = false;
    });
  }

  return {
    files,
    settings,
    outputDir,
    outputMode,
    outputError,
    outputErrorText,
    autoHintName,
    selected,
    queueFilter,
    filterCounts,
    filteredFiles,
    exportToast,
    lastExportedCount,
    folderOpenedHint,
    running,
    dragging,
    settingsOpen,
    aboutOpen,
    preflightDismissed,
    engines,
    engineMap,
    missingEngines,
    version,
    desktop,
    canStart,
    waitingJobs,
    retryableJobs,
    rerunnableJobs,
    hasCompletedRerunnable,
    undoableJobs,
    showLossy,
    jpegAlphaWarn,
    pngFromJpegWarn,
    animatedWebpWarn,
    animatedWebpFlipWarn,
    resizeOriginalWarn,
    svgVectorKeptWarn,
    summary,
    addPaths,
    start,
    startOne: (id: string) => start(id),
    rerun,
    rerunOne: (id: string) => rerun(id),
    undoOutputs,
    undoOne: (id: string) => undoOutputs(id),
    retry,
    retryOne: (id: string) => retry(id),
    cancel,
    remove,
    clear,
    chooseOutput,
    resetOutput,
    openOutputDir,
    revealOutputFile,
    revealExportedZip,
    dismissExportToast,
    toggleSelected,
    toggleAllDownloadable,
    downloadOne,
    downloadZip,
    persist,
    resetSettings,
    refreshEngines,
    init,
    pickFiles: async () => addPaths(await api.pickFiles()),
    pickFolder: async () => {
      const dir = await api.pickDirectory();
      if (dir) await addPaths([dir]);
    },
  };
});
