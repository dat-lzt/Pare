export function isMacOS(): boolean {
  if (typeof navigator === "undefined") return false;
  const ua = navigator.userAgent || "";
  const plat = (navigator as Navigator & { userAgentData?: { platform?: string } }).userAgentData?.platform || "";
  return /mac/i.test(plat) || /macintosh|mac os x/i.test(ua);
}

export function applyPlatformAttr(): "macos" | "other" {
  const plat = isMacOS() ? "macos" : "other";
  if (typeof document !== "undefined") {
    document.documentElement.dataset.platform = plat;
  }
  return plat;
}
