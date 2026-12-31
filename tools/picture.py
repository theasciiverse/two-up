#!/usr/bin/env python3
"""Draws what a terminal shows after reading a file of output, as a PNG.

usage: python3 tools/picture.py <cols>x<rows> <output of the program> <png>

Blocks, shades, sextants, wedges and Braille dots are drawn exactly, as many
terminals do; other characters use DejaVu Sans Mono.
"""
import re
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

CW, CH = 10, 20
BLOCKS = dict(zip(" ▘▝▀▖▌▞▛▗▚▐▜▄▙▟█", range(16)))
DOTS = [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3)]
LEVELS = [0, 95, 135, 175, 215, 255]
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono%s.ttf"
SHADES = {"░": 0.25, "▒": 0.5, "▓": 0.75}
# The lines of U+1FB3C to U+1FB51 in cell units, and whether the lower left
# corner is filled (or the lower right one); U+1FB52 to U+1FB67 are opposite.
H, A, B = 0.5, 1 / 3, 2 / 3
WEDGES = [
    (0, B, H, 1, 1), (0, B, 1, 1, 1), (0, A, H, 1, 1), (0, A, 1, 1, 1), (0, 0, H, 1, 1),
    (0, A, H, 0, 0), (0, A, 1, 0, 0), (0, B, H, 0, 0), (0, B, 1, 0, 0), (0, 1, H, 0, 0),
    (0, B, 1, A, 0), (H, 1, 1, B, 0), (0, 1, 1, B, 0), (H, 1, 1, A, 0), (0, 1, 1, A, 0),
    (H, 1, 1, 0, 0), (H, 0, 1, A, 1), (0, 0, 1, A, 1), (H, 0, 1, B, 1), (0, 0, 1, B, 1),
    (H, 0, 1, 1, 1), (0, A, 1, B, 1),
]
GY, GX = np.mgrid[0:CH, 0:CW]
GX, GY = (GX + 0.5) / CW, (GY + 0.5) / CH


def legacy(code):
    """The part of the cell that a sextant or wedge fills."""
    if code < 0x1FB3C:
        bits = code - 0x1FB00 + 1
        bits += (bits >= 21) + (bits >= 41)
        return bits >> ((GX >= 0.5) + 2 * (GY * 3).astype(int)) & 1 == 1
    n = code - 0x1FB3C
    x0, y0, x1, y1, left = WEDGES[n % 22]
    side = lambda x, y: (x1 - x0) * (y - y0) - (y1 - y0) * (x - x0)
    return ((side(GX, GY) > 0) == (side(0 if left else 1, 1) > 0)) != (n >= 22)


def palette(i):
    if i >= 232:
        return (8 + 10 * (i - 232),) * 3
    i -= 16
    return LEVELS[i // 36], LEVELS[i // 6 % 6], LEVELS[i % 6]


def screen(text, cols, rows):
    fg, bg = (200, 200, 200), (0, 0, 0)
    cells = [[(" ", fg, bg, False)] * cols for _ in range(rows)]
    r = c = 0
    weight, reverse = 0, False
    for m in re.finditer(r"\x1b\[([?0-9;]*)([a-zA-Z])|\x1b[^\[]|([^\x1b])", text):
        args, kind, char = m.groups()
        if char:
            if char >= " " and r < rows and c < cols:
                ink = {1: fg if fg != (200, 200, 200) else (255, 255, 255), 2: (105, 105, 105)}.get(weight, fg)
                pair = (bg, ink) if reverse else (ink, bg)
                cells[r][c] = (char, *pair, weight == 1)
                c += 1
        elif kind == "H":
            r, c = [int(v or 1) - 1 for v in (args.split(";") + ["1"])[:2]] if args else (0, 0)
        elif kind == "J":
            cells = [[(" ", fg, bg, False)] * cols for _ in range(rows)]
        elif kind == "m":
            v = [int(x or 0) for x in args.split(";")]
            i = 0
            while i < len(v):
                if v[i] == 0:
                    fg, bg, weight, reverse = (200, 200, 200), (0, 0, 0), 0, False
                elif v[i] in (1, 2):
                    weight = v[i]
                elif v[i] == 7:
                    reverse = True
                elif v[i] in (38, 48):
                    n = 5 if v[i + 1] == 2 else 3
                    rgb = tuple(v[i + 2 : i + 5]) if n == 5 else palette(v[i + 2])
                    if v[i] == 38:
                        fg = rgb
                    else:
                        bg = rgb
                    i += n - 1
                i += 1
    return cells


def draw(cells):
    rows, cols = len(cells), len(cells[0])
    out = np.zeros((rows * CH, cols * CW, 3), np.uint8)
    letters = []
    for r, line in enumerate(cells):
        for c, (char, fg, bg, bold) in enumerate(line):
            box = out[r * CH : (r + 1) * CH, c * CW : (c + 1) * CW]
            box[:] = bg
            if char in BLOCKS:
                for i in range(4):
                    if BLOCKS[char] >> i & 1:
                        y, x = i // 2 * CH // 2, i % 2 * CW // 2
                        box[y : y + CH // 2, x : x + CW // 2] = fg
            elif 0x2800 <= ord(char) < 0x2900:
                for i, (x, y) in enumerate(DOTS):
                    if ord(char) >> i & 1:
                        box[y * 5 + 1 : y * 5 + 4, x * 5 + 1 : x * 5 + 4] = fg
            elif char in SHADES:
                box[:] = [round(b + (f - b) * SHADES[char]) for f, b in zip(fg, bg)]
            elif 0x1FB00 <= ord(char) <= 0x1FB67:
                box[legacy(ord(char))] = fg
            else:
                letters.append((r, c, char, fg, bold))
    image = Image.fromarray(out)
    pen = ImageDraw.Draw(image)
    fonts = [ImageFont.truetype(FONT % name, 16.6) for name in ("", "-Bold")]
    for r, c, char, fg, bold in letters:
        pen.text((c * CW, r * CH), char, fill=fg, font=fonts[bold])
    return image


if __name__ == "__main__":
    cols, rows = map(int, sys.argv[1].split("x"))
    text = open(sys.argv[2], encoding="utf-8", errors="replace").read()
    draw(screen(text, cols, rows)).save(sys.argv[3])
