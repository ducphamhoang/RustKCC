//! comic2panel.py: mergeDirectory + splitImage (webtoon)
use crate::pil::*;

/// mergeDirectory: gộp mọi ảnh (đã theo thứ tự) thành 1 ảnh RGB cao
pub fn merge(imgs: &[Img]) -> Img {
    let mut counts: Vec<(usize, usize)> = vec![];
    for i in imgs {
        match counts.iter_mut().find(|c| c.0 == i.w) { Some(c) => c.1 += 1, None => counts.push((i.w, 1)) }
    }
    let tw = counts.iter().max_by_key(|c| c.1).map(|c| c.0).unwrap_or(0); // hoà: lấy cái xuất hiện đầu
    let tw = { let m = counts.iter().map(|c| c.1).max().unwrap_or(0); counts.iter().find(|c| c.1 == m).map(|c| c.0).unwrap_or(tw) };
    let mut tot_h = 0usize;
    let conv: Vec<Img> = imgs.iter().map(|i| {
        let mut r = i.to_rgb();
        if r.w != tw {
            let hs = (r.h as f64 * (tw as f64 / r.w as f64)) as usize;
            r = fit(&r, (tw, hs), Filter::Bicubic);
        }
        tot_h += r.h;
        r
    }).collect();
    let mut out = Img::new(tw, tot_h, Mode::Rgb, 0);
    let mut y = 0i64;
    for r in &conv { out.paste(r, 0, y); y += r.h as i64; }
    out
}

fn find_edges_binary(img: &Img) -> Img {
    let l = img.to_l();
    let (w, h) = (l.w, l.h);
    let mut out = l.clone();
    let k = [-1i32, -1, -1, -1, 8, -1, -1, -1, -1];
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let mut s = 0i32;
            for dy in 0..3 { for dx in 0..3 { s += k[dy * 3 + dx] * l.data[(y + dy - 1) * w + x + dx - 1] as i32; } }
            out.data[y * w + x] = s.clamp(0, 255) as u8;
        }
    }
    for v in out.data.iter_mut() { *v = if *v > 6 { 255 } else { 0 }; }
    out
}

fn solid(img: &Img) -> bool {
    img.getbbox().is_none() || img.invert().getbbox().is_none()
}

/// splitImage → danh sách trang (ảnh RGB). None nếu ảnh không cao hơn `height` (giữ nguyên)
pub fn split(img: &Img, width: usize, height: usize) -> Option<Vec<Img>> {
    let (wi, hi) = (img.w, img.h);
    if hi <= height { return None; }
    let proc_ = find_edges_binary(img);
    let h_pad = wi / 20;
    let mut v_pad = wi / 80;
    if v_pad % 2 == 1 { v_pad += 1; }
    let mut y = 0usize;
    let mut detected = false;
    let mut y1 = 0usize;
    let mut panels: Vec<(usize, usize, usize)> = vec![];
    while y < hi {
        let tmp = proc_.crop(h_pad as i64, y as i64, wi as i64 - h_pad as i64, (y + v_pad) as i64);
        let sol = solid(&tmp);
        if !sol && !detected { detected = true; y1 = y; }
        if hi - y <= v_pad / 2 && !sol && detected {
            detected = false;
            panels.push((y1, hi, hi - y1));
        }
        if sol && detected {
            detected = false;
            let y2 = y;
            if y1 < v_pad * 2 && y2 - y1 < v_pad * 2 { continue; }
            panels.push((y1, y2, y2 - y1));
        }
        y += v_pad / 2;
    }
    let max_width = 1072usize;
    let vw = max_width.min(width).min(wi);
    let vh = if width > max_width { (height as f64 / max_width as f64 * vw as f64) as usize } else { (height as f64 / width as f64 * vw as f64) as usize };
    let mut pp: Vec<(usize, usize, usize)> = vec![];
    for p in &panels {
        if p.2 as f64 <= vh as f64 * 1.5 { pp.push(*p); }
        else if p.2 as f64 <= vh as f64 * 2.0 {
            let diff = p.2 - vh;
            pp.push((p.0, p.1 - diff, vh));
            pp.push((p.1 - vh, p.1, vh));
        } else {
            let parts = (p.2 as f64 / vh as f64).ceil() as usize;
            let diff = p.2 / parts;
            pp.push((p.0, p.0 + vh, vh));
            for x in 1..parts - 1 { let s = p.0 + x * diff; pp.push((s, s + vh, vh)); }
            pp.push((p.1 - vh, p.1, vh));
        }
    }
    let mut pages: Vec<Vec<usize>> = vec![];
    let mut cur: Vec<usize> = vec![];
    let mut left = vh as i64;
    for (n, p) in pp.iter().enumerate() {
        if left - p.2 as i64 > 0 { left -= p.2 as i64; cur.push(n); }
        else {
            if !cur.is_empty() { pages.push(cur.clone()); }
            left = vh as i64 - p.2 as i64;
            cur = vec![n];
        }
    }
    if !cur.is_empty() { pages.push(cur); }
    let rgb = img.to_rgb();
    let mut out = vec![];
    for pg in pages {
        let ph: usize = pg.iter().map(|&p| pp[p].2).sum();
        if ph > 15 {
            let mut np = Img::new(wi, ph, Mode::Rgb, 0);
            let mut ty = 0i64;
            for &p in &pg {
                let c = rgb.crop(0, pp[p].0 as i64, wi as i64, pp[p].1 as i64);
                np.paste(&c, 0, ty);
                ty += pp[p].2 as i64;
            }
            out.push(np);
        }
    }
    Some(out)
}
