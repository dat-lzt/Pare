# 03 · 国际化文案、状态与错误码映射表（v2.0）

本文件规定 `apps/desktop/src/i18n/messages/zh-CN.json` 与 `en.json` 的统一键名与语气规范。**严禁出现繁体中文；后端错误一律通过 `ErrorCode` 在前端查表。**

---

## 一、插值与命名规则

- 使用 `{param}` 占位符，例如 `startCount: "开始处理 {count} 张"` / `"Start ({count})"`.
- 缺失某键时开发模式告警、运行期回退英文，绝不崩溃。
- 文件名、扩展名、引擎二进制名（`cwebp`、`oxipng` 等）保持英文原样。

---

## 二、任务状态标签

| `FileStatus` | `zh-CN` | `en` |
| :--- | :--- | :--- |
| `waiting` | 等待 | Waiting |
| `running` | 处理中 | Processing |
| `done` | 完成 | Done |
| `unchanged` | 未变小 | Unchanged |
| `first-frame` | 已用第一帧 | First frame |
| `unsupported` | 不支持 | Unsupported |
| `failed` | 失败 | Failed |
| `cancelled` | 已取消 | Cancelled |

---

## 三、质量档位与输出格式文案

| 语义 | `zh-CN` | `en` |
| :--- | :--- | :--- |
| `formatOriginal` | 保持原格式 | Original |
| `formatWebp` | WebP | WebP |
| `formatJpeg` | JPEG | JPEG |
| `formatPng` | PNG | PNG |
| `presetPhoto` | 照片 | Photo |
| `presetUi` | 截图 | UI & Text |
| `presetLosslessSame` | 画质不变 | Lossless |
| `presetLosslessConvert` | 只换格式 | Max Quality |
| `jpegMaxQualityHint` | 最高质量 Q100（非像素级无损） | Max quality Q100 (not mathematically lossless) |
| `warnAlpha` | 透明区域会铺成白底 | Transparent areas will be filled with white |
| `warnJpegPng` | 从 JPEG 转成 PNG 不会更清晰，文件通常会变大 | Converting JPEG to PNG adds no detail and usually increases size |
| `warnAnimatedWebp` | 动画 WebP 暂不支持重压或缩放，将保持原样 | Animated WebP resize/re-encode is not supported yet and will be copied as-is |
| `warnResizeOriginal` | 启用缩放后，原格式也会从原图重新编码一次 | Resizing re-encodes once from the original file even in Original format |
| `warnAnimatedWebpFlip` | 动画 WebP 暂不支持镜像翻转 | Animated WebP does not support mirror flip yet |
| `modeSmart` | 智能 | Smart |
| `modePro` | 自定义 | Custom |
| `smartGoal` | 目标偏好 | Goal |
| `smartStrength` | 压缩强度 | Strength |
| `flip` | 镜像翻转 | Flip / Mirror |
| `flipHorizontal` | 水平翻转 | Horizontal |
| `flipVertical` | 垂直翻转 | Vertical |

---

## 四、结构化错误码全量映射（`errors.*`）

| `ErrorCode` | `zh-CN` | `en` |
| :--- | :--- | :--- |
| `OUTPUT_DIR_EMPTY` | 请先选择输出文件夹 | Choose an output folder first |
| `OUTPUT_NESTED_IN_INPUT` | 输出文件夹不能放在输入文件夹里面 | Output folder cannot be inside an input folder |
| `OUTPUT_PATH_ESCAPE` | 输出路径指向目录外（已拦截符号链接） | Output path escapes the selected folder (symlink blocked) |
| `NO_PROCESSABLE_JOBS` | 没有可处理的图片 | No processable images in the queue |
| `BATCH_ALREADY_RUNNING` | 当前已有批次正在处理 | A batch is already running |
| `BATCH_NOT_RUNNING` | 当前没有正在运行的批次 | No running batch to update |
| `FILE_NOT_FOUND` | 原文件或输出文件已不存在 | File no longer exists on disk |
| `PERMISSION_DENIED` | 没有写入权限 | Permission denied |
| `DISK_FULL` | 磁盘空间已满 | Disk is full |
| `TEMP_DIR_FAILED` | 无法创建临时文件 | Failed to create temporary directory |
| `IMAGE_UNREADABLE` | 这张图无法读取或已损坏 | Unable to read or decode this image |
| `UNSUPPORTED_FORMAT` | 不支持的格式 {detail} | Unsupported format {detail} |
| `ANIMATED_TO_STATIC_BLOCKED` | 动画不能变成单张静图（可在设置开启「只用第一帧」） | Animations cannot become a static image (enable "First frame only" in Settings) |
| `ANIMATED_WEBP_UNSUPPORTED` | 动画 WebP 暂不支持转为该格式或执行镜像翻转（可保持 WebP 原样处理） | Animated WebP cannot convert to this format or be flipped yet |
| `ENGINE_MISSING` | 缺少引擎 {engine} | Missing engine {engine} |
| `ENGINE_FAILED` | 引擎 {engine} 处理失败 | Engine {engine} failed |
| `ENGINE_TIMEOUT` | 引擎 {engine} 处理超时 | Engine {engine} timed out |
| `ENCODE_INVALID_OUTPUT` | 引擎 {engine} 未生成有效图片 | Engine {engine} did not produce a valid image |
| `ZIP_OPEN_FAILED` | 压缩包无法打开 | Unable to open ZIP archive |
| `ZIP_TOO_LARGE` | 压缩包文件数或体积超出上限 | ZIP archive exceeds file or size limits |
| `ZIP_PATH_UNSAFE` | 压缩包内包含不安全路径 | ZIP archive contains an unsafe path |
| `ZIP_EMPTY` | 压缩包里没有支持的图片 | No supported images found inside the ZIP |
| `ZIP_CREATE_FAILED` | 无法创建压缩包 | Failed to create ZIP archive |
| `PREVIEW_UNSUPPORTED` | 暂不支持预览该格式 | Preview is not available for this format |
| `PREVIEW_TOO_LARGE` | 图片过大（超过 25 MB），暂不支持预览 | Image exceeds 25 MB preview limit |
| `OPEN_PATH_FAILED` | 无法打开目标位置 | Unable to open path |
| `TRASH_FAILED` | 无法将输出文件移至废纸篓 | Unable to move output file to Trash |
| `INVALID_PATH` | 路径无效 | Invalid path |
| `IO_ERROR` | 文件读写失败 | File I/O error |

---

## 五、引擎说明文字（用于侧栏与设置）

| 引擎名 | `zh-CN` 名称 | `zh-CN` 说明 | `en` 名称 | `en` 说明 |
| :--- | :--- | :--- | :--- | :--- |
| `oxipng` | PNG 无损压缩 | oxipng（多线程重构） | PNG Lossless | oxipng |
| `pngquant` | PNG 减色 | pngquant（仅允许有损时） | PNG Palette | pngquant (lossy only) |
| `zopflipng` | PNG 深度压缩 | zopflipng（慢，受超时保护） | PNG Deep Compress | zopflipng (slow, timeout guarded) |
| `jpegtran` | JPEG 无损整理 | jpegtran（移除 EXIF/GPS） | JPEG Lossless | jpegtran (strips EXIF/GPS) |
| `jpegoptim` | JPEG 有损压缩 | jpegoptim（仅允许有损时） | JPEG Lossy | jpegoptim (lossy only) |
| `gifsicle` | GIF 优化 | gifsicle（帧数保留） | GIF Optimize | gifsicle (keeps frames) |
| `svgcleaner` | SVG 清理 | svgcleaner（移除冗余节点） | SVG Clean | svgcleaner (strips metadata) |
| `cwebp` | WebP 编码 | libwebp 静态图编码 | WebP Encode | libwebp static encoder |
| `gif2webp` | GIF 转 WebP | libwebp 动画转换 | GIF to WebP | libwebp animation encoder |
| `cjpeg` | JPEG 编码 | MozJPEG 编码器 | JPEG Encode | MozJPEG encoder |

---

## 六、输出目录状态提示

| `outputMode` | `zh-CN` | `en` |
| :--- | :--- | :--- |
| `default` | 默认输出位置 | Default output folder |
| `autoSibling` | 已自动设为旁边的「{name}」 | Auto-set to sibling "{name}" |
| `manual` | 已手动指定输出位置（可恢复自动） | Custom output folder (reset available) |

---

## 七、v3.0 工作台增量键（筛选、拖拽预览、导出轻提示）

| 键名 | `zh-CN` | `en` |
| :--- | :--- | :--- |
| `dropReleaseTitle` | 松开鼠标，立即加入队列 | Release to add to queue |
| `dropRulePreview` | 将按当前规则处理：{rule} | Will process with: {rule} |
| `workbench` | 工作台 | Workbench |
| `selectAll` | 全选 | All |
| `filterAll` / `filterDone` / `filterFailed` | 全部 / 完成 / 失败 `{count}` | All / Done / Failed `{count}` |
| `addMore` | 继续添加 | Add more |
| `exportToastDone` | 已导出 {count} 张至「{name}」 | Exported {count} image(s) to "{name}" |
| `exportToastSaved` | 省下 {size} | saved {size} |
| `revealInFinder` / `revealInExplorer` | 在 Finder / 资源管理器 中显示 | Show in Finder / Explorer |
| `openedInFinder` / `openedInExplorer` | 已在 Finder / 资源管理器 中打开 | Opened in Finder / Explorer |
| `zipExportedCount` | 已导出 ZIP ({count}) | Exported ZIP ({count}) |
| `rerunAllFooter` | 重新运行 ({count}) | Rerun ({count}) |
| `previewActualShort` | 1:1 | 1:1 |
