#!/usr/bin/env python3
"""Pare v2 fixture benchmark gate across real staged engines."""

import os
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import zlib

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
ENGINE_DIR = os.path.join(ROOT, "apps", "desktop", "src-tauri", "resources", "engines")
IMAGEOPTIM_DIR = (
    "/Applications/ImageOptim.app/Contents/Frameworks/"
    "ImageOptimGPL.framework/Versions/A/Resources"
)


def find_bin(name):
    exe = f"{name}.exe" if os.name == "nt" else name
    for d in [
        os.environ.get("PARE_ENGINES", ""),
        ENGINE_DIR,
        IMAGEOPTIM_DIR if sys.platform == "darwin" else "",
        "/opt/homebrew/bin" if sys.platform == "darwin" else "",
        "/usr/local/bin" if sys.platform == "darwin" else "",
    ]:
        if d and os.path.isfile(os.path.join(d, exe)):
            return os.path.join(d, exe)
    return shutil.which(name)


def make_png(path, width, height, rgba=False, noisy=False):
    raw = bytearray()
    for y in range(height):
        raw.append(0)
        for x in range(width):
            if noisy:
                r = (x * 73 + y * 31) % 256
                g = (x * 19 + y * 97) % 256
                b = (x * 53 + y * 13) % 256
            else:
                r, g, b = 32, 96, 180
            if rgba:
                a = 0 if (x < width // 4 and y < height // 4) else 255
                raw.extend([r, g, b, a])
            else:
                raw.extend([r, g, b])

    def chunk(ctype, data):
        crc = zlib.crc32(ctype + data) & 0xFFFFFFFF
        return struct.pack(">I", len(data)) + ctype + data + struct.pack(">I", crc)

    color_type = 6 if rgba else 2
    ihdr = struct.pack(">IIBBBBB", width, height, 8, color_type, 0, 0, 0)
    idat = zlib.compress(bytes(raw), level=6)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", idat) + chunk(b"IEND", b""))


def make_gif(path, frames=2):
    # Valid minimal 1x1 multi-frame GIF89a (LZW min code size 2: clear=4, idx0=0/1, eoi=5 -> 0x44 0x01)
    header = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\xFF\x00\x00\x00\x00\xFF"
    frame_a = b"\x21\xF9\x04\x04\x0A\x00\x00\x00\x2C\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x44\x01\x00"
    frame_b = b"\x21\xF9\x04\x04\x0A\x00\x00\x00\x2C\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02\x4C\x01\x00"
    data = header + frame_a + (frame_b if frames > 1 else b"") + b"\x3B"
    with open(path, "wb") as f:
        f.write(data)


def make_svg(path):
    svg = (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<!-- editor comment -->\n'
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120">\n'
        '  <defs></defs>\n'
        '  <circle cx="60" cy="60" r="48" fill="#5e6ad2" opacity="1.0" />\n'
        '</svg>\n'
    )
    with open(path, "w", encoding="utf-8") as f:
        f.write(svg)


def make_ppm(path, width, height):
    with open(path, "wb") as f:
        f.write(f"P6\n{width} {height}\n255\n".encode("ascii"))
        buf = bytearray()
        for y in range(height):
            for x in range(width):
                buf.extend([(x * 3) % 256, (y * 5) % 256, (x + y) % 256])
        f.write(buf)


def check_step(name, cmd, out_path, magic=None, in_bytes=None):
    t0 = time.perf_counter()
    res = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    elapsed_ms = (time.perf_counter() - t0) * 1000
    if res.returncode != 0:
        err = res.stderr.decode("utf-8", "replace").strip()[:200]
        return (name, False, f"exit {res.returncode}: {err}", in_bytes, 0, elapsed_ms)
    if not os.path.isfile(out_path):
        return (name, False, "missing output file", in_bytes, 0, elapsed_ms)
    data = open(out_path, "rb").read()
    if magic and not data.startswith(magic):
        return (name, False, f"bad header {data[:8]!r}", in_bytes, len(data), elapsed_ms)
    return (name, True, "ok", in_bytes, len(data), elapsed_ms)


def main():
    tmp = tempfile.mkdtemp(prefix="pare-bench-")
    try:
        photo_ppm = os.path.join(tmp, "photo.ppm")
        photo_jpg = os.path.join(tmp, "photo.jpg")
        alpha_png = os.path.join(tmp, "alpha.png")
        ui_png = os.path.join(tmp, "ui.png")
        tiny_png = os.path.join(tmp, "tiny.png")
        anim_gif = os.path.join(tmp, "anim.gif")
        vec_svg = os.path.join(tmp, "vec.svg")
        make_ppm(photo_ppm, 256, 256)
        make_png(alpha_png, 128, 128, rgba=True, noisy=True)
        make_png(ui_png, 256, 128, rgba=False, noisy=False)
        make_png(tiny_png, 8, 8, rgba=False, noisy=False)
        make_gif(anim_gif, frames=2)
        make_svg(vec_svg)

        results = []
        cjpeg = find_bin("cjpeg")
        if cjpeg:
            t0 = time.perf_counter()
            res = subprocess.run(
                [cjpeg, "-quality", "85", "-progressive", "-optimize", photo_ppm],
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
            )
            dt = (time.perf_counter() - t0) * 1000
            if res.returncode == 0 and res.stdout.startswith(b"\xff\xd8"):
                open(photo_jpg, "wb").write(res.stdout)
                results.append(("cjpeg (photo)", True, "ok", os.path.getsize(photo_ppm), len(res.stdout), dt))
            else:
                results.append(("cjpeg (photo)", False, f"exit {res.returncode}", os.path.getsize(photo_ppm), 0, dt))
        else:
            results.append(("cjpeg (photo)", False, "missing", 0, 0, 0))

        cwebp = find_bin("cwebp")
        if cwebp and os.path.isfile(photo_jpg):
            out = os.path.join(tmp, "photo.webp")
            results.append(check_step("cwebp (photo->webp)", [cwebp, "-q", "85", "-m", "6", "-sharp_yuv", photo_jpg, "-o", out], out, b"RIFF", os.path.getsize(photo_jpg)))
            out_ui = os.path.join(tmp, "ui.webp")
            results.append(check_step("cwebp (ui near_lossless)", [cwebp, "-near_lossless", "60", "-m", "6", ui_png, "-o", out_ui], out_ui, b"RIFF", os.path.getsize(ui_png)))
            out_alpha = os.path.join(tmp, "alpha.webp")
            results.append(check_step("cwebp (alpha->webp)", [cwebp, "-q", "85", "-alpha_q", "100", alpha_png, "-o", out_alpha], out_alpha, b"RIFF", os.path.getsize(alpha_png)))
            out_rt = os.path.join(tmp, "webp_roundtrip.webp")
            results.append(check_step("cwebp (webp->webp)", [cwebp, "-lossless", "-z", "9", out, "-o", out_rt], out_rt, b"RIFF", os.path.getsize(out)))
        else:
            results.append(("cwebp", False, "missing", 0, 0, 0))

        gif2webp = find_bin("gif2webp")
        if gif2webp:
            out = os.path.join(tmp, "anim.webp")
            results.append(check_step("gif2webp (anim)", [gif2webp, "-lossy", "-q", "85", anim_gif, "-o", out], out, b"RIFF", os.path.getsize(anim_gif)))
        else:
            results.append(("gif2webp", False, "missing", 0, 0, 0))

        oxipng = find_bin("oxipng")
        if oxipng:
            out = os.path.join(tmp, "alpha_oxi.png")
            results.append(check_step("oxipng (alpha)", [oxipng, "-o", "4", "--strip", "safe", "--out", out, alpha_png], out, b"\x89PNG", os.path.getsize(alpha_png)))
            out_tiny = os.path.join(tmp, "tiny_oxi.png")
            results.append(check_step("oxipng (tiny)", [oxipng, "-o", "4", "--strip", "safe", "--out", out_tiny, tiny_png], out_tiny, b"\x89PNG", os.path.getsize(tiny_png)))
        else:
            results.append(("oxipng", False, "missing", 0, 0, 0))

        pngquant = find_bin("pngquant")
        if pngquant:
            out = os.path.join(tmp, "alpha_pq.png")
            res = subprocess.run([pngquant, "--quality=80-100", "--skip-if-larger", "--force", "--output", out, alpha_png], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            if res.returncode in (0, 98, 99):
                size = os.path.getsize(out) if os.path.isfile(out) else os.path.getsize(alpha_png)
                results.append(("pngquant (alpha)", True, f"exit {res.returncode}", os.path.getsize(alpha_png), size, 0.0))
            else:
                results.append(("pngquant (alpha)", False, f"exit {res.returncode}", os.path.getsize(alpha_png), 0, 0.0))
        else:
            results.append(("pngquant", False, "missing", 0, 0, 0))

        zopfli = find_bin("zopflipng")
        if zopfli:
            out = os.path.join(tmp, "ui_zop.png")
            results.append(check_step("zopflipng (ui)", [zopfli, "-y", ui_png, out], out, b"\x89PNG", os.path.getsize(ui_png)))
        else:
            results.append(("zopflipng", False, "missing", 0, 0, 0))

        jpegtran = find_bin("jpegtran")
        if jpegtran and os.path.isfile(photo_jpg):
            out = os.path.join(tmp, "photo_jt.jpg")
            results.append(check_step("jpegtran (lossless)", [jpegtran, "-copy", "none", "-optimize", "-progressive", "-outfile", out, photo_jpg], out, b"\xff\xd8", os.path.getsize(photo_jpg)))
        else:
            results.append(("jpegtran", False, "missing", 0, 0, 0))

        jpegoptim = find_bin("jpegoptim")
        if jpegoptim and os.path.isfile(photo_jpg):
            out = os.path.join(tmp, "photo_jo.jpg")
            shutil.copy2(photo_jpg, out)
            results.append(check_step("jpegoptim (max=80)", [jpegoptim, "--strip-all", "--max=80", out], out, b"\xff\xd8", os.path.getsize(photo_jpg)))
        else:
            results.append(("jpegoptim", False, "missing", 0, 0, 0))

        gifsicle = find_bin("gifsicle")
        if gifsicle:
            out = os.path.join(tmp, "anim_gs.gif")
            results.append(check_step("gifsicle (-O3)", [gifsicle, "-O3", anim_gif, "-o", out], out, b"GIF", os.path.getsize(anim_gif)))
        else:
            results.append(("gifsicle", False, "missing", 0, 0, 0))

        svgcleaner = find_bin("svgcleaner")
        if svgcleaner:
            out = os.path.join(tmp, "vec_sc.svg")
            results.append(check_step("svgcleaner", [svgcleaner, vec_svg, out], out, b"<svg", os.path.getsize(vec_svg)))
        else:
            results.append(("svgcleaner", False, "missing", 0, 0, 0))

        print(f"{'CASE':<24} {'STATUS':<7} {'IN':>8} {'OUT':>8} {'DELTA':>8} {'MS':>7}  NOTE")
        print("-" * 80)
        failed = 0
        for name, ok, note, in_b, out_b, ms in results:
            if not ok:
                failed += 1
            delta = f"{(out_b - in_b) * 100 / in_b:+.1f}%" if in_b and out_b else "—"
            print(f"{name:<24} {'PASS' if ok else 'FAIL':<7} {in_b:>8} {out_b:>8} {delta:>8} {ms:>7.1f}  {note}")
        if failed:
            print(f"\nBenchmark failed: {failed} case(s) did not pass.", file=sys.stderr)
            return 1
        print(f"\nBenchmark OK: all {len(results)} real-engine cases passed.")
        return 0
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    raise SystemExit(main())
