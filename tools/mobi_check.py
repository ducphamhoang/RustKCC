"""So sánh -f MOBI: KCC gốc vs Rust (cần kindlegen trong PATH hoặc KCC_KINDLEGEN_DIR). Cùng độ dài; byte khác chỉ nằm ở vùng UUID
và các trường 4 byte thời gian/ID (đo bằng cách chạy KCC gốc 2 lần: vị trí khác nhau giữa 2 lần chạy = vùng 'dễ đổi').
Chạy: .venv-ref/Scripts/python.exe tools/mobi_check.py"""
import os, re, shutil, subprocess, sys
from pathlib import Path
R = Path(__file__).resolve().parent.parent
W = R / "work/mb3"; shutil.rmtree(W, ignore_errors=True); (W / "tmp").mkdir(parents=True)
env = dict(os.environ, TEMP=str(W / "tmp"), TMP=str(W / "tmp"))
if os.environ.get("KCC_KINDLEGEN_DIR"): env["PATH"] = os.environ["KCC_KINDLEGEN_DIR"] + os.pathsep + env["PATH"]
env["PATH"] = r"C:\Program Files\7-Zip" + os.pathsep + env["PATH"]
RUST = R / "target/release/kcc-cli.exe"
CASES = ["c01_gray_rgb_jpg", "c02_L_jpg", "c03_spreads_png_mix", "c06_color_palette_mixed", "c12_multi_chapter"]
SETS = {"default": ["-p", "KPW5"], "ebok": ["-p", "KPW5", "--ebok"], "manga": ["-p", "KPW5", "-m"], "ks": ["-p", "KS"], "k11": ["-p", "K11", "-q"]}
UU = re.compile(rb"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")
def run(impl, case, sn, args, tag):
    out = W / f"{impl}{tag}_{case}_{sn}"; out.mkdir(parents=True)
    cmd = ([sys.executable, str(R / "reference/kcc/kcc-c2e.py")] if impl == "ref" else [str(RUST)]) + args + ["-f", "MOBI", "-o", str(out), str(R / "work/input" / case)]
    p = subprocess.run(cmd, env=env, capture_output=True, text=True)
    return [f.read_bytes() for f in sorted(out.glob("*.mobi"))] or None
import struct
def records(d):
    n = struct.unpack_from(">H", d, 76)[0]
    offs = [struct.unpack_from(">L", d, 78 + 8 * i)[0] for i in range(n)] + [len(d)]
    return [d[offs[i]:offs[i + 1]] for i in range(n)]
def exth(rec0):
    base = 16 + struct.unpack_from(">L", rec0, 20)[0]
    assert rec0[base:base + 4] == b"EXTH"
    n = struct.unpack_from(">L", rec0, base + 8)[0]; i = base + 12; out = {}
    for _ in range(n):
        t, sz = struct.unpack_from(">LL", rec0, i); out.setdefault(t, []).append(rec0[i + 8:i + sz]); i += sz
    return out
def summarize(d):
    rs = records(d)
    imgs = [r for r in rs if r[:3] == b"\xff\xd8\xff"]
    e = exth(rs[0])
    return imgs, e.get(501), [len(x) for x in e.get(113, [])], len(rs)
fails = tot = 0
for case in CASES:
    for sn, args in SETS.items():
        tot += 1
        a, b = run("ref", case, sn, args, ""), run("rust", case, sn, args, "")
        if not (a and b): print(f"FAIL {case}__{sn}: thiếu output (ref={bool(a)} rust={bool(b)})"); fails += 1; continue
        errs = []
        if len(a) != len(b): errs.append(f"số file .mobi {len(a)} vs {len(b)}")
        ia = ib = []; ea = eb = None; la = lb = []; na = nb = 0; tl = (sum(map(len, a)), sum(map(len, b)))
        for x, y in zip(a, b):
            ia, ea, la, na = summarize(x); ib, eb, lb, nb = summarize(y)
            if abs(len(x) - len(y)) > 128: errs.append(f"độ dài {len(x)} vs {len(y)}")
            if na != nb: errs.append(f"số record {na} vs {nb}")
            if ea != eb: errs.append(f"EXTH501 {ea} vs {eb}")
            if la != lb: errs.append(f"EXTH113 len {la} vs {lb}")
            if len(ia) != len(ib): errs.append(f"số ảnh {len(ia)} vs {len(ib)}")
            else:
                bad = [i for i, (u, v) in enumerate(zip(ia, ib)) if u != v]
                if bad: errs.append(f"{len(bad)} ảnh khác byte (đầu: {bad[:3]})")
        print(("FAIL " if errs else "PASS ") + f"{case}__{sn}: {len(ia)} ảnh, {na} record, 501={ea}, {len(a)} tập, dài {tl[0]}/{tl[1]}", "; ".join(errs))
        fails += bool(errs)
print(f"MOBI {tot - fails}/{tot} PASS"); shutil.rmtree(W, ignore_errors=True)
