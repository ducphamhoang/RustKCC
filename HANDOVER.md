# HANDOVER (ghi đè mỗi lần cập nhật — trạng thái mới nhất)

**Cập nhật:** 2026-12-16 — Goal đang chạy: port KCC→Rust xong và e2e 52/52 PASS (PLAN.md P9).

## Trạng thái (cập nhật cuối)
- **E2E: 455/459 PASS + 4 KNOWN (corpus mặc định, không tính c17-c19 PDF) (lỗi KCC gốc: --ipc trên ảnh mode P), 0 FAIL.** Lệnh: `.venv-ref\Scripts\python tools\run_impl.py --impl rust -j 4 --force` rồi `.venv-ref\Scripts\python tools\e2e.py` → work/e2e_report.md. Build: `cargo build --release`. KCC baseline đã cache trong work/ref (chạy thêm bằng `run_impl.py --impl ref --case X --set Y`).
- Code: crates/kcc-core/src/{pil,codec,opts,page,panel,epub,ycbcr_tables}.rs + crates/kcc-cli/src/main.rs (clap).
- Đã port: EPUB/CBZ, profile, webtoon, KS (above/below), --forcepng/quantize, --ipc, --autolevel, thư mục con/chương, ComicInfo.xml (+bookmark), README.md. Git đã init (CHƯA commit; chỉ commit khi user yêu cầu). Repo ~6.7GB (<10GB; work/ phình dần, chạy tools/check_size.ps1).
- Corpus: tools/make_corpus.py (15 case, 343 lượt, thêm case/option set ở đây; ComicInfo thật ở $KCC_MANGA_ROOT/BillyBat-waifu).

## work/ đã bị xoá lần 2 (dọn dung lượng): dựng lại baseline bằng make_corpus.py + run_impl.py --impl ref trước khi so sánh. Trước khi xoá: non-PDF 455 PASS + 4 KNOWN; PDF c17/c18/c19 đều PASS (binary pdf).

## Bước tiếp theo (PLAN P11, theo ưu tiên)
1. (XONG) -b/--ts chia tập. Còn thiếu nhỏ: chữ 'n/N' trên cover mỗi tập (Pillow font).
2. (XONG) --eraserainbow.
3. (XONG) GIF Kindle+forcepng (+noquantize, +Scribe), --webp, --keepcomicinfo. Còn nhỏ: chữ 'n/N' trên cover mỗi tập (Pillow font, cosmetic).
4. PDF vào: XONG bằng lopdf (thuần Rust, extract). MuPDF đã bỏ khỏi repo; PDF cần render = chưa hỗ trợ (c19 SKIP trong e2e). Feature tùy chọn `pdf-render` (hayro) chưa khớp KCC.
5. BLOCKED: rar/7z (không có 7z/unrar để chạy KCC gốc), MOBI/KFX (kindlegen/ngoài).
Quy tắc: mỗi tính năng thêm case/option set vào corpus, chạy ref + rust + e2e; ghi WORKLOG/PLAN/HANDOVER sau mỗi mốc.

## Ghi chú port quan trọng (đã đọc nguồn, khỏi đọc lại)
- KCC mặc định (KPW5, EPUB, không -q/-u): pipeline mỗi ảnh = ComicPageParser (fillCheck→bg color; nếu trang đầu & màu thì bỏ crop; else cropping==2 → cropPageNumber, ==1 → cropMargin; splitCheck) → ComicPage: gamma → convertToGrayscale (nếu không colorOutput=color&&forcecolor) → autocontrast (preserve_tone=True, bỏ qua nếu color && !colorautocontrast, hoặc extrema range < 159) → resizeImage → (quantize CHỈ khi --forcepng) → saveToDir: JPEG optimize=1 quality 85 (90 nếu profile KS*/KCS). Tên file đầu ra `kcc-NNNN-kcc-x.jpg` (hậu tố -kcc-x thường, -kcc-b/-c = nửa trái/phải khi tách trang đôi, -kcc-d = xoay, -kcc-a = xoay trước).
- resizeImage: method = BICUBIC nếu ảnh <= size cả 2 chiều, ngược lại LANCZOS; nếu BICUBIC && !upscale → KHÔNG resize. Ngược lại: |ratio_img-ratio_dev|<0.015 → ImageOps.fit; elif format CBZ/PDF && !white_borders → pad(fill); else contain. stretch → resize thẳng. hq → size*1.5. Profile KPW5=(1236,1648); ProfileData ở image.py:76-176 (dùng grep nếu cần bảng).
- Pillow: resize = 2-pass (ngang trước) 22-bit fixed point (đã port trong pil.rs); box là f32; fit dùng box float. rotate(90/-90, expand) = transpose ROTATE_90/270. crop(float box) = map(int,map(round)) (round half-even). JPEG→L/RGB dùng libjpeg-turbo ISLOW + fancy upsampling. RGB→L = (r*19595+g*38470+b*7471+0x8000)>>16. BoxBlur(1) port trong pil.rs. Quantize (chỉ forcepng): FS dither, tìm màu gần nhất tại góc ô 4x4x4 (palette cache) — chưa port.
- EPUB mẫu: mimetype đầu STORED; tất cả STORED; META-INF/container.xml; OEBPS/{content.opf,toc.ncx,nav.xhtml,Text/style.css,Text/kcc-NNNN-kcc-x.xhtml,Images/cover.jpg,Images/kcc-NNNN-kcc-x.jpg}. Mã tạo HTML/OPF/NCX/NAV ở comic2ebook.py:110-520 (đọc lại khi viết epub.rs; chuỗi text cố định). CBZ: ảnh ở gốc zip + `##cover.jpg` chỉ khi smartcover/customcover.
- sanitizeTree: đổi tên mọi ảnh thành kcc-NNNN theo thứ tự natural sort (os_sorted, StrCmpLogicalW trên Windows), thư mục → slugify (ASCII, trừ CBZ). webtoon `-w`: comic2panel merge+split (comic2panel.py:49-232), white borders, righttoleft=false, panelview=false.
- KCC `-o` phải là đường dẫn tuyệt đối; tên output = tên input (thư mục) hoặc stem (file) + .epub/.cbz; Kobo profile → .kepub.epub.
- Nguồn Pillow C đã tải ở `reference/pillow-src/` (Resample.c, Convert.c, Palette.c, BoxBlur.c, ...). Python Pillow source trong `.venv-ref/Lib/site-packages/PIL`.

## Lưu ý
- Chưa phải git repo; không commit nếu user không yêu cầu. Context hay bị compact: cập nhật file này sau mỗi milestone.


## CẬP NHẬT (phiên sau PDF): trạng thái mới nhất
- Corpus 19 case / 504 lượt: **500 PASS + 4 KNOWN, 0 FAIL** (build mặc định + binary pdf cho c17–c19). PDF vào/ra, nhãn n/N cover: XONG.
- **ĐANG LÀM: PLAN P12** — 15 tùy chọn KCC chưa port (đối chiếu argparse): -n, --customwidth/height, --smartcovercrop, --coverfill, --filename, --wallpaper, --lightnovel, --ebok, --maximizestrips, --filefusion, --pnglegacy, --force-png-rgb, --mozjpeg, --legacyextract, --tempdir, -f PDF-200MB. Mỗi mục: đọc logic trong comic2ebook.py/image.py (grep tên option), port, thêm option set vào tools/make_corpus.py, chạy ref+rust, e2e.
- Bị chặn (công cụ ngoài): rar/7z/cbr/cb7, MOBI/KFX.

## CẬP NHẬT P12 (mới nhất): 565/582 PASS + 4 KNOWN (13 FAIL chỉ là PDF vào khi chạy build mặc định; chạy c17–c19 bằng binary pdf thì PASS)
- Đã xong trong P12: -n, --customwidth/height, --filename, --smartcovercrop, --coverfill, --wallpaper, --maximizestrips, --pnglegacy, --force-png-rgb, -f PDF-200MB; cờ nhận-không-làm: --mozjpeg, --ebok, --tempdir, --legacyextract.
- CÒN LẠI P12: `--lightnovel` (nhánh riêng comic2ebook.py:1900: chỉ ImageOps.contain bằng profile size, lưu cùng định dạng, zip ra .cbz; bỏ sanitize), `--filefusion` (makeFusion, comic2ebook.py:93-106,1958), `--legacyextract` thật (pdfjpgextract.py).
- Bị chặn: rar/7z/cbr/cb7, MOBI/KFX (công cụ ngoài).

## CẬP NHẬT CUỐI: 578/582 PASS + 4 KNOWN, 0 FAIL (corpus 19 case; PDF vào cần binary pdf)
- P12 xong: ... + --filefusion (tools/fusion_check.py PASS). CÒN: `--lightnovel` (nhánh riêng comic2ebook.py:1900), `--legacyextract` thật (pdfjpgextract.py), flatten thư mục con trong fusion; rar/7z/MOBI/KFX bị chặn công cụ ngoài.
- Việc tiếp theo gợi ý: port --lightnovel (thêm option set trên c01/c02/c03 – tránh RGBA vì Pillow LA), rồi báo cáo cuối P10 (bảng khớp theo option set từ work/e2e_report.md) và commit git nếu user yêu cầu.

## LƯU Ý: work/ và target-* đã bị xoá (dọn lần 3, repo 0.25GB) — muốn so sánh lại phải dựng baseline: xem WORKLOG mục 'DỌN lần 3'.


## CẬP NHẬT: --legacyextract xong. 593 lượt = 589 PASS + 4 KNOWN, 0 FAIL. P12 xong trừ: fusion với nguồn có thư mục con/.cbz (chưa kiểm), --mozjpeg/--ebok/--tempdir chỉ nhận cờ (không đổi output pixel). BLOCKED (công cụ ngoài): rar/7z/cbr/cb7, MOBI/KFX.

## CẬP NHẬT: RAR/7z/cb7 xong (7z ngoài), unwrap thư mục bọc, deunicode slug. 602 lượt = 598 PASS + 4 KNOWN, 0 FAIL. CÒN: MOBI/KFX (kindlegen không có), --mozjpeg/--ebok/--tempdir chỉ nhận cờ, fusion nguồn có thư mục con/cbz chưa kiểm. work/input/c22_rar_real.rar ~282MB — xoá nếu cần dung lượng (make_corpus.py copy lại).

## CẬP NHẬT CUỐI: --mozjpeg (giống hệt byte), --tempdir xong. PLAN chỉ còn 2 mục BLOCKED (MOBI/KFX: thiếu kindlegen). 614 lượt: 609 PASS + 4 KNOWN; 1 'FAIL' là c22 (RAR 282MB) đã xoá output — chạy lại `make_corpus.py` + run_impl `--case c22` nếu cần kiểm, hoặc bỏ c22 khỏi corpus.
- c22 (RAR thật) giờ là tuỳ chọn: `KCC_RAR=1 python tools/make_corpus.py` rồi run_impl `--case c22` (ref+rust). Mặc định corpus 613 lượt, 0 FAIL.

## CẬP NHẬT: -f MOBI (qua kindlegen, thiếu thì xuất EPUB+báo lỗi), --install-kindlegen, giải nén 7z/tar thuần Rust. 613 lượt: 609 PASS + 4 KNOWN, 0 FAIL. CHƯA KIỂM: kindlegen thật (cài bằng `kcc-cli --install-kindlegen` rồi thêm set `-f MOBI` vào corpus, port makeMOBIFix), nhánh brew/Linux. KFX bị chặn.

## CẬP NHẬT CUỐI: MOBI XONG (kiểm với kindlegen V2.9 thật): tools/mobi_check.py 25/25 PASS. EPUB text ghi CRLF trên Windows như KCC. 613 lượt: 609 PASS + 4 KNOWN, 0 FAIL. KFX ngoài phạm vi. Chưa kiểm: nhánh brew/Linux của --install-kindlegen; `winget install` thất bại trong phiên không elevate → cách lấy kindlegen: 7z mở KindlePreviewerSetup.exe (winget cache %TEMP%\WinGet\Amazon.KindlePreviewer.4.0.1) → msix → KFXGen\bin\kindlegen.exe, rồi đặt vào PATH hoặc KCC_KINDLEGEN_DIR. Chạy kiểm: `KCC_KINDLEGEN_DIR=<dir bin> python tools/mobi_check.py`.


## Benchmark (2026-12-17)
`.venv-ref/Scripts/python.exe tools/bench.py --runs 3` — kết quả trong WORKLOG. Đã tìm ra: 'tuần tự' là do kindlegen (MOBI); bench phải dùng -f EPUB/CBZ. Webtoon đã tối ưu (0.43s). Debug hiệu năng: KCC_PROFILE=1.


## Cấu hình cục bộ (không commit)
Thư mục ảnh test: biến `KCC_MANGA_ROOT` hoặc file `.local/manga_root.txt` (đã gitignore; trên máy dev đã trỏ tới thư mục Manga).
