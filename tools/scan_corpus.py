"""Quet co gioi han thu muc KCC_MANGA_ROOT de tim ung vien corpus. Output: work/scan.json"""
import json, os, random, sys
from pathlib import Path
from PIL import Image
import numpy as np

import os, sys
def _manga_root():
    """Thư mục ảnh test: biến môi trường KCC_MANGA_ROOT hoặc file .local/manga_root.txt (không commit)."""
    v = os.environ.get("KCC_MANGA_ROOT")
    f = Path(__file__).resolve().parent.parent / ".local" / "manga_root.txt"
    if not v and f.exists(): v = f.read_text(encoding="utf8").strip()
    if not v: sys.exit("Đặt KCC_MANGA_ROOT hoặc ghi đường dẫn vào .local/manga_root.txt")
    return Path(v)
ROOT = _manga_root()
random.seed(7)
EXT = {".jpg", ".jpeg", ".png", ".webp", ".gif"}
out = []
for series in sorted(p for p in ROOT.iterdir() if p.is_dir() and not p.name.startswith((".", "_"))):
    chaps = [c for c in series.iterdir() if c.is_dir()]
    random.shuffle(chaps)
    for ch in chaps[:2]:
        files = sorted(f for f in ch.iterdir() if f.suffix.lower() in EXT)[:40]
        if len(files) < 8:
            continue
        info = dict(series=series.name, chapter=ch.name, n=len(files), exts={}, wide=0, tall=0,
                    color=0, gray_rgb=0, modes={}, sizes={})
        for f in files:
            try:
                im = Image.open(f)
                w, h = im.size
                e = f.suffix.lower(); info["exts"][e] = info["exts"].get(e, 0) + 1
                info["modes"][im.mode] = info["modes"].get(im.mode, 0) + 1
                info["sizes"][f"{w}x{h}"] = info["sizes"].get(f"{w}x{h}", 0) + 1
                if w > h: info["wide"] += 1
                if h > 2.5 * w: info["tall"] += 1
                if im.mode in ("RGB", "RGBA", "P"):
                    t = im.convert("RGB"); t.thumbnail((64, 64))
                    a = np.asarray(t).astype(int)
                    sat = (a.max(2) - a.min(2)).mean()
                    if sat > 12: info["color"] += 1
                    elif im.mode == "RGB": info["gray_rgb"] += 1
            except Exception as ex:
                info.setdefault("err", 0); info["err"] += 1
        info["sizes"] = dict(sorted(info["sizes"].items(), key=lambda kv: -kv[1])[:3])
        out.append(info)
Path("work").mkdir(exist_ok=True)
json.dump(out, open("work/scan.json", "w", encoding="utf8"), ensure_ascii=False, indent=1)
print(len(out), "chapters scanned")
