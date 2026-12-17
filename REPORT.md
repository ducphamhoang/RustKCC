# RustKCC vs KCC v13.0.4 — báo cáo khớp output

Tổng: **613 lượt** — PASS 609, khác biệt đã biết do lỗi KCC gốc 4, FAIL 0.
Trang giống hệt từng byte: 8048/10868 (74.1%). Tiêu chí PASS: thứ tự trang, kích thước/mode ảnh, PSNR>=40dB, SSIM>=0.98, độ nét 0.95–1.05, cấu trúc EPUB/CBZ/PDF.

## Theo option set

| option set | PASS | KNOWN | FAIL |
|---|---|---|---|
| autolevel | 11 | 0 | 0 |
| b1_ts1 | 2 | 0 | 0 |
| b1_ts1#x2 | 2 | 0 | 0 |
| b1_ts1#x3 | 1 | 0 | 0 |
| b1_ts1#x4 | 1 | 0 | 0 |
| b2 | 2 | 0 | 0 |
| b2#x2 | 1 | 0 | 0 |
| b2#x3 | 1 | 0 | 0 |
| b2#x4 | 1 | 0 | 0 |
| blackb | 11 | 0 | 0 |
| cbz | 15 | 0 | 0 |
| colorac | 11 | 0 | 0 |
| coverfill | 4 | 0 | 0 |
| cp2 | 11 | 0 | 0 |
| crop0 | 4 | 0 | 0 |
| crop1 | 2 | 0 | 0 |
| customsize | 4 | 0 | 0 |
| customw | 4 | 0 | 0 |
| default | 21 | 0 | 0 |
| filename | 4 | 0 | 0 |
| forcecolor | 2 | 0 | 0 |
| forcepng_cbz | 13 | 0 | 0 |
| forcepng_kindle | 11 | 0 | 0 |
| forcepng_kobo | 11 | 0 | 0 |
| fp_kindle_noq | 11 | 0 | 0 |
| fp_ks | 11 | 0 | 0 |
| gamma | 2 | 0 | 0 |
| hq | 4 | 0 | 0 |
| hq_two | 11 | 0 | 0 |
| ipc1 | 9 | 2 | 0 |
| ipc2 | 9 | 2 | 0 |
| k1_cbz | 11 | 0 | 0 |
| k2_4level | 1 | 0 | 0 |
| kcs_color | 11 | 0 | 0 |
| kdx | 11 | 0 | 0 |
| keepci | 1 | 0 | 0 |
| koa | 17 | 0 | 0 |
| kobo | 1 | 0 | 0 |
| ks | 16 | 0 | 0 |
| legacyx | 3 | 0 | 0 |
| lightnovel | 4 | 0 | 0 |
| ln_color | 4 | 0 | 0 |
| manga | 20 | 0 | 0 |
| maxstrips | 4 | 0 | 0 |
| maxstrips_m | 4 | 0 | 0 |
| moz_color | 4 | 0 | 0 |
| moz_ebok | 4 | 0 | 0 |
| moz_ks | 4 | 0 | 0 |
| mozjpeg | 4 | 0 | 0 |
| mt1 | 1 | 0 | 0 |
| mt2 | 1 | 0 | 0 |
| noac | 11 | 0 | 0 |
| noproc | 5 | 0 | 0 |
| noproc_cbz | 5 | 0 | 0 |
| norot_k1920 | 1 | 0 | 0 |
| norot_ks | 1 | 0 | 0 |
| norotate | 12 | 0 | 0 |
| onepage | 11 | 0 | 0 |
| pdf200 | 4 | 0 | 0 |
| pdfout | 10 | 0 | 0 |
| pdfout_m | 8 | 0 | 0 |
| pdfout_png | 8 | 0 | 0 |
| pdfout_rmk | 8 | 0 | 0 |
| pdfw | 3 | 0 | 0 |
| pnglegacy | 4 | 0 | 0 |
| pngrgb | 4 | 0 | 0 |
| pngrgb_k | 4 | 0 | 0 |
| presmargin | 11 | 0 | 0 |
| rainbow | 11 | 0 | 0 |
| rainbow_color | 11 | 0 | 0 |
| rotfirst | 11 | 0 | 0 |
| rotright | 12 | 0 | 0 |
| scc | 4 | 0 | 0 |
| scc_cbz | 4 | 0 | 0 |
| scc_m | 4 | 0 | 0 |
| scc_pdf | 4 | 0 | 0 |
| split0 | 4 | 0 | 0 |
| split1 | 5 | 0 | 0 |
| spreadshift | 11 | 0 | 0 |
| stretch | 1 | 0 | 0 |
| stretch_cbz | 11 | 0 | 0 |
| ts1 | 2 | 0 | 0 |
| ts1#x2 | 2 | 0 | 0 |
| ts1#x3 | 1 | 0 | 0 |
| ts1#x4 | 1 | 0 | 0 |
| twopanel | 11 | 0 | 0 |
| upscale | 3 | 0 | 0 |
| wallp_nr | 4 | 0 | 0 |
| wallpaper | 4 | 0 | 0 |
| webp_cbz | 11 | 0 | 0 |
| webp_kobo | 11 | 0 | 0 |
| webp_lossless | 11 | 0 | 0 |
| webtoon | 1 | 0 | 0 |
| whiteb_cbz | 11 | 0 | 0 |

## Theo case

| case | PASS | KNOWN | FAIL |
|---|---|---|---|
| c01_gray_rgb_jpg | 68 | 0 | 0 |
| c02_L_jpg | 44 | 0 | 0 |
| c03_spreads_png_mix | 65 | 0 | 0 |
| c04_png_palette | 49 | 2 | 0 |
| c05_color_covers | 37 | 0 | 0 |
| c06_color_palette_mixed | 49 | 2 | 0 |
| c07_rgba_png_jpeg | 38 | 0 | 0 |
| c08_small_wide | 46 | 0 | 0 |
| c09_webp_webtoon | 35 | 0 | 0 |
| c10_gif_oddsizes | 38 | 0 | 0 |
| c11_cbz_input | 39 | 0 | 0 |
| c12_multi_chapter | 22 | 0 | 0 |
| c13_multi_nat | 19 | 0 | 0 |
| c14_comicinfo | 5 | 0 | 0 |
| c15_comicinfo_rich | 9 | 0 | 0 |
| c16_big_spreads | 22 | 0 | 0 |
| c17_pdf_inuyasha | 6 | 0 | 0 |
| c18_pdf_hxh | 6 | 0 | 0 |
| c19_pdf_render | 4 | 0 | 0 |
| c20_cb7_chapters | 4 | 0 | 0 |
| c21_7z_flat | 4 | 0 | 0 |

## Khác biệt có chủ đích
- `--ipc` trên ảnh PNG palette: KCC gốc dùng chỉ số palette (ảnh ra gần đen); bản Rust cho ảnh đúng.
- Nhãn n/N trên cover nhiều tập: font FreeType (Pillow) vs ab_glyph → PSNR cover ~33dB (ngưỡng 28).

## Chưa hỗ trợ / bị chặn
- MOBI: đã port (kindlegen + makeMOBIFix), tools/mobi_check.py 25/25 PASS (so ảnh/EXTH/record, không so từng byte vì KCC gốc tự dao động); thiếu kindlegen thì xuất EPUB + báo lỗi; `--install-kindlegen` (winget thất bại khi không có quyền admin; macOS/Linux chưa kiểm). KFX: ngoài phạm vi.
- `--ebok` chỉ ảnh hưởng MOBI (không có output tương ứng); `--mozjpeg` và `--tempdir` đã port (mozjpeg giống hệt byte).
- RAR/7z/CBR/CB7: giải nén bằng 7-Zip (như KCC gốc). Đã kiểm .cb7 (có thư mục chương), .7z, và RAR thật 1565 trang; .cbr dùng cùng đường 7z.
- `--filefusion`: kiểm bằng tools/fusion_check.py (nguồn thư mục phẳng).

## Tốc độ
Baseline KCC gốc ~755s cho ~590 lượt (-j 4); bản Rust ~107s (-j 4) ≈ 7 lần nhanh hơn.
