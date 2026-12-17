"""Sinh REPORT.md (bảng khớp theo option set / case) từ work/e2e_report.md. Chạy sau tools/e2e.py."""
import re, collections
from pathlib import Path
R = Path(__file__).resolve().parent.parent
import sys
sys.path.insert(0, str(R / "tools"))
KNOWN = {"c04_png_palette__ipc1", "c04_png_palette__ipc2", "c06_color_palette_mixed__ipc1", "c06_color_palette_mixed__ipc2"}  # đồng bộ với tools/e2e.py
rows = []
for l in (R / "work/e2e_report.md").read_text(encoding="utf8").splitlines():
    c = [x.strip() for x in l.strip().strip("|").split("|")]
    if len(c) >= 9 and "__" in c[0]: rows.append(c)
by_set, by_case = collections.defaultdict(lambda: [0, 0, 0]), collections.defaultdict(lambda: [0, 0, 0])
ident = tot = 0
for c in rows:
    case, s = c[0].split("__", 1)
    k = 0 if c[1] == "PASS" else (1 if c[0] in KNOWN else 2)
    for d, key in ((by_set, s), (by_case, case)): d[key][k] += 1
    m = re.match(r"(\d+)/(\d+)", c[3])
    if m: ident += int(m.group(1)); tot += int(m.group(2))
n = len(rows); p = sum(v[0] for v in by_set.values()); kn = sum(v[1] for v in by_set.values()); f = sum(v[2] for v in by_set.values())
out = ["# RustKCC vs KCC v13.0.4 — báo cáo khớp output", "",
       f"Tổng: **{n} lượt** — PASS {p}, khác biệt đã biết do lỗi KCC gốc {kn}, FAIL {f}.",
       f"Trang giống hệt từng byte: {ident}/{tot} ({100*ident/max(tot,1):.1f}%). Tiêu chí PASS: thứ tự trang, kích thước/mode ảnh, PSNR>=40dB, SSIM>=0.98, độ nét 0.95–1.05, cấu trúc EPUB/CBZ/PDF.", "",
       "## Theo option set", "", "| option set | PASS | KNOWN | FAIL |", "|---|---|---|---|"]
out += [f"| {k} | {v[0]} | {v[1]} | {v[2]} |" for k, v in sorted(by_set.items())]
out += ["", "## Theo case", "", "| case | PASS | KNOWN | FAIL |", "|---|---|---|---|"]
out += [f"| {k} | {v[0]} | {v[1]} | {v[2]} |" for k, v in sorted(by_case.items())]
out += ["", "## Khác biệt có chủ đích", "- `--ipc` trên ảnh PNG palette: KCC gốc dùng chỉ số palette (ảnh ra gần đen); bản Rust cho ảnh đúng.",
        "- Nhãn n/N trên cover nhiều tập: font FreeType (Pillow) vs ab_glyph → PSNR cover ~33dB (ngưỡng 28).",
        "", "## Chưa hỗ trợ / bị chặn", "- MOBI: đã port (kindlegen + makeMOBIFix), tools/mobi_check.py 25/25 PASS (so ảnh/EXTH/record, không so từng byte vì KCC gốc tự dao động); thiếu kindlegen thì xuất EPUB + báo lỗi; `--install-kindlegen` (winget thất bại khi không có quyền admin; macOS/Linux chưa kiểm). KFX: ngoài phạm vi.",
        "- `--ebok` chỉ ảnh hưởng MOBI (không có output tương ứng); `--mozjpeg` và `--tempdir` đã port (mozjpeg giống hệt byte).",
        "- RAR/7z/CBR/CB7: giải nén bằng 7-Zip (như KCC gốc). Đã kiểm .cb7 (có thư mục chương), .7z, và RAR thật 1565 trang; .cbr dùng cùng đường 7z.",
        "- `--filefusion`: kiểm bằng tools/fusion_check.py (nguồn thư mục phẳng).", "", "## Tốc độ", "Baseline KCC gốc ~755s cho ~590 lượt (-j 4); bản Rust ~107s (-j 4) ≈ 7 lần nhanh hơn."]
(R / "REPORT.md").write_text("\n".join(out) + "\n", encoding="utf8"); print("REPORT.md", n, p, kn, f)
