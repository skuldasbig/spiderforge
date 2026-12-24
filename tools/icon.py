"""Zeichnet das Programmsymbol: eine Spinne auf einer Karte. Eigene Zeichnung, nichts davon stammt aus dem Original.

    python tools/icon.py        schreibt icon.png und icon.ico
"""
import math
import os
import struct
import zlib

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
GREEN, WHITE, BLACK, RED = (0, 110, 0), (250, 250, 245), (25, 25, 30), (190, 20, 40)


def distance(x, y, ax, ay, bx, by):
    """vom Punkt zur Strecke"""
    dx, dy = bx - ax, by - ay
    t = max(0, min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)))
    return math.hypot(x - ax - t * dx, y - ay - t * dy)


LEGS = []
for side in (-1, 1):
    for knee_x, knee_y, foot_x, foot_y in ((.19, -.13, .24, -.27), (.23, -.03, .31, -.10), (.23, .07, .31, .16), (.18, .15, .23, .30)):
        LEGS.append((.5 + side * .05, .5, .5 + side * knee_x, .5 + knee_y))
        LEGS.append((.5 + side * knee_x, .5 + knee_y, .5 + side * foot_x, .5 + foot_y))


def color(x, y):
    """Farbe und Deckung an einer Stelle von 0 bis 1"""
    def rounded(left, top, right, bottom, radius):
        cx, cy = min(max(x, left + radius), right - radius), min(max(y, top + radius), bottom - radius)
        return math.hypot(x - cx, y - cy) <= radius
    if not rounded(.02, .02, .98, .98, .16):
        return None
    if not rounded(.14, .08, .86, .92, .07):
        return GREEN
    if math.hypot((x - .5) / .035, (y - .60) / .06) < 1 or math.hypot((x - .5) / .035, (y - .70) / .035) < 1:
        return RED
    if math.hypot((x - .5) / .105, (y - .635) / .14) < 1 or math.hypot((x - .5) / .07, (y - .45) / .075) < 1:
        return BLACK
    if any(distance(x, y, *leg) < .016 for leg in LEGS) or (abs(x - .5) < .007 and y < .45):
        return BLACK
    return WHITE


def picture(size, fine=4):
    """RGBA, geglättet durch mehrere Proben je Punkt"""
    out = bytearray()
    for py in range(size):
        for px in range(size):
            found = [color((px + (i + .5) / fine) / size, (py + (j + .5) / fine) / size) for i in range(fine) for j in range(fine)]
            shown = [c for c in found if c]
            out += bytes(round(sum(c[k] for c in shown) / len(shown)) for k in range(3)) if shown else bytes(3)
            out.append(round(255 * len(shown) / len(found)))
    return bytes(out)


def png(size):
    data = picture(size)
    rows = b"".join(b"\0" + data[y * size * 4:(y + 1) * size * 4] for y in range(size))

    def chunk(kind, content):
        return struct.pack(">I", len(content)) + kind + content + struct.pack(">I", zlib.crc32(kind + content))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


def main():
    images = {size: png(size) for size in (16, 32, 48, 256)}
    with open(os.path.join(ROOT, "icon.png"), "wb") as file:
        file.write(images[256])
    at, entries = 6 + 16 * len(images), b""
    for size, data in images.items():
        entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), at)
        at += len(data)
    with open(os.path.join(ROOT, "icon.ico"), "wb") as file:
        file.write(struct.pack("<HHH", 0, 1, len(images)) + entries + b"".join(images.values()))


if __name__ == "__main__":
    main()
