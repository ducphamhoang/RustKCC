"""Chay corpus bang KCC goc (ref) hoac ban Rust, ghi vao work/<impl>/<case>__<set>/ .
  .venv-ref/Scripts/python.exe tools/run_impl.py --impl ref  [--case c02] [--set manga] [-j 4] [--force]
  .venv-ref/Scripts/python.exe tools/run_impl.py --impl rust [...]
Moi thu muc ket qua: book.<epub|cbz>, x/ (giai nen), meta.json (rc, giay, stdout tail)."""
import argparse, os, json, shutil, subprocess, sys, time, zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PY = ROOT / ".venv-ref" / "Scripts" / "python.exe"
REF = ROOT / "reference" / "kcc" / "kcc-c2e.py"
import os
RUST = Path(os.environ.get("KCC_RUST_BIN", str(ROOT / "target" / "release" / "kcc-cli.exe")))


def cmd_for(impl, args, out, inp):
    base = [str(PY), str(REF)] if impl == "ref" else [str(RUST)]
    return base + args + ["-o", str(out), str(inp)]


def run_one(impl, case, sname, sargs, force):
    d = ROOT / "work" / impl / f"{case['id']}__{sname}"
    if (d / "meta.json").exists() and not force:
        return d, "cached"
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    inp = (ROOT / case["input"]).resolve()
    t = time.time()
    tmp = (ROOT / "work" / "tmp" / d.name).resolve()  # KCC xoa moi thu muc tam 'KCC-*' => tach TEMP moi lan chay
    tmp.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, TEMP=str(tmp), TMP=str(tmp))
    env['PATH'] = r'C:\Program Files\7-Zip' + os.pathsep + env.get('PATH', '')  # KCC gốc cần 7z trong PATH
    try:
        p = subprocess.run(cmd_for(impl, sargs, d.resolve(), inp), capture_output=True, text=True, env=env,
                           encoding="utf8", errors="replace", timeout=1800)
        rc, out = p.returncode, (p.stdout + p.stderr)
    except Exception as e:  # noqa
        rc, out = -1, repr(e)
    dt = time.time() - t
    shutil.rmtree(tmp, ignore_errors=True)
    books = sorted(f for f in d.iterdir() if f.suffix in (".epub", ".cbz", ".pdf"))
    for k, b in enumerate(books):  # nhiều tập: book.*, x ; book2.*, x2 ; ...
        stem_ = "book" if k == 0 else f"book{k + 1}"
        nb = d / (stem_ + (".kepub.epub" if b.name.endswith(".kepub.epub") else b.suffix))
        shutil.move(str(b), str(nb))
        if nb.suffix == ".pdf":
            try:  # PDF ra: trích ảnh từng trang + metadata để so sánh
                import pymupdf
                xd = d / ("x" if k == 0 else f"x{k + 1}"); xd.mkdir(exist_ok=True)
                with pymupdf.open(nb) as doc:
                    info = {"title": doc.metadata.get("title"), "author": doc.metadata.get("author"), "pages": []}
                    for i, pg in enumerate(doc):
                        ims = pg.get_images()
                        info["pages"].append({"w": round(pg.rect.width), "h": round(pg.rect.height), "n_images": len(ims)})
                        if ims:
                            xi = ims[0][0]; pm = pymupdf.Pixmap(doc, xi)
                            if pm.alpha or pm.colorspace is None or pm.colorspace.n not in (1, 3): pm = pymupdf.Pixmap(pymupdf.csRGB, pm)
                            pm.save(xd / f"page-{i + 1:04d}.png")
                    (xd / "pdfmeta.json").write_text(json.dumps(info, indent=1), encoding="utf8")
            except Exception as e:  # noqa
                out += f"\nPDF EXTRACT FAIL {e!r}"
        if nb.suffix in (".epub", ".cbz"):
            try:
                zipfile.ZipFile(nb).extractall(d / ("x" if k == 0 else f"x{k + 1}"))
            except Exception as e:  # noqa
                out += f"\nEXTRACT FAIL {e!r}"
    for b in d.glob("book*"):  # chỉ giữ thư mục đã giải nén (x/, x2/...) để tiết kiệm dung lượng; e2e không cần file gốc
        if b.is_file() and os.environ.get("KCC_KEEP_BOOKS") is None: b.unlink()
    (d / "meta.json").write_text(json.dumps({"rc": rc, "sec": round(dt, 2), "args": sargs,
                                             "books": [f.name for f in d.iterdir()],
                                             "log_tail": out[-1500:]}, ensure_ascii=False, indent=1), encoding="utf8")
    return d, f"rc={rc} {dt:.1f}s"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--impl", choices=["ref", "rust"], required=True)
    ap.add_argument("--case", default="")
    ap.add_argument("--set", default="")
    ap.add_argument("-j", type=int, default=4)
    ap.add_argument("--force", action="store_true")
    a = ap.parse_args()
    corpus = json.load(open(ROOT / "tests" / "corpus.json", encoding="utf8"))
    jobs = [(c, s, corpus["option_sets"][s]) for c in corpus["cases"] if a.case in c["id"]
            for s in c["sets"] if (not a.set or a.set == s)]
    print(len(jobs), "runs")
    t0 = time.time()
    with ThreadPoolExecutor(a.j) as ex:
        futs = [ex.submit(run_one, a.impl, c, s, sa, a.force) for c, s, sa in jobs]
        bad = 0
        for (c, s, _), f in zip(jobs, futs):
            d, msg = f.result()
            bad += "rc=0" not in msg and msg != "cached"
            print(f"{c['id']}__{s}: {msg}", flush=True)
    print(f"done {time.time()-t0:.0f}s, failures={bad}")


main()
