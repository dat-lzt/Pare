---
name: Pare Design System
version: 2.0.0
product: Pare (Local Image Optimizer & Single-Pass Transcoder)
platforms:
  - macos-desktop
  - windows-desktop
default_theme: system
supports_light_theme: true
supports_dark_theme: true
languages:
  - zh-CN
  - en
tokens:
  colors:
    dark:
      bg: "#090a0d"
      surface: "#101217"
      surface_raised: "#161920"
      surface_sunken: "#060709"
      hover: "#1c2029"
      border: "rgba(255, 255, 255, 0.08)"
      border_strong: "rgba(255, 255, 255, 0.16)"
      text_primary: "#f2f4f7"
      text_secondary: "#98a2b3"
      text_muted: "#667085"
      accent: "#5e6ad2"
      accent_hover: "#717ce0"
      accent_soft: "rgba(94, 106, 210, 0.16)"
      on_accent: "#ffffff"
      success: "#3dd68c"
      success_soft: "rgba(61, 214, 140, 0.12)"
      warning: "#f5a524"
      warning_soft: "rgba(245, 165, 36, 0.12)"
      danger: "#f05a5b"
      danger_soft: "rgba(240, 90, 91, 0.12)"
      info: "#58a6ff"
    light:
      bg: "#f7f8fa"
      surface: "#ffffff"
      surface_raised: "#f2f4f7"
      surface_sunken: "#eef0f4"
      hover: "#ebedf2"
      border: "rgba(15, 23, 42, 0.08)"
      border_strong: "rgba(15, 23, 42, 0.16)"
      text_primary: "#101319"
      text_secondary: "#4b5565"
      text_muted: "#7c8696"
      accent: "#4f46e5"
      accent_hover: "#4338ca"
      accent_soft: "rgba(79, 70, 229, 0.10)"
      on_accent: "#ffffff"
      success: "#12805c"
      success_soft: "rgba(18, 128, 92, 0.10)"
      warning: "#b45309"
      warning_soft: "rgba(180, 83, 9, 0.10)"
      danger: "#c92a2a"
      danger_soft: "rgba(201, 42, 42, 0.10)"
      info: "#0b69c7"
  typography:
    sans: '"Inter", -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei UI", sans-serif'
    mono: '"JetBrains Mono", ui-monospace, "SF Mono", Menlo, Consolas, monospace'
    tabular_nums: true
  radius:
    xs: "6px"
    sm: "8px"
    md: "10px"
    lg: "14px"
    pill: "9999px"
  spacing:
    base: "4px"
    topbar_height: "48px"
    actionbar_height: "56px"
    rail_width: "304px"
  window:
    default_width: "1080px"
    default_height: "720px"
    min_width: "860px"
    min_height: "580px"
---

# Pare Design System (`DESIGN.md`)

## 1. Aesthetic Philosophy — Precision Dark Utility

**Pare** is a calm, surgical, offline desktop instrument for compressing and single-pass transcoding images (inspired by the quiet clarity of **Linear** and **Raycast**). Every pixel prioritizes legible telemetry, predictable controls, and immediate drag-and-drop speed—zero marketing noise, zero heavy drop shadows, zero neon clutter.

- **Theme behavior**: Follows OS appearance by default (`system`), with in-app override (`light` / `dark`) persisted in `settings.json`.
- **Dark Mode ("Obsidian Slate")**: Deep neutral charcoal canvas (`#090a0d`), crisp hairline `1px` borders (`rgba(255,255,255,0.08)`), subtle surface stepping (`#101217` / `#161920`), restrained indigo accent (`#5e6ad2`) reserved strictly for primary CTAs, active segments, focus rings, and drag-over borders.
- **Light Mode ("Crisp Paper Tool")**: Cool neutral off-white canvas (`#f7f8fa`), pure white raised workbench panels (`#ffffff`), identical hairline hierarchy and semantic contrast ratios (WCAG AA+).

## 2. Typography & Numeric Discipline

- **Hierarchy**:
  - Brand wordmark: `14px` semibold, tight tracking (`-0.01em`).
  - Panel titles / section labels: `11px` medium uppercase/quiet secondary (`text_secondary`), `letter-spacing: 0.04em`.
  - Primary body / filenames: `13px` regular/medium, single-line truncation with full-path tooltip.
  - Telemetry / sizes / percentages / dimensions / progress counts: `12px` `mono` with `font-variant-numeric: tabular-nums`.
- **Delta coloring**:
  - Negative delta (file shrunk): `success` (`#3dd68c` dark / `#12805c` light).
  - Zero / unchanged: `text_muted`.
  - Positive delta (file grew): `warning` (`#f5a524` dark / `#b45309` light).

## 3. Spatial Layout (Single-Window Workbench)

- **Top bar (`48px`)**: Brand mark + `Pare` + subtle offline privacy pill (`Local · Offline`) on the left; `Settings` and `About` quiet icon buttons on the right. Optional slim preflight warning strip sits directly beneath only when an engine is missing.
- **Main workspace (`1fr` + `304px` right control rail)**:
  - **Left Queue Area**:
    - *Empty state*: Full-height framed dashed drop canvas with crisp icon, supported formats line (`JPEG · PNG · GIF · SVG · WebP · ZIP`), and two actions (`Add Files`, `Add Folder`).
    - *Populated state*: Compact drop-more bar + summary strip (`N files · Total · Saved · Larger warning`) + thin live progress track when running + hairline data table (`Check | Thumbnail + Path/Meta | Dimensions | Input | Result | Delta | Status | Row Actions`).
  - **Right Control Rail (`304px`)**:
    - Top mode switch: `Smart` (default, calm simplified controls) | `Pro` (full technical control).
    - **Smart mode**: Goal (`Smaller · WebP | Original | Compatible · JPEG`), Strength (`Compact | Balanced | High`), optional compact `Resize` and `Flip` (`Horizontal | Vertical` toggle buttons).
    - **Pro mode** (grouped cleanly with hairline dividers, no nested boxes inside boxes):
      1. **Output Format** (4-segment control: `Original | WebP | JPEG | PNG`)
      2. **Quality** (3-card/segment presets: `Photo | UI & Text | Lossless / Max Quality` + collapsible `Custom quality` numeric slider `1–100`)
      3. **Resize** (custom dropdown `Off | Max W | Max H | Max Edge | %` + inline numeric input with unit suffix; subtle caption `Never upscales`)
      4. **Flip / Mirror** (two compact toggle buttons: `Horizontal | Vertical`)
      5. **Lossy Optimization** (only visible when `Original` + non-`Lossless`)
      6. **Context Warnings** (quiet tinted callouts for transparent→JPEG, JPEG→PNG, animated WebP passthrough/flip block, resize/transform re-encode)
      7. **Engines** (collapsible per-format toggle switches with plain-language captions & availability dots)
- **Bottom Action Bar (`56px`)**: Output mode badge (`Default` / `Auto` / `Custom`), truncated monospace path, `Change`, `Reset` (when `Auto`/`Custom`), `Open`, `Export ZIP (N)`, `Clear`, optional `Retry failed (N)`, and single high-contrast `Start (N)` / `Cancel` primary CTA.

## 4. Key Dialogs

- **Compare Preview Dialog (`PreviewDialog`)**: Near-fullscreen modal (`92vw × 88vh`, max `1320px`) with dark neutral canvas, top diff header (`path`, `PNG → WEBP`, `1.8 MB → 420 KB · -77%`, `1920×1080 → 1280×720`, transparent badge, prev/next/close), central stage supporting `Single`, `Toggle (Space)`, and `Split Slider` modes with synchronized zoom/pan & `checker | dark | light` backdrop switcher, and compact bottom zoom bar (`-`, `%`, `+`, `Fit`, `100%`, view mode segmented control, backdrop cycle).
- **Settings Sheet**: Clean tabbed or sectioned `520px` modal covering Appearance & Language, Processing (Concurrency `1–8`, Timeout `10–300s`, Animated GIF first frame), Engines (grouped toggles + live status dots), Debug Log, and Reset to Defaults.
- **About Sheet**: `420px` modal showing app mark, dynamic version, offline privacy statement, platform/arch label, and 10-engine availability/version table.

## 5. Native Control Hygiene (WKWebView & WebView2)

- Every segmented control, switch, checkbox, and range slider uses `-webkit-appearance: none; appearance: none;` with explicit focus-visible rings (`2px` `accent`).
- Zero nested interactive containers (never place buttons inside clickable `<div>` rows).
- Subtle motion only: `120ms–160ms ease-out` transitions on hovers, tabs, progress width, and modal fades; respect `prefers-reduced-motion: reduce`.
