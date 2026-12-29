import { beforeEach, describe, expect, it } from "vitest";
import type { ErrorCode } from "@pare/contracts";
import { languageSetting } from "../i18n";
import { formatPareError } from "./errors";

const ALL_ERROR_CODES: ErrorCode[] = [
  "OUTPUT_DIR_EMPTY",
  "OUTPUT_NESTED_IN_INPUT",
  "OUTPUT_PATH_ESCAPE",
  "NO_PROCESSABLE_JOBS",
  "BATCH_ALREADY_RUNNING",
  "BATCH_NOT_RUNNING",
  "FILE_NOT_FOUND",
  "PERMISSION_DENIED",
  "DISK_FULL",
  "TEMP_DIR_FAILED",
  "IMAGE_UNREADABLE",
  "UNSUPPORTED_FORMAT",
  "ANIMATED_TO_STATIC_BLOCKED",
  "ANIMATED_WEBP_UNSUPPORTED",
  "ENGINE_MISSING",
  "ENGINE_FAILED",
  "ENGINE_TIMEOUT",
  "ENCODE_INVALID_OUTPUT",
  "ZIP_OPEN_FAILED",
  "ZIP_TOO_LARGE",
  "ZIP_PATH_UNSAFE",
  "ZIP_EMPTY",
  "ZIP_CREATE_FAILED",
  "PREVIEW_UNSUPPORTED",
  "PREVIEW_TOO_LARGE",
  "OPEN_PATH_FAILED",
  "TRASH_FAILED",
  "INVALID_PATH",
  "IO_ERROR",
];

describe("formatPareError", () => {
  beforeEach(() => {
    languageSetting.value = "zh-CN";
  });

  it("maps every ErrorCode in both zh-CN and en without raw fallback keys", () => {
    for (const lang of ["zh-CN", "en"] as const) {
      languageSetting.value = lang;
      for (const code of ALL_ERROR_CODES) {
        const msg = formatPareError({ code, engine: "cwebp", detail: ".bmp", retryable: false });
        expect(msg.trim().length).toBeGreaterThan(0);
        expect(msg).not.toBe(`errors.${code}`);
      }
    }
  });

  it("interpolates engine and detail and falls back for generic errors", () => {
    expect(formatPareError({ code: "ENGINE_FAILED", engine: "oxipng", retryable: true })).toContain("oxipng");
    expect(formatPareError({ code: "UNSUPPORTED_FORMAT", detail: ".bmp", retryable: false })).toContain(".bmp");
    expect(formatPareError(new Error("boom"))).toBe("boom");
    expect(formatPareError("plain")).toBe("plain");
  });
});
