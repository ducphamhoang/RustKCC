# RustKCC — port Kindle Comic Converter (KCC) sang Rust

Mục tiêu: viết lại https://github.com/ciromattia/kcc (Python) bằng Rust, **output phải khớp với KCC gốc** (so sánh trực tiếp).
Bản tham chiếu KCC nằm ở `reference/kcc/` (clone shallow, KHÔNG sửa file trong đó).

## Quy tắc bắt buộc (user yêu cầu, luôn tuân thủ)

1. **So sánh trực tiếp với KCC**: mọi tính năng port xong phải chạy cả KCC (Python) và bản Rust trên cùng input + cùng option, rồi so output bằng `tools/compare.py`. Không coi là xong nếu chưa so sánh.
2. **Ảnh test lấy từ `$KCC_MANGA_ROOT` (thư mục ảnh test của bạn)** (~280k file, 128GB — KHÔNG quét/copy cả thư mục). Chỉ dùng mẫu nhỏ đã chọn, liệt kê trong `tests/corpus.json` (đường dẫn gốc, không copy vào repo).
3. **Dọn cargo khi repo > 10GB**: chạy `powershell -File tools/check_size.ps1` định kỳ (sau mỗi build lớn / mỗi vài milestone). Script tính dung lượng `<repo>`; nếu > 10GB thì `cargo clean` (và xoá `work/` output tạm nếu vẫn còn > 10GB). Ghi lại vào WORKLOG khi đã dọn.
4. **Cập nhật liên tục 3 file** để làm tiếp được sau auto-compact:
   - `PLAN.md`  — checklist; tick `[x]` ngay khi xong từng mục, thêm mục mới khi phát sinh.
   - `WORKLOG.md` — nhật ký append-only (ngày, việc đã làm, kết quả so sánh, lỗi).
   - `HANDOVER.md` — trạng thái hiện tại + **bước tiếp theo cụ thể** + lệnh để chạy lại. Ghi đè mỗi lần cập nhật (luôn là bản mới nhất).
   Cập nhật sau MỖI milestone nhỏ, không đợi cuối phiên. Đầu phiên mới/sau compact: đọc `HANDOVER.md` → `PLAN.md` trước khi làm gì.
5. **Không làm UI ở phiên bản này** (CLI + thư viện thôi). Bỏ qua mọi file `KCC_*.py`/`gui/`/i18n.
6. **E2E bắt buộc** (PLAN.md P9): output Rust vs KCC gốc phải giống về thứ tự trang, nội dung ảnh, độ nét; khác byte được, giống byte càng tốt.
7. Git: đã `git init` (theo yêu cầu user). Chỉ commit/push khi user yêu cầu. `reference/kcc/` bị ignore (repo lồng nhau, clone lại từ https://github.com/ciromattia/kcc tag v13.0.4).

## Cấu trúc dự kiến

```
RustKCC/
  CLAUDE.md PLAN.md WORKLOG.md HANDOVER.md
  Cargo.toml                 # workspace
  crates/kcc-core/           # profiles, image pipeline, epub/cbz/pdf builders
  crates/kcc-cli/            # CLI (clap), cờ giống kcc-c2e.py
  reference/kcc/             # KCC Python gốc (read-only)
  tools/                     # check_size.ps1, compare.py, run_ref.py, run_rust.ps1
  tests/corpus.json          # danh sách ảnh/folder test từ $KCC_MANGA_ROOT
  work/                      # output tạm (ref/ và rust/) — gitignore, xoá được
```

## Môi trường

- Windows 11, PowerShell/Git Bash. Rust: cargo 1.97. Python 3.11 (Pillow 11.3, numpy 2.2 có sẵn).
- Chạy KCC tham chiếu bằng venv riêng `.venv-ref` (cài deps từ `reference/kcc/requirements.txt`), CLI: `python reference/kcc/kcc-c2e.py -p KPW5 -m ... <input>`.
- Nguồn cần port (số dòng): `image.py` 732 (profiles, page parser, resize, quantize), `comic2ebook.py` 2236 (pipeline, HTML/OPF/NCX/NAV/EPUB), `comic2panel.py` 328, `page_number_crop_alg.py`, `inter_panel_crop_alg.py`, `rainbow_artifacts_eraser.py`, `comicarchive.py`, `metadata.py`, `shared.py`. Bỏ qua GUI (`KCC_*.py`).

## Tiêu chí "khớp" khi so sánh

- Cùng số trang, cùng tên file, cùng kích thước ảnh (bắt buộc, sai là lỗi).
- Thứ tự trang giống hệt (kể cả trang tách đôi, đảo chiều `-m`).
- Pixel: ưu tiên giống hệt byte; chấp nhận PSNR ≥ 40dB và SSIM ≥ 0.98 (khác implementation Lanczos); độ nét (variance Laplacian) lệch ≤ 5%; ghi ngưỡng thực tế trong WORKLOG.
- EPUB/OPF/NCX/NAV/HTML: so sánh text sau khi chuẩn hoá (UUID, timestamp); metadata và thứ tự spine phải khớp.
- MOBI/AZW3 cần `kindlegen` ngoài — không port, chỉ gọi ngoài nếu có.
