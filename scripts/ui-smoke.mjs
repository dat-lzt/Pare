#!/usr/bin/env node
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const DIST_DIR = path.join(ROOT, "apps/desktop/dist");
const OUT_DIR = process.env.UI_SMOKE_OUT || path.join(ROOT, "tmp/ui-smoke");

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".json": "application/json",
};

const REAL_10_ENGINES = [
  "oxipng",
  "pngquant",
  "zopflipng",
  "jpegtran",
  "jpegoptim",
  "cjpeg",
  "cwebp",
  "gif2webp",
  "gifsicle",
  "svgcleaner",
];

const FAKE_ENGINES = ["svgo", "avifenc", "cjxl", "magick", "mozjpeg"];

function findChrome() {
  const candidates = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
  ];
  return candidates.find((p) => fs.existsSync(p));
}

function startStaticServer() {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      const urlPath = (req.url || "/").split("?")[0];
      if (urlPath === "/favicon.ico") {
        res.writeHead(204);
        res.end();
        return;
      }
      const rel = urlPath === "/" ? "/index.html" : urlPath;
      const target = path.join(DIST_DIR, rel);
      if (!target.startsWith(DIST_DIR) || !fs.existsSync(target) || fs.statSync(target).isDirectory()) {
        res.writeHead(404);
        res.end("Not found");
        return;
      }
      const ext = path.extname(target);
      res.writeHead(200, { "Content-Type": MIME[ext] || "application/octet-stream" });
      fs.createReadStream(target).pipe(res);
    });
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const addr = server.address();
      resolve({ server, url: `http://127.0.0.1:${addr.port}/` });
    });
  });
}

function buildMockInitScript() {
  // Valid minimal SVG data URL base64 for thumbnails & preview images
  const svgOrig = `<svg xmlns="http://www.w3.org/2000/svg" width="800" height="533" viewBox="0 0 800 533"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#2c3e80"/><stop offset="100%" stop-color="#141826"/></linearGradient></defs><rect width="800" height="533" fill="url(#g)"/><circle cx="560" cy="180" r="85" fill="#f5a524"/><path d="M0 420 Q240 290 480 390 T800 350 L800 533 L0 533Z" fill="#3dd68c" opacity="0.85"/><rect x="70" y="90" width="220" height="120" rx="16" fill="#191d2b" stroke="#5e6ad2" stroke-width="3"/></svg>`;
  const svgOut = `<svg xmlns="http://www.w3.org/2000/svg" width="800" height="533" viewBox="0 0 800 533"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0%" stop-color="#354896"/><stop offset="100%" stop-color="#121624"/></linearGradient></defs><rect width="800" height="533" fill="url(#g)"/><circle cx="560" cy="180" r="85" fill="#f5a524"/><path d="M0 420 Q240 290 480 390 T800 350 L800 533 L0 533Z" fill="#3dd68c" opacity="0.85"/></svg>`;

  return `
    (() => {
      const listeners = new Map();
      const callbacks = new Map();
      let cbSeq = 1;
      let listenerSeq = 1;
      let currentSettings = {
        schemaVersion: 2,
        controlMode: "pro",
        smart: { goal: "smaller", strength: "balanced" },
        outputFormat: "webp",
        preset: "photo",
        lossy: false,
        quality: { enabled: false, value: 85 },
        resize: { mode: "maxEdge", value: 1600 },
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
        appearance: "dark",
        language: "zh-CN",
      };

      const sampleFiles = [
        { inputPath: "/in/活动/封面.jpg", relativePath: "活动/封面.jpg", inputBytes: 4800000, kind: "jpeg", width: 2400, height: 1600, animated: false, hasAlpha: false, zipSessionId: null, warningCode: null, error: null },
        { inputPath: "/in/界面/图标.png", relativePath: "界面/图标.png", inputBytes: 240000, kind: "png", width: 512, height: 512, animated: false, hasAlpha: true, zipSessionId: null, warningCode: null, error: null },
        { inputPath: "/in/海报/大图.png", relativePath: "海报/大图.png", inputBytes: 5600000, kind: "png", width: 3840, height: 2160, animated: false, hasAlpha: true, zipSessionId: null, warningCode: null, error: null },
        { inputPath: "/in/导出/封面.jpg", relativePath: "导出/封面.jpg", inputBytes: 240000, kind: "jpeg", width: 1200, height: 800, animated: false, hasAlpha: false, zipSessionId: null, warningCode: "JPEG_TO_PNG_LARGER", error: null },
        { inputPath: "/in/界面/旧图.jpg", relativePath: "界面/旧图.jpg", inputBytes: 82000, kind: "jpeg", width: 1200, height: 800, animated: false, hasAlpha: false, zipSessionId: null, warningCode: null, error: null },
        { inputPath: "/in/演示/动画.gif", relativePath: "演示/动画.gif", inputBytes: 910000, kind: "gif", width: 480, height: 320, animated: true, hasAlpha: false, zipSessionId: null, warningCode: null, error: null },
      ];

      const sampleEngines = [
        { name: "oxipng", version: "9.1.4", path: "/app/engines/oxipng", available: true, requiredFor: ["original", "png"] },
        { name: "pngquant", version: "3.0.3", path: "/app/engines/pngquant", available: true, requiredFor: ["original", "png"] },
        { name: "zopflipng", version: "1.0.3", path: "/app/engines/zopflipng", available: true, requiredFor: ["original", "png"] },
        { name: "jpegtran", version: "9f", path: "/app/engines/jpegtran", available: true, requiredFor: ["original", "jpeg"] },
        { name: "jpegoptim", version: "1.5.5", path: "/app/engines/jpegoptim", available: true, requiredFor: ["original", "jpeg"] },
        { name: "cjpeg", version: "3.0.3", path: "/app/engines/cjpeg", available: true, requiredFor: ["jpeg"] },
        { name: "cwebp", version: "1.5.0", path: "/app/engines/cwebp", available: true, requiredFor: ["webp"] },
        { name: "gif2webp", version: "1.5.0", path: "/app/engines/gif2webp", available: true, requiredFor: ["webp"] },
        { name: "gifsicle", version: "1.95", path: "/app/engines/gifsicle", available: true, requiredFor: ["original", "gif"] },
        { name: "svgcleaner", version: null, path: null, available: false, requiredFor: ["original", "svg"] },
      ];

      const origB64 = btoa(unescape(encodeURIComponent(${JSON.stringify(svgOrig)})));
      const outB64 = btoa(unescape(encodeURIComponent(${JSON.stringify(svgOut)})));

      function emit(eventName, payload) {
        const list = listeners.get(eventName) || [];
        for (const item of list) {
          const cb = callbacks.get(item.handler);
          if (cb) cb({ event: eventName, id: item.id, payload });
        }
      }

      window.__PARE_SMOKE__ = { emit };

      window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
        unregisterListener(eventName, id) {
          const list = listeners.get(eventName) || [];
          listeners.set(eventName, list.filter((x) => x.id !== id));
        },
      };

      window.__TAURI_INTERNALS__ = {
        metadata: {
          currentWindow: { label: "main" },
          currentWebview: { label: "main" },
        },
        convertFileSrc(p) { return p; },
        transformCallback(fn) {
          const id = cbSeq++;
          callbacks.set(id, fn);
          return id;
        },
        unregisterCallback(id) {
          callbacks.delete(id);
        },
        async invoke(cmd, args = {}) {
          if (cmd === "plugin:event|listen") {
            const id = listenerSeq++;
            const list = listeners.get(args.event) || [];
            list.push({ id, handler: args.handler });
            listeners.set(args.event, list);
            return id;
          }
          if (cmd === "plugin:event|unlisten") {
            const list = listeners.get(args.event) || [];
            listeners.set(args.event, list.filter((x) => x.id !== args.eventId));
            return null;
          }
          if (cmd === "plugin:app|version") return "0.2.0";
          if (cmd === "plugin:dialog|open") return args?.options?.directory ? "/in/活动" : ["/in/活动/封面.jpg"];
          if (cmd === "plugin:dialog|save") return "/out/活动-pare.zip";
          if (cmd === "default_output") return "/Users/demo/Documents/Pare";
          if (cmd === "load_settings") return structuredClone(currentSettings);
          if (cmd === "save_settings") {
            currentSettings = structuredClone(args.settings);
            return null;
          }
          if (cmd === "engine_status") return sampleEngines;
          if (cmd === "validate_output") return null;
          if (cmd === "inspect") {
            return {
              files: sampleFiles,
              roots: ["/in"],
              suggestedOutput: "/in/活动-pare",
              zipSessionIds: [],
            };
          }
          if (cmd === "start_batch" || cmd === "retry_jobs") {
            const bid = 1;
            const jobs = args.request.jobs;
            setTimeout(() => {
              const results = [
                { status: "done", outputBytes: 1100000, outputWidth: 1600, outputHeight: 1067, deltaRatio: -0.77, engine: "cwebp", warningCode: null, error: null, outputPath: "/out/活动/封面.webp" },
                { status: "done", outputBytes: 118000, outputWidth: 512, outputHeight: 512, deltaRatio: -0.51, engine: "oxipng", warningCode: null, error: null, outputPath: "/out/界面/图标.png" },
                { status: "done", outputBytes: 1400000, outputWidth: 1600, outputHeight: 900, deltaRatio: -0.75, engine: "cwebp", warningCode: null, error: null, outputPath: "/out/海报/大图.webp" },
                { status: "done", outputBytes: 510000, outputWidth: 1200, outputHeight: 800, deltaRatio: 1.12, engine: "oxipng", warningCode: "JPEG_TO_PNG_LARGER", error: null, outputPath: "/out/导出/封面.png" },
                { status: "unchanged", outputBytes: 82000, outputWidth: 1200, outputHeight: 800, deltaRatio: 0, engine: "jpegtran", warningCode: null, error: null, outputPath: "/out/界面/旧图.jpg" },
                { status: "failed", outputBytes: null, outputWidth: null, outputHeight: null, deltaRatio: null, engine: null, warningCode: null, error: { code: "ANIMATED_TO_STATIC_BLOCKED", retryable: true }, outputPath: null },
              ];
              jobs.forEach((job, idx) => {
                const r = results[idx % results.length];
                emit("file-updated", { batchId: bid, id: job.id, elapsedMs: 40 + idx * 12, ...r });
              });
              emit("batch-finished", { batchId: bid, cancelled: false });
            }, 30);
            return bid;
          }
          if (cmd === "cancel_batch" || cmd === "remove_waiting" || cmd === "enqueue_jobs" || cmd === "open_output" || cmd === "reveal_path" || cmd === "save_copy" || cmd === "export_zip" || cmd === "cleanup_zip_sessions") {
            return null;
          }
          if (cmd === "trash_outputs") {
            return { trashed: args.paths || [], missing: [], failed: [] };
          }
          if (cmd === "read_thumbnail" || cmd === "read_preview") {
            const isOut = String(args.path || "").startsWith("/out/");
            return {
              mime: "image/svg+xml",
              base64: isOut ? outB64 : origB64,
              width: 800,
              height: 533,
              bytes: 1024,
            };
          }
          throw new Error("Unhandled mock invoke: " + cmd);
        },
      };
    })();
  `;
}

async function assertNoOverflow(page, label) {
  const stats = await page.evaluate(() => {
    const doc = document.documentElement;
    const shell = document.querySelector(".shell");
    const topbar = document.querySelector(".topbar");
    const brand = document.querySelector(".brand")?.getBoundingClientRect();
    const nav = document.querySelector(".nav-pill")?.getBoundingClientRect();
    const status = document.querySelector(".status-chip")?.getBoundingClientRect();
    const navOverlap = Boolean(
      brand && nav && status && (brand.right > nav.left + 1 || nav.right > status.left + 1),
    );
    const rail = document.querySelector(".control-rail")?.getBoundingClientRect();
    const firstRailSection = document.querySelector(".control-rail .rail-section")?.getBoundingClientRect();
    const railClippedTop = Boolean(rail && firstRailSection && firstRailSection.top < rail.top - 1);
    return {
      overflowX: doc.scrollWidth > doc.clientWidth + 1,
      scrollW: doc.scrollWidth,
      clientW: doc.clientWidth,
      shellOverflowX: shell ? shell.scrollWidth > shell.clientWidth + 1 : false,
      topbarOverflowX: topbar ? topbar.scrollWidth > topbar.clientWidth + 1 : false,
      navOverlap,
      railClippedTop,
    };
  });
  if (stats.overflowX || stats.shellOverflowX || stats.topbarOverflowX || stats.navOverlap || stats.railClippedTop) {
    throw new Error(`Layout check failed at ${label}: ${JSON.stringify(stats)}`);
  }
}

async function main() {
  if (!fs.existsSync(path.join(DIST_DIR, "index.html"))) {
    throw new Error("apps/desktop/dist missing; run `pnpm --filter @pare/desktop build` first.");
  }
  fs.mkdirSync(OUT_DIR, { recursive: true });
  const executablePath = findChrome();
  const { server, url } = await startStaticServer();
  const launchOpts = executablePath ? { executablePath, headless: true } : { channel: "chrome", headless: true };
  const browser = await chromium.launch(launchOpts);
  const errors = [];

  try {
    const context = await browser.newContext({ viewport: { width: 1080, height: 720 }, deviceScaleFactor: 1 });
    await context.addInitScript(buildMockInitScript());
    const page = await context.newPage();
    page.on("pageerror", (err) => errors.push(`pageerror: ${err.message}`));
    page.on("console", (msg) => {
      if (msg.type() === "error") errors.push(`console.error: ${msg.text()}`);
    });

    await page.goto(url, { waitUntil: "networkidle" });
    await page.waitForSelector(".drop-empty");
    await assertNoOverflow(page, "W1-dark-1080x720");
    await page.screenshot({ path: path.join(OUT_DIR, "w1-empty-dark-1080x720.png") });

    // 860x580 min window check
    await page.setViewportSize({ width: 860, height: 580 });
    await page.waitForTimeout(120);
    await assertNoOverflow(page, "W1-dark-860x580");
    await page.screenshot({ path: path.join(OUT_DIR, "w1-empty-dark-860x580.png") });
    await page.setViewportSize({ width: 1080, height: 720 });

    // W1b drag-over highlight + rule pill
    await page.evaluate(() => window.__PARE_SMOKE__.emit("tauri://drag-over", { position: { x: 200, y: 200 } }));
    await page.waitForSelector(".drop-rule-pill");
    await page.screenshot({ path: path.join(OUT_DIR, "w1b-drag-hover-dark-1080x720.png") });
    await page.evaluate(() => window.__PARE_SMOKE__.emit("tauri://drag-leave", {}));

    // Populate queue & run batch -> W3 completed
    await page.getByRole("button", { name: "选择文件", exact: true }).click();
    await page.waitForSelector(".queue-row");
    await page.getByRole("button", { name: /开始处理/ }).click();
    await page.waitForSelector(".delta-pill");
    await page.waitForTimeout(150);
    await assertNoOverflow(page, "W3-dark-1080x720");
    const w3Text = await page.textContent("body");
    for (const token of ["全部 6", "完成 5", "失败 1", "撤销 (5)", "重跑 (6)", "2400×1600 → 1600×1067"]) {
      if (!w3Text?.includes(token)) throw new Error(`Missing expected W3 text: ${token}`);
    }
    await page.screenshot({ path: path.join(OUT_DIR, "w3-completed-dark-1080x720.png") });

    // Hover first row to reveal secondary actions
    await page.locator(".queue-row").first().hover();
    await page.waitForTimeout(100);
    await page.locator(".queue-row").first().locator(".row-secondary-actions button").first().waitFor({ state: "visible" });
    await page.screenshot({ path: path.join(OUT_DIR, "w3-hover-dark-1080x720.png") });

    // W3b export ZIP toast + reveal
    await page.locator(".queue-row").first().locator('input[type="checkbox"]').check();
    await page.getByRole("button", { name: /导出 ZIP \(1\)/ }).click();
    await page.waitForSelector(".export-toast");
    await page.locator(".export-toast-btn").click();
    await page.waitForTimeout(80);
    await page.screenshot({ path: path.join(OUT_DIR, "w3b-export-done-dark-1080x720.png") });
    await page.locator(".export-toast-close").click();

    // W4 compare preview modal (4 modes + 1:1)
    await page.locator(".queue-row").first().getByRole("button", { name: "对比", exact: true }).click();
    await page.waitForSelector(".preview-sheet");
    await page.waitForTimeout(150);
    const w4Text = await page.locator(".preview-sheet").textContent();
    for (const token of ["单图", "切换", "分屏", "并排", "适应", "1:1", "棋盘格"]) {
      if (!w4Text?.includes(token)) throw new Error(`Missing expected W4 text: ${token}`);
    }
    await page.screenshot({ path: path.join(OUT_DIR, "w4-preview-split-dark-1080x720.png") });
    await page.keyboard.press("Escape");

    // W5 Settings -> check 7 real engine toggles + switch theme to Light
    await page.locator(".nav-pill").getByRole("button", { name: "设置", exact: true }).click();
    await page.waitForSelector(".sheet-settings");
    const settingsText = await page.locator(".sheet-settings").textContent();
    for (const fake of FAKE_ENGINES) {
      if (settingsText?.includes(fake)) throw new Error(`Fake engine found in Settings: ${fake}`);
    }
    await page.screenshot({ path: path.join(OUT_DIR, "w5-settings-dark-1080x720.png") });
    await page.locator(".sheet-settings").getByRole("button", { name: "浅色", exact: true }).click();
    await page.locator(".sheet-settings").getByRole("button", { name: "完成", exact: true }).click();
    await page.waitForTimeout(120);
    await assertNoOverflow(page, "W3-light-1080x720");
    await page.screenshot({ path: path.join(OUT_DIR, "w3-completed-light-1080x720.png") });

    // W5 About -> verify exact 10 real engines, zero fake names
    await page.locator(".nav-pill").getByRole("button", { name: "关于", exact: true }).click();
    await page.waitForSelector(".sheet-about");
    const aboutText = await page.locator(".sheet-about").textContent();
    for (const eng of REAL_10_ENGINES) {
      if (!aboutText?.includes(eng)) throw new Error(`Missing real engine in About: ${eng}`);
    }
    for (const fake of FAKE_ENGINES) {
      if (aboutText?.includes(fake)) throw new Error(`Fake engine found in About: ${fake}`);
    }
    await page.screenshot({ path: path.join(OUT_DIR, "w5-about-light-1080x720.png") });
    await page.keyboard.press("Escape");

    // Dismiss preflight banner and verify bottom action bar stays fixed 56px height
    await page.locator(".preflight-bar").getByRole("button", { name: "知道了" }).click();
    await page.waitForTimeout(80);
    const barH = await page.locator(".actionbar").evaluate((el) => el.getBoundingClientRect().height);
    if (Math.abs(barH - 56) > 2) {
      throw new Error(`Actionbar height stretched after dismissing preflight banner: ${barH}px`);
    }
    await assertNoOverflow(page, "W3-light-no-banner");

    if (errors.length > 0) {
      throw new Error(`Console/page errors detected:\n${errors.join("\n")}`);
    }
    console.log(`UI smoke OK: all assertions passed. Screenshots saved to ${OUT_DIR}`);
  } finally {
    await browser.close();
    server.close();
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});
