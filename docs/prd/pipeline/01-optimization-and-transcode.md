# 01 · 压缩、转码、缩放与安全流水线（v2.0）

## 一、核心原则

1. **一次转码红线**：只要目标格式与原格式不同，或启用了尺寸缩放（且实际触发了像素变化），必须从**原图**只解码/编码一次，禁止先跑有损优化器再二次编码。
2. **同格式不放大红线**：未启用缩放的同格式优化，每步仅在候选文件严格小于当前最优时替换；最终仍不小于原图时复制原图并标 `unchanged`（「未变小」）。
3. **透明与动画保护**：
   - 透明图（PNG / GIF / SVG / WebP）转 WebP 或 PNG 时保留透明；转 JPEG 时铺白底并预先警示。
   - 动画 GIF：保持 GIF 或转 WebP 保留全部帧；转 JPEG / PNG 默认返回 `ANIMATED_TO_STATIC_BLOCKED`，除非开启 `gifFirstFrame`。
   - **动画 WebP**（v2.0 新增）：通过探测 WebP `VP8X` 扩展头 `ANIM` 标志位识别。
     - 保持原格式 / 目标 WebP：暂不支持安全重压动画帧，直接无损复制原图并标 `unchanged` + `warningCode: "ANIMATED_WEBP_PASSTHROUGH"`（禁止误把动画压成单帧静图！）。
     - 目标 JPEG / PNG：默认返回 `ANIMATED_WEBP_UNSUPPORTED`；若开启 `gifFirstFrame` 则明确说明当前不支持从动画 WebP 解首帧，或若 `image` / `webpmux` 可用再提取（v2.0 先走保守策略：避免依赖额外未声明工具，明确报错并提示保持 WebP）。
4. **独立模块**：`jpeg` / `png` / `gif` / `webp` / `svg` 五个编码适配模块放在 `infra/encoders/`，彼此禁止互相调用。

---

## 二、质量模型：三档预设 + 可选自定义质量滑块

| 档位 | `original`（未开缩放） | 转 `webp` | 转 `jpeg` | 转 `png` |
| :--- | :--- | :--- | :--- | :--- |
| **`photo`（默认）** | 无损链；开「允许有损」时按 `max=80`（可被自定义值覆盖） | `cwebp -q 85 -m 6 -sharp_yuv`；GIF 用 `gif2webp -lossy -q 85 -m 6` | `cjpeg -quality 85 -progressive -optimize` | 无损保存 + `oxipng -o 4 --strip safe` |
| **`ui`** | 同上（无损链，或开「允许有损」时 `max=80`） | `cwebp -near_lossless 60 -m 6`；GIF 用 `gif2webp -lossless` | `cjpeg -quality 85 -progressive -optimize` | 无损保存 + `oxipng -o 4 --strip safe` |
| **`lossless`** | 强制关闭有损与自定义质量：`jpegtran` / `oxipng`+`zopflipng` / `gifsicle -O3` / `svgcleaner` | `cwebp -lossless -z 9`；GIF 用 `gif2webp -lossless` | `cjpeg -quality 100 -progressive -optimize`（界面注明非像素级无损） | 无损保存（不再重复跑 `oxipng`） |

### 自定义质量滑块（`quality.enabled === true` 且 `preset !== "lossless"`）

- 取值 `1–100`（UI 建议高亮 `60–92` 舒适区间）。
- `original` + `lossy`:
  - `jpegoptim --max=<value>`
  - `pngquant --quality=<min>-100`（`min = value.min(95)`）
  - `gifsicle --lossy=<(100 - value) * 3 / 2>`（`value == 100` 不传 `--lossy`）
  - 静图 WebP：`cwebp -q <value> -m 6 -sharp_yuv`
- 转 `webp`：静图 `cwebp -q <value> -m 6 -sharp_yuv`；动画 GIF `gif2webp -lossy -q <value> -m 6`。
- 转 `jpeg`：`cjpeg -quality <value> -progressive -optimize`。
- 转 `png`：无损格式不受质量滑块影响（界面置灰提示）。

---

## 三、等比缩放规则（`ResizeConfig`，默认 `mode: "none"`）

纯计算函数位于 `domain/resize.rs`，**严格遵守不放大、保持宽高比、最小 1px**：

| `mode` | 计算逻辑（输入 `w × h`，参数 `v`） |
| :--- | :--- |
| `none` | 返回 `None`（不缩放） |
| `maxWidth` | 若 `w <= v` 不缩放；否则 `w' = v`，`h' = round(h * v / w).max(1)` |
| `maxHeight` | 若 `h <= v` 不缩放；否则 `h' = v`，`w' = round(w * v / h).max(1)` |
| `maxEdge` | 若 `max(w, h) <= v` 不缩放；否则按长边缩到 `v` |
| `percent` | `v` 限定 `[10, 100]`；`v == 100` 不缩放；否则 `w' = round(w * v / 100).max(1)`，`h' = round(h * v / 100).max(1)` |

### 各格式执行策略

- **SVG**：直接按目标宽高用 `resvg` 矢量渲染（无位图模糊）；同格式 `original` 保持矢量不做位图缩放，并在状态说明保留原矢量。
- **静图 JPEG / PNG / GIF / WebP**：在 Rust 内存中使用 `image::imageops::FilterType::Lanczos3` 缩放后，**直接送入对应编码器编码一次**（转 JPEG 铺白底；原格式 JPEG 用 `cjpeg`、原格式 PNG 用 `oxipng`、原格式 WebP 用 `cwebp`、原格式静图 GIF 保存 PNG 再或交 `gifsicle --resize`）。
- **动画 GIF**：通过 `gifsicle --resize-fit WxH` 一次处理全部帧并保持动画。
- **结果判定**：实际发生了像素缩放时，即使文件体积未变小（如极小图），仍采用缩放后的结果并标 `done`（同时上报 `outputWidth`、`outputHeight`）。

---

## 四、WebP 输入支持（v2.0 新增）

- 扩展名识别：`.webp` 归入 `Kind::Webp`。
- `infra/probe.rs` 解析 WebP RIFF/VP8/VP8L/VP8X 容器头：提取宽高、是否含 Alpha（`VP8X` bit 4 或 `VP8L` alpha bit）、是否含动画（`VP8X` bit 1 / `ANIM` chunk）。
- 解码：在 `Cargo.toml` 为 `image` crate 开启 `"webp"` feature；同时提供缩略图与预览（`image/webp`）。
- 静图 WebP 优化：`cwebp` 按当前 `preset` / `lossy` / `quality` 重新编码；无缩放时仅严格更小才采用。

---

## 五、引擎清单与超时、符号链接、临时文件安全

### 1. 超时与 stderr 截断（`infra/process.rs`）

- **所有**外部子进程（包括捕获 stdout 的 `cjpeg`）都必须通过 `spawn()` + 轮询 `try_wait()` 启动，禁止调用不可中断的阻塞 `command.output()`。
- 轮询间隔 25–40ms，检查：
  1. `cancel_token.is_cancelled()` → 立即 `kill()` + `wait()` 并返回 `Cancelled`。
  2. `elapsed > timeout`（默认取 `settings.timeoutSecs`，范围 10–300s，默认值 60s）→ 立即 `kill()` + `wait()` 并返回 `ENGINE_TIMEOUT`。
- `stdout` / `stderr` 在独立读取线程中消费，避免子进程管道缓冲写满死锁（修复大图 `cjpeg` 管道潜在阻塞风险）。
- 错误信息中的 `stderr` 截断上限：**2048 字节**（按 UTF-8 字符边界安全截断）。

### 2. 输出路径与符号链接越界防护（`infra/fs_safe.rs`）

- `safe_join` 拒绝 `..` 与绝对路径段。
- 写入前检查输出根目录与所有已存在的父级目录：若任一路径解析 `canonicalize()` 后不在 `output_root.canonicalize()` 之内（例如目录中存在指向 `/etc` 或原图目录的符号链接），立即拒绝并返回 `OUTPUT_PATH_ESCAPE`。
- 原子写：先写目标同目录下的 `.paretmp` 临时文件（若重名已避让），写完 `sync_all()`（或确认关闭无错误）后 `rename()`。取消/异常时删除 `.paretmp`。

### 3. ZIP 解压临时目录生命周期

- 每次 `inspect` 解压 `.zip` 生成唯一 `zipSessionId`，由 `InspectService` 在进程内维护 `session_id -> TempDir` 映射。
- 触发清理时机：
  - 前端移除该 ZIP 来源的全部文件 / 点击「清空」时调用 `cleanup_zip_sessions`。
  - 窗口/应用退出时统一清理全部剩余会话目录。

---

## 六、色彩与元数据

- 支持时保留 ICC（`cwebp`/`gif2webp` 传 `-metadata icc`）。
- 移除 EXIF、GPS 与注释（`jpegtran -copy none`、`jpegoptim --strip-all`、`oxipng --strip safe`）。

---

## 七、真实样图基准门闩（`scripts/bench.py`）

每次调整引擎版本或编码参数，必须运行 `scripts/bench.py` 并核对以下 7 类夹具：

1. 普通写真 JPEG（渐变/细节）
2. 带透明通道 PNG（UI 图标/图层）
3. 含小字的桌面截图 PNG
4. 多帧动画 GIF
5. 静图 WebP 与动画 WebP
6. 无 `width`/`height` 的 SVG
7. 极小已最优 PNG（断言输出标 `unchanged` 且字节完全一致）

断言项：输出文件头魔数正确、尺寸符合缩放规则、透明/动画标志未意外丢失、零残留 `.paretmp` 文件、输出平均耗时与压缩比不发生未授权回退。

---

## 九、智能模式与镜像翻转（v2.1 新增）

### 1. 智能模式（默认 `controlMode: "smart"`）

面向普通用户，隐藏底层引擎开关、自定义滑块与「允许有损」，仅提供：
- **目标（`smart.goal`）**：`smaller`（更小推荐 · WebP）/ `original`（保持原格式）/ `compatible`（兼容通用 · JPEG）
- **强度（`smart.strength`）**：`compact`（体积更小）/ `balanced`（均衡，默认）/ `high`（高画质）

纯本地分流规则（`domain/smart.rs`，无网络/无 AI）：
- 透明图（PNG / SVG / GIF 含透明 / WebP 含透明）且 `goal === "smaller"`：自动采用 `ui` 档保清晰边缘与透明（`compact` → WebP Q75；`balanced` → `near_lossless 60`；`high` → `-lossless`）。
- 照片 / 无透明大图：采用 `photo` 档（`compact` → Q75；`balanced` → Q85；`high` → Q92）。
- `goal === "original"`：`compact` 开有损（Q75）、`balanced` 仅照片 JPEG/GIF 轻度有损（Q82）、`high` 纯无损。
- `goal === "compatible"`：有透明且需要保留透明场景按提示铺白底转 JPEG（`compact` Q75 / `balanced` Q85 / `high` Q94）；动画 GIF 默认保持拦截或提示切换 `smaller`/`original`（若开启 `gifFirstFrame` 则导首帧）。
- 动画 WebP：`smaller` / `original` 无损原样复制并标 `ANIMATED_WEBP_PASSTHROUGH`。

### 2. 图片镜像翻转（`flip: { horizontal, vertical }`）

- **JPEG 原格式无缩放无有损**：优先走 `jpegtran -flip horizontal|vertical`（两者都开时用 `-rotate 180`），实现真正无损翻转（注：若 `jpegtran` 不可用则回退内存翻转 + `cjpeg`）。
- **静图 JPEG / PNG / WebP（含缩放/转码场景）**：在内存中与缩放合并执行 `fliph()` / `flipv()`，仅编码一次，并标 `TRANSFORM_REENCODE`。
- **SVG**：转位图时通过 `tiny_skia::Transform` 直接翻转渲染；保持原格式 SVG 时，给根内容外包 `<g transform="...">` 矩阵变换，保持矢量不模糊。
- **动画 GIF**：通过 `gifsicle --flip-horizontal` / `--flip-vertical` 一次处理全部帧并保留动画。
- **动画 WebP**：返回 `ANIMATED_WEBP_UNSUPPORTED`，严禁误压成单帧静图。
- **结果判定**：开启翻转属于显式编辑，即使输出体积不小于原图也采纳翻转结果并标 `done`。

---

## 十、已知维护风险与后续评估

- `svgcleaner` 上游已归档不再维护。v2.0/v2.1 仍兼容随包分发的 `svgcleaner`；后续可单立 PRD 对 `oxvg` 做基准对比评估，通过后替代。
- 动画 WebP 的重压、缩放与镜像翻转待后续引入 `webpmux` / `libwebp` 逐帧管线后再开放。
