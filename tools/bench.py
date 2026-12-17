"""Do thoi gian, RAM dinh (tong cay tien trinh), CPU time: KCC goc vs ban Rust.
  .venv-ref/Scripts/python.exe tools/bench.py [--runs 3]"""
import argparse, os, shutil, statistics, subprocess, sys, time
from pathlib import Path
import psutil

ROOT = Path(__file__).resolve().parent.parent
PY = ROOT / ".venv-ref" / "Scripts" / "python.exe"
REF = ROOT / "reference" / "kcc" / "kcc-c2e.py"
RUST = ROOT / "target" / "release" / "kcc-cli.exe"
INP = ROOT / "work" / "input"
# LUU Y: phai co -f (EPUB/CBZ). Profile Kindle mac dinh ra MOBI => ca hai ben cho kindlegen (ngoai, don luong) lam sai so do.
CASES = [("c02_L_jpg", ["-p", "KPW5", "-m", "-f", "EPUB"]), ("c03_spreads_png_mix", ["-p", "KPW5", "-m", "-q", "-f", "EPUB"]),
         ("c09_webp_webtoon", ["-p", "KPW5", "-m", "-w", "-f", "EPUB"]), ("c12_multi_chapter", ["-p", "KO", "-m", "-u", "-f", "EPUB"]),
         ("c16_big_spreads", ["-p", "KS", "-m", "-f", "EPUB"]), ("c11_cbz_input.cbz", ["-p", "KPW5", "-f", "CBZ"])]


def measure(cmd, env):
    t = time.perf_counter()
    p = psutil.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=env)
    last, peak = {}, 0
    while p.poll() is None:
        try:
            procs = [p] + p.children(recursive=True)
        except psutil.Error:
            procs = []
        rss = 0
        for q in procs:
            try:
                rss += q.memory_info().rss
                c = q.cpu_times(); last[q.pid] = c.user + c.system
            except psutil.Error:
                pass
        peak = max(peak, rss)
        time.sleep(0.01)
    wall = time.perf_counter() - t
    return wall, peak / 2**20, sum(last.values()), len(last)


def main():
    ap = argparse.ArgumentParser(); ap.add_argument("--runs", type=int, default=3); a = ap.parse_args()
    env = dict(os.environ); env["PATH"] = r"C:\Program Files\7-Zip" + os.pathsep + env["PATH"]
    out = ROOT / "work" / "bench"
    print(f"cores={psutil.cpu_count()}  runs={a.runs} (median)\n")
    print(f"{'case':24}{'impl':6}{'wall s':>8}{'peak MB':>9}{'cpu s':>8}{'procs':>6}")
    rows = []
    for name, args in CASES:
        for impl in ("ref", "rust"):
            res = []
            for k in range(a.runs):
                shutil.rmtree(out, ignore_errors=True); out.mkdir(parents=True)
                tmp = out / "tmp"; tmp.mkdir(); e = dict(env, TEMP=str(tmp), TMP=str(tmp))
                cmd = ([str(PY), str(REF)] if impl == "ref" else [str(RUST)]) + args + ["-o", str(out / "o"), str(INP / name)]
                (out / "o").mkdir()
                res.append(measure(cmd, e))
            m = [statistics.median(r[i] for r in res) for i in range(4)]
            rows.append((name, impl, *m)); print(f"{name:24}{impl:6}{m[0]:8.2f}{m[1]:9.0f}{m[2]:8.2f}{int(m[3]):6}", flush=True)
    print("\nTy le Rust/ref (thap hon = tot hon):")
    for i in range(0, len(rows), 2):
        r, u = rows[i], rows[i + 1]
        print(f"{r[0]:24} wall x{u[2]/r[2]:.2f}  ram x{u[3]/r[3]:.2f}  cpu x{u[4]/r[4]:.2f}")
    # khoi dong (--help)
    for impl, cmd in (("ref", [str(PY), str(REF), "--help"]), ("rust", [str(RUST), "--help"])):
        w = statistics.median(measure(cmd, env)[0] for _ in range(5)); print(f"startup --help {impl}: {w*1000:.0f} ms")
    shutil.rmtree(out, ignore_errors=True)

main()
