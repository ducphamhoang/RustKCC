"""Dung tests/corpus.json va vat chat hoa input vao work/input/<case>/ (toi da MAXP anh/case).
Chay lai bat ky luc nao (idempotent): .venv-ref/Scripts/python.exe tools/make_corpus.py"""
import json, os, shutil, zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
import os, sys
def _manga_root():
    """Thư mục ảnh test: biến môi trường KCC_MANGA_ROOT hoặc file .local/manga_root.txt (không commit)."""
    v = os.environ.get("KCC_MANGA_ROOT")
    f = Path(__file__).resolve().parent.parent / ".local" / "manga_root.txt"
    if not v and f.exists(): v = f.read_text(encoding="utf8").strip()
    if not v: sys.exit("Đặt KCC_MANGA_ROOT hoặc ghi đường dẫn vào .local/manga_root.txt")
    return Path(v)
MANGA = _manga_root()
MAXP = 20
EXT = {".jpg", ".jpeg", ".png", ".webp", ".gif"}

OPTION_SETS = {  # ten -> tham so CLI chung cho ca KCC ref va ban Rust (khong gom -p/-o/input)
    "default":    ["-p", "KPW5", "-f", "EPUB"],
    "manga":      ["-p", "KPW5", "-f", "EPUB", "-m"],
    "hq":         ["-p", "KPW5", "-f", "EPUB", "-q"],
    "upscale":    ["-p", "KPW5", "-f", "EPUB", "-u"],
    "stretch":    ["-p", "KPW5", "-f", "EPUB", "-s"],
    "crop0":      ["-p", "KPW5", "-f", "EPUB", "-c", "0"],
    "crop1":      ["-p", "KPW5", "-f", "EPUB", "-c", "1"],
    "split0":     ["-p", "KPW5", "-f", "EPUB", "-r", "0"],
    "split1":     ["-p", "KPW5", "-f", "EPUB", "-r", "1"],
    "cbz":        ["-p", "KPW5", "-f", "CBZ"],
    "pdfout":     ["-p", "KPW5", "-f", "PDF"],
    "legacyx":    ["-p", "KPW5", "-f", "EPUB", "--legacyextract"],
    "lightnovel": ["-p", "KPW5", "-f", "EPUB", "--lightnovel"],
    "ln_color":   ["-p", "KPW5", "-f", "CBZ", "--lightnovel", "--forcecolor"],
    "pnglegacy":  ["-p", "KPW5", "-f", "CBZ", "--forcepng", "--pnglegacy"],
    "pngrgb":     ["-p", "KPW5", "-f", "CBZ", "--forcepng", "--force-png-rgb"],
    "pngrgb_k":   ["-p", "KO", "-f", "EPUB", "--forcepng", "--force-png-rgb"],
    "pdf200":     ["-p", "KPW5", "-f", "PDF-200MB"],
    "mozjpeg":    ["-p", "KPW5", "-f", "EPUB", "--mozjpeg"],
    "moz_color":  ["-p", "KPW5", "-f", "CBZ", "--mozjpeg", "--forcecolor"],
    "moz_ks":     ["-p", "KS", "-f", "EPUB", "--mozjpeg"],
    "moz_ebok":   ["-p", "KPW5", "-f", "EPUB", "--mozjpeg", "--ebok", "--tempdir"],
    "wallpaper":  ["-p", "KPW5", "-f", "EPUB", "--wallpaper"],
    "wallp_nr":   ["-p", "KPW5", "-f", "EPUB", "--wallpaper", "--norotate"],
    "maxstrips":  ["-p", "KPW5", "-f", "EPUB", "--maximizestrips"],
    "maxstrips_m":["-p", "KPW5", "-f", "CBZ", "--maximizestrips", "-m"],
    "scc":        ["-p", "KPW5", "-f", "EPUB", "--smartcovercrop"],
    "scc_m":      ["-p", "KPW5", "-f", "EPUB", "--smartcovercrop", "-m"],
    "scc_cbz":    ["-p", "KPW5", "-f", "CBZ", "--smartcovercrop"],
    "scc_pdf":    ["-p", "KPW5", "-f", "PDF", "--smartcovercrop", "-m"],
    "coverfill":  ["-p", "KPW5", "-f", "EPUB", "--coverfill"],
    "noproc":     ["-p", "KPW5", "-f", "EPUB", "-n"],
    "noproc_cbz": ["-p", "KPW5", "-f", "CBZ", "-n"],
    "customsize": ["-p", "KPW5", "-f", "EPUB", "--customwidth", "1000", "--customheight", "1400"],
    "customw":    ["-p", "KS", "-f", "EPUB", "--customwidth", "1200"],
    "filename":   ["-p", "KPW5", "-f", "CBZ", "--filename", "my:book/name!"],
    "pdfout_m":   ["-p", "KPW5", "-f", "PDF", "-m"],
    "pdfout_png": ["-p", "KPW5", "-f", "PDF", "--forcepng"],
    "pdfout_rmk": ["-p", "RmkPP", "-f", "PDF"],
    "forcecolor": ["-p", "KPW5", "-f", "EPUB", "--forcecolor"],
    "gamma":      ["-p", "KPW5", "-f", "EPUB", "-g", "1.8"],
    "k2_4level":  ["-p", "K2", "-f", "EPUB"],
    "kobo":       ["-p", "KoF", "-f", "EPUB"],
    "twopanel":   ["-p", "KPW5", "-f", "EPUB", "-2"],
    "spreadshift":["-p", "KPW5", "-f", "EPUB", "-m", "--spreadshift"],
    "cp2":        ["-p", "KPW5", "-f", "EPUB", "--cp", "2.0", "--cm", "0.1"],
    "blackb":     ["-p", "KPW5", "-f", "EPUB", "--blackborders"],
    "whiteb_cbz": ["-p", "KPW5", "-f", "CBZ", "--whiteborders"],
    "rotright":   ["-p", "KPW5", "-f", "EPUB", "-r", "1", "--rotateright"],
    "norotate":   ["-p", "KPW5", "-f", "EPUB", "-r", "1", "--norotate"],
    "stretch_cbz":["-p", "KPW5", "-f", "CBZ", "-s"],
    "forcepng_cbz":["-p", "KPW5", "-f", "CBZ", "--forcepng"],
    "forcepng_kobo":["-p", "KoF", "-f", "EPUB", "--forcepng"],
    "ks":         ["-p", "KS", "-f", "EPUB"],
    "kcs_color":  ["-p", "KCS", "-f", "EPUB", "--forcecolor"],
    "k1_cbz":     ["-p", "K1", "-f", "CBZ"],
    "kdx":        ["-p", "KDX"],
    "koa":        ["-p", "KoA", "-m"],
    "rotfirst":   ["-p", "KPW5", "-f", "EPUB", "-r", "1", "--rotatefirst", "-m"],
    "presmargin": ["-p", "KPW5", "-f", "EPUB", "-c", "1", "--preservemargin", "20"],
    "noac":       ["-p", "KPW5", "-f", "EPUB", "--noautocontrast"],
    "colorac":    ["-p", "KPW5", "-f", "EPUB", "--forcecolor", "--colorautocontrast"],
    "onepage":    ["-p", "KPW5", "-f", "EPUB", "--onepagelandscape", "--invertdirection", "--vertical4panel"],
    "hq_two":     ["-p", "KPW5", "-f", "EPUB", "-q", "-2"],
    "ipc1":       ["-p", "KPW5", "-f", "EPUB", "--ipc", "1"],
    "ipc2":       ["-p", "KPW5", "-f", "EPUB", "--ipc", "2"],
    "autolevel":  ["-p", "KPW5", "-f", "EPUB", "--autolevel"],
    "mt1":        ["-p", "KPW5", "-f", "EPUB", "--metadatatitle", "1"],
    "mt2":        ["-p", "KoA", "-f", "EPUB", "--metadatatitle", "2"],
    "ts1":        ["-p", "KPW5", "-f", "EPUB", "--ts", "1"],
    "b2":         ["-p", "KPW5", "-f", "CBZ", "-b", "2"],
    "b1_ts1":     ["-p", "KPW5", "-f", "EPUB", "-b", "1", "--ts", "1"],
    "rainbow":    ["-p", "KPW5", "-f", "EPUB", "--eraserainbow"],
    "rainbow_color":["-p", "KPW5", "-f", "EPUB", "--eraserainbow", "--forcecolor"],
    "norot_ks":   ["-p", "KS", "-f", "EPUB", "-r", "1", "--norotate"],
    "norot_k1920":["-p", "K1920", "-f", "EPUB", "-r", "1", "--norotate"],
    "forcepng_kindle":["-p", "KPW5", "-f", "EPUB", "--forcepng"],
    "webp_cbz":   ["-p", "KPW5", "-f", "CBZ", "--webp"],
    "webp_kobo":  ["-p", "KoF", "-f", "EPUB", "--webp"],
    "webp_lossless":["-p", "KPW5", "-f", "CBZ", "--webp", "--forcepng"],
    "keepci":     ["-p", "KPW5", "-f", "CBZ", "--keepcomicinfo", "1"],
    "fp_kindle_noq":["-p", "KPW5", "-f", "EPUB", "--forcepng", "--noquantize"],
    "fp_ks":      ["-p", "KS", "-f", "EPUB", "--forcepng"],
    "pdfw":       ["-p", "KPW5", "-f", "EPUB", "--pdfwidth"],
    "kfx":        ["-p", "KPW5", "-f", "KFX", "-m"],
    "kfx_k11":    ["-p", "K11", "-f", "KFX"],
    "webtoon":    ["-p", "KPW5", "-f", "EPUB", "-w"],
}
BASE = ["default", "manga", "twopanel", "spreadshift", "cp2", "blackb", "whiteb_cbz", "rotright", "norotate", "stretch_cbz", "forcepng_cbz", "forcepng_kobo", "ks", "kcs_color", "k1_cbz", "kdx", "koa", "rotfirst", "presmargin", "noac", "colorac", "onepage", "hq_two", "ipc1", "ipc2", "autolevel", "rainbow", "rainbow_color", "forcepng_kindle", "webp_cbz", "webp_kobo", "webp_lossless", "fp_kindle_noq", "fp_ks"]

# id, nguon (series/chapter), so anh toi da, mo ta, option set bo sung ngoai BASE
CASES = [
    ("c01_gray_rgb_jpg", "Hunter X Hunter/Chapter-405", "RGB xam (jpg), 1 trang cao 880x2047", ["hq", "crop0", "crop1", "split0", "split1", "gamma"]),
    ("c02_L_jpg", "Clover/Chapter-19", "mode L jpg, 1 trang mau xen", ["upscale", "stretch", "k2_4level", "kobo"]),
    ("c03_spreads_png_mix", "Fairy Tail/Chapter-320", "5 trang doi ngang, jpg+png", ["split0", "split1", "cbz"]),
    ("c04_png_palette", "Kushuku Gakkou No Alice/Chapter-2", "PNG mode P 1120x1600", ["hq", "cbz", "crop0"]),
    ("c05_color_covers", "Claymore-waifu/covers", "toan anh mau 760x1200", ["forcecolor", "cbz", "gamma"]),
    ("c06_color_palette_mixed", "Tình Yêu Giả Tạo/Chapter-15", "mode P, xen trang mau, trang cao", ["forcecolor", "crop1"]),
    ("c07_rgba_png_jpeg", "Mysterious Girlfriend X/Chapter-14", "RGBA/png/jpeg/L tron lan, anh nho", ["crop0", "upscale"]),
    ("c08_small_wide", "Mashle Magic And Muscles/Chapter-94", "anh nho 900x450, 900x657 + trang doi", ["split0", "split1", "upscale"]),
    ("c09_webp_webtoon", "Hội Pháp Sư Nhiệm Vụ 100 Năm/Chapter-201", "webp 900x4000 (webtoon that)", ["webtoon"]),
    ("c10_gif_oddsizes", "Fairy Tail/Chapter-367", "gif dong 9 frame, kich thuoc le", ["crop0", "cbz"]),
]
CBZ_CASE = ("c11_cbz_input", "Dr.stone/Chapter-92", "dau vao .cbz tu 15 trang", ["cbz"])


def pick(src, n):
    d = MANGA / src
    return sorted(f for f in d.iterdir() if f.suffix.lower() in EXT)[:n]


def main():
    inp = ROOT / "work" / "input"
    corpus = {"option_sets": OPTION_SETS, "cases": []}
    for cid, src, desc, extra in CASES + [CBZ_CASE]:
        is_cbz = cid.startswith("c11")
        files = pick(src, 15 if is_cbz else MAXP)
        dst = inp / cid
        if dst.exists() and not dst.is_file():
            shutil.rmtree(dst)
        inp.mkdir(parents=True, exist_ok=True)
        if is_cbz:
            dst = inp / (cid + ".cbz")
            with zipfile.ZipFile(dst, "w", zipfile.ZIP_STORED) as z:
                for f in files:
                    z.write(f, f.name)
        else:
            dst.mkdir(parents=True)
            for f in files:
                shutil.copy2(f, dst / f.name)
        corpus["cases"].append({
            "id": cid, "source": src, "desc": desc, "n_pages": len(files),
            "input": str(dst.relative_to(ROOT)).replace("\\", "/"),
            "files": [f.name for f in files],
            "sets": BASE + extra,
        })
    # --- case nhiều chương (thư mục con), tên cần slugify
    MULTI = [("c12_multi_chapter", {
        "Chapter 10 - Tên Đẹp!": ("Clover/Chapter-19", 3),
        "Chapter 2 - Đầu Tiên": ("Dr.stone/Chapter-92", 3),
        "Chương 3": ("Clover/Chapter-19", 2),
        "vol.1": {"ch 1": ("Fairy Tail/Chapter-320", 3), "ch 12": ("Dr.stone/Chapter-92", 2)},
        "__root__": ("Hunter X Hunter/Chapter-405", 2)}),
        ("c13_multi_nat", {"Ch1": ("Clover/Chapter-19", 2), "Ch2": ("Dr.stone/Chapter-92", 2), "Ch10": ("Clover/Chapter-19", 2), "ch3 b": ("Fairy Tail/Chapter-320", 2)})]
    def put(base, spec):
        for name, v in spec.items():
            if name == "__root__":
                src, n = v
                for f in pick(src, n): shutil.copy2(f, base / ("root_" + f.name))
            elif isinstance(v, dict):
                (base / name).mkdir(parents=True); put(base / name, v)
            else:
                src, n = v
                (base / name).mkdir(parents=True)
                for f in pick(src, n): shutil.copy2(f, base / name / f.name)
    for cid, spec in MULTI:
        dst = inp / cid
        if dst.exists(): shutil.rmtree(dst)
        dst.mkdir(parents=True)
        put(dst, spec)
        fl = sorted(str(p.relative_to(dst)) for p in dst.rglob("*") if p.is_file())
        corpus["cases"].append({"id": cid, "source": "multi", "desc": "nhieu thu muc con/chuong", "n_pages": len(fl),
            "input": str(dst.relative_to(ROOT)).replace("\\", "/"), "files": fl,
            "sets": ["default", "manga", "cbz", "hq", "ks", "koa", "forcepng_cbz", "ts1", "b2", "b1_ts1"]})
    # --- case ComicInfo.xml thật (BillyBat): xml ở gốc + chapter-NNNN
    bb = MANGA / "BillyBat-waifu" / "Billy Bat - Volume 01"
    dst = inp / "c14_comicinfo"
    if dst.exists(): shutil.rmtree(dst)
    dst.mkdir(parents=True)
    shutil.copy2(bb / "ComicInfo.xml", dst / "ComicInfo.xml")
    for ch in sorted(d.name for d in bb.iterdir() if d.is_dir())[:3]:
        (dst / ch).mkdir()
        for f in sorted(f for f in (bb / ch).iterdir() if f.suffix.lower() in EXT)[:3]:
            shutil.copy2(f, dst / ch / f.name)
    fl = sorted(str(p.relative_to(dst)) for p in dst.rglob("*") if p.is_file())
    corpus["cases"].append({"id": "c14_comicinfo", "source": "BillyBat-waifu/Billy Bat - Volume 01", "desc": "ComicInfo.xml that + chapter dirs",
        "n_pages": len(fl) - 1, "input": str(dst.relative_to(ROOT)).replace("\\", "/"), "files": fl,
        "sets": ["default", "manga", "cbz", "koa", "ks"]})
    # --- ComicInfo đầy đủ (tự tạo): Title, Number, Summary có entity, nhiều tác giả, bookmark
    dst2 = inp / "c15_comicinfo_rich"
    if dst2.exists(): shutil.rmtree(dst2)
    shutil.copytree(inp / "c14_comicinfo", dst2)
    (dst2 / "ComicInfo.xml").write_text('''<?xml version="1.0" encoding="utf-8"?>
<ComicInfo><Series>Billy &amp; Bat</Series><Volume>1</Volume><Number>12</Number><Title>Dau tien</Title>
<Summary>Tom tat &lt;1&gt; &amp; hai</Summary><Writer>Zed Writer, Alpha Writer</Writer><Penciller>Alpha Writer</Penciller>
<Pages><Page Image="0" Bookmark="Mo dau"/><Page Image="1"/><Page Image="3" Bookmark="Chuong &amp; hai"/><Page Image="7" Bookmark="Ket"/></Pages></ComicInfo>''', encoding="utf-8")
    fl = sorted(str(p.relative_to(dst2)) for p in dst2.rglob("*") if p.is_file())
    corpus["cases"].append({"id": "c15_comicinfo_rich", "source": "synthetic", "desc": "ComicInfo day du + bookmark",
        "n_pages": len(fl) - 1, "input": str(dst2.relative_to(ROOT)).replace("\\", "/"), "files": fl,
        "sets": ["default", "manga", "cbz", "koa", "ks", "mt1", "mt2", "split1", "keepci"]})
    # --- ảnh ngang >1920px (nhánh --norotate / kindle_azw3 cap 1920)
    from PIL import Image
    dst3 = inp / "c16_big_spreads"
    if dst3.exists(): shutil.rmtree(dst3)
    dst3.mkdir(parents=True)
    n3 = 0
    for f in pick("Fairy Tail/Chapter-320", 20):
        im = Image.open(f)
        if im.width > im.height and n3 < 3:
            im.convert("RGB").resize((int(im.width * 1.6), int(im.height * 1.6))).save(dst3 / f"big{n3}.png"); n3 += 1
    for f in pick("Clover/Chapter-19", 2): shutil.copy2(f, dst3 / f.name)
    fl = sorted(p.name for p in dst3.iterdir())
    corpus["cases"].append({"id": "c16_big_spreads", "source": "synthetic", "desc": "trang doi ngang >1920px", "n_pages": len(fl),
        "input": str(dst3.relative_to(ROOT)).replace("\\", "/"), "files": fl,
        "sets": ["default", "manga", "split0", "split1", "norotate", "rotright", "ks", "norot_ks", "norot_k1920", "cbz"]})
    # --- PDF (cắt vài trang bằng pymupdf từ PDF thật trong thư mục KCC_MANGA_ROOT)
    import pymupdf
    for cid, srcpdf in (("c17_pdf_inuyasha", MANGA / "Inuyasha" / "Inuyasha-T01.pdf"), ("c18_pdf_hxh", MANGA / "Hunter X Hunter" / "Vol-2.pdf")):
        dstp = inp / (cid + ".pdf")
        with pymupdf.open(srcpdf) as d:
            d.select(list(range(min(6, d.page_count)))[2:6] if d.page_count > 6 else list(range(d.page_count)))
            d.save(dstp, garbage=4, deflate=False)
        corpus["cases"].append({"id": cid, "source": str(srcpdf.relative_to(MANGA)), "desc": "PDF 4 trang", "n_pages": 4,
            "input": str(dstp.relative_to(ROOT)).replace("\\", "/"), "files": [dstp.name], "sets": ["default", "manga", "cbz", "koa", "pdfw", "legacyx"]})
    # PDF có chữ trên trang -> nhánh render
    srcp = inp / "c18_pdf_hxh.pdf"; dstr = inp / "c19_pdf_render.pdf"
    with pymupdf.open(srcp) as d:
        d[0].insert_text((60, 80), "KCC render test", fontsize=40)
        d.save(dstr, garbage=4)
    corpus["cases"].append({"id": "c19_pdf_render", "source": "synthetic", "desc": "PDF co chu -> render", "skip": "cần render trang (PDF có chữ): bản mặc định chỉ tách ảnh nhúng", "n_pages": 4,
        "input": str(dstr.relative_to(ROOT)).replace("\\", "/"), "files": [dstr.name], "sets": ["default", "pdfw", "cbz", "legacyx"]})
    # Lưu trữ ngoài (cần 7z): .cb7 có thư mục con chương, .7z phẳng
    import subprocess
    SZ = r"C:\Program Files\7-Zip\7z.exe"
    if Path(SZ).exists():
        for cid, srcdir, name, desc in (("c20_cb7_chapters", "c12_multi_chapter", "c20_cb7_chapters.cb7", "cb7 nhieu chuong"), ("c21_7z_flat", "c02_L_jpg", "c21_7z_flat.7z", "7z phang")):
            dst = inp / name
            if dst.exists(): dst.unlink()
            subprocess.run([SZ, "a", "-y", str(dst), "."], cwd=inp / srcdir, check=True, capture_output=True)
            corpus["cases"].append({"id": cid, "source": "synthetic", "desc": desc, "n_pages": 0,
                "input": str(dst.relative_to(ROOT)).replace("\\", "/"), "files": [name], "sets": ["default", "manga", "cbz", "pdfout"]})
    # RAR thật (7z chỉ giải nén được RAR, không tạo được) — nặng (1565 trang), chỉ chạy bộ default
    rar_src = MANGA / "Choujin Locke" / "Choujin Locke v31-38e.rar"
    if rar_src.exists() and os.environ.get("KCC_RAR"):  # nặng (282MB, 1565 trang): bật bằng KCC_RAR=1
        dst = inp / "c22_rar_real.rar"
        if not dst.exists(): shutil.copy(rar_src, dst)
        corpus["cases"].append({"id": "c22_rar_real", "source": str(rar_src.relative_to(MANGA)), "desc": "RAR that 8 tap 1565 trang", "n_pages": 1565,
            "input": str(dst.relative_to(ROOT)).replace("\\", "/"), "files": [dst.name], "sets": ["default"]})
    (ROOT / "tests").mkdir(exist_ok=True)
    # PDF ra: vài case đại diện (xám, L, PNG palette, nhiều chương, màu, trang đôi)
    for c in corpus["cases"]:
        if c["id"].split("_")[0] in ("c01", "c02", "c04", "c06", "c12", "c13", "c03", "c11"):
            c["sets"] += ["pdfout", "pdfout_m", "pdfout_png", "pdfout_rmk"]
        if c["id"].split("_")[0] in ("c01", "c03", "c06", "c16"):
            c["sets"] += ["customsize", "customw", "filename"]
        if c["id"].split("_")[0] in ("c01", "c03", "c04", "c07", "c10"):
            c["sets"] += ["noproc", "noproc_cbz"]
        if c["id"].split("_")[0] in ("c03", "c08", "c16", "c01"):
            c["sets"] += ["scc", "scc_m", "scc_cbz", "scc_pdf", "coverfill", "wallpaper", "wallp_nr", "maxstrips", "maxstrips_m"]
        if c["id"].split("_")[0] in ("c01", "c06", "c04", "c03"):
            c["sets"] += ["pnglegacy", "pngrgb", "pngrgb_k", "pdf200", "moz_ebok", "mozjpeg", "moz_color", "moz_ks"]
        if c["id"].split("_")[0] in ("c01", "c02", "c03", "c12"):
            c["sets"] += ["lightnovel", "ln_color"]
    json.dump(corpus, open(ROOT / "tests" / "corpus.json", "w", encoding="utf8"), ensure_ascii=False, indent=1)
    total = sum(len(c["sets"]) for c in corpus["cases"])
    print(f"{len(corpus['cases'])} cases, {total} (case x option-set) runs")


main()
