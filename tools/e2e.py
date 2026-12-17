"""E2E: so work/ref vs work/rust. python tools/e2e.py [--case c01] [--set manga]  -> work/e2e_report.md"""
import argparse, json, re, hashlib
from pathlib import Path
import numpy as np
from PIL import Image
R = Path(__file__).resolve().parent.parent
def norm(t):
    t = re.sub(r"urn:uuid:[0-9a-f-]{36}", "urn:uuid:X", t)
    t = re.sub(r'(dcterms:modified">)[^<]*', r"\1T", t)
    return t
def lapvar(a):
    a = a.astype(float)
    l = a[1:-1, 1:-1] * -4 + a[:-2, 1:-1] + a[2:, 1:-1] + a[1:-1, :-2] + a[1:-1, 2:]
    return l.var() if l.size else 0.0
def psnr(a, b):
    m = ((a.astype(float) - b.astype(float)) ** 2).mean()
    return 99.0 if m == 0 else 10 * np.log10(255 ** 2 / m)
def ssim_g(a, b):  # SSIM toan cuc don gian (nhanh), du de phat hien sai lech
    a = a.astype(float); b = b.astype(float)
    ma, mb = a.mean(), b.mean(); va, vb = a.var(), b.var(); cov = ((a - ma) * (b - mb)).mean()
    c1, c2 = 6.5025, 58.5225
    return ((2 * ma * mb + c1) * (2 * cov + c2)) / ((ma ** 2 + mb ** 2 + c1) * (va + vb + c2))
def pages(d, xn="x"):
    x = d / xn
    if not x.exists(): return []
    if (x / "OEBPS/content.opf").exists():
        opf = (x / "OEBPS/content.opf").read_text(encoding="utf8")
        ids = re.findall(r'<itemref idref="page_([^"]+)"', opf)
        hrefs = dict(re.findall(r'<item id="img_([^"]+)" href="([^"]+)"', opf))
        return ["OEBPS/" + hrefs[i] for i in ids]
    return sorted(str(p.relative_to(x)).replace("\\", "/") for p in x.rglob("*") if p.is_file() and p.suffix != ".json")
# Lệch có chủ đích: lỗi của KCC gốc, bản Rust cho kết quả đúng (có lý do, được đếm riêng)
KNOWN = {
    "c04_png_palette__ipc1": "KCC bug: --ipc trên ảnh mode P dùng chỉ số palette (ảnh ra gần đen)",
    "c04_png_palette__ipc2": "KCC bug: --ipc trên ảnh mode P dùng chỉ số palette (ảnh ra gần đen)",
    "c06_color_palette_mixed__ipc1": "KCC bug: --ipc trên ảnh mode P dùng chỉ số palette",
    "c06_color_palette_mixed__ipc2": "KCC bug: --ipc trên ảnh mode P dùng chỉ số palette",
}
def compare(case, sname, xn="x"):
    k = f"{case}__{sname}" + ("" if xn == "x" else "#" + xn); a, b = R / "work/ref" / f"{case}__{sname}", R / "work/rust" / f"{case}__{sname}"
    res = {"key": k, "ok": True, "notes": []}
    if not (b / xn).exists():
        res.update(ok=False); res["notes"].append("rust: không có output"); return res
    pa, pb = pages(a, xn), pages(b, xn)
    if pa != pb: res["ok"] = False; res["notes"].append(f"thứ tự/tên trang khác ({len(pa)} vs {len(pb)})")
    n_same = 0; ps = []; ss = []; sh = []; sizeerr = 0; total = 0
    for p in pa:
        fa, fb = a / xn / p, b / xn / p
        if not fb.exists(): continue
        total += 1
        if fa.read_bytes() == fb.read_bytes(): n_same += 1; ps.append(99.0); ss.append(1.0); sh.append(1.0); continue
        ia, ib = Image.open(fa), Image.open(fb)
        if ia.size != ib.size or ia.mode != ib.mode:
            sizeerr += 1; res["notes"].append(f"{p}: {ia.size}/{ia.mode} vs {ib.size}/{ib.mode}"); continue
        A = np.asarray(ia.convert("L")); B = np.asarray(ib.convert("L"))
        ps.append(psnr(A, B)); ss.append(ssim_g(A, B)); la, lb = lapvar(A), lapvar(B); sh.append(lb / la if la else 1.0)
    if sizeerr: res["ok"] = False
    if ps and min(ps) < 40: res["ok"] = False; res["notes"].append(f"PSNR min {min(ps):.1f}")
    if ss and min(ss) < 0.98: res["ok"] = False; res["notes"].append(f"SSIM min {min(ss):.3f}")
    if sh and not (0.95 <= min(sh) and max(sh) <= 1.05): res["ok"] = False; res["notes"].append(f"sharp {min(sh):.3f}-{max(sh):.3f}")
    # cover nhiều tập: có nhãn "n/N" vẽ bằng font Pillow (FreeType) -> bản Rust gần đúng, ngưỡng PSNR >= 28
    ca, cb = a / xn / "OEBPS/Images/cover.jpg", b / xn / "OEBPS/Images/cover.jpg"
    if ca.exists() and cb.exists() and (a / "x2").exists():
        A = np.asarray(Image.open(ca).convert("L")); B = np.asarray(Image.open(cb).convert("L"))
        if A.shape != B.shape: res["ok"] = False; res["notes"].append(f"cover size {A.shape} vs {B.shape}")
        else:
            cp = psnr(A, B)
            if cp < 28: res["ok"] = False; res["notes"].append(f"cover PSNR {cp:.1f} < 28")
    # cấu trúc epub
    sa = sorted(str(p.relative_to(a / xn)).replace("\\", "/") for p in (a / xn).rglob("*") if p.is_file())
    sb = sorted(str(p.relative_to(b / xn)).replace("\\", "/") for p in (b / xn).rglob("*") if p.is_file())
    if sa != sb: res["ok"] = False; res["notes"].append(f"danh sách file khác: -{sorted(set(sa)-set(sb))[:3]} +{sorted(set(sb)-set(sa))[:3]}")
    txt = 0
    for p in sa:
        if p.endswith((".opf", ".ncx", ".xhtml", ".css", "pdfmeta.json")) and p in sb:
            if norm((a/xn/p).read_text(encoding="utf8")) != norm((b/xn/p).read_text(encoding="utf8")):
                txt += 1
                if txt <= 2: res["notes"].append(f"text khác: {p}")
    if txt: res["ok"] = False
    res.update(pages=len(pa), same=n_same, total=total, psnr=min(ps) if ps else None, ssim=min(ss) if ss else None,
               sharp=(min(sh), max(sh)) if sh else None, txt_diff=txt)
    return res
def shp(r):
    s = r.get('sharp')
    return '-' if not s else '%.3f-%.3f' % s
def main():
    ap = argparse.ArgumentParser(); ap.add_argument("--case", default=""); ap.add_argument("--set", default=""); a = ap.parse_args()
    corpus = json.load(open(R / "tests/corpus.json", encoding="utf8"))
    rows = []
    for c in corpus["cases"]:
        if a.case not in c["id"]: continue
        if c.get("skip"): print(f"SKIP {c['id']}: {c['skip']}"); continue
        for s in c["sets"]:
            if a.set and a.set != s: continue
            rows.append(compare(c["id"], s))
            k = 2
            while (R / "work/ref" / f"{c['id']}__{s}" / f"x{k}").exists():  # các tập tiếp theo (-b/--ts)
                rows.append(compare(c["id"], s, f"x{k}")); k += 1
    out = ["| run | PASS | pages | byte-identical | PSNR min | SSIM min | sharp | txt diff | notes |", "|---|---|---|---|---|---|---|---|---|"]
    for r in rows:
        f = lambda v, d=2: "-" if v is None else f"{v:.{d}f}"
        out.append(f"| {r['key']} | {'PASS' if r['ok'] else 'FAIL'} | {r.get('pages','-')} | {r.get('same','-')}/{r.get('total','-')} | {f(r.get('psnr'),1)} | {f(r.get('ssim'),3)} | {shp(r)} | {r.get('txt_diff','-')} | {'; '.join(r['notes'])[:140]} |")
    for r in rows:
        if not r["ok"] and r["key"] in KNOWN: r["known"] = KNOWN[r["key"]]
    npass = sum(r["ok"] for r in rows); nknown = sum(1 for r in rows if r.get("known"))
    out.append(f"\n**{npass}/{len(rows)} PASS** (+{nknown} khác biệt đã biết do lỗi KCC gốc; còn lại FAIL = {len(rows)-npass-nknown})")
    for r in rows:
        if r.get("known"): out.append(f"- KNOWN {r['key']}: {r['known']}")
    (R / "work/e2e_report.md").write_text("\n".join(out), encoding="utf8")
    print(next(l for l in out if "PASS**" in l))
    for l in out[2:]:
        if "| FAIL |" in l and not any(k in l for k in KNOWN): print(l[:300])
main()
