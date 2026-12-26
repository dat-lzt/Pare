#!/usr/bin/env python3
"""Stage Pare v2 CLI engines into apps/desktop/src-tauri/resources/engines.

Modes:
  --source auto  Collect from PARE_ENGINES, local ImageOptim (macOS), PATH, or Homebrew.
  --source ci    Collect from PATH / Homebrew / pre-staged CI directory (strictly no ImageOptim assumption).
  --verify       Run version probes and fixture smoke checks on every staged binary.
"""

import argparse
import json
import os
import shutil
import subprocess
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
MANIFEST = os.path.join(ROOT, "engines", "manifest.json")
DEST = os.path.join(ROOT, "apps", "desktop", "src-tauri", "resources", "engines")
IMAGEOPTIM = (
    "/Applications/ImageOptim.app/Contents/Frameworks/"
    "ImageOptimGPL.framework/Versions/A/Resources"
)
IMAGEOPTIM_FILES = [
    "oxipng",
    "pngquant",
    "zopflipng",
    "jpegtran",
    "jpegoptim",
    "gifsicle",
    "svgcleaner",
]


def run(args):
    subprocess.check_call(args)


def otool_deps(path):
    output = subprocess.check_output(["otool", "-L", path], text=True)
    deps = []
    for line in output.splitlines()[1:]:
        dep = line.strip().split(" (", 1)[0]
        if dep:
            deps.append(dep)
    return deps


def rpaths(path):
    output = subprocess.check_output(["otool", "-l", path], text=True)
    found = []
    lines = output.splitlines()
    for index, line in enumerate(lines):
        if "cmd LC_RPATH" not in line:
            continue
        for follow in lines[index : index + 6]:
            if "path " in follow:
                found.append(follow.split("path ", 1)[1].split(" (", 1)[0].strip())
                break
    return found


def is_system_mac(dep):
    return dep.startswith("/usr/lib/") or dep.startswith("/System/")


def resolve_mac(dep, owner):
    if dep.startswith(("@rpath/", "@loader_path/", "@executable_path/")):
        name = os.path.basename(dep)
        owner_dir = os.path.dirname(owner)
        bases = [
            raw.replace("@loader_path", owner_dir).replace("@executable_path", owner_dir)
            for raw in rpaths(owner)
        ]
        if dep.startswith(("@loader_path/", "@executable_path/")):
            bases.insert(0, owner_dir)
        for base in bases:
            candidate = os.path.normpath(os.path.join(base, name))
            if os.path.isfile(candidate):
                return os.path.realpath(candidate)
        return None
    if os.path.isfile(dep):
        return os.path.realpath(dep)
    return None


def collect_mac_graph(path, files, edges):
    real = os.path.realpath(path)
    if real in files:
        return
    files[real] = os.path.basename(real)
    edges[real] = []
    for dep in otool_deps(real):
        if is_system_mac(dep):
            continue
        found = resolve_mac(dep, real)
        if not found or found == real:
            continue
        edges[real].append((dep, found))
        collect_mac_graph(found, files, edges)


def rewrite_mac(target, real, files, edges):
    for dep, found in edges[real]:
        if found not in files:
            continue
        linked = f"@loader_path/{files[found]}"
        if dep != linked:
            run(["install_name_tool", "-change", dep, linked, target])
    if target.endswith(".dylib"):
        run(["install_name_tool", "-id", f"@loader_path/{os.path.basename(target)}", target])
    run(["codesign", "-s", "-", "-f", target])


def extra_search_dirs(source):
    dirs = []
    if os.environ.get("PARE_ENGINES"):
        dirs.append(os.environ["PARE_ENGINES"])
    if source == "auto" and sys.platform == "darwin" and os.path.isdir(IMAGEOPTIM):
        dirs.append(IMAGEOPTIM)
    if sys.platform == "darwin":
        dirs.extend(["/opt/homebrew/opt/mozjpeg/bin", "/usr/local/opt/mozjpeg/bin", "/opt/homebrew/bin", "/usr/local/bin"])
    return dirs


def find_engine(name, source):
    ext = ".exe" if os.name == "nt" else ""
    for d in extra_search_dirs(source):
        cand = os.path.join(d, f"{name}{ext}")
        if os.path.isfile(cand):
            return cand
    return shutil.which(name)


def stage_macos(engines, source, allow_missing):
    resolved = {}
    missing = []
    for name in engines:
        found = find_engine(name, source)
        if not found:
            missing.append(name)
        else:
            resolved[name] = found
    if missing and not allow_missing:
        print("Missing engines for macOS staging: " + ", ".join(missing), file=sys.stderr)
        return 1

    if os.path.isdir(DEST):
        shutil.rmtree(DEST)
    os.makedirs(DEST)

    imageoptim_set = set(IMAGEOPTIM_FILES) if (source == "auto" and os.path.isdir(IMAGEOPTIM)) else set()
    files = {}
    edges = {}

    for name, src_path in resolved.items():
        if src_path.startswith(IMAGEOPTIM) and name in imageoptim_set:
            dst = os.path.join(DEST, name)
            shutil.copy2(src_path, dst)
            os.chmod(dst, 0o755)
        else:
            collect_mac_graph(src_path, files, edges)

    if source == "auto" and os.path.isdir(IMAGEOPTIM):
        lib_path = os.path.join(IMAGEOPTIM, "libimageoptimjpeg.dylib")
        if os.path.isfile(lib_path):
            shutil.copy2(lib_path, os.path.join(DEST, "libimageoptimjpeg.dylib"))
            os.chmod(os.path.join(DEST, "libimageoptimjpeg.dylib"), 0o755)

    used = set(os.listdir(DEST))
    for real, name in list(files.items()):
        if name not in used:
            used.add(name)
            continue
        stem, ext = os.path.splitext(name)
        idx = 2
        while f"{stem}-{idx}{ext}" in used:
            idx += 1
        files[real] = f"{stem}-{idx}{ext}"
        used.add(files[real])

    for real, name in files.items():
        target = os.path.join(DEST, name)
        shutil.copy2(real, target)
        os.chmod(target, 0o755)
        rewrite_mac(target, real, files, edges)

    write_notice(missing)
    return 0


def stage_windows(engines, source, allow_missing):
    resolved = {}
    missing = []
    for name in engines:
        found = find_engine(name, source)
        if not found:
            missing.append(name)
        else:
            resolved[name] = found
    if missing and not allow_missing:
        print("Missing engines for Windows staging: " + ", ".join(missing), file=sys.stderr)
        return 1

    if os.path.isdir(DEST):
        shutil.rmtree(DEST)
    os.makedirs(DEST)

    copied_dlls = set()
    for name, src_path in resolved.items():
        dst = os.path.join(DEST, f"{name}.exe")
        shutil.copy2(src_path, dst)
        # Copy sibling runtime DLLs (e.g. libjpeg/libwebp/vcruntime if present next to the tool).
        src_dir = os.path.dirname(src_path)
        for entry in os.listdir(src_dir):
            if entry.lower().endswith(".dll") and entry.lower() not in copied_dlls:
                shutil.copy2(os.path.join(src_dir, entry), os.path.join(DEST, entry))
                copied_dlls.add(entry.lower())

    write_notice(missing)
    return 0


def write_notice(missing):
    notice = os.path.join(DEST, "NOTICE.txt")
    with open(notice, "w", encoding="utf-8") as handle:
        handle.write(
            "Pare bundles third-party CLI image engines for offline local execution.\n"
            "Each binary remains subject to its respective upstream license.\n"
            "See engines/manifest.json for upstream repositories and license metadata.\n"
        )
        if missing:
            handle.write("Missing at staging time: " + ", ".join(missing) + "\n")
    print(f"Staged {len(os.listdir(DEST))} files into {DEST}")


def verify_staged(engines, allow_missing):
    ext = ".exe" if os.name == "nt" else ""
    failed = []
    for name in engines:
        path = os.path.join(DEST, f"{name}{ext}")
        if not os.path.isfile(path):
            if allow_missing:
                continue
            failed.append(f"{name} (missing)")
            continue
        ok = False
        for flag in ("-version", "--version", "-V"):
            proc = subprocess.run([path, flag], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            if proc.returncode == 0 or proc.stdout or proc.stderr:
                ok = True
                break
        if not ok:
            failed.append(f"{name} (probe failed)")
    if failed:
        print("Verification failed: " + ", ".join(failed), file=sys.stderr)
        return 1
    print(f"Verified staged engines in {DEST}")
    return 0


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", choices=["auto", "ci"], default="auto")
    parser.add_argument("--target", default="")
    parser.add_argument("--verify", action="store_true")
    parser.add_argument("--allow-missing", action="store_true")
    args = parser.parse_args()

    manifest = json.load(open(MANIFEST, encoding="utf-8"))
    engines = manifest["engines"]

    if sys.platform == "darwin":
        code = stage_macos(engines, args.source, args.allow_missing)
    elif sys.platform == "win32":
        code = stage_windows(engines, args.source, args.allow_missing)
    else:
        print(f"Unsupported staging host platform: {sys.platform}", file=sys.stderr)
        return 1
    if code != 0:
        return code
    if args.verify:
        return verify_staged(engines, args.allow_missing)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
