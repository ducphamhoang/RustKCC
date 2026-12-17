"""Kiểm tra --filefusion: KCC gốc vs Rust trên 3 nguồn (thứ tự tên đảo để thử tiền tố fusion_NNNN_).
Cần work/input (make_corpus.py). Chạy: .venv-ref/Scripts/python.exe tools/fusion_check.py"""
import shutil, subprocess, zipfile, re, os, sys
from pathlib import Path
R = Path(__file__).resolve().parent.parent
src = R / "work/fz/src"; shutil.rmtree(R / "work/fz", ignore_errors=True); src.mkdir(parents=True)
for name, case in (("bbb", "c02_L_jpg"), ("aaa", "c04_png_palette"), ("ccc", "c03_spreads_png_mix")):
    d = src / name; d.mkdir()
    for p in sorted(q for q in (R / "work/input" / case).iterdir() if q.is_file())[:5]: shutil.copy(p, d / p.name)
# nguồn 2 (aaa) -> .cbz ; nguồn 3 (ccc) -> thư mục có thư mục con (2 chương)
import zipfile as _zf
with _zf.ZipFile(src / "aaa.cbz", "w", _zf.ZIP_STORED) as _z:
    for _p in sorted((src / "aaa").iterdir()): _z.write(_p, _p.name)
shutil.rmtree(src / "aaa")
_fs = sorted((src / "ccc").iterdir()); (src / "ccc" / "ch1").mkdir(); (src / "ccc" / "ch2").mkdir()
for _i, _p in enumerate(_fs): shutil.move(str(_p), str(src / "ccc" / ("ch1" if _i < 3 else "ch2") / _p.name))
srcs = [str(src / "bbb"), str(src / "aaa.cbz"), str(src / "ccc")]
env = dict(os.environ, TEMP=str(R / "work/fz/tmp"), TMP=str(R / "work/fz/tmp")); (R / "work/fz/tmp").mkdir()
cmd = {"ref": [sys.executable, str(R / "reference/kcc/kcc-c2e.py")], "rust": [str(R / "target/release/kcc-cli.exe")]}
x = {}
for impl, c in cmd.items():
    out = R / f"work/fz/out_{impl}"; out.mkdir()
    subprocess.run(c + ["-p", "KPW5", "-f", "EPUB", "--filefusion", "-o", str(out)] + srcs, env=env, check=True, capture_output=True)
    z = zipfile.ZipFile(next(out.glob("*.epub"))); x[impl] = R / f"work/fz/x_{impl}"; z.extractall(x[impl])
norm = lambda t: re.sub(r'modified">[^<]*', 'modified">T', re.sub(r"urn:uuid:[0-9a-f-]+", "U", t))
ok = True
for f in ("OEBPS/toc.ncx", "OEBPS/nav.xhtml", "OEBPS/content.opf"):
    same = norm((x["ref"] / f).read_text(encoding="utf8")) == norm((x["rust"] / f).read_text(encoding="utf8"))
    ok &= same; print(f, "same" if same else "DIFF")
a = {p.relative_to(x["ref"]): p.read_bytes() for p in (x["ref"] / "OEBPS/Images").rglob("*") if p.is_file()}
b = {p.relative_to(x["rust"]): p.read_bytes() for p in (x["rust"] / "OEBPS/Images").rglob("*") if p.is_file()}
same_img = a.keys() == b.keys() and all(a[k] == b[k] for k in a); ok &= same_img
print("images", len(a), "byte-identical" if same_img else "DIFF"); print("FUSION", "PASS" if ok else "FAIL")
