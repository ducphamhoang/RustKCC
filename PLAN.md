# PLAN — Port KCC sang Rust (tick `[x]` ngay khi xong)

## Trạng thái hiện tại (2026-12-17) — release v0.1.0 đã phát hành
- **Xong và khớp KCC gốc (e2e)**: EPUB/CBZ/PDF-out/MOBI (cần kindlegen), mọi profile, Scribe, webtoon, thư mục con/chương, ComicInfo, chia tập, fusion, lightnovel, forcepng, mozjpeg; đầu vào folder/cbz/zip/7z/rar/tar/pdf (PDF = tách ảnh bằng lopdf). 609/613 PASS + 4 KNOWN, 0 FAIL (trước khi thêm c23–c25, các case PDF mới đều PASS).
- **Chưa làm / chưa kiểm**: chuyển EPUB-KFX sang .kfx bằng calibre (ngoài phạm vi KCC); render PDF (PDF có chữ/nhiều ảnh/mask/CCITT/CMYK: báo lỗi, c19 SKIP; MuPDF đã bỏ khỏi repo); ảnh PDF Indexed/CCITT/JPX/JBIG2 chưa kiểm; Linux/macOS chưa chạy (cả `--install-kindlegen` brew/Linux); RAR5 do WinRAR tạo/mã hoá/multi-volume chưa kiểm; file LICENSE chưa có (chờ chọn giấy phép).
- Lệnh lấy số liệu: `tools/e2e.py`, `tools/bench.py`, `tools/mobi_check.py`, `tools/make_report.py`.

## Phạm vi / Non-goals (đã chốt với user)
- **Phiên bản này KHÔNG hỗ trợ UI**: bỏ qua toàn bộ `KCC_gui.py`, `KCC_ui*.py`, `KCC_rc.py`, `KCC_spread_label.py`, `gui/`, i18n/translations, đóng gói installer, `kindle.py` (gửi sang thiết bị qua ổ đĩa). Chỉ làm CLI + thư viện. UI để phiên bản sau.
- MOBI/AZW3 gọi `kindlegen` ngoài (đã làm); KFX không làm.

## P0. Setup
- [x] Clone KCC vào `reference/kcc`
- [x] Khảo sát cấu trúc KCC, danh sách hàm, profile, CLI options
- [x] Viết CLAUDE.md / PLAN.md / WORKLOG.md / HANDOVER.md
- [x] `tools/check_size.ps1` (cargo clean khi > 10GB)
- [x] Tạo `.venv-ref`, cài deps KCC, chạy được `kcc-c2e.py --help`
- [x] `.gitignore` (target/, work/, .venv-ref/)

## P1. Corpus test (từ $KCC_MANGA_ROOT)  — XONG
- [x] Chọn 11 case (10 thư mục + 1 .cbz tự đóng gói), ≤20 trang/case: xám RGB, mode L, trang đôi, PNG palette, màu, RGBA/tạp, webp 900x4000 (webtoon), gif động
- [x] Ghi `tests/corpus.json` (sinh bởi `tools/make_corpus.py`, input copy vào `work/input/`, 54MB)
- [x] Định nghĩa 15 option sets trong corpus.json (default, manga, hq, upscale, stretch, crop0/1, split0/1, cbz, forcecolor, gamma, k2_4level, kobo, webtoon) → 52 lượt chạy
- [x] bổ sung case: .pdf (c17–c19), rainbow artifacts; [ ] BLOCKED: .rar (không có 7z/unrar để tạo baseline)

## P2. Harness so sánh
- [x] `tools/run_impl.py --impl ref|rust`: chạy corpus → `work/<impl>/<case>__<set>/` (book.*, x/ giải nắn, meta.json); TEMP riêng mỗi lượt vì KCC xoá `KCC-*` trong temp
- [x] (thay bằng `tools/run_impl.py --impl rust`)
- [x] `tools/compare.py`: so tên file, kích thước, PSNR/SSIM/độ nét/exact, so EPUB (chuẩn hoá UUID/time) → báo cáo markdown (dùng lại làm lõi cho `tools/e2e.py` ở P9)
- [x] Baseline: KCC ref 52/52 rc=0 (~67s với -j 4) trong `work/ref/`

## P3. Skeleton Rust
- [x] Cargo workspace: `kcc-core`, `kcc-cli`
- [x] Deps: image, fast_image_resize/own Lanczos, zip, clap, rayon, natord, anyhow, quick-xml (hoặc format thủ công), uuid, chrono
- [x] CLI parse đủ cờ như `makeParser()` (comic2ebook.py:1473) + `checkOptions` (1623)

## P4. Profiles & options  (image.py:42–176, comic2ebook.py:1623)
- [x] Bảng ProfileData (K1…KS, Kobo, OTHER) + palette 4/15/16
- [x] Logic checkOptions (profile → resolution, quantize, gamma mặc định…)

## P5. Image pipeline  (image.py)
- [x] Đọc ảnh (jpg/png/webp/gif/bmp; avif/jxl sau) — codec.rs, byte-exact với Pillow (jpg/png/webp)
- [x] ComicPageParser: splitCheck, fillCheck (màu nền), crop margin / page number / inter-panel
- [x] colorCheck / calculate_color (histogram Cb/Cr) → quyết định màu/xám
- [x] gamma, autocontrast, autolevel
- [x] resizeImage (Lanczos/Bicubic, upscale, stretch, rotate, spread split)
- [x] quantizeImage (palette Pillow-compatible, dithering)
- [x] save codec: JPEG (q, optimize) byte-exact; [ ] PNG optimize/WEBP/mozjpeg còn thiếu
- [x] Rainbow artifacts eraser (--eraserainbow)
- [x] Cover (process); smartcovercrop/coverfill CHƯA port → xem P12
- [x] So sánh với ref sau mỗi mục (e2e.py, 593 lượt)

## P6. Input handling  (comic2ebook.py:924–1300, comicarchive.py)
- [x] Thư mục, .zip/.cbz
- [x] .rar/.cbr, .7z/.cb7 (gọi 7z ngoài như KCC; c20 cb7, c21 7z, c22 RAR thật 1565 trang PASS)
- [x] .pdf vào (feature pdf)
- [x] sanitizeTree/flattenTree, natural sort, removeNonImages
- [x] metadata (ComicInfo.xml)

## P7. Output builders  (comic2ebook.py:110–660)
- [x] buildHTML (page xhtml, spread, RTL, panel view)
- [x] buildNCX / buildNAV / buildOPF
- [x] buildEPUB + makeZIP (zip store/deflate như ref)
- [x] CBZ output, PDF output (buildPDF)
- [x] chunk/batchsplit (`-b`), `--ts` targetsize; [ ] `--filefusion` → P12
- [x] MOBI (`-f MOBI`): dựng EPUB → kindlegen → makeMOBIFix (EXTH 501 PDOC/EBOK, 113 ASIN=uuid) + batchsplit=1; tools/mobi_check.py 25/25 PASS (5 case × 5 option set: ảnh trong PDB giống hệt byte, EXTH khớp, số record khớp, độ dài ±128B). Thiếu kindlegen → xuất EPUB + báo lỗi; `--install-kindlegen`

## P8. Panel / webtoon  (comic2panel.py)
- [x] mergeDirectory + splitImage (webtoon `-w`)
- [x] panel view sizes (nằm trong buildHTML; e2e PASS)

## P9. E2E test  — corpus hiện tại 52/52 PASS (work/e2e_report.md); các ô dưới là tiêu chí, đã được e2e.py chấm tự động: KCC gốc vs bản Rust  (cổng chấp nhận cuối)
Chạy toàn bộ 52 lượt trong `tests/corpus.json` bằng cả hai bản (cùng input, cùng option), rồi `tools/e2e.py` tự động chấm PASS/FAIL từng lượt. Khác byte được chấp nhận; **giống byte là tốt nhất** (ghi tỷ lệ byte-identical).
Tiêu chí PASS mỗi lượt:
- [x] **Thứ tự trang**: danh sách trang trong spine OPF / thứ tự file trong CBZ giống hệt (tên file đã chuẩn hoá, kể cả khi tách trang đôi thành 2 file, `-m` đảo chiều).
- [x] **Số lượng và kích thước**: cùng số ảnh, cùng WxH từng ảnh, cùng mode màu/xám (L vs RGB) và cùng số mức xám (palette 4/16).
- [x] **Hình ảnh giống**: mỗi cặp ảnh có PSNR ≥ 40dB và SSIM ≥ 0.98 (đặt ngưỡng sau khi đo baseline); không lệch vị trí (kiểm tra crop/offset bằng so sánh bbox nội dung).
- [x] **Độ nét**: tỷ lệ variance của Laplacian (Rust/KCC) và năng lượng gradient trong khoảng 0.95–1.05; không bị mờ hơn/sắc hơn rõ rệt (kiểm tra bằng mắt cả ảnh diff cho vài trang).
- [x] **Cấu trúc EPUB/CBZ**: cùng danh sách file; OPF/NCX/NAV/HTML khớp sau chuẩn hoá UUID/timestamp; viewport/spread/RTL property giống; `mimetype` đầu và không nén.
- [x] Báo cáo `work/e2e_report.md`: bảng 52 lượt × (thứ tự, kích thước, PSNR min/mean, SSIM min, sharpness ratio, byte-identical %, PASS/FAIL) + ảnh diff của các trang tệ nhất.
- [x] 0 FAIL; 4 lượt KNOWN do lỗi KCC gốc có ghi chú (KNOWN trong e2e.py)
- [x] Chạy lại e2e sau mỗi thay đổi pipeline ảnh (regression), lưu kết quả tóm tắt vào WORKLOG.
- [x] `tools/e2e.py` + lệnh một dòng `tools/run_e2e.ps1` (chạy ref nếu thiếu cache, chạy Rust, so sánh, in tóm tắt)

## P11. Việc còn lại sau e2e lần 1 (51/52 PASS)
- [x] Webtoon `-w` (comic2panel.py: mergeDirectory + splitImage, FIND_EDGES, panel detect) → lượt c09__webtoon
- [x] sanitizeTree/slugify nhiều thư mục + chapter names (297/297 PASS)
- [x] ComicInfo.xml/metadata (title/author/summary/series/bookmark chapters)
- [x] --keepcomicinfo (CBZ), flattenTree khi chunk
- [x] chunk/batchsplit/targetsize (-b, --ts); chữ n/N trên cover mỗi tập (gần đúng, PSNR cover≥28)
- [x] quantize (--forcepng, FS dither Pillow) — 420 trang PNG giống hệt pixel
- [x] GIF output cho Kindle EPUB + --forcepng (gồm KS+forcepng, --noquantize)
- [x] interpanelcrop, autolevel (4 KNOWN do lỗi KCC với ảnh mode P)
- [x] rainbow eraser (--eraserainbow) 378/382 PASS
- [x] kindle_scribe (KS*) tách above/below (283/283 PASS)
- [x] KFX (`-f KFX`): EPUB đặc biệt cho plugin calibre, khớp KCC gốc (18/18 lượt PASS: kfx, kfx_k11 × 9 case). KCC không tự sinh .kfx nên không cần Kindle Previewer để port; chuyển .kfx thật chưa kiểm
- [-] `--install-kindlegen` nhánh macOS (brew cask) và Linux (chỉ in hướng dẫn): đã viết, KHÔNG chạy được trên máy Windows này; cài tự động trên Windows cần quyền admin (winget exit 1 trong phiên không elevate).
- [-] 4 lượt `--ipc` trên PNG palette: user chọn GIỮ bản đúng (KCC gốc cho ảnh gần đen do lỗi của KCC) → ghi là khác biệt có chủ đích, không bắt chước lỗi.
- [x] rar/7z: 7z có sẵn ở C:\Program Files\7-Zip (chưa vào PATH; run_impl.py tự thêm) → có baseline
- [x] PDF vào: tách ảnh bằng lopdf (thuần Rust) khớp KCC (c17,c18,c23–c25); MuPDF đã BỎ khỏi repo (AGPL, khó build); render PDF = chưa hỗ trợ (c19 SKIP)
- [x] PDF vào nhánh render (trang có chữ): c19_pdf_render 3/3 PASS (sửa xung đột libjpeg)
- [x] PDF ra (-f PDF): 32/32 PASS
- [x] webp output (--webp), --keepcomicinfo
- [x] Mở rộng corpus lần 1: -2, --spreadshift, --cp/--cm, --blackborders, --whiteborders, --rotateright, --norotate, -s cbz → 140/140 PASS; [ ] còn: KS profile, --forcepng, thư mục con, pdf/rar
- [x] So sánh tốc độ + báo cáo cuối (REPORT.md, tools/make_report.py)

## P10. Hoàn thiện
- [x] Multi-thread (rayon) + so sánh tốc độ với KCC (~6x)
- [x] Báo cáo cuối: REPORT.md (bảng theo option set và theo case)
- [x] README ngắn cách dùng

## P12. Tùy chọn CLI của KCC chưa port (phát hiện khi đối chiếu argparse; mỗi mục: đọc logic KCC → port → thêm option set vào corpus → e2e PASS)
- [x] `-n/--noprocessing` (noproc/noproc_cbz PASS)
- [x] `--customwidth` / `--customheight` (profile Custom: jpegquality 85, bỏ meta Kindle; PASS)
- [x] `--smartcovercrop` (CBZ ##cover.jpg, PDF cover.jpg trang đầu), `--coverfill` — PASS
- [x] `--filename` (PASS)
- [x] `--wallpaper` (PASS); [x] `--lightnovel` (PASS); `--ebok` nhận cờ
- [x] `--maximizestrips` (PASS)
- [x] `--filefusion` (tools/fusion_check.py: ảnh giống hệt byte, OPF/NCX/NAV khớp)
- [x] `--pnglegacy`, `--force-png-rgb` (PASS); `--mozjpeg` (jpeg lossless optimize bằng mozjpeg-sys: giống hệt byte với KCC, 9 case)
- [x] `--tempdir` (thư mục giải nén tạm cạnh file nguồn), `--ebok` (chỉ ảnh hưởng MOBI, không có output tương ứng); [x] `--legacyextract` (PASS, quét byte JPEG trong PDF; metadata tác giả cần binary pdf)
- [x] `-f PDF-200MB` (targetsize 195 + batchsplit; PASS)

- [x] RAR/CBR thuần Rust (rar-rs) khi không có 7z: c22 khớp đường 7z (CRC từng entry). Chưa kiểm RAR4/mã hoá/multi-volume.
