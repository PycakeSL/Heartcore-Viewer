"""Draws Heartcore's logo: a heart with a keyhole for a core.

Writes, in assets/branding/:
  heartcore-logo.svg / .png (720 px)  the logo in colour, transparent
  heartcore-logo-white.svg            a white silhouette, tinted by the theme
  heartcore.ico                       the Windows icon (16 to 256 px)
  heartcore.icns                      the macOS icon (128 to 1024 px)

Needs numpy. Run it from anywhere: python scripts/generate-logo.py
"""

import struct
import zlib
from pathlib import Path

import numpy as np

OUT = Path(__file__).resolve().parent.parent / "assets" / "branding"
SIZE = 720.0
# The right half of the heart, from its dip to its tip; the left one mirrors it.
HEART = [
    ((360, 172), (388, 112), (442, 78), (502, 78)),
    ((502, 78), (600, 78), (668, 154), (668, 250)),
    ((668, 250), (668, 420), (510, 548), (360, 662)),
]
KEYHOLE = (360.0, 300.0, 66.0)  # centre and radius of its round part
KEYHOLE_FOOT = ((334, 330), (386, 330), (414, 482), (306, 482))
TOP, BOTTOM = (0xFF, 0x5C, 0x8A), (0x8E, 0x1F, 0x63)


def heart_path():
    def mirrored(p):
        return (720 - p[0], p[1])

    start = HEART[0][0]
    path = f"M{start[0]} {start[1]}"
    for _, a, b, end in HEART:
        path += f"C{a[0]} {a[1]} {b[0]} {b[1]} {end[0]} {end[1]}"
    for first, a, b, _ in reversed(HEART):
        (a, b, end) = (mirrored(b), mirrored(a), mirrored(first))
        path += f"C{a[0]} {a[1]} {b[0]} {b[1]} {end[0]} {end[1]}"
    return path + "Z"


def svg(fill, defs=""):
    x, y, r = KEYHOLE
    foot = " ".join(f"{px},{py}" for px, py in KEYHOLE_FOOT)
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 720 720">\n'
        f"  <defs>{defs}\n"
        '    <mask id="core" maskUnits="userSpaceOnUse" x="0" y="0" width="720" height="720">\n'
        '      <rect width="720" height="720" fill="#fff"/>\n'
        f'      <circle cx="{x:g}" cy="{y:g}" r="{r:g}" fill="#000"/>\n'
        f'      <polygon points="{foot}" fill="#000"/>\n'
        "    </mask>\n"
        "  </defs>\n"
        f'  <path mask="url(#core)" fill="{fill}" d="{heart_path()}"/>\n'
        "</svg>\n"
    )


def outline():
    points = []
    for first, a, b, end in HEART:
        t = np.linspace(0.0, 1.0, 200, endpoint=False)[:, None]
        first, a, b, end = map(np.array, (first, a, b, end))
        points.append((1 - t) ** 3 * first + 3 * (1 - t) ** 2 * t * a + 3 * (1 - t) * t**2 * b + t**3 * end)
    right = np.vstack([*points, [HEART[-1][3]]])
    left = right[::-1] * [-1, 1] + [SIZE, 0]
    return np.vstack([right, left])


def spans(polygon, y):
    """The x where the line at `y` crosses the polygon, sorted."""
    a, b = polygon, np.roll(polygon, -1, axis=0)
    crosses = (a[:, 1] <= y) != (b[:, 1] <= y)
    a, b = a[crosses], b[crosses]
    return np.sort(a[:, 0] + (y - a[:, 1]) * (b[:, 0] - a[:, 0]) / (b[:, 1] - a[:, 1]))


def filled(polygon, side):
    axis = (np.arange(side) + 0.5) * SIZE / side
    mask = np.zeros((side, side), bool)
    for row, y in enumerate(axis):
        xs = spans(polygon, y)
        for left, right in zip(xs[::2], xs[1::2]):
            mask[row] |= (axis >= left) & (axis < right)
    return mask


def render(size, margin=0.0, background=None):
    """The logo at `size` px, `margin` of its width left free on each side."""
    scale = 8 if size <= 64 else 4
    inner = max(1, round(size * (1 - 2 * margin)))
    side = inner * scale
    axis = (np.arange(side) + 0.5) * SIZE / side
    xx, yy = np.meshgrid(axis, axis)
    x, y, r = KEYHOLE
    shape = filled(outline(), side) & ~((xx - x) ** 2 + (yy - y) ** 2 < r * r)
    shape &= ~filled(np.array(KEYHOLE_FOOT, float), side)
    alpha = shape.reshape(inner, scale, inner, scale).mean(axis=(1, 3))
    down = np.clip(((np.arange(inner) + 0.5) * SIZE / inner - 78) / (662 - 78), 0, 1)[:, None, None]
    colour = np.broadcast_to(np.array(TOP) * (1 - down) + np.array(BOTTOM) * down, (inner, inner, 3))
    out = np.zeros((size, size, 4))
    at = (size - inner) // 2
    out[at : at + inner, at : at + inner, :3] = colour
    out[at : at + inner, at : at + inner, 3] = alpha * 255
    if background is not None:
        back = rounded(size, background)
        a = out[..., 3:] / 255
        out = np.dstack([out[..., :3] * a + back[..., :3] * (1 - a), np.maximum(out[..., 3], back[..., 3])])
    else:
        # a colour under the transparent pixels, for the smaller mips
        out[out[..., 3] == 0, :3] = BOTTOM
    return np.round(out).astype(np.uint8)


def rounded(size, colour):
    """Apple's icon body: 824 px of 1024, corners of 185 px."""
    axis = (np.arange(size * 4) + 0.5) / 4 / size * 1024 - 512
    xx, yy = np.meshgrid(np.abs(axis), np.abs(axis))
    corner = 412 - 185
    inside = np.hypot(np.maximum(xx - corner, 0), np.maximum(yy - corner, 0)) <= 185
    alpha = inside.reshape(size, 4, size, 4).mean(axis=(1, 3)) * 255
    return np.dstack([np.full((size, size), float(c)) for c in colour] + [alpha])


def png(pixels):
    height, width = pixels.shape[:2]
    rows = b"".join(b"\0" + row.tobytes() for row in pixels)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b"")


def dib(pixels):
    """An icon image as Windows reads it at small sizes: 32-bit BGRA rows from
    the bottom, then an empty mask."""
    size = pixels.shape[0]
    header = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    mask = b"\0" * (((size + 31) // 32) * 4 * size)
    return header + pixels[::-1, :, [2, 1, 0, 3]].tobytes() + mask


def ico(sizes):
    images = [(size, png(render(size)) if size == 256 else dib(render(size))) for size in sizes]
    at = 6 + 16 * len(images)
    head, body = struct.pack("<HHH", 0, 1, len(images)), b""
    for size, data in images:
        head += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), at + len(body))
        body += data
    return head + body


def icns():
    body = b""
    for kind, size in ((b"ic07", 128), (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024)):
        data = png(render(size, margin=0.2, background=(0x1A, 0x10, 0x1C)))
        body += kind + struct.pack(">I", len(data) + 8) + data
    return b"icns" + struct.pack(">I", len(body) + 8) + body


def main():
    gradient = (
        '\n    <linearGradient id="heart" gradientUnits="userSpaceOnUse" x1="0" y1="78" x2="0" y2="662">'
        f'<stop stop-color="#{bytes(TOP).hex()}"/><stop offset="1" stop-color="#{bytes(BOTTOM).hex()}"/></linearGradient>'
    )
    (OUT / "heartcore-logo.svg").write_text(svg("url(#heart)", gradient), encoding="utf-8", newline="\n")
    (OUT / "heartcore-logo-white.svg").write_text(svg("#ffffff"), encoding="utf-8", newline="\n")
    (OUT / "heartcore-logo.png").write_bytes(png(render(720)))
    (OUT / "heartcore.ico").write_bytes(ico((16, 20, 24, 32, 40, 48, 64, 128, 256)))
    (OUT / "heartcore.icns").write_bytes(icns())


if __name__ == "__main__":
    main()
