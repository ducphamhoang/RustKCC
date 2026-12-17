"""Them case PDF Flate (anh khong phai JPEG) vao tests/corpus.json (idempotent).
  .venv-ref/Scripts/python.exe tools/add_pdf_cases.py
PDF dung ảnh PNG từ work/input (gray / RGB / palette) -> PyMuPDF nhúng bằng Flate."""
import io, json
from pathlib import Path
import pymupdf
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
inp = ROOT / "work" / "input"
CASES = [("c23_pdf_flate_gray", "c02_L_jpg", "L", "PDF anh Flate xam"),
         ("c24_pdf_flate_rgb", "c05_color_covers", "RGB", "PDF anh Flate RGB"),
         ("c25_pdf_flate_palette", "c04_png_palette", "P", "PDF anh palette (PNG mode P)")]
corpus = json.load(open(ROOT / "tests" / "corpus.json", encoding="utf8"))
corpus["cases"] = [c for c in corpus["cases"] if c["id"] not in {x[0] for x in CASES}]
for cid, src, mode, desc in CASES:
    imgs = sorted(p for p in (inp / src).iterdir() if p.suffix.lower() in (".jpg", ".jpeg", ".png"))[:4]
    dst = inp / (cid + ".pdf")
    doc = pymupdf.open()
    for f in imgs:
        im = Image.open(f)
        im = im.convert(mode) if mode != "P" or im.mode != "P" else im
        buf = io.BytesIO(); im.save(buf, "PNG")
        pg = doc.new_page(width=im.width * 0.75, height=im.height * 0.75)
        pg.insert_image(pg.rect, stream=buf.getvalue())
    doc.save(dst, garbage=4, deflate=False)
    with pymupdf.open(dst) as d:
        print(cid, [(x[5], x[8]) for x in d[0].get_images()], "pages", d.page_count)
    corpus["cases"].append({"id": cid, "source": "synthetic:" + src, "desc": desc, "n_pages": len(imgs),
        "input": str(dst.relative_to(ROOT)).replace("\\", "/"), "files": [dst.name], "sets": ["default", "manga", "cbz"]})
json.dump(corpus, open(ROOT / "tests" / "corpus.json", "w", encoding="utf8"), indent=1, ensure_ascii=False)
