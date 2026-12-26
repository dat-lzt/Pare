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

print(f"OK: {len(ts_cmds)} IPC commands & {len(zh)} i18n keys aligned.")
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
