"""Готовит значки Lisa из assets/lisa-icon.webp: ICO для Windows и PNG для Linux.

Pillow нужен только для ручной регенерации ресурсов: pip install Pillow.
Запуск: python assets/make_icons.py
"""

import struct
import zlib
from pathlib import Path

from PIL import Image

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "lisa-icon.webp"


def source_rows(size):
    image = Image.open(SOURCE).convert("RGBA").resize((size, size), Image.Resampling.LANCZOS)
    pixels = image.tobytes()
    stride = size * 4
    return [pixels[y * stride:(y + 1) * stride] for y in range(size)]

def png(size, rows):
    raw = b"".join(b"\0" + r for r in rows)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    header = struct.pack(">IIBBBBB", size, len(rows), 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def ico(images):
    head = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    entries, blobs = b"", b""
    for size, data in images:
        dim = 0 if size >= 256 else size
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(data), offset)
        blobs += data
        offset += len(data)
    return head + entries + blobs


def tinted_rows(size, target_hue, saturation=1.0):
    """Same Lisa lightning icon, with a subtle colour variant for window-icon settings."""
    image = Image.open(SOURCE).convert("RGBA").resize((size, size), Image.Resampling.LANCZOS)
    hsv = image.convert("HSV")
    pixels = bytearray(hsv.tobytes())
    alpha = image.getchannel("A")
    for i in range(0, len(pixels), 3):
        h, sat, value = pixels[i:i + 3]
        if sat > 28:
            pixels[i] = target_hue
            pixels[i + 1] = min(255, round(sat * saturation))
    rgba = Image.frombytes("HSV", (size, size), bytes(pixels)).convert("RGBA")
    rgba.putalpha(alpha)
    raw = rgba.tobytes()
    stride = size * 4
    return [raw[y * stride:(y + 1) * stride] for y in range(size)]


def window_icons():
    # Порядок совпадает с ui/settings.js и src/app/window_icon.rs.
    # Все пять вариантов сохраняют узнаваемый знак Lisa.
    images = [
        source_rows(64),          # Исходный фиолетовый логотип.
        tinted_rows(64, 198, .55),  # Фарфор: мягкий лавандовый оттенок.
        tinted_rows(64, 112, 1.0),  # Сияние: бирюзовый неон.
        tinted_rows(64, 18, 1.0),   # Закат: тёплый неон.
        tinted_rows(64, 145, .9),   # Полярная ночь: холодный голубой.
    ]
    # Отдельные RGBA для tao и одна полоска для интерфейса. Декодер PNG не нужен.
    pixels = b"".join(row for rows in images for row in rows)
    (HERE / "window-icons.rgba.z").write_bytes(zlib.compress(pixels, 9))
    strip = [b"".join(row) for row in zip(*images)]
    (HERE.parent / "ui" / "window-icons.png").write_bytes(png(64 * len(images), strip))


def main():
    window_icons()
    cache = {}

    def get(size):
        if size not in cache:
            cache[size] = png(size, source_rows(size))
        return cache[size]

    (HERE / "lisa.ico").write_bytes(ico([(s, get(s)) for s in (16, 20, 24, 32, 40, 48, 64, 128, 256)]))
    linux = HERE / "linux"
    linux.mkdir(exist_ok=True)
    for size in (16, 24, 32, 48, 64, 128, 256, 512):
        (linux / f"lisa-{size}.png").write_bytes(get(size))
    (HERE / "logo-512.png").write_bytes(get(512))
    (HERE.parent / "ui" / "lisa-icon.png").write_bytes(get(512))
    print("Lisa icon resources generated: Windows, Linux, UI and all window-icon variants")


if __name__ == "__main__":
    main()
