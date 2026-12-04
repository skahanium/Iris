#!/usr/bin/env python3
"""生成 dogfood/m3 综述配图（Pillow 矢量感示意图，白底细线）。"""
from PIL import Image, ImageDraw, ImageFont

FONT = "/System/Library/Fonts/Hiragino Sans GB.ttc"
INK = (40, 40, 42)
MUTED = (130, 130, 135)
HAIR = (170, 170, 175)
ACCENT = (176, 58, 46)
PAPER = (255, 255, 255)


def font(sz):
    return ImageFont.truetype(FONT, sz, index=0)


def center_text(d, xy, text, fnt, fill=INK):
    x, y = xy
    bb = d.textbbox((0, 0), text, font=fnt)
    d.text((x - (bb[2] - bb[0]) / 2, y - (bb[3] - bb[1]) / 2 - bb[1]), text, font=fnt, fill=fill)


def arrow(d, x0, y0, x1, y1, fill=HAIR, w=2):
    d.line((x0, y0, x1, y1), fill=fill, width=w)
    import math
    ang = math.atan2(y1 - y0, x1 - x0)
    L = 9
    for s in (0.5, -0.5):
        d.line((x1, y1, x1 - L * math.cos(ang + s), y1 - L * math.sin(ang + s)), fill=fill, width=w)


def box(d, cx, cy, w, h, label, fnt, sub=None, accent=False):
    x0, y0, x1, y1 = cx - w / 2, cy - h / 2, cx + w / 2, cy + h / 2
    col = ACCENT if accent else INK
    d.rectangle((x0, y0, x1, y1), outline=col, width=2)
    center_text(d, (cx, cy - (6 if sub else 0)), label, fnt, fill=col)
    if sub:
        center_text(d, (cx, cy + 16), sub, font(15), fill=MUTED)


def fig_flow():
    W, H = 1400, 760
    im = Image.new("RGB", (W, H), PAPER)
    d = ImageDraw.Draw(im)
    f20, f16 = font(22), font(16)
    center_text(d, (W / 2, 42), "缩放点积注意力（Scaled Dot-Product Attention）", font(26))

    box(d, 260, 200, 170, 74, "查询 Q", f20)
    box(d, 260, 360, 170, 74, "键 K", f20)
    box(d, 260, 560, 170, 74, "值 V", f20)
    box(d, 560, 280, 180, 74, "MatMul", f20, "QK^T")
    box(d, 830, 280, 180, 74, "缩放", f20, "÷ √d_k")
    box(d, 1090, 280, 180, 74, "Softmax", f20)
    box(d, 830, 520, 180, 74, "MatMul", f20, "权重 × V", accent=True)
    box(d, 1120, 520, 170, 74, "输出", f20, accent=True)

    arrow(d, 345, 200, 468, 255)
    arrow(d, 345, 360, 468, 305)
    arrow(d, 650, 280, 738, 280)
    arrow(d, 920, 280, 998, 280)
    arrow(d, 1090, 318, 922, 482)
    arrow(d, 345, 560, 738, 535)
    arrow(d, 920, 520, 1032, 520)

    center_text(d, (W / 2, 706), "图 1 · 缩放点积注意力的计算流程（示意）", font(20), fill=MUTED)
    im.save("dogfood/m3/assets/fig-attention-flow.png")


def fig_params():
    W, H = 1200, 720
    im = Image.new("RGB", (W, H), PAPER)
    d = ImageDraw.Draw(im)
    f20, f16 = font(22), font(17)
    center_text(d, (W / 2, 42), "主流注意力模型参数量对比（示意）", font(26))

    data = [
        ("Transformer-Base", 65),
        ("Transformer-Big", 213),
        ("BERT-Base", 110),
        ("BERT-Large", 340),
        ("GPT-2", 1542),
        ("Longformer", 1490),
    ]
    maxv = max(v for _, v in data)
    x0, y0, plot_w, plot_h = 170, 110, 860, 460
    d.line((x0, y0 + plot_h, x0 + plot_w, y0 + plot_h), fill=INK, width=2)
    d.line((x0, y0, x0, y0 + plot_h), fill=INK, width=2)
    for i in range(5):
        y = y0 + plot_h - i * plot_h / 4
        d.line((x0, y, x0 + plot_w, y), fill=(225, 225, 228), width=1)
        center_text(d, (x0 - 52, y), f"{int(maxv * i / 4)}", f16, fill=MUTED)
    bw = plot_w / len(data) * 0.52
    for i, (name, v) in enumerate(data):
        cx = x0 + plot_w / len(data) * (i + 0.5)
        bh = plot_h * v / maxv
        col = ACCENT if name == "Transformer-Base" else (70, 70, 74)
        d.rectangle((cx - bw / 2, y0 + plot_h - bh, cx + bw / 2, y0 + plot_h), fill=col)
        center_text(d, (cx, y0 + plot_h + 28), name, f15 if False else font(15), fill=INK)
        center_text(d, (cx, y0 + plot_h - bh - 16), f"{v}", f16, fill=MUTED)
    center_text(d, (150, y0 + plot_h / 2), "百万参数", f16, fill=MUTED)
    center_text(d, (W / 2, H - 32), "图 2 · 典型注意力模型参数量（单位：百万）", font(20), fill=MUTED)
    im.save("dogfood/m3/assets/fig-param-compare.png")


fig_flow()
fig_params()
print("ok")
