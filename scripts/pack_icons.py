#!/usr/bin/env python3
"""Packs the rendered icon sizes into assets/app.ico and assets/app.icns.

Run after `swift scripts/gen_icon.swift <tmp-dir>`; expects `<tmp-dir>/raw` and
`<tmp-dir>/AppIcon.iconset`.
"""
import os
import struct
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256]


def bmp_entry(rgba: bytes, size: int) -> bytes:
    # BITMAPINFOHEADER (height doubled for XOR + AND masks)
    header = struct.pack(
        "<IiiHHIIiiII",
        40, size, size * 2, 1, 32, 0, size * size * 4, 0, 0, 0, 0,
    )
    pixels = bytearray()
    for y in range(size - 1, -1, -1):
        row = rgba[y * size * 4 : (y + 1) * size * 4]
        for x in range(size):
            r, g, b, a = row[x * 4 : x * 4 + 4]
            pixels += bytes((b, g, r, a))
    # AND mask: one bit per pixel, rows padded to 32 bits, bottom-up.
    row_bytes = ((size + 31) // 32) * 4
    mask = bytearray()
    for y in range(size - 1, -1, -1):
        bits = bytearray(row_bytes)
        for x in range(size):
            a = rgba[(y * size + x) * 4 + 3]
            if a == 0:
                bits[x // 8] |= 0x80 >> (x % 8)
        mask += bits
    return header + bytes(pixels) + bytes(mask)


def build_ico(raw_dir: str, out_path: str) -> None:
    images = []
    for size in SIZES:
        if size == 256:
            with open(os.path.join(raw_dir, "icon_256.png"), "rb") as f:
                data = f.read()
        else:
            with open(os.path.join(raw_dir, f"icon_{size}.rgba"), "rb") as f:
                data = bmp_entry(f.read(), size)
        images.append((size, data))

    count = len(images)
    offset = 6 + 16 * count
    entries = []
    payload = bytearray()
    for size, data in images:
        dim = 0 if size >= 256 else size
        entries.append(struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset))
        payload += data
        offset += len(data)
    with open(out_path, "wb") as f:
        f.write(struct.pack("<HHH", 0, 1, count))
        for entry in entries:
            f.write(entry)
        f.write(payload)
    print(f"wrote {out_path} ({sum(len(d) for _, d in images) + 6 + 16 * count} bytes)")


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    tmp = sys.argv[1]
    assets = os.path.join(ROOT, "assets")
    os.makedirs(assets, exist_ok=True)
    build_ico(os.path.join(tmp, "raw"), os.path.join(assets, "app.ico"))

    iconset = os.path.join(tmp, "AppIcon.iconset")
    icns = os.path.join(assets, "app.icns")
    subprocess.run(["iconutil", "-c", "icns", iconset, "-o", icns], check=True)
    print(f"wrote {icns}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
