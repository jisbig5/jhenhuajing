#!/usr/bin/env python3
"""JhenHuaJing 圖標產生器（v29.18）
來源：assets/deer-head-source.png（新版：白花枝 + 深色底，版畫線風格，跟 LightCraft 的猞猁圖標同一路）
規則：
  · 色塊大小與 LightCraft 圖標一致 —— 滿版圓角方塊，圓角半徑 ≈ 19% 邊長（取自 lightcraft hicolor 512 實測）
  · 底色換成「LightCraft 同純度、同明度」的紫色：LightCraft 底 #F2A516 的 S=0.909 / V=0.949，
    配上 LightCraft 自家的紫相 H≈267°，得 #7916F2
輸出：jhenhuajing_icon.png / jhenhuajing_icon_clean.png(512)、jhenhuajing_winicon.png / jhenhuajing_winicon_clean.png(128)、jhenhuajing.ico
"""
import os
from PIL import Image, ImageDraw
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "deer-head-source.png")
PURPLE = (121, 22, 242)      # #7916F2：H 267 / S 0.909 / V 0.949（與 LightCraft 底 #F2A516 同純度同明度）
RADIUS_RATIO = 0.191         # LightCraft hicolor 512：頂端左右各內縮 98px = 19.1%

def load_square(path):
    """把來源圖（白底＋酒紅圓角方塊）裁成「滿版方形」。
    舊版只做白底 bbox 方化，四周白邊會留在色塊外面，輸出後就變成圖標外圍一圈白框
    ——使用者回報的「圖標瑕疵」。改成：先抓圓角方塊的實際範圍（酒紅，不是深綠葉），
    裁到它，再等比拉伸成正方形（來源本來略高，拉伸約 10%，有機題材看不出來），
    最後把「與邊界相連的白色」整片填成底色，角上就不會再有白楔子。"""
    im = Image.open(path).convert("RGB")
    a = np.asarray(im).astype(np.int16)
    r, g, b = a[:, :, 0], a[:, :, 1], a[:, :, 2]
    # 酒紅底：偏紅、暗、紅通道明顯高於綠藍；深綠葉片（g 接近 r）不會被誤抓
    red = (r > 50) & (r < 200) & (r > g + 45) & (r > b + 45) & (g < 80)
    ys, xs = np.where(red)
    if len(xs) == 0:
        raise SystemExit("找不到酒紅底色塊")
    box = (xs.min(), ys.min(), xs.max() + 1, ys.max() + 1)
    crop = im.crop(box)
    w, h = crop.size
    # 邊界相連的白 → 填底色（白花、白花瓣不與邊界相連，所以安全）
    ca = np.asarray(crop).astype(np.uint8).copy()
    white = (ca[:, :, 0] > 232) & (ca[:, :, 1] > 232) & (ca[:, :, 2] > 232)
    wim = Image.fromarray((white * 255).astype(np.uint8))
    for seed in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)]:
        if white[seed[1], seed[0]]:
            ImageDraw.floodfill(wim, seed, 128, thresh=24)
    bgm = np.asarray(wim) == 128
    ca[bgm] = np.array(PURPLE, dtype=np.uint8)
    sq = Image.fromarray(ca).resize((1024, 1024), Image.LANCZOS)
    return sq

def recolor_bg(sq):
    a = np.asarray(sq).astype(np.float32)
    r, g, b = a[:, :, 0], a[:, :, 1], a[:, :, 2]
    # 深色底判別：偏紅、暗、不是白花/綠葉/金蕊
    m = (r > 60) & (r < 165) & (g < 80) & (b < 95) & (r > g + 30)
    ref = np.median(a[m], axis=0)
    lum = (0.2126 * r + 0.7152 * g + 0.0722 * b)
    ref_l = 0.2126 * ref[0] + 0.7152 * ref[1] + 0.0722 * ref[2]
    k = np.clip(lum / max(ref_l, 1.0), 0.0, 1.0)
    for i, c in enumerate(PURPLE):
        a[:, :, i] = np.where(m, c * k + (1 - k) * 0, a[:, :, i])
    return Image.fromarray(a.clip(0, 255).astype(np.uint8))

def squircle(sq, side=1024):
    base = sq.resize((side, side), Image.LANCZOS)
    ss = 4
    mask = Image.new("L", (side * ss, side * ss), 0)
    d = ImageDraw.Draw(mask)
    r = int(side * ss * RADIUS_RATIO)
    d.rounded_rectangle([0, 0, side * ss - 1, side * ss - 1], radius=r, fill=255)
    mask = mask.resize((side, side), Image.LANCZOS)
    out = base.convert("RGBA")
    # 半透明邊緣把底色補回去，避免一圈白邊
    al = np.asarray(out)[:, :, :3].astype(np.float32)
    mk = np.asarray(mask).astype(np.float32)[:, :, None] / 255.0
    comp = al * mk + np.array(PURPLE, dtype=np.float32) * (1 - mk)
    out = Image.fromarray(comp.clip(0, 255).astype(np.uint8)).convert("RGBA")
    out.putalpha(mask)
    return out

def main():
    sq = load_square(SRC)
    sq = recolor_bg(sq)
    ic = squircle(sq, 1024)
    ic.save(os.path.join(HERE, "deer-source.png"))
    for name, size in [("jhenhuajing_icon.png", 512), ("jhenhuajing_icon_clean.png", 512), ("jhenhuajing_winicon.png", 128), ("jhenhuajing_winicon_clean.png", 128)]:
        ic.resize((size, size), Image.LANCZOS).save(os.path.join(HERE, name))
    ico_path = os.path.join(HERE, "jhenhuajing.ico")
    ic.resize((256, 256), Image.LANCZOS).save(ico_path, sizes=[(256, 256), (128, 128), (64, 64), (48, 48), (32, 32), (24, 24), (16, 16)])
    print("icon ok")

if __name__ == "__main__":
    main()
