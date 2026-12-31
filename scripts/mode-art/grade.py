# The finish a render gets before it ships: a little more contrast and color, a soft bloom, and WebP.
import os
from PIL import Image, ImageChops, ImageEnhance, ImageFilter

HERE = os.path.dirname(os.path.abspath(__file__))
R = os.path.join(HERE, "out", "")
O = os.path.join(HERE, "..", "..", "apps", "web", "src", "modes", "art", "")
for n in [
    "bo1",
    "bo3",
    "random_",
    "battlegrounds",
    "jlards",
    "daily",
    "lobby",
    "casual",
    "challenge",
    "practice",
    "dungeon",
    "assault",
    "puzzles",
    "tutorial",
]:
    hi = R + n + "_hi.png"
    src = hi if os.path.exists(hi) else R + n + ".png"
    i = Image.open(src).convert("RGB").resize((1200, 900), Image.LANCZOS)
    b = i.point(lambda v: max(0, int((v - 190) * 3.2))).filter(ImageFilter.GaussianBlur(16))
    i = ImageChops.screen(i, b.point(lambda v: int(v * 0.45)))
    i = ImageEnhance.Color(ImageEnhance.Contrast(i).enhance(1.1)).enhance(1.18)
    p = O + n.rstrip("_") + ".webp"
    i.save(p, quality=80, method=6)
    print(n, "full" if src == hi else "draft", os.path.getsize(p) // 1024, "KB")
