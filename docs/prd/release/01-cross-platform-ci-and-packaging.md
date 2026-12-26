# 01 · 跨平台引擎分发与 GitHub Actions 打包（v2.0）

## 一、背景

v1 的 `scripts/stage-engines.py` 依赖本机 `/Applications/ImageOptim.app` 和 Homebrew，无法在 GitHub Actions 的干净 runner 上稳定产出 macOS（Apple Silicon + Intel）与 Windows（x64）安装包。v2.0 建立统一的 `engines/manifest.json`、双模式收集脚本和 GitHub Actions 双工作流。

---

## 二、目标平台矩阵

| 平台 | Rust Target | 安装包格式 | GitHub Runner | 签名策略 |
| :--- | :--- | :--- | :--- | :--- |
| **macOS (Apple Silicon)** | `aarch64-apple-darwin` | `.dmg`（含 `.app`） | `macos-14` | 默认 ad-hoc；配置 Apple Secrets 时启用 Developer ID + Notarization |
| **macOS (Intel)** | `x86_64-apple-darwin` | `.dmg`（含 `.app`） | `macos-15-intel`（或 `macos-14` 交叉/Intel runner 探测） | 同上 |
| **Windows (x64)** | `x86_64-pc-windows-msvc` | NSIS `.exe` + `.msi` | `windows-latest` | 默认无签名；配置证书 Secrets 时启用 Authenticode |

> 说明：如 GitHub runner 标签未来演进（例如 `macos-13` 退役），可在 workflow 矩阵中调整 runner 名称而不影响打包逻辑。Linux 安装包列为后续扩展，不在本期发布矩阵内。

---

## 三、`engines/manifest.json` v2 规范

```json
{
  "schemaVersion": 2,
  "engines": [
    "oxipng",
    "pngquant",
    "zopflipng",
    "jpegtran",
    "jpegoptim",
    "cjpeg",
    "cwebp",
    "gif2webp",
    "gifsicle",
    "svgcleaner"
  ],
  "localSearchOrder": [
    "PARE_ENGINES",
    "exe_dir/engines",
    "macos_resources/engines",
    "imageoptim_macos",
    "PATH",
    "homebrew_bins"
  ],
  "targets": {
    "aarch64-apple-darwin": { "strategy": "homebrew-and-pinned", "ext": "" },
    "x86_64-apple-darwin": { "strategy": "homebrew-and-pinned", "ext": "" },
    "x86_64-pc-windows-msvc": { "strategy": "pinned-or-source", "ext": ".exe" }
  },
  "sources": { ... }
}
```

### 10 个引擎在 CI 中的确定性获取方案

| 引擎 | macOS CI (`arm64` / `x64`) | Windows CI (`x64`) |
| :--- | :--- | :--- |
| `oxipng` | GitHub Release 官方预编译 tar.gz（SHA-256 校验） | GitHub Release 官方预编译 `.zip`（SHA-256 校验） |
| `cwebp`, `gif2webp` | Homebrew `webp`（固定版本/瓶子或从官方 `libwebp` tarball 编译）+ dylib 重写 | Google 官方 `libwebp-*-windows-x64.zip`（SHA-256 校验） |
| `cjpeg`, `jpegtran` | Homebrew `mozjpeg` + dylib 重写 | vcpkg / GitHub Release 固定版本或 CI CMake 编译缓存（`actions/cache`） |
| `pngquant` | Homebrew `pngquant` + dylib 重写（或 Cargo 编译 `pngquant`） | Cargo 编译 / 官方预编译 zip 缓存 |
| `zopflipng` | CI CMake 编译 `google/zopfli`（带 `actions/cache`） | CI CMake 编译 `google/zopfli`（带 `actions/cache`） |
| `jpegoptim` | Homebrew `jpegoptim` + dylib 重写 | 固定 GitHub Release `jpegoptim-windows`（SHA-256）或 CMake 编译 |
| `gifsicle` | Homebrew `gifsicle` + dylib 重写 | 固定 Release / Chocolatey / MinGW 静态构建缓存 |
| `svgcleaner` | 官方 GitHub Release / `cargo build` 固定 tag（或记录可选） | 官方 GitHub Release / `cargo build` 固定 tag（带缓存） |

> **关键原则**：任何引擎在 `stage-engines.py --source ci` 执行完毕后，必须对**每一个**落盘二进制跑一次夹具冒烟（版本探针 + 小样图输出头校验），缺失或不兼容时 CI 直接失败并打印具体引擎名，严禁打出“缺引擎残包”。同时自动生成 `NOTICE.txt`，写明各第三方引擎名称、版本、来源与许可证提示。

---

## 四、GitHub Actions 双工作流

### 1. `.github/workflows/ci.yml`（每次 PR / push `main` / 手动触发）

- Job `frontend-check`（`ubuntu-latest`）：`pnpm install --frozen-lockfile` → `pnpm --filter @pare/desktop lint` → `vue-tsc --noEmit` → `vitest run` → `vite build`。
- Job `rust-check`（矩阵 `macos-14` + `windows-latest`）：`cargo test` + `cargo clippy -- -D warnings`（带 `Swatinem/rust-cache` 缓存）。
- Job `contract-check`：校验 `apps/desktop/src-tauri/permissions/app.toml` 与 `packages/contracts/` 中命令列表完全一致，且 `messages/zh-CN.json` 与 `messages/en.json` 键集合完全一致。

### 2. `.github/workflows/release.yml`（手动 `workflow_dispatch` + 推送 `v*` 标签）

- 矩阵三端并行构建：
  1. `macos-14` → `aarch64-apple-darwin`
  2. `macos-15-intel` → `x86_64-apple-darwin`
  3. `windows-latest` → `x86_64-pc-windows-msvc`
- 步骤：
  1. 安装 Node 20、pnpm、Rust stable + target。
  2. 运行 `python3 scripts/stage-engines.py --source ci --target <target>` 收集并冒烟验证全部引擎。
  3. 若配置了签名 Secrets（`APPLE_CERTIFICATE`、`APPLE_CERTIFICATE_PASSWORD`、`APPLE_SIGNING_IDENTITY`、`APPLE_ID`、`APPLE_PASSWORD`、`APPLE_TEAM_ID` 或 Windows `WINDOWS_CERTIFICATE`），注入 Tauri 环境变量；否则自动以 ad-hoc / unsigned 模式打包并在 Artifact 名称标注。
  4. 调用 `tauri-apps/tauri-action`（或 `pnpm --filter @pare/desktop tauri build --target <target>` + `make-dmg.sh`）产出安装包。
  5. 产出 `SHA256SUMS.txt` 并上传 GitHub Actions Artifacts；若由 `v*` 标签触发，自动创建草稿 GitHub Release 并附带各端安装包与校验和。

---

## 五、验收标准

1. `ci.yml` 与 `release.yml` 语法合法且路径全部指向 `apps/desktop/`。
2. 本地 macOS 上运行 `python3 scripts/stage-engines.py --source auto --verify` 能收集全部 10 个引擎、完成 dylib 重写、ad-hoc 签名并逐一通过冒烟测试。
3. `engines/manifest.json` 覆盖全部 3 个 target，无写死本机 `/Users/...` 绝对路径。
4. `release.yml` 支持无证书直接出包与有证书自动签名双模式，避免私库缺 Secrets 阻断构建。
