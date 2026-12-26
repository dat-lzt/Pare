import { describe, expect, it } from "vitest";
import { formatBytes, formatDelta, formatDimChange, fileBaseName, fileExtUpper } from "./format";

describe("format helpers", () => {
  it("formats bytes using 1024 units", () => {
    expect(formatBytes(null)).toBe("—");
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(2 * 1024 * 1024)).toBe("2.0 MB");
  });

  it("formats deltas accurately", () => {
    expect(formatDelta(null)).toBe("—");
    expect(formatDelta(-0.424)).toBe("-42%");
    expect(formatDelta(0)).toBe("0%");
    expect(formatDelta(0.156)).toBe("+16%");
  });

  it("formats dimension changes and cross-platform basenames", () => {
    expect(formatDimChange(2400, 1600, 1600, 1067)).toBe("2400×1600 → 1600×1067");
    expect(formatDimChange(800, 600, 800, 600)).toBe("800×600");
    expect(fileBaseName("C:\\Users\\demo\\cover.JPG")).toBe("cover.JPG");
    expect(fileExtUpper("folder/cover.webp")).toBe("WEBP");
  });
});
