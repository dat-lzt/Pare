import { describe, expect, it } from "vitest";
import type { FileStatus, WarningCode } from "@pare/contracts";
import { languageSetting, locale, statusLabel, t, warningLabel } from "./index";

describe("i18n helpers", () => {
  it("switches locale and interpolates parameters", () => {
    languageSetting.value = "zh-CN";
    expect(locale.value).toBe("zh-CN");
    expect(t("summarySaved", { size: "1.2 MB" })).toBe("已省下 1.2 MB");

    languageSetting.value = "en";
    expect(locale.value).toBe("en");
    expect(t("summarySaved", { size: "1.2 MB" })).toBe("Saved 1.2 MB");
    expect(t("exportToastDone", { count: 2, name: "Pare.zip" })).toContain("Pare.zip");
  });

  it("resolves every status and warning code", () => {
    const statuses: FileStatus[] = [
      "waiting",
      "running",
      "done",
      "unchanged",
      "first-frame",
      "unsupported",
      "failed",
      "cancelled",
    ];
    const warnings: WarningCode[] = [
      "ANIMATED_WEBP_PASSTHROUGH",
      "JPEG_TO_PNG_LARGER",
      "SVG_VECTOR_KEPT",
      "RESIZE_REENCODE",
      "TRANSFORM_REENCODE",
    ];
    languageSetting.value = "zh-CN";
    for (const s of statuses) {
      expect(statusLabel(s)).not.toBe(`status.${s}`);
    }
    for (const w of warnings) {
      expect(warningLabel(w)).not.toBe(`warnings.${w}`);
    }
    expect(warningLabel(null)).toBe("");
  });
});
