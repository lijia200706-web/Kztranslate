#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""从 hexagonal-diamond.svg 的路径生成：托盘图标 raw RGBA(32x32) + 程序 ICO(多尺寸)。"""
import os
from PIL import Image, ImageDraw

HERE = os.path.dirname(os.path.abspath(__file__))
PROJECT = os.path.dirname(HERE)
OUTDIR = os.path.join(PROJECT, "assets", "icons")

PATHS = [
    "M78 24H178L156 59H100Z", "M71 29 94 65 68 112 22 140Z", "M185 29 234 140 188 112 162 65Z",
    "M101 70H155L180 119 155 180H101L76 119Z", "M22 151 68 127 94 187 71 259Z",
    "M234 151 185 259 162 187 188 127Z", "M101 193H155L178 264H78Z",
]
VB_W, VB_H = 256, 288

def parse_path(d):
    import re
    toks = re.findall(r"[MHVZLmhvlz]|-?\d+\.?\d*", d)
    pts = []; cmd = None; i = 0
    while i < len(toks):
        t = toks[i]
        if t in "MHVZLmhvlz":
            cmd = t.upper(); i += 1; continue
        if cmd in ("M", "L"):
            pts.append((float(toks[i]), float(toks[i + 1]))); i += 2
            if cmd == "M": cmd = "L"
        elif cmd == "H":
            pts.append((float(toks[i]), pts[-1][1] if pts else 0)); i += 1
        elif cmd == "V":
            pts.append((pts[-1][0] if pts else 0, float(toks[i]))); i += 1
        elif cmd == "Z":
            break
        else:
            i += 1
    return pts

def render_img(color, outsize):
    img = Image.new("RGBA", (VB_W, VB_H), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    polys = [parse_path(p) for p in PATHS]
    for poly in polys:
        d.polygon(poly, fill=(color, color, color, 255))
        d.line(poly + [poly[0]], fill=(0x22, 0x22, 0x22, 255), width=5)
    return img.resize((outsize, outsize), Image.LANCZOS)

def main():
    os.makedirs(OUTDIR, exist_ok=True)
    render_img(255, 32).tobytes() and open(os.path.join(OUTDIR, "tray_on.rgba"), "wb").write(render_img(255, 32).tobytes())
    open(os.path.join(OUTDIR, "tray_off.rgba"), "wb").write(render_img(150, 32).tobytes())
    # 程序 ICO（多尺寸）
    render_img(255, 256).save(
        os.path.join(PROJECT, "assets", "app.ico"),
        sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)],
    )
    print("written tray_on/off.rgba + assets/app.ico")

if __name__ == "__main__":
    main()