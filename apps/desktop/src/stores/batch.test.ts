import { createPinia, setActivePinia } from "pinia";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { defaultSettings, type BatchFinishedPayload, type FileRecord, type FileUpdate } from "@pare/contracts";

const mockApi = vi.hoisted(() => ({
  fileUpdatedCb: null as ((payload: FileUpdate) => void) | null,
  batchFinishedCb: null as ((payload: BatchFinishedPayload) => void) | null,
  dragDropCb: null as ((event: { type: string; paths?: string[] }) => void) | null,
  inTauri: vi.fn(() => true),
  loadSettings: vi.fn(async () => defaultSettings()),
  saveSettings: vi.fn(async () => undefined),
  defaultOutput: vi.fn(async () => "/tmp/PareOut"),
  appVersion: vi.fn(async () => "0.2.0"),
  engineStatus: vi.fn(async () => []),
  validateOutput: vi.fn(async () => undefined),
  inspectPaths: vi.fn(),
  startBatch: vi.fn(),
  enqueueJobs: vi.fn(async () => undefined),
  retryJobs: vi.fn(),
  cancelBatch: vi.fn(async () => undefined),
  removeWaiting: vi.fn(async () => undefined),
  openOutput: vi.fn(async () => undefined),
  revealPath: vi.fn(async () => undefined),
  saveCopy: vi.fn(async () => undefined),
  exportZip: vi.fn(async () => undefined),
  cleanupZipSessions: vi.fn(async () => undefined),
  trashOutputs: vi.fn(),
  pickFiles: vi.fn(async () => []),
  pickDirectory: vi.fn(async () => null as string | null),
  pickSave: vi.fn(async () => null as string | null),
  onFileUpdated: vi.fn(async (cb: (payload: FileUpdate) => void) => {
    mockApi.fileUpdatedCb = cb;
    return () => undefined;
  }),
  onBatchFinished: vi.fn(async (cb: (payload: BatchFinishedPayload) => void) => {
    mockApi.batchFinishedCb = cb;
    return () => undefined;
  }),
  onDragDrop: vi.fn(async (cb: (event: { type: string; paths?: string[] }) => void) => {
    mockApi.dragDropCb = cb;
    return () => undefined;
  }),
}));

vi.mock("../lib/api", () => mockApi);

import { useBatchStore } from "./batch";

function makeRecord(overrides: Partial<FileRecord>): FileRecord {
  return {
    inputPath: "/in/photo.jpg",
    relativePath: "photo.jpg",
    inputBytes: 1000,
    kind: "jpeg",
    width: 800,
    height: 600,
    animated: false,
    hasAlpha: false,
    zipSessionId: null,
    warningCode: null,
    error: null,
    ...overrides,
  };
}

describe("useBatchStore", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    mockApi.fileUpdatedCb = null;
    mockApi.batchFinishedCb = null;
    mockApi.dragDropCb = null;
    mockApi.inTauri.mockReturnValue(true);
    mockApi.loadSettings.mockResolvedValue(defaultSettings());
    mockApi.defaultOutput.mockResolvedValue("/tmp/PareOut");
    mockApi.validateOutput.mockResolvedValue(undefined);
  });

  it("manages outputMode transitions cleanly", async () => {
    const store = useBatchStore();
    await store.init();
    expect(store.outputMode).toBe("default");
    expect(store.outputDir).toBe("/tmp/PareOut");

    mockApi.inspectPaths.mockResolvedValueOnce({
      files: [makeRecord({})],
      roots: ["/in/Album"],
      suggestedOutput: "/in/Album-pare",
      zipSessionIds: [],
    });
    await store.addPaths(["/in/Album"]);
    expect(store.outputMode).toBe("autoSibling");
    expect(store.autoHintName).toBe("Album-pare");

    mockApi.pickDirectory.mockResolvedValueOnce("/custom/out");
    await store.chooseOutput();
    expect(store.outputMode).toBe("manual");
    expect(store.outputDir).toBe("/custom/out");

    mockApi.inspectPaths.mockResolvedValueOnce({
      files: [makeRecord({ inputPath: "/in/Other/a.png", relativePath: "a.png", kind: "png" })],
      roots: ["/in/Other"],
      suggestedOutput: "/in/Other-pare",
      zipSessionIds: [],
    });
    await store.addPaths(["/in/Other"]);
    expect(store.outputMode).toBe("manual");
    expect(store.outputDir).toBe("/custom/out");

    await store.resetOutput();
    expect(store.outputMode).toBe("default");
    expect(store.outputDir).toBe("/tmp/PareOut");
  });

  it("isolates stale batch events, rolls back failed rerun, and tracks queue filters", async () => {
    const store = useBatchStore();
    await store.init();

    mockApi.inspectPaths.mockResolvedValueOnce({
      files: [
        makeRecord({ inputPath: "/in/a.jpg", relativePath: "a.jpg", inputBytes: 2000 }),
        makeRecord({ inputPath: "/in/b.gif", relativePath: "b.gif", kind: "gif", animated: true }),
      ],
      roots: ["/in"],
      suggestedOutput: null,
      zipSessionIds: [],
    });
    await store.addPaths(["/in"]);
    const [a, b] = store.files;

    mockApi.startBatch.mockResolvedValueOnce(10);
    await store.start();
    expect(store.running).toBe(true);

    // Stale event from batchId=9 must be ignored
    mockApi.fileUpdatedCb?.({
      batchId: 9,
      id: a.id,
      status: "failed",
      outputBytes: null,
      outputWidth: null,
      outputHeight: null,
      deltaRatio: null,
      engine: null,
      warningCode: null,
      error: { code: "IO_ERROR", retryable: true },
      outputPath: null,
      elapsedMs: 10,
    });
    mockApi.batchFinishedCb?.({ batchId: 9, cancelled: true });
    expect(a.status).toBe("waiting");
    expect(store.running).toBe(true);

    // Active batchId=10 updates cleanly
    mockApi.fileUpdatedCb?.({
      batchId: 10,
      id: a.id,
      status: "done",
      outputBytes: 500,
      outputWidth: 800,
      outputHeight: 600,
      deltaRatio: -0.75,
      engine: "cwebp",
      warningCode: null,
      error: null,
      outputPath: "/tmp/PareOut/a.webp",
      elapsedMs: 42,
    });
    mockApi.fileUpdatedCb?.({
      batchId: 10,
      id: b.id,
      status: "failed",
      outputBytes: null,
      outputWidth: null,
      outputHeight: null,
      deltaRatio: null,
      engine: null,
      warningCode: null,
      error: { code: "ANIMATED_TO_STATIC_BLOCKED", retryable: false },
      outputPath: null,
      elapsedMs: 5,
    });
    mockApi.batchFinishedCb?.({ batchId: 10, cancelled: false });
    expect(store.running).toBe(false);
    expect(store.filterCounts).toEqual({ all: 2, done: 1, failed: 1 });
    store.queueFilter = "done";
    expect(store.filteredFiles.map((f) => f.id)).toEqual([a.id]);
    store.queueFilter = "failed";
    expect(store.filteredFiles.map((f) => f.id)).toEqual([b.id]);

    // Rerun rollback restores row snapshot and selection
    store.toggleSelected(a.id, true);
    mockApi.startBatch.mockRejectedValueOnce({ code: "PERMISSION_DENIED", retryable: false });
    await store.rerunOne(a.id);
    expect(a.status).toBe("done");
    expect(a.outputPath).toBe("/tmp/PareOut/a.webp");
    expect(store.selected).toEqual([a.id]);
    expect(store.running).toBe(false);
    expect(store.outputError?.code).toBe("PERMISSION_DENIED");
  });

  it("handles export toast, reveal state, undo grouping, and zip session cleanup", async () => {
    const store = useBatchStore();
    await store.init();

    mockApi.inspectPaths.mockResolvedValueOnce({
      files: [makeRecord({ inputPath: "/tmp/zip1/c.jpg", relativePath: "c.jpg", inputBytes: 1000, zipSessionId: "zip-1" })],
      roots: ["/tmp/zip1"],
      suggestedOutput: null,
      zipSessionIds: ["zip-1"],
    });
    await store.addPaths(["/in/pack.zip"]);
    const row = store.files[0];

    mockApi.startBatch.mockResolvedValueOnce(1);
    await store.start();
    mockApi.fileUpdatedCb?.({
      batchId: 1,
      id: row.id,
      status: "done",
      outputBytes: 300,
      outputWidth: 800,
      outputHeight: 600,
      deltaRatio: -0.7,
      engine: "cwebp",
      warningCode: null,
      error: null,
      outputPath: "/tmp/PareOut/c.webp",
      elapsedMs: 20,
    });
    mockApi.batchFinishedCb?.({ batchId: 1, cancelled: false });

    store.toggleSelected(row.id, true);
    mockApi.pickSave.mockResolvedValueOnce("/tmp/export/out.zip");
    await store.downloadZip();
    expect(store.exportToast?.count).toBe(1);
    expect(store.exportToast?.fileName).toBe("out.zip");
    expect(store.exportToast?.savedBytes).toBe(700);
    expect(store.lastExportedCount).toBe(1);

    await store.revealExportedZip();
    expect(mockApi.revealPath).toHaveBeenCalledWith("/tmp/export/out.zip");
    expect(store.folderOpenedHint).toBe(true);

    mockApi.trashOutputs.mockResolvedValueOnce({
      trashed: ["/tmp/PareOut/c.webp"],
      missing: [],
      failed: [],
    });
    await store.undoOne(row.id);
    expect(row.status).toBe("waiting");
    expect(row.outputPath).toBeNull();

    await store.remove(row.id);
    expect(mockApi.cleanupZipSessions).toHaveBeenCalledWith(["zip-1"]);
  });
});
