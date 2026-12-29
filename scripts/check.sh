#!/bin/bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"

echo "==> Checking contract & i18n parity"
python3 - <<'PY'
import json, pathlib, re, sys

root = pathlib.Path(".")
app_toml = (root / "apps/desktop/src-tauri/permissions/app.toml").read_text(encoding="utf-8")
toml_cmds = set(re.findall(r'"([a-z_]+)"', app_toml.split("commands.allow", 1)[1]))

contracts = (root / "packages/contracts/src/index.ts").read_text(encoding="utf-8")
block = contracts.split("export const COMMANDS = [", 1)[1].split("] as const;", 1)[0]
ts_cmds = set(re.findall(r'"([a-z_]+)"', block))

lib_rs = (root / "apps/desktop/src-tauri/src/lib.rs").read_text(encoding="utf-8")
handler_block = lib_rs.split("generate_handler![", 1)[1].split("]", 1)[0]
rs_cmds = set(re.findall(r"::([a-z_]+)\s*,", handler_block))

if not (toml_cmds == ts_cmds == rs_cmds):
    print("COMMAND MISMATCH:")
    print("  app.toml :", sorted(toml_cmds))
    print("  contracts:", sorted(ts_cmds))
    print("  lib.rs   :", sorted(rs_cmds))
    sys.exit(1)

def flatten(obj, prefix=""):
    keys = set()
    for k, v in obj.items():
        full = f"{prefix}.{k}" if prefix else k
        if isinstance(v, dict):
            keys |= flatten(v, full)
        else:
            keys.add(full)
    return keys

zh = flatten(json.loads((root / "apps/desktop/src/i18n/messages/zh-CN.json").read_text(encoding="utf-8")))
en = flatten(json.loads((root / "apps/desktop/src/i18n/messages/en.json").read_text(encoding="utf-8")))
if zh != en:
    print("I18N MISMATCH:")
    print("  missing in en   :", sorted(zh - en))
    print("  missing in zh-CN:", sorted(en - zh))
    sys.exit(1)

zh_data = json.loads((root / "apps/desktop/src/i18n/messages/zh-CN.json").read_text(encoding="utf-8"))
en_data = json.loads((root / "apps/desktop/src/i18n/messages/en.json").read_text(encoding="utf-8"))

def flatten_kv(obj, prefix=""):
    items = {}
    for k, v in obj.items():
        full = f"{prefix}.{k}" if prefix else k
        if isinstance(v, dict):
            items.update(flatten_kv(v, full))
        else:
            items[full] = v
    return items

zh_kv = flatten_kv(zh_data)
en_kv = flatten_kv(en_data)
empty_keys = [k for k, v in {**zh_kv, **en_kv}.items() if not isinstance(v, str) or not v.strip()]
if empty_keys:
    print("EMPTY I18N VALUES:", empty_keys)
    sys.exit(1)

# Guard against unambiguous Traditional Chinese characters slipping into zh-CN copy
unambiguous_trad = set("設置關於畫質縮放選擇檔案夾錯誤失敗壓縮開始處理轉碼輸出圖片動畫預覽檢視取消重試撤銷定位另存刪除瀏覽關閉開啟允許視窗語言外觀跟隨系統深色淺色簡體預設無損損耗鏡像翻轉") - set("设置关于画质缩放选择文件夹错误失败压缩开始处理转码输出图片动画预览检视取消重试撤销定位另存删除浏览关闭开启允许视窗语言外观跟随系统深色浅色简体预设无损损耗镜像翻转")
bad_trad = [(k, sorted(set(v) & unambiguous_trad)) for k, v in zh_kv.items() if set(v) & unambiguous_trad]
if bad_trad:
    print("TRADITIONAL CHINESE DETECTED:", bad_trad)
    sys.exit(1)

# Verify every ErrorCode in packages/contracts is mapped in zh-CN & en
err_block = contracts.split("export type ErrorCode =", 1)[1].split(";", 1)[0]
err_codes = set(re.findall(r'"([A-Z0-9_]+)"', err_block))
zh_errs = set(zh_data.get("errors", {}).keys())
en_errs = set(en_data.get("errors", {}).keys())
if err_codes != zh_errs or err_codes != en_errs:
    print("ERROR CODE PARITY MISMATCH:")
    print("  contracts-zh:", sorted(err_codes - zh_errs))
    print("  zh-contracts:", sorted(zh_errs - err_codes))
    print("  contracts-en:", sorted(err_codes - en_errs))
    sys.exit(1)

# Verify no placeholder drift between zh-CN and en
ph_re = re.compile(r"\{(\w+)\}")
ph_mismatch = [
    (k, sorted(ph_re.findall(zh_kv[k])), sorted(ph_re.findall(en_kv[k])))
    for k in zh_kv
    if sorted(ph_re.findall(zh_kv[k])) != sorted(ph_re.findall(en_kv[k]))
]
if ph_mismatch:
    print("I18N PLACEHOLDER MISMATCH:", ph_mismatch)
    sys.exit(1)

print(f"OK: {len(ts_cmds)} IPC commands, {len(err_codes)} ErrorCodes & {len(zh)} i18n keys aligned.")
PY

echo "==> Ensuring resources/engines directory exists"
mkdir -p "$ROOT/apps/desktop/src-tauri/resources/engines"

echo "==> Rust clippy & tests"
cargo clippy --manifest-path "$ROOT/apps/desktop/src-tauri/Cargo.toml" --all-targets -- -D warnings
cargo test --manifest-path "$ROOT/apps/desktop/src-tauri/Cargo.toml"

echo "==> Contracts & Desktop Frontend checks"
pnpm --filter @pare/contracts typecheck
pnpm --filter @pare/desktop lint
pnpm --filter @pare/desktop test
pnpm --filter @pare/desktop build

echo "==> All Pare v2 checks passed!"
