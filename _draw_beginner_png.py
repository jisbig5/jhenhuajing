# -*- coding: utf-8 -*-
"""绘制《眞畵境 初学者图文入门》单张 PNG 信息图。"""
from PIL import Image, ImageDraw, ImageFont

W, H = 1400, 2020
REG = r"C:\Windows\Fonts\msyh.ttc"
BOLD = r"C:\Windows\Fonts\msyhbd.ttc"

def F(size, bold=False):
    return ImageFont.truetype(BOLD if bold else REG, size)

BLUE   = "#2E6FD8"
ORANGE = "#F26B1D"
GREEN  = "#2EA36F"
PURPLE = "#8A5CD8"
RED    = "#D83F6B"
GOLD   = "#E3B21C"
INK    = "#1F2937"
SUB    = "#5B6B7E"
LINE   = "#DEE6F0"
BG     = "#F5F7FB"
WHITE  = "#FFFFFF"

def tint(hexc, a):
    h = hexc.lstrip("#")
    r, g, b = int(h[0:2],16), int(h[2:4],16), int(h[4:6],16)
    return (r, g, b, a)

def rr(d, box, r, fill, outline=None, width=1):
    d.rounded_rectangle(box, radius=r, fill=fill, outline=outline, width=width)

def txt(d, xy, s, size, fill=INK, bold=False, anchor=None):
    d.text(xy, s, font=F(size, bold), fill=fill, anchor=anchor)

def arrow(d, x1, y1, x2, y2, color, w=3):
    d.line([(x1,y1),(x2,y2)], fill=color, width=w)
    if x2 > x1:
        d.polygon([(x2,y2),(x2-12,y2-7),(x2-12,y2+7)], fill=color)
    elif y2 > y1:
        d.polygon([(x2,y2),(x2-7,y2-12),(x2+7,y2-12)], fill=color)

img = Image.new("RGBA", (W, H), BG)
d = ImageDraw.Draw(img)

# ---- 顶部标题 ----
for x in range(W):
    t = x / W
    r = int(46 + (138-46)*t); g = int(111 + (92-111)*t); b = int(216 + (216-216)*t)
    d.line([(x,0),(x,212)], fill=(r,g,b,255))
txt(d, (60, 62), "眞畵境 · 初学者入门", 56, WHITE, True)
txt(d, (62, 146), "两个程序，拖过去就完成 —— 看图就会，不用背操作", 27, "#EAF1FF")
for i, (label, col) in enumerate([("拖过去就完成", "#3E82E8"), ("不动原文件", "#3FB487"), ("全程繁体", "#9C74E0")]):
    x = 62 + i*250
    rr(d, (x, 184, x+228, 226), 21, WHITE, None)
    txt(d, (x+114, 205), label, 17, col, True, anchor="mm")

# ---- 区块标题 helper ----
def section(y, title, sub=None):
    rr(d, (58, y+6, 66, y+38), 4, BLUE)
    txt(d, (84, y), title, 31, INK, True)
    if sub:
        txt(d, (86, y+44), sub, 19, SUB)

# ---- 1. 两个入口 ----
section(244, "先分清：两个程序，各管一摊")
cards = [
    (58, BLUE, "圖", "图片模式", "管照片：调色、按关键字找图、从网上抓图"),
    (720, ORANGE, "檔", "文件模式", "管文件：两栏对照、多栏浏览、按方案压缩"),
]
for x, col, glyph, title, desc in cards:
    rr(d, (x, 312, x+622, 486), 14, WHITE, LINE, 2)
    rr(d, (x+26, 340, x+110, 424), 12, tint(col, 30))
    txt(d, (x+68, 382), glyph, 38, col, True, "mm")
    txt(d, (x+132, 346), title, 30, INK, True)
    txt(d, (x+132, 396), desc, 19, SUB)

# ---- 2. 核心：拖到哪变成什么 ----
section(520, "最重要的一件事：拖到哪，就变成什么",
        "同一个文件夹，拖到不同地方做不同的事 —— 不用先填表单解释意图")
rr(d, (58, 632, 332, 770), 14, "#EEF3FA", LINE, 2)
txt(d, (195, 676), "一个文件夹", 25, INK, True, "mm")
txt(d, (195, 714), "（文件本身不动）", 17, SUB, anchor="mm")

rows = [
    (628, BLUE,   "拖到主页砖",     "＝ 加入收藏"),
    (710, GREEN,  "拖到关键字砖",   "＝ 贴上标签"),
    (792, ORANGE, "拖到分装箱",     "＝ 归档整理"),
    (874, PURPLE, "拖到压缩方案砖", "＝ 立即压缩"),
]
d.line([(332,701),(420,701)], fill="#94A3B8", width=3)
d.line([(420,658),(420,904)], fill="#94A3B8", width=3)
for y, col, name, meaning in rows:
    arrow(d, 420, y+29, 548, y+29, "#94A3B8", 3)
    rr(d, (552, y, 1338, y+58), 10, tint(col, 22), tint(col, 90), 1)
    rr(d, (552, y, 558, y+58), 3, col)
    txt(d, (578, y+29), name, 23, INK, True, "lm")
    txt(d, (880, y+29), meaning, 21, col, True, "lm")
txt(d, (720, 950), "拖错了？Ctrl+Z 撤销，或到回收桶还原。", 18, SUB, anchor="mm")

# ---- 3. 六个功能 ----
section(976, "八个功能里最常用的六个", "不用一次学完，看到哪个顺眼先试哪个")
feats = [
    (BLUE,   "主", "主页：摆砖",       "常用文件夹变成砖放门口，双击打开，拖进去归盒。"),
    (ORANGE, "採", "採集：抓网图",     "贴上网址抓原图，群组、回覆里的图也一起抓。"),
    (GREEN,  "鍵", "关键字：多标签",   "照片不挪位置，贴标签就能从多条路找到。"),
    (PURPLE, "調", "画廊：先试再存",   "鼠标悬停试调色，满意才保存，原图不动。"),
    (BLUE,   "欄", "多栏：看多层",     "一次看好几层目录，不用反复点回退。"),
    (RED,    "壓", "压缩：拖砖就压",   "拖到方案砖按该方案压缩，砖上有锁＝会加密。"),
]
for i, (col, glyph, title, desc) in enumerate(feats):
    cx = 58 + (i % 2) * 680
    cy = 1052 + (i // 2) * 176
    rr(d, (cx, cy, cx+622, cy+158), 12, WHITE, LINE, 2)
    rr(d, (cx+22, cy+22, cx+94, cy+94), 10, tint(col, 28))
    txt(d, (cx+58, cy+58), glyph, 31, col, True, "mm")
    txt(d, (cx+118, cy+28), title, 25, INK, True)
    txt(d, (cx+118, cy+76), desc, 18, SUB)

# ---- 4. 三步上手 ----
section(1608, "第一次用，三步上手")
steps = [
    ("1", "先玩主页", "拖一两个文件夹进去变砖，试双击打开、右键改名，确认「拖进去不等于搬文件」。"),
    ("2", "再试拖放", "拖到关键字砖贴标签，拖到分装箱归档；不对就 Ctrl+Z。"),
    ("3", "按偏好深入", "爱修图玩画廊和採集；常搬文件玩多栏、会话和压缩方案。"),
]
for i, (n, title, desc) in enumerate(steps):
    y = 1686 + i*84
    rr(d, (58, y, 1338, y+72), 10, WHITE, LINE, 1)
    rr(d, (74, y+14, 116, y+56), 21, BLUE)
    txt(d, (95, y+35), n, 22, WHITE, True, "mm")
    txt(d, (136, y+35), title, 23, INK, True, "lm")
    txt(d, (340, y+35), desc, 18, SUB, anchor="lm")

# ---- 页脚提示 ----
rr(d, (58, 1950, 1338, 2004), 10, "#EDF2F9")
txt(d, (78, 1977), "小提醒：界面里的「叶」就是一般说的「页」；「盒子」是主页分组，「分装箱」是文件归档，两者不同。", 17, SUB, anchor="lm")

out = r"C:\Users\HP\WorkBuddy\2026-12-01-17-09-28\眞畵境_初學者功能圖文介紹.png"
img.convert("RGB").save(out, "PNG", optimize=True)
print("saved:", out, img.size)
