# -*- coding: utf-8 -*-
"""从两张 2048px 原图生成程序图标与圆钮贴图。

1. app.ico / app_icon.rgba —— 圆角紫底白樱，右下角的「豆包AI生成」水印先抹掉
2. start_btn.rgba / start_btn.png —— 圆形金边白樱，圆外抠成透明
"""
import io
import os

from PIL import Image, ImageDraw

SRC = os.path.expanduser("~/textpro/ref")
OUT = os.path.expanduser("~/textpro/assets")
os.makedirs(OUT, exist_ok=True)

# ---------- 程序图标 ----------
img = Image.open(os.path.join(SRC, "icon_src.png")).convert("RGBA")
w, h = img.size

# 水印落在右下角：先用附近底色补一块，再整体缩
patch = Image.new("RGBA", (w, h), (0, 0, 0, 0))
d = ImageDraw.Draw(patch)
xs, ys, xe, ye = int(w * 0.74), int(h * 0.905), w, h
d.rectangle([xs, ys, xe, ye], fill=img.getpixel((int(w * 0.55), int(h * 0.87)) + (255,)))
img = Image.alpha_composite(img, patch)

icon = img.resize((256, 256), Image.LANCZOS)
icon.save(os.path.join(OUT, "app_icon.png"))
icon.save(
    os.path.join(OUT, "app.ico"),
    sizes=[(256, 256), (128, 128), (64, 64), (48, 48), (32, 32), (16, 16)],
)
io.open(os.path.join(OUT, "app_icon.rgba"), "wb").write(icon.tobytes())

# ---------- 圆钮 ----------
btn = Image.open(os.path.join(SRC, "btn_src.png")).convert("RGB")
bw, bh = btn.size

# 黑底上找非黑内容的包围盒，就是那枚金边圆
px = btn.load()
x0, y0, x1, y1 = bw, bh, 0, 0
for y in range(0, bh, 4):
    for x in range(0, bw, 4):
        r, g, b = px[x, y]
        if r + g + b > 40:
            if x < x0:
                x0 = x
            if x > x1:
                x1 = x
            if y < y0:
                y0 = y
            if y > y1:
                y1 = y
print("bbox", x0, y0, x1, y1)

side = max(x1 - x0, y1 - y0) + 8
cx, cy = (x0 + x1) // 2, (y0 + y1) // 2
box = (cx - side // 2, cy - side // 2, cx + side // 2, cy + side // 2)
card = btn.crop(box).resize((512, 512), Image.LANCZOS).convert("RGBA")

# 圆遮罩用 4 倍超采样，缩下来边缘才有抗锯齿
m = Image.new("L", (512 * 4, 512 * 4), 0)
ImageDraw.Draw(m).ellipse((0, 0, 512 * 4 - 1, 512 * 4 - 1), fill=255)
mask = m.resize((512, 512), Image.LANCZOS)
card.putalpha(mask)
card = card.resize((128, 128), Image.LANCZOS)
card.save(os.path.join(OUT, "start_btn.png"))
io.open(os.path.join(OUT, "start_btn.rgba"), "wb").write(card.tobytes())

print("icon", icon.size, "btn", card.size)
