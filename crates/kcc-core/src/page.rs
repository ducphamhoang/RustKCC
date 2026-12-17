//! image.py: ComicPageParser / ComicPage / Cover + page_number_crop_alg + colour check
use crate::opts::Opts;
use crate::pil::*;

pub const AUTO_CROP_THRESHOLD: f64 = 0.015;

/// Một trang đầu ra: tên hậu tố, ảnh, cờ
pub struct Payload { pub mode: &'static str, pub img: Img }

// ---------------------------------------------------------------- colour
fn hist_cutoff(h: &mut [i64], cutoff: (f64, f64)) {
    let n: i64 = h.iter().sum();
    let mut cut = (n as f64 * cutoff.0 / 100.0).floor() as i64;
    for lo in 0..256 {
        if cut > h[lo] { cut -= h[lo]; h[lo] = 0; } else { h[lo] -= cut; cut = 0; }
        if cut <= 0 { break; }
    }
    let mut cut = (n as f64 * cutoff.1 / 100.0).floor() as i64;
    for hi in (0..256).rev() {
        if cut > h[hi] { cut -= h[hi]; h[hi] = 0; } else { h[hi] -= cut; cut = 0; }
        if cut <= 0 { break; }
    }
}

fn color_precision(cb: &[i64], cr: &[i64], cutoff: (f64, f64), diff: i32, forcecolor: bool) -> (bool, bool) {
    let (mut cb, mut cr) = (cb.to_vec(), cr.to_vec());
    if cutoff != (0.0, 0.0) { hist_cutoff(&mut cb, cutoff); hist_cutoff(&mut cr, cutoff); }
    let nz = |h: &Vec<i64>| -> (i32, i32) {
        let f = h.iter().position(|&v| v != 0).unwrap_or(0) as i32;
        let l = h.iter().rposition(|&v| v != 0).unwrap_or(0) as i32;
        (f, l)
    };
    let (cb0, cb1) = nz(&cb);
    let (cr0, cr1) = nz(&cr);
    if forcecolor {
        if cb0 > 128 || cr0 > 128 || cb1 < 128 || cr1 < 128 { return (true, true); }
    } else if cb1 - cb0 < 7 && cr1 - cr0 < 7 {
        return (true, false);
    }
    if cb0 <= 128 - diff || cr0 <= 128 - diff || cb1 >= 128 + diff || cr1 >= 128 + diff { return (true, true); }
    (false, false)
}

pub fn calculate_color(img: &Img, forcecolor: bool) -> bool {
    let (_, cb, cr) = img.ycbcr_planes();
    let mut hb = vec![0i64; 256];
    let mut hr = vec![0i64; 256];
    for &v in &cb { hb[v as usize] += 1; }
    for &v in &cr { hr[v as usize] += 1; }
    for (cut, d) in [((0.0, 0.0), 22), ((0.2, 0.2), 10), ((3.0, 3.0), 4)] {
        let (done, dec) = color_precision(&hb, &hr, cut, d, forcecolor);
        if done { return dec; }
    }
    false
}

pub fn color_check(img: &Img, orig_mode: &str, o: &Opts) -> bool {
    if orig_mode == "L" || orig_mode == "1" { return false; }
    if o.webtoon { return true; }
    calculate_color(img, o.forcecolor)
}

// ---------------------------------------------------------------- fillCheck
fn hist_flag(bw: &Img, x0: i64, y0: i64, x1: i64, y1: i64) -> i32 {
    let c = bw.crop(x0, y0, x1, y1);
    let h = c.histogram();
    if h[0] == 0 { -1 } else if h[255] == 0 { 1 } else { 0 }
}

pub fn fill_check(img: &Img) -> &'static str {
    let l = img.to_l();
    let bw = Img { w: l.w, h: l.h, mode: Mode::L, data: l.data.iter().map(|&v| if v < 128 { 0 } else { 255 }).collect() };
    let a = bw.getbbox();
    let b = bw.invert().getbbox();
    let (sb, sw, diff);
    match (a, b) {
        (Some(a), Some(b)) => {
            sb = ((a.2 - a.0) * (a.3 - a.1)) as f64;
            sw = ((b.2 - b.0) * (b.3 - b.1)) as f64;
            diff = (sb.max(sw) - sb.min(sw)) / sb.min(sw) * 100.0;
        }
        _ => { sb = 0.0; sw = 0.0; diff = 0.0; }
    }
    if diff > 0.5 {
        if sw < sb { return "white"; } else if sw > sb { return "black"; }
    }
    let mut fill = 0;
    let (w, h) = (bw.w as i64, bw.h as i64);
    let mut sy = 0i64;
    while sy < h {
        if sy + 5 > h { sy = h - 5; }
        fill += hist_flag(&bw, 0, sy, w, sy + 5);
        sy += 5;
    }
    let mut sx = 0i64;
    while sx < w {
        if sx + 5 > w { sx = w - 5; }
        fill += hist_flag(&bw, sx, 0, sx + 5, h);
        sx += 5;
    }
    if fill > 0 { "black" } else { "white" }
}

// ---------------------------------------------------------------- crop algs
const MAX_SHAPE: (f64, f64) = (0.015 * 3.0, 0.02);
const MIN_SHAPE: (f64, f64) = (0.003, 0.006);
const MAX_DIST: (f64, f64) = (0.01, 0.002);

fn threshold(power: f64) -> f64 { 240.0 - power * 64.0 }

fn group_close(vals: &[usize], maxd: f64) -> Vec<(i64, i64)> {
    let mut g = vec![];
    let (mut gs, mut ge) = (-1i64, 0i64);
    for &v in vals {
        let v = v as i64;
        let dist = v - ge;
        if gs == -1 { gs = v; ge = v; }
        else if dist as f64 <= maxd { ge = v; }
        else { g.push((gs, ge)); gs = -1; ge = -1; }
    }
    if gs != -1 { g.push((gs, ge)); }
    g
}

fn ignore_near_edge(bw: &mut Img) {
    let (w, h) = (bw.w as f64, bw.h as f64);
    if (0.02 * h) as i64 == (0.025 * h) as i64 || (0.02 * w) as i64 == (0.025 * w) as i64 { return; }
    let i = |v: f64| v as i64;
    let (wi, hi) = (bw.w as i64, bw.h as i64);
    let edge = [(0, 0, wi, i(0.02 * h)), (0, i(0.98 * h), wi, hi), (0, 0, i(0.02 * w), hi), (i(0.98 * w), 0, wi, hi)];
    let inner = [(i(0.02 * w), i(0.02 * h), i(0.98 * w), i(0.025 * h)), (i(0.02 * w), i(0.975 * h), i(0.98 * w), i(0.98 * h)),
        (i(0.02 * w), i(0.02 * h), i(0.025 * w), i(0.98 * h)), (i(0.975 * w), i(0.02 * h), i(0.98 * w), i(0.98 * h))];
    for (e, n) in edge.iter().zip(inner.iter()) {
        let ie = bw.crop(n.0, n.1, n.2, n.3);
        let hh = ie.histogram();
        let area = (ie.w * ie.h) as f64;
        let imp = hh[255] as f64 / area;
        let blank = |bw: &mut Img, b: &(i64, i64, i64, i64)| {
            let z = Img::new((b.2 - b.0).max(0) as usize, (b.3 - b.1).max(0) as usize, Mode::L, 0);
            bw.paste(&z, b.0, b.1);
        };
        if imp > 0.0 && imp < 0.001 { blank(bw, n); }
        if imp < 0.001 {
            let ed = bw.crop(e.0, e.1, e.2, e.3);
            if ed.histogram()[255] != 0 { blank(bw, e); }
        }
    }
}

fn prep(img: &Img, power: f64, bg: &str) -> (Img, Img) {
    let mut g = img.to_l();
    if bg != "white" { g = g.invert(); }
    let g = g.autocontrast(1.0).box_blur(1.0);
    let t = threshold(power);
    let bw = Img { w: g.w, h: g.h, mode: Mode::L, data: g.data.iter().map(|&p| if (p as f64) <= t { 255 } else { 0 }).collect() };
    (g, bw)
}

pub fn bbox_margin(img: &Img, power: f64, bg: &str) -> Option<(usize, usize, usize, usize)> {
    let (_, mut bw) = prep(img, power, bg);
    ignore_near_edge(&mut bw);
    bw.getbbox()
}

fn empty_sections(bw: &Img, keep: f64, horizontal: bool) -> Vec<usize> {
    let (w, h) = (bw.w, bw.h);
    let vals: Vec<usize> = if horizontal {
        (0..h).filter(|&y| bw.row(y).iter().all(|&p| p == 0)).collect()
    } else {
        (0..w).filter(|&x| (0..h).all(|y| bw.data[y * w + x] == 0)).collect()
    };
    let mut rem = vec![];
    for (a, b) in group_close(&vals, 1.0) {
        // KCC dùng img.size[1] cho cả hai hướng
        if (b as f64) < h as f64 * 0.99 && (a as f64) > h as f64 * 0.01 {
            let d = (b - a) as f64;
            let (s, e) = ((a as f64 + (keep / 2.0) * d) as i64, (b as f64 - (keep / 2.0) * d) as i64);
            for i in s..e { rem.push(i as usize); }
        }
    }
    rem
}

/// inter_panel_crop_alg.crop_empty_inter_panel
pub fn crop_inter_panel(img: &Img, both: bool, bg: &str) -> Img {
    let (_, bw) = prep(img, 1.0, bg);
    let rows: std::collections::HashSet<usize> = empty_sections(&bw, 0.04, true).into_iter().collect();
    let cols: std::collections::HashSet<usize> = if both { empty_sections(&bw, 0.04, false).into_iter().collect() } else { Default::default() };
    let bpp = img.data.len() / (img.w * img.h);
    let keep_rows: Vec<usize> = (0..img.h).filter(|y| !rows.contains(y)).collect();
    let keep_cols: Vec<usize> = (0..img.w).filter(|x| !cols.contains(x)).collect();
    let mut data = Vec::with_capacity(keep_rows.len() * keep_cols.len() * bpp);
    for &y in &keep_rows { for &x in &keep_cols { let i = (y * img.w + x) * bpp; data.extend_from_slice(&img.data[i..i + bpp]); } }
    Img { w: keep_cols.len(), h: keep_rows.len(), mode: img.mode, data }
}

/// ComicPage.autolevelImage
pub fn autolevel(img: &Img, color: bool) -> Img {
    let work = if color { img.to_rgb() } else { img.to_l() };
    let (y, cb, cr) = if color { work.ycbcr_planes() } else { (work.data.clone(), vec![], vec![]) };
    let yi = Img { w: work.w, h: work.h, mode: Mode::L, data: y };
    let h = yi.histogram();
    let mx = h[..64].iter().max().copied().unwrap_or(0);
    let bp = h.iter().position(|&v| v == mx).unwrap_or(0) as u8;
    let lut: Vec<u8> = (0..256u32).map(|p| if p as u8 > bp || p > 255 { p as u8 } else { bp }).collect();
    let yo = yi.point(&lut);
    if color { Img::from_ycbcr(work.w, work.h, &yo.data, &cb, &cr) } else { yo }
}

fn box_intersect(a: &[i64; 4], b: &[i64; 4], d: (f64, f64)) -> bool {
    !((b[0] as f64 - d.0 > a[1] as f64) || (b[1] as f64 + d.0 < a[0] as f64) || (b[2] as f64 - d.1 > a[3] as f64) || (b[3] as f64 + d.1 < a[2] as f64))
}

fn merge_boxes(mut boxes: Vec<[i64; 4]>, d: (f64, f64)) -> Vec<[i64; 4]> {
    let mut j = 0usize;
    while j + 1 < boxes.len() {
        let g1 = boxes[j];
        let (mut inter, mut other) = (vec![], vec![]);
        for i in j + 1..boxes.len() {
            if box_intersect(&g1, &boxes[i], d) { inter.push(boxes[i]); } else { other.push(boxes[i]); }
        }
        if !inter.is_empty() {
            let mut all = vec![g1];
            all.extend(inter);
            let m = [all.iter().map(|b| b[0]).min().unwrap(), all.iter().map(|b| b[1]).max().unwrap(),
                     all.iter().map(|b| b[2]).min().unwrap(), all.iter().map(|b| b[3]).max().unwrap()];
            other.push(m);
            let mut nb = boxes[..j].to_vec();
            nb.extend(other);
            boxes = nb;
            j = 0;
        } else { j += 1; }
    }
    boxes
}

pub fn bbox_page_number(img: &Img, power: f64, bg: &str) -> Option<(usize, usize, usize, usize)> {
    let (g, mut bw) = prep(img, power, bg);
    let t = threshold(power);
    ignore_near_edge(&mut bw);
    let bb = bw.getbbox()?;
    let (left, _top, right, bot) = bb;
    let (w, h) = (g.w as f64, g.h as f64);
    let window_h = (h * (MAX_SHAPE.1 * 1.25)) as i64;
    let part = g.crop(left as i64, bot as i64 - window_h, right as i64, bot as i64);
    let mut groups: Vec<[i64; 4]> = vec![];
    for i in 0..part.h {
        let vals: Vec<usize> = part.row(i).iter().enumerate().filter(|(_, &p)| (p as f64) <= t).map(|(x, _)| x).collect();
        for (a, b) in group_close(&vals, w * MAX_DIST.0) { groups.push([a, b, i as i64, i as i64]); }
    }
    let boxes = merge_boxes(groups, (w * MAX_DIST.0, h * MAX_DIST.1));
    let boxes: Vec<[i64; 4]> = boxes.into_iter().filter(|b| (b[1] - b[0]) as f64 >= w * MIN_SHAPE.0 && (b[3] - b[2]) as f64 >= h * MIN_SHAPE.1).collect();
    let lowest: Vec<&[i64; 4]> = boxes.iter().filter(|b| b[3] == window_h - 1).collect();
    let min_y = lowest.iter().map(|b| b[2]).min().unwrap_or(0);
    let same: Vec<&[i64; 4]> = boxes.iter().filter(|b| b[3] >= min_y).collect();
    let max_shape = (w * MAX_SHAPE.0, (h * MAX_SHAPE.1).max(3.0));
    let force = same.len() == 1 && ((same[0][1] - same[0][0]) as f64) <= max_shape.0 && ((same[0][3] - same[0][2]) as f64) <= max_shape.1;
    let mut cb = (0i64, 0i64, g.w as i64, g.h as i64);
    if force { cb = (0, 0, g.w as i64, bot as i64 - (window_h - same[0][2] + 1)); }
    bw.crop(cb.0, cb.1, cb.2, cb.3).getbbox()
}

// ---------------------------------------------------------------- Parser
fn maybe_crop(img: &Img, bbox: (usize, usize, usize, usize), o: &Opts, minimum: f64) -> Img {
    let (w, h) = (img.w as f64, img.h as f64);
    let mut b = [(0.1 * w).min(bbox.0 as f64), (0.1 * h).min(bbox.1 as f64), (0.9 * w).max(bbox.2 as f64), (0.9 * h).max(bbox.3 as f64)];
    if o.preservemargin != 0 {
        let r = 1.0 - o.preservemargin as f64 / 100.0;
        let (l, u, rr, lo) = (b[0], b[1], b[2], b[3]);
        b = [l * r, u * r, rr + (w - rr) * (1.0 - r), lo + (h - lo) * (1.0 - r)];
    }
    let ba = (b[2] - b[0]) * (b[3] - b[1]);
    if ba / (w * h) >= minimum { img.crop_f(b) } else { img.clone() }
}

pub fn parse_page(img0: &Img, orig_mode: &str, first: bool, o: &Opts) -> (Vec<Payload>, &'static str, &'static str) {
    let bg = fill_check(img0);
    let fill = o.borders_color.unwrap_or(bg);
    let mut img = img0.clone();
    if first && color_check(&img, orig_mode, o) {
    } else {
        if o.cropping == 2 && !o.webtoon {
            if let Some(b) = bbox_page_number(&img, o.croppingp, bg) { img = maybe_crop(&img, b, o, o.croppingm); }
        }
        if o.cropping == 1 && !o.webtoon {
            if let Some(b) = bbox_margin(&img, o.croppingp, bg) { img = maybe_crop(&img, b, o, o.croppingm); }
        }
    }
    if o.interpanelcrop > 0 && !(first && color_check(&img0.clone(), orig_mode, o)) {
        img = crop_inter_panel(&img, o.interpanelcrop != 1, bg);
    }
    let (w, h) = (img.w, img.h);
    let (dw, dh) = o.size;
    let mut out = vec![];
    let rot = |im: &Img| -> Img { if o.norotate { im.clone() } else if !o.rotateright { im.rotate90() } else { im.rotate270() } };
    let landscape_mismatch = (w > h) != (dw > dh);
    if o.maximizestrips {
        // hai nửa trái/phải xếp dọc thành một ảnh (w/2 × 2h); RTL đảo thứ tự
        let (hw, fh) = (w / 2, h);
        let left = img.crop(0, 0, hw as i64, fh as i64);
        let right = img.crop(hw as i64, 0, w as i64, fh as i64);
        let (one, two) = if o.righttoleft { (right, left) } else { (left, right) };
        let mut ni = Img::new(hw, fh * 2, Mode::Rgb, 0);
        let (one, two) = (one.to_rgb(), two.to_rgb());
        ni.paste(&one, 0, 0);
        ni.paste(&two, 0, fh as i64);
        out.push(Payload { mode: "N", img: ni });
    } else if o.webtoon {
        out.push(Payload { mode: "N", img });
    } else if landscape_mismatch && w <= dh && h <= dw && o.splitter == 1 {
        out.push(Payload { mode: "R", img: rot(&img) });
    } else if landscape_mismatch && w as f64 / h as f64 > 1.16 {
        let ratio = w as f64 / h as f64;
        if o.splitter != 1 && ratio < 1.8 {
            let (l, r) = if w > h {
                (img.crop(0, 0, (w / 2) as i64, h as i64), img.crop((w / 2) as i64, 0, w as i64, h as i64))
            } else {
                (img.crop(0, 0, w as i64, (h / 2) as i64), img.crop(0, (h / 2) as i64, w as i64, h as i64))
            };
            let (p1, p2) = if o.righttoleft { (r, l) } else { (l, r) };
            out.push(Payload { mode: "S1", img: p1 });
            out.push(Payload { mode: "S2", img: p2 });
        }
        if o.splitter > 0 || (o.splitter == 0 && ratio >= 1.8) {
            out.push(Payload { mode: "R", img: rot(&img) });
        }
    } else {
        out.push(Payload { mode: "N", img });
    }
    (out, bg, fill)
}

// ---------------------------------------------------------------- ComicPage
pub struct Page { pub color_output: bool, pub img: Img, pub suffix: &'static str, pub rotated: bool, pub black_bg: bool }

pub fn process_payload(p: Payload, orig_mode: &str, fill: &str, o: &Opts) -> Page {
    let mut size = o.size;
    if o.hq { size = ((size.0 as f64 * 1.5) as usize, (size.1 as f64 * 1.5) as usize); }
    let color = color_check(&p.img, orig_mode, o);
    let mut img = if color { p.img.to_rgb() } else { p.img.to_l() };
    let color_output = color && o.forcecolor;
    let suffix = match p.mode { "N" => "-kcc-x", "R" => if o.rotatefirst { "-kcc-a" } else { "-kcc-d" }, "S1" => "-kcc-b", _ => "-kcc-c" };
    let rotated = p.mode == "R" && !o.norotate;
    // gamma
    let gamma = if o.gamma < 0.1 { 1.0 } else { o.gamma };
    if gamma != 1.0 {
        let lut: Vec<u8> = (0..256).map(|a| (255.0 * (a as f64 / 255.0).powf(gamma)) as i64 as u8).collect();
        img = img.point(&lut);
    }
    if !color_output { img = img.to_l(); }
    // autocontrast
    let skip = o.webtoon || o.noautocontrast || (color && !o.colorautocontrast) || {
        let (lo, hi) = img.extrema_l();
        (hi as i32 - lo as i32) < 255 - 32 * 3
    };
    if !skip {
        if o.autolevel { img = autolevel(&img, color); }
        img = img.autocontrast_preserve_tone(0.0);
    }
    // resize
    let fillv: u8 = if fill == "white" { 255 } else { 0 };
    let (iw, ih) = (img.w, img.h);
    let method = if iw <= size.0 && ih <= size.1 { Filter::Bicubic } else { Filter::Lanczos };
    if !o.wallpaper && o.norotate && (suffix == "-kcc-a" || suffix == "-kcc-d") && !o.kindle_scribe {
        let kindle_azw3 = o.iskindle && o.format == "EPUB";
        if kindle_azw3 && (iw > 1920 || ih > 1920) { img = contain(&img, (1920, 1920), Filter::Lanczos); }
        else if iw > size.0 * 2 || ih > size.1 { img = contain(&img, (size.0 * 2, size.1), Filter::Lanczos); }
    } else if o.kfx {
        let kr = o.kfx_resolution.unwrap_or(size);
        let ratio_kfx = kr.1 as f64 / kr.0 as f64;
        let cs = contain_size(iw, ih, size);
        let ri = ih as f64 / iw as f64;
        if (ri - ratio_kfx).abs() < AUTO_CROP_THRESHOLD {
            if cs.0 > kr.0 || cs.1 > kr.1 { img = fit(&img, kr, method); } else { img = pad(&img, kr, method, fillv); }
        } else { img = pad(&img, kr, method, fillv); }
    } else if o.stretch {
        img = img.resize(size.0, size.1, method, None);
    } else if o.wallpaper {
        img = fit(&img, size, method);
    } else if method == Filter::Bicubic && !o.upscale {
    } else {
        let rd = size.1 as f64 / size.0 as f64;
        let ri = ih as f64 / iw as f64;
        if o.profile == "KDX" && (ri - rd).abs() < AUTO_CROP_THRESHOLD * 3.0 { img = fit(&img, size, method); }
        else if (ri - rd).abs() < AUTO_CROP_THRESHOLD { img = fit(&img, size, method); }
        else if (o.format == "CBZ" || o.format == "PDF") && !o.white_borders { img = pad(&img, size, method, fillv); }
        else { img = contain(&img, size, method); }
    }
    if o.eraserainbow && img.w > 1 && img.h > 1 { img = crate::rainbow::erase(&img, color_output); }
    Page { color_output, img, suffix, rotated, black_bg: fill != "white" }
}

/// Cover.process
/// Cover.process (image.py): trả về (ảnh cover, smartcover). smartcover=true khi cover bị cắt từ ảnh trang đôi (--smartcovercrop)
pub fn make_cover(src: &Img, o: &Opts) -> (Img, bool) {
    let mut img = src.to_rgb().autocontrast_preserve_tone(0.0);
    if !o.forcecolor { img = img.to_l(); }
    let mut smart = false;
    if o.smartcovercrop {
        let (w, h) = (img.w as f64, img.h as f64);
        let r = w / h;
        let rtl = o.righttoleft;
        let b: Option<[f64; 4]> = if r > 2.0 {
            Some(if rtl { [w / 6.0, 0.0, w / 2.0 - w * 0.02, h] } else { [w / 2.0 + w * 0.02, 0.0, 5.0 / 6.0 * w, h] })
        } else if r > 1.83 {
            Some(if rtl { [w * 0.19, 0.0, w * 0.575, h] } else { [w * 0.425, 0.0, 0.81 * w, h] })
        } else if r > 1.7 {
            Some(if rtl { [w * 0.2, 0.0, w * 0.583, h] } else { [w * 0.417, 0.0, 0.8 * w, h] })
        } else if r > 1.34 {
            Some(if rtl { [0.0, 0.0, w / 2.0 - w * 0.03, h] } else { [w / 2.0 + w * 0.03, 0.0, w, h] })
        } else if r > 1.0 {
            Some(if rtl { [w * 0.36, 0.0, w, h] } else { [0.0, 0.0, 0.64 * w, h] })
        } else { None };
        if let Some(b) = b { img = img.crop_f(b); smart = true; }
    }
    let mut size = o.size;
    if o.kindle_scribe { size = (size.0.min(1920), size.1.min(1920)); }
    let out = if o.coverfill && !o.kindle_scribe { fit(&img, size, Filter::Lanczos) } else { thumbnail(&img, size, Filter::Lanczos) };
    (out, smart)
}
