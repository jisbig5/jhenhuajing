#!/usr/bin/env python3
"""JhenHuaJing Windows 圖標底：9 階斜向階梯漸層（v30.36）
做法：45° 方向切 9 階，同一黃相、只改明度（#783E00 → #FFCE40），
階與階只留 1.5px 抗鋸齒過渡（純色階梯，沒有亮線/暗線，也不是平滑漸層）。
主體（柴犬）用平塗底色鍵出 alpha 後原樣保留，只換背景。
輸出：jhenhuajing_winicon.png(512) / jhenhuajing_winicon_clean.png(128) / jhenhuajing.ico(16~256)
用法：python3 make_winicon_steps.py   （需先有 src_flat.png = 平塗黃底的原始圖標）
"""
from PIL import Image
import numpy as np, sys, os

K = np.array([230, 161, 25], np.float32)   # 原平塗底色
STEPS = 9
DARK = (120, 62, 0)
LIGHT = (255, 206, 64)
FEATHER_PX = 1.5

def steps_bg(n):
    y, x = np.mgrid[0:n, 0:n].astype(np.float32)
    u = ((x - y) / n + 1.0) / 2.0          # 0=左下角 1=右上角
    cols = [np.array(DARK, float) * (1 - i / (STEPS - 1)) +
            np.array(LIGHT, float) * (i / (STEPS - 1)) for i in range(STEPS)]
    img = np.zeros((n, n, 3), np.float32)
    idx = np.clip(np.floor(u * STEPS).astype(np.int32), 0, STEPS - 1)
    for i in range(STEPS):
        img[idx == i] = cols[i]
    fw = FEATHER_PX / n
    for k in range(1, STEPS):
        b = k / STEPS
        d = np.abs(u - b)
        m = d < fw
        w = np.clip(((u - b) / fw + 1) / 2, 0, 1)[..., None]
        img = np.where(m[..., None], cols[k - 1] * (1 - w) + cols[k] * w, img)
    return img

def main():
    src = sys.argv[1] if len(sys.argv) > 1 else "src_flat.png"
    here = os.path.dirname(os.path.abspath(__file__))
    flat = Image.open(os.path.join(here, src)).convert("RGBA").resize((512, 512), Image.LANCZOS)
    a = np.asarray(flat).astype(np.float32)
    rgb = a[:, :, :3]
    alpha = np.clip((np.abs(rgb - K).max(axis=2) - 8) / 155.0, 0, 1)
    fg = np.zeros_like(rgb)
    m = alpha > 0.03
    fg[m] = (rgb[m] - (1 - alpha[m, None]) * K[None, :]) / alpha[m, None]
    out = (np.clip(fg, 0, 255) * alpha[..., None] +
           steps_bg(512) * (1 - alpha[..., None]))
    ic = Image.fromarray(np.concatenate([out.clip(0, 255), a[:, :, 3:]], axis=2).astype(np.uint8))
    ic.save(os.path.join(here, "jhenhuajing_winicon.png"))
    ic.resize((128, 128), Image.LANCZOS).save(os.path.join(here, "jhenhuajing_winicon_clean.png"))
    ic.save(os.path.join(here, "jhenhuajing.ico"),
            sizes=[(256, 256), (128, 128), (64, 64), (48, 48), (32, 32), (24, 24), (16, 16)])
    print("icon ok: 9 steps")

if __name__ == "__main__":
    main()
