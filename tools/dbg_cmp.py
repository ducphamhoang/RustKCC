"""So sanh ban Rust (dbg) voi Pillow cho tung phep toan. Dung: python tools/dbg_cmp.py"""
import subprocess, sys, io, glob
from pathlib import Path
from PIL import Image, ImageOps, ImageFilter
import numpy as np
R = Path(__file__).resolve().parent.parent
EXE = R / "target/release/kcc-cli.exe"
def pillow_ref(src, mode, op, args):
    im = Image.open(src); im.load(); im = im.copy().convert(mode)
    L = Image.Resampling.LANCZOS; B = Image.Resampling.BICUBIC
    if op == "lanczos": im = im.resize((int(args[0]), int(args[1])), L)
    elif op == "bicubic": im = im.resize((int(args[0]), int(args[1])), B)
    elif op == "fit": im = ImageOps.fit(im, (int(args[0]), int(args[1])), L)
    elif op == "pad": im = ImageOps.pad(im, (int(args[0]), int(args[1])), L, color=255 if mode=="L" else (255,255,255))
    elif op == "contain": im = ImageOps.contain(im, (int(args[0]), int(args[1])), L)
    elif op == "autocontrast": im = ImageOps.autocontrast(im, preserve_tone=True)
    elif op == "blur": im = im.filter(ImageFilter.BoxBlur(1))
    elif op == "rot90": im = im.rotate(90, Image.Resampling.BICUBIC, True)
    b = io.BytesIO(); im.save(b, "JPEG", optimize=1, quality=85); return b.getvalue()
def main():
    files = sorted(glob.glob(str(R/"work/input/c01*/*.jpg")))[:2] + sorted(glob.glob(str(R/"work/input/c04*/*.png")))[:1] + sorted(glob.glob(str(R/"work/input/c09*/*.webp")))[:1] + sorted(glob.glob(str(R/"work/input/c05*/*.jpg")))[:1]
    tests = [("L","none",[]),("RGB","none",[]),("L","lanczos",[600,800]),("L","bicubic",[1500,2000]),("RGB","lanczos",[500,300]),
             ("L","fit",[1236,1648]),("L","pad",[1236,1648]),("L","contain",[1236,1648]),("L","autocontrast",[]),("L","blur",[]),("RGB","rot90",[])]
    bad = 0
    for f in files:
        for mode, op, args in tests:
            out = R/"work/dbg_out.jpg"
            subprocess.run([str(EXE),"dbg",f,str(out),mode,op]+[str(a) for a in args],check=True)
            mine = out.read_bytes(); ref = pillow_ref(f, mode, op, args)
            same = mine == ref
            if not same:
                a = np.asarray(Image.open(io.BytesIO(mine))).astype(int); b = np.asarray(Image.open(io.BytesIO(ref))).astype(int)
                d = f"shape {a.shape} vs {b.shape}" if a.shape != b.shape else f"maxdiff={abs(a-b).max()} meandiff={abs(a-b).mean():.4f}"
                bad += 1
            print(f"{'OK ' if same else 'DIFF'} {Path(f).parent.name[:12]}/{Path(f).name[-14:]} {mode} {op}{args} {'' if same else d}")
    print("diffs:", bad)
main()
