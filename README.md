# RustKCC

Bản port Rust (CLI + thư viện, **không có UI**) của [Kindle Comic Converter](https://github.com/ciromattia/kcc) v13.0.4.
Output được so trực tiếp với KCC gốc bằng `tools/e2e.py` (xem `PLAN.md`, `WORKLOG.md`, `REPORT.md`).

> Trạng thái (release v0.1.0): dùng được cho EPUB / CBZ / PDF / MOBI (cần `kindlegen`). **Chưa hoàn tất 100%**, xem mục "Chưa làm / hạn chế" bên dưới.

## Build & chạy
```
cargo build --release
target/release/kcc-cli -p KPW5 -m -f EPUB -o out  manga/chapter-1      # thư mục, .cbz/.zip, .7z, .rar, ...
```
Cờ giống `kcc-c2e.py` (`-p -f -o -t -a -m -q -2 -w -u -s -r -g -c --cp --cm --forcecolor --forcepng --mozjpeg --filefusion --lightnovel ...`).
Xem `kcc-cli --help`.

**PDF đầu vào (mặc định, thuần Rust):** tách ảnh nhúng bằng `lopdf` (JPEG giữ nguyên bytes; ảnh Flate/không nén xám/RGB/Indexed ghi ra PNG), giống `extract_page` của KCC. PDF cần render trang (có chữ, nhiều ảnh trên một trang, ảnh mask, CCITT, JPEG CMYK) sẽ báo lỗi rõ ràng, hoặc dùng `--legacyextract`. Repo này không dùng MuPDF (giấy phép AGPL, khó build). Feature tùy chọn `pdf-render` (hayro, thuần Rust) có render nhưng chưa khớp KCC gốc nên không bật mặc định.

## Đã làm (đã kiểm bằng e2e so với KCC gốc)
- Đầu ra: EPUB, CBZ, PDF (`-f PDF`, `PDF-200MB`), MOBI (gọi `kindlegen` ngoài, kèm port bản vá EXTH PDOC/EBOK).
- Mọi profile Kindle/Kobo/reMarkable, Kindle Scribe (above/below), webtoon, panel view, tách/xoay trang đôi, cắt viền/số trang, thư mục con/chương, `ComicInfo.xml`, chia tập (`-b`, `--ts`), `--filefusion`, `--lightnovel`, `--eraserainbow`, `--forcepng` (PNG/GIF), `--ipc`, `--autolevel`, `--mozjpeg`...
- KFX (`-f KFX`): tạo đúng EPUB đặc biệt như KCC gốc (targetsize 195, `original-resolution` chung, region-mag=false, fit/pad theo độ phân giải đó) để chuyển bằng plugin "KFX Output" của calibre; khớp KCC 18/18 lượt. KCC không tự sinh `.kfx` nên bản Rust cũng không (bước chuyển bằng calibre chưa kiểm).
- Đầu vào: thư mục, `.cbz/.zip`, `.cb7/.7z`, `.cbt/.tar`, `.rar/.cbr`, `.pdf`; ảnh jpg/png/gif/webp/bmp/tiff.
- PDF đầu vào thuần Rust: c17, c18 (JPEG) và c23–c25 (Flate gray/RGB/ICC) khớp KCC gốc 100%; chưa kiểm ảnh Indexed thật, CCITT, JPX, CMYK.
- Kết quả: 609/613 lượt PASS, 4 lượt khác biệt có chủ đích, 0 FAIL (đo trước khi thêm c23–c25; các case PDF mới đều PASS); MOBI 25/25 (với `kindlegen` thật).
- Hiệu năng: xem bảng "Benchmark" bên dưới. File chạy 7.5MB (Python venv của KCC 173MB).

## Chưa làm / hạn chế
- **MOBI/AZW3 cần `kindlegen`** (KCC gốc cũng vậy). Thiếu `kindlegen` thì vẫn xuất EPUB và báo lỗi (KCC gốc thoát không xuất gì). `--install-kindlegen` chạy `winget` (Windows): lần thử thật bị `winget` thoát lỗi không rõ lý do, có thể do thiếu quyền admin, nên chưa xác nhận nó cài được; nhánh macOS (`brew`) và Linux (chỉ in hướng dẫn) **chưa được thử** vì chỉ phát triển trên Windows.
- **4 lượt `--ipc` trên PNG palette khác KCC gốc có chủ đích**: KCC dùng chỉ số palette nên ảnh ra gần đen (lỗi của KCC); bản Rust cho ảnh đúng.
- **PDF cần render trang** (có chữ, nhiều ảnh/trang, mask, CCITT, JPEG CMYK): chưa hỗ trợ trong bản mặc định, chương trình báo lỗi rõ ràng; case `c19` trong corpus được đánh dấu SKIP.
- **Chưa kiểm trên Linux/macOS**: toàn bộ test chỉ chạy trên Windows 11. Ghi EPUB dùng CRLF trên Windows để khớp KCC gốc.
- `.rar/.cbr/.7z/.cb7/.tar/.cbt`: dùng `7z` nếu có trong PATH, không thì dùng thư viện Rust thuần (`rar-rs`, `sevenz-rust`, `tar`). RAR thuần Rust đã kiểm: 1 file RAR4 thật (1568 trang, khớp đường 7z từng entry) và 1 file RAR5 do chính `rar-rs` tạo (20 trang); chưa kiểm RAR5 do WinRAR tạo, file mã hoá, nhiều volume.
- Chữ "n/N" trên cover từng tập chỉ gần đúng (PSNR cover ~33dB so với KCC) do rasterize font khác FreeType.
- Resize/dither: khoảng 74% trang giống hệt từng byte so với KCC gốc (`REPORT.md`), phần còn lại khác byte nhưng vượt tiêu chí là PSNR ≥ 40dB, SSIM ≥ 0.98, thứ tự trang/kích thước ảnh khớp.
- Một số tổ hợp cờ báo lỗi "chưa hỗ trợ": `--noquantize` hoặc `--force-png-rgb` với Kindle EPUB (xuất GIF). Phần GUI/gửi thiết bị bị bỏ (`kindle.py`, GUI, i18n, installer).
- Bộ ảnh test không nằm trong repo (ảnh truyện có bản quyền). `tests/corpus.json` chỉ mô tả các case và option set; muốn chạy e2e phải tự dựng corpus từ ảnh của mình bằng `tools/make_corpus.py` (thư mục ảnh lấy từ biến môi trường `KCC_MANGA_ROOT`).

## Benchmark
Máy 20 luồng, Windows 11, ~20 trang/case, output EPUB/CBZ, trung vị 3 lần, đo bằng `tools/bench.py` (RAM = đỉnh của cả cây tiến trình).

| Case | Thời gian KCC → Rust | RAM KCC → Rust | CPU time KCC → Rust |
|---|---|---|---|
| c02 xám jpg | 2.47s → 0.16s | 1441 → 131MB | 15.8 → 1.2s |
| c03 trang đôi png | 1.88s → 0.14s | 1526 → 190MB | 15.7 → 0.95s |
| c09 webtoon webp (`-w`) | 6.11s → 0.46s | 1458 → 280MB | 23.4 → 1.9s |
| c12 nhiều chương (`-u`) | 1.82s → 0.17s | 1234 → 133MB | 11.8 → 1.2s |
| c16 trang đôi lớn (KS) | 1.35s → 0.17s | 737 → 79MB | 5.2 → 0.39s |
| c11 đầu vào .cbz | 1.80s → 0.10s | 1237 → 100MB | 13.4 → 0.67s |
| khởi động `--help` | 400ms → 23ms | | |

Rust chỉ tốn khoảng 5–13% thời gian, 8–19% RAM, 5–10% CPU so với KCC gốc. Lưu ý: profile Kindle mặc định ra MOBI, khi đó cả hai bên phải chờ `kindlegen` (chương trình ngoài, đơn luồng) nên chênh lệch nhỏ hơn nhiều. Bench phải dùng `-f EPUB`/`CBZ`. `KCC_PROFILE=1` in thời gian từng giai đoạn để chẩn đoán.

## Kiểm thử
```
.venv-ref\Scripts\python tools\make_corpus.py          # dựng corpus từ thư mục ảnh của bạn -> tests\corpus.json
.venv-ref\Scripts\python tools\run_impl.py --impl ref  # chạy KCC gốc (baseline, work/ref)
.venv-ref\Scripts\python tools\run_impl.py --impl rust --force
.venv-ref\Scripts\python tools\e2e.py                  # work/e2e_report.md
.venv-ref\Scripts\python tools\mobi_check.py           # cần kindlegen
.venv-ref\Scripts\python tools\bench.py                # thời gian / RAM / CPU
powershell -File tools\check_size.ps1                  # dọn cargo/work khi repo > 10GB
```
`reference/kcc/` là bản KCC gốc (clone tag v13.0.4 từ GitHub, không nằm trong repo này).

## Giấy phép

ISC, giống KCC gốc (xem `LICENSE`, giữ nguyên thông báo bản quyền của các tác giả KCC). Các thư viện Rust phụ thuộc có giấy phép riêng của chúng.
