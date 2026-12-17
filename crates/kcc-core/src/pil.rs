//! Tái hiện các phép toán Pillow 11.3 mà KCC dùng (L / RGB, 8-bit). Port từ libImaging C để giữ kết quả giống từng pixel.
use crate::ycbcr_tables as yt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    L,
    Rgb,
}

impl Mode {
    pub fn ch(self) -> usize {
        match self {
            Mode::L => 1,
            Mode::Rgb => 3,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Img {
    pub w: usize,
    pub h: usize,
    pub mode: Mode,
    pub data: Vec<u8>,
}

/// Python round(): làm tròn half-to-even
pub fn py_round(x: f64) -> i64 {
    let r = x.round();
    if (x - x.trunc()).abs() == 0.5 {
        // tie -> chẵn
        let t = x.trunc() as i64;
        if t % 2 == 0 {
            t
        } else {
            t + x.signum() as i64
        }
    } else {
        r as i64
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Filter {
    Bicubic,
    Lanczos,
}

impl Img {
    pub fn new(w: usize, h: usize, mode: Mode, fill: u8) -> Img {
        Img { w, h, mode, data: vec![fill; w * h * mode.ch()] }
    }

    pub fn ch(&self) -> usize {
        self.mode.ch()
    }

    #[inline]
    pub fn row(&self, y: usize) -> &[u8] {
        let n = self.w * self.ch();
        &self.data[y * n..(y + 1) * n]
    }

    /// Image.convert('L')   (RGB->L dùng L24)
    pub fn to_l(&self) -> Img {
        match self.mode {
            Mode::L => self.clone(),
            Mode::Rgb => {
                let mut out = Vec::with_capacity(self.w * self.h);
                for p in self.data.chunks_exact(3) {
                    let v = (p[0] as u32 * 19595 + p[1] as u32 * 38470 + p[2] as u32 * 7471 + 0x8000) >> 16;
                    out.push(v as u8);
                }
                Img { w: self.w, h: self.h, mode: Mode::L, data: out }
            }
        }
    }

    pub fn to_rgb(&self) -> Img {
        match self.mode {
            Mode::Rgb => self.clone(),
            Mode::L => {
                let mut out = Vec::with_capacity(self.w * self.h * 3);
                for &v in &self.data {
                    out.extend_from_slice(&[v, v, v]);
                }
                Img { w: self.w, h: self.h, mode: Mode::Rgb, data: out }
            }
        }
    }

    /// Image.crop((x0,y0,x1,y1)) – vùng ngoài ảnh được tô đen như Pillow
    pub fn crop(&self, x0: i64, y0: i64, x1: i64, y1: i64) -> Img {
        let nw = (x1 - x0).max(0) as usize;
        let nh = (y1 - y0).max(0) as usize;
        let ch = self.ch();
        let mut out = Img::new(nw, nh, self.mode, 0);
        for y in 0..nh as i64 {
            let sy = y0 + y;
            if sy < 0 || sy >= self.h as i64 {
                continue;
            }
            let sx_start = x0.max(0);
            let sx_end = x1.min(self.w as i64);
            if sx_end <= sx_start {
                continue;
            }
            let len = (sx_end - sx_start) as usize * ch;
            let src = (sy as usize * self.w + sx_start as usize) * ch;
            let dst = (y as usize * nw + (sx_start - x0) as usize) * ch;
            out.data[dst..dst + len].copy_from_slice(&self.data[src..src + len]);
        }
        out
    }

    /// Image.crop với box float: map(int, map(round, box))
    pub fn crop_f(&self, b: [f64; 4]) -> Img {
        self.crop(py_round(b[0]), py_round(b[1]), py_round(b[2]), py_round(b[3]))
    }

    pub fn paste(&mut self, src: &Img, x: i64, y: i64) {
        assert_eq!(self.mode, src.mode);
        let ch = self.ch();
        for sy in 0..src.h as i64 {
            let dy = y + sy;
            if dy < 0 || dy >= self.h as i64 {
                continue;
            }
            let x_start = x.max(0);
            let x_end = (x + src.w as i64).min(self.w as i64);
            if x_end <= x_start {
                continue;
            }
            let len = (x_end - x_start) as usize * ch;
            let s = (sy as usize * src.w + (x_start - x) as usize) * ch;
            let d = (dy as usize * self.w + x_start as usize) * ch;
            self.data[d..d + len].copy_from_slice(&src.data[s..s + len]);
        }
    }

    /// Histogram nối các band (L: 256, RGB: 768)
    pub fn histogram(&self) -> Vec<u32> {
        let ch = self.ch();
        let mut h = vec![0u32; 256 * ch];
        for p in self.data.chunks_exact(ch) {
            for (c, &v) in p.iter().enumerate() {
                h[c * 256 + v as usize] += 1;
            }
        }
        h
    }

    /// Image.point(lut) với lut 256 (áp cho mọi band) hoặc 256*ch
    pub fn point(&self, lut: &[u8]) -> Img {
        let ch = self.ch();
        let mut out = self.clone();
        if lut.len() == 256 {
            for v in out.data.iter_mut() {
                *v = lut[*v as usize];
            }
        } else {
            for (i, v) in out.data.iter_mut().enumerate() {
                let c = i % ch;
                *v = lut[c * 256 + *v as usize];
            }
        }
        out
    }

    /// Image.getbbox(): bbox các pixel khác 0 (x1,y1 loại trừ)
    pub fn getbbox(&self) -> Option<(usize, usize, usize, usize)> {
        let ch = self.ch();
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
        let mut any = false;
        for y in 0..self.h {
            let row = self.row(y);
            let mut first = None;
            let mut last = 0;
            for x in 0..self.w {
                if row[x * ch..(x + 1) * ch].iter().any(|&v| v != 0) {
                    if first.is_none() {
                        first = Some(x);
                    }
                    last = x;
                }
            }
            if let Some(f) = first {
                any = true;
                x0 = x0.min(f);
                x1 = x1.max(last + 1);
                y0 = y0.min(y);
                y1 = y + 1;
            }
        }
        if any {
            Some((x0, y0, x1, y1))
        } else {
            None
        }
    }

    pub fn invert(&self) -> Img {
        let mut o = self.clone();
        for v in o.data.iter_mut() {
            *v = 255 - *v;
        }
        o
    }

    /// (min,max) của ảnh L
    pub fn extrema_l(&self) -> (u8, u8) {
        let l = self.to_l();
        let mn = *l.data.iter().min().unwrap_or(&0);
        let mx = *l.data.iter().max().unwrap_or(&0);
        (mn, mx)
    }

    /// Transpose ROTATE_90 (ngược chiều kim đồng hồ)
    pub fn rotate90(&self) -> Img {
        let ch = self.ch();
        let (nw, nh) = (self.h, self.w);
        let mut out = Img::new(nw, nh, self.mode, 0);
        for j in 0..nh {
            for i in 0..nw {
                let sx = self.w - 1 - j;
                let sy = i;
                let s = (sy * self.w + sx) * ch;
                let d = (j * nw + i) * ch;
                out.data[d..d + ch].copy_from_slice(&self.data[s..s + ch]);
            }
        }
        out
    }

    /// Transpose ROTATE_270 (thuận chiều kim đồng hồ, tức rotate(-90))
    pub fn rotate270(&self) -> Img {
        let ch = self.ch();
        let (nw, nh) = (self.h, self.w);
        let mut out = Img::new(nw, nh, self.mode, 0);
        for j in 0..nh {
            for i in 0..nw {
                let sx = j;
                let sy = self.h - 1 - i;
                let s = (sy * self.w + sx) * ch;
                let d = (j * nw + i) * ch;
                out.data[d..d + ch].copy_from_slice(&self.data[s..s + ch]);
            }
        }
        out
    }

    /// Transpose.TRANSPOSE (chéo chính) – dùng cho box blur dọc
    pub fn transpose(&self) -> Img {
        let ch = self.ch();
        let mut out = Img::new(self.h, self.w, self.mode, 0);
        for y in 0..self.h {
            for x in 0..self.w {
                let s = (y * self.w + x) * ch;
                let d = (x * self.h + y) * ch;
                out.data[d..d + ch].copy_from_slice(&self.data[s..s + ch]);
            }
        }
        out
    }

    // ---------------------------------------------------------------- resize
    /// Image.resize((w,h), filter, box) – port ImagingResampleInner của Pillow 13.0 (có chọn thứ tự pass)
    pub fn resize(&self, ow: usize, oh: usize, filter: Filter, bx: Option<[f32; 4]>) -> Img {
        let bx = bx.unwrap_or([0.0, 0.0, self.w as f32, self.h as f32]);
        let need_h = ow != self.w || bx[0] != 0.0 || bx[2] != ow as f32;
        let need_v = oh != self.h || bx[1] != 0.0 || bx[3] != oh as f32;
        let (ksize_h, mut bounds_h, kk_h) = precompute_coeffs(self.w, bx[0], bx[2], ow, filter);
        let (ksize_v, mut bounds_v, kk_v) = precompute_coeffs(self.h, bx[1], bx[3], oh, filter);
        let dh = self.h as i64 - oh as i64;
        let dw = self.w as i64 - ow as i64;
        let horizontal_first = !(dh > 0 && dh > dw * 2);
        let ch = self.ch();
        let kk_h = normalize(&kk_h);
        let kk_v = normalize(&kk_v);
        // pass dọc: đọc cột [col0, col0+cols) của src, ghi ảnh (cols x oh)
        let vpass = |src: &Img, col0: usize, cols: usize, bounds_v: &[i32]| -> Img {
            let mut t = Img::new(cols, oh, self.mode, 0);
            for yy in 0..oh {
                let k = &kk_v[yy * ksize_v..];
                let ymin = bounds_v[yy * 2] as usize;
                let ymax = bounds_v[yy * 2 + 1] as usize;
                for xx in 0..cols {
                    for c in 0..ch {
                        let mut ss: i32 = 1 << (PRECISION_BITS - 1);
                        for y in 0..ymax {
                            ss = ss.wrapping_add((src.data[((y + ymin) * src.w + xx + col0) * ch + c] as i32).wrapping_mul(k[y]));
                        }
                        t.data[(yy * cols + xx) * ch + c] = clip8(ss);
                    }
                }
            }
            t
        };
        // pass ngang: đọc hàng [row0, row0+rows) của src, ghi ảnh (ow x rows)
        let hpass = |src: &Img, row0: usize, rows: usize, bounds_h: &[i32]| -> Img {
            let mut out = Img::new(ow, rows, self.mode, 0);
            for yy in 0..rows {
                let srow = src.row(yy + row0);
                for xx in 0..ow {
                    let xmin = bounds_h[xx * 2] as usize;
                    let xmax = bounds_h[xx * 2 + 1] as usize;
                    let k = &kk_h[xx * ksize_h..];
                    for c in 0..ch {
                        let mut ss: i32 = 1 << (PRECISION_BITS - 1);
                        for x in 0..xmax {
                            ss = ss.wrapping_add((srow[(x + xmin) * ch + c] as i32).wrapping_mul(k[x]));
                        }
                        out.data[(yy * ow + xx) * ch + c] = clip8(ss);
                    }
                }
            }
            out
        };
        if horizontal_first {
            let ybox_first = bounds_v[0] as usize;
            let ybox_last = (bounds_v[oh * 2 - 2] + bounds_v[oh * 2 - 1]) as usize;
            let mut cur: Option<Img> = None;
            if need_h {
                for i in 0..oh {
                    bounds_v[i * 2] -= ybox_first as i32;
                }
                cur = Some(hpass(self, ybox_first, ybox_last - ybox_first, &bounds_h));
            }
            if need_v {
                let src: &Img = cur.as_ref().unwrap_or(self);
                return vpass(src, 0, src.w, &bounds_v);
            }
            cur.unwrap_or_else(|| self.clone())
        } else {
            let xbox_first = bounds_h[0] as usize;
            let xbox_last = (bounds_h[ow * 2 - 2] + bounds_h[ow * 2 - 1]) as usize;
            let mut cur: Option<Img> = None;
            if need_v {
                for i in 0..ow {
                    bounds_h[i * 2] -= xbox_first as i32;
                }
                cur = Some(vpass(self, xbox_first, xbox_last - xbox_first, &bounds_v));
            }
            if need_h {
                let src: &Img = cur.as_ref().unwrap_or(self);
                return hpass(src, 0, src.h, &bounds_h);
            }
            cur.unwrap_or_else(|| self.clone())
        }
    }

    // ---------------------------------------------------------------- box blur
    /// ImageFilter.BoxBlur(radius) với n=1 passes (x và y cùng radius)
    pub fn box_blur(&self, radius: f32) -> Img {
        let mut out = self.clone();
        if radius != 0.0 {
            out = horizontal_box_blur(&out, radius);
            let t = out.transpose();
            let t = horizontal_box_blur(&t, radius);
            out = t.transpose();
        }
        out
    }

    // ---------------------------------------------------------------- khác
    /// ImageOps.autocontrast(image, cutoff, preserve_tone=False) cho L / RGB (histogram theo từng band)
    pub fn autocontrast(&self, cutoff: f64) -> Img {
        let hist = self.histogram();
        self.autocontrast_with_hist(&hist, cutoff)
    }

    /// preserve_tone=True: histogram lấy từ bản L, LUT áp cho mọi band
    pub fn autocontrast_preserve_tone(&self, cutoff: f64) -> Img {
        let hist = self.to_l().histogram();
        let lut = autocontrast_lut(&hist[..256], cutoff);
        self.point(&lut)
    }

    fn autocontrast_with_hist(&self, hist: &[u32], cutoff: f64) -> Img {
        let mut lut = Vec::new();
        for layer in 0..self.ch() {
            lut.extend(autocontrast_lut(&hist[layer * 256..(layer + 1) * 256], cutoff));
        }
        if self.ch() == 1 {
            self.point(&lut)
        } else {
            self.point(&lut)
        }
    }

    /// Image.convert('YCbCr') -> (Y, Cb, Cr) planes (đã bỏ Y nếu không cần)
    pub fn ycbcr_planes(&self) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        let rgb = self.to_rgb();
        let n = rgb.w * rgb.h;
        let (mut y, mut cb, mut cr) = (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
        for p in rgb.data.chunks_exact(3) {
            let (r, g, b) = (p[0] as usize, p[1] as usize, p[2] as usize);
            y.push(((yt::Y_R[r] as i32 + yt::Y_G[g] as i32 + yt::Y_B[b] as i32) >> 6) as u8);
            cb.push((((yt::CB_R[r] as i32 + yt::CB_G[g] as i32 + yt::CB_B[b] as i32) >> 6) + 128) as u8);
            cr.push((((yt::CR_R[r] as i32 + yt::CR_G[g] as i32 + yt::CR_B[b] as i32) >> 6) + 128) as u8);
        }
        (y, cb, cr)
    }

    /// YCbCr -> RGB (Image.merge('YCbCr').convert('RGB'))
    pub fn from_ycbcr(w: usize, h: usize, y: &[u8], cb: &[u8], cr: &[u8]) -> Img {
        let mut data = Vec::with_capacity(w * h * 3);
        for i in 0..w * h {
            let (yy, cbv, crv) = (y[i] as i32, cb[i] as usize, cr[i] as usize);
            let r = yy + ((yt::R_CR[crv] as i32) >> 6);
            let g = yy + ((yt::G_CB[cbv] as i32 + yt::G_CR[crv] as i32) >> 6);
            let b = yy + ((yt::B_CB[cbv] as i32) >> 6);
            data.push(r.clamp(0, 255) as u8);
            data.push(g.clamp(0, 255) as u8);
            data.push(b.clamp(0, 255) as u8);
        }
        Img { w, h, mode: Mode::Rgb, data }
    }
}

pub fn autocontrast_lut(h_in: &[u32], cutoff: f64) -> Vec<u8> {
    let mut h: Vec<i64> = h_in.iter().map(|&v| v as i64).collect();
    if cutoff != 0.0 {
        let n: i64 = h.iter().sum();
        // int(n * cutoff // 100)  (cutoff float => float floor division)
        let mut cut = ((n as f64 * cutoff) / 100.0).floor() as i64;
        for lo in 0..256 {
            if cut > h[lo] {
                cut -= h[lo];
                h[lo] = 0;
            } else {
                h[lo] -= cut;
                cut = 0;
            }
            if cut <= 0 {
                break;
            }
        }
        let mut cut = ((n as f64 * cutoff) / 100.0).floor() as i64;
        for hi in (0..256).rev() {
            if cut > h[hi] {
                cut -= h[hi];
                h[hi] = 0;
            } else {
                h[hi] -= cut;
                cut = 0;
            }
            if cut <= 0 {
                break;
            }
        }
    }
    let mut lo = 0usize;
    while lo < 256 && h[lo] == 0 {
        lo += 1;
    }
    // Python: for lo in range(256): if h[lo]: break  -> nếu không có thì lo = 255
    if lo == 256 {
        lo = 255;
    }
    let mut hi = 255i32;
    while hi >= 0 && h[hi as usize] == 0 {
        hi -= 1;
    }
    if hi < 0 {
        hi = 0;
    }
    let hi = hi as usize;
    if hi <= lo {
        (0..=255u8).collect()
    } else {
        let scale = 255.0 / (hi - lo) as f64;
        let offset = -(lo as f64) * scale;
        (0..256)
            .map(|ix| {
                let v = (ix as f64 * scale + offset) as i64; // int() truncates toward zero
                v.clamp(0, 255) as u8
            })
            .collect()
    }
}

fn horizontal_box_blur(img: &Img, float_radius: f32) -> Img {
    let ch = img.ch();
    let radius = float_radius as i64;
    let ww = ((1u32 << 24) as f32 / (float_radius * 2.0 + 1.0)) as u32;
    let fw = (((1u64 << 24) as i64 - (radius * 2 + 1) * ww as i64) / 2) as u32;
    let xs = img.w as i64;
    let edge_a = (radius + 1).min(xs);
    let edge_b = (xs - radius - 1).max(0);
    let lastx = xs - 1;
    let mut out = img.clone();
    for y in 0..img.h {
        for c in 0..ch {
            let line: Vec<u32> = (0..img.w).map(|x| img.data[(y * img.w + x) * ch + c] as u32).collect();
            let li = |i: i64| line[i as usize];
            let mut acc: u32 = li(0).wrapping_mul((radius + 1) as u32);
            let mut x = 0i64;
            while x < edge_a - 1 {
                acc = acc.wrapping_add(li(x));
                x += 1;
            }
            acc = acc.wrapping_add(li(lastx).wrapping_mul((radius - edge_a + 1) as u32));
            let mut save = |x: i64, bulk: u32| {
                out.data[(y * img.w + x as usize) * ch + c] = (bulk.wrapping_add(1 << 23) >> 24) as u8;
            };
            let mut step = |acc: &mut u32, sub: i64, add: i64, left: i64, right: i64| -> u32 {
                *acc = acc.wrapping_add(li(add)).wrapping_sub(li(sub));
                (*acc).wrapping_mul(ww).wrapping_add((li(left).wrapping_add(li(right))).wrapping_mul(fw))
            };
            if edge_a <= edge_b {
                for x in 0..edge_a {
                    let b = step(&mut acc, 0, x + radius, 0, x + radius + 1);
                    save(x, b);
                }
                for x in edge_a..edge_b {
                    let b = step(&mut acc, x - radius - 1, x + radius, x - radius - 1, x + radius + 1);
                    save(x, b);
                }
                for x in edge_b..=lastx {
                    let b = step(&mut acc, x - radius - 1, lastx, x - radius - 1, lastx);
                    save(x, b);
                }
            } else {
                for x in 0..edge_b {
                    let b = step(&mut acc, 0, x + radius, 0, x + radius + 1);
                    save(x, b);
                }
                for x in edge_b..edge_a {
                    let b = step(&mut acc, 0, lastx, 0, lastx);
                    save(x, b);
                }
                for x in edge_a..=lastx {
                    let b = step(&mut acc, x - radius - 1, lastx, x - radius - 1, lastx);
                    save(x, b);
                }
            }
        }
    }
    out
}

const PRECISION_BITS: i32 = 32 - 8 - 2;

#[inline]
fn clip8(v: i32) -> u8 {
    (v >> PRECISION_BITS).clamp(0, 255) as u8
}

fn filter_fn(f: Filter, x: f64) -> f64 {
    match f {
        Filter::Bicubic => {
            let a = -0.5;
            let x = x.abs();
            if x < 1.0 {
                ((a + 2.0) * x - (a + 3.0)) * x * x + 1.0
            } else if x < 2.0 {
                (((x - 5.0) * x + 8.0) * x - 4.0) * a
            } else {
                0.0
            }
        }
        Filter::Lanczos => {
            fn sinc(x: f64) -> f64 {
                if x == 0.0 {
                    1.0
                } else {
                    let x = x * std::f64::consts::PI;
                    x.sin() / x
                }
            }
            if (-3.0..3.0).contains(&x) {
                sinc(x) * sinc(x / 3.0)
            } else {
                0.0
            }
        }
    }
}

fn filter_support(f: Filter) -> f64 {
    match f {
        Filter::Bicubic => 2.0,
        Filter::Lanczos => 3.0,
    }
}

fn precompute_coeffs(in_size: usize, in0: f32, in1: f32, out_size: usize, f: Filter) -> (usize, Vec<i32>, Vec<f64>) {
    let scale = (in1 - in0) as f64 / out_size as f64;
    let filterscale = if scale < 1.0 { 1.0 } else { scale };
    let support = filter_support(f) * filterscale;
    let ksize = support.ceil() as usize * 2 + 1;
    let mut kk = vec![0.0f64; out_size * ksize];
    let mut bounds = vec![0i32; out_size * 2];
    for xx in 0..out_size {
        let center = in0 as f64 + (xx as f64 + 0.5) * scale;
        let ss = 1.0 / filterscale;
        let mut xmin = (center - support + 0.5) as i32;
        if xmin < 0 {
            xmin = 0;
        }
        let mut xmax = (center + support + 0.5) as i32;
        if xmax > in_size as i32 {
            xmax = in_size as i32;
        }
        xmax -= xmin;
        let k = &mut kk[xx * ksize..(xx + 1) * ksize];
        let mut ww = 0.0;
        for x in 0..xmax as usize {
            let w = filter_fn(f, (x as f64 + xmin as f64 - center + 0.5) * ss);
            k[x] = w;
            ww += w;
        }
        for x in 0..xmax as usize {
            if ww != 0.0 {
                k[x] /= ww;
            }
        }
        bounds[xx * 2] = xmin;
        bounds[xx * 2 + 1] = xmax;
    }
    (ksize, bounds, kk)
}

fn normalize(kk: &[f64]) -> Vec<i32> {
    kk.iter()
        .map(|&v| {
            if v < 0.0 {
                (-0.5 + v * (1 << PRECISION_BITS) as f64) as i32
            } else {
                (0.5 + v * (1 << PRECISION_BITS) as f64) as i32
            }
        })
        .collect()
}

// ------------------------------------------------------------------ ImageOps
/// ImageOps.contain
pub fn contain_size(w: usize, h: usize, size: (usize, usize)) -> (usize, usize) {
    let mut size = size;
    let im_ratio = w as f64 / h as f64;
    let dest_ratio = size.0 as f64 / size.1 as f64;
    if im_ratio != dest_ratio {
        if im_ratio > dest_ratio {
            let new_h = py_round(h as f64 / w as f64 * size.0 as f64) as usize;
            if new_h != size.1 {
                size = (size.0, new_h);
            }
        } else {
            let new_w = py_round(w as f64 / h as f64 * size.1 as f64) as usize;
            if new_w != size.0 {
                size = (new_w, size.1);
            }
        }
    }
    size
}

pub fn contain(img: &Img, size: (usize, usize), f: Filter) -> Img {
    let s = contain_size(img.w, img.h, size);
    if s.0 == 0 || s.1 == 0 {
        return Img::new(s.0, s.1, img.mode, 0);
    }
    img.resize(s.0, s.1, f, None)
}

/// ImageOps.fit(img, size, method, centering=(0.5,0.5))
pub fn fit(img: &Img, size: (usize, usize), f: Filter) -> Img {
    if size.0 == 0 || size.1 == 0 {
        return Img::new(size.0, size.1, img.mode, 0);
    }
    let live = (img.w as f64, img.h as f64);
    let live_ratio = live.0 / live.1;
    let out_ratio = size.0 as f64 / size.1 as f64;
    let (cw, ch);
    if live_ratio == out_ratio {
        cw = live.0;
        ch = live.1;
    } else if live_ratio >= out_ratio {
        cw = out_ratio * live.1;
        ch = live.1;
    } else {
        cw = live.0;
        ch = live.0 / out_ratio;
    }
    let cl = (live.0 - cw) * 0.5;
    let ct = (live.1 - ch) * 0.5;
    let b = [cl as f32, ct as f32, (cl + cw) as f32, (ct + ch) as f32];
    img.resize(size.0, size.1, f, Some(b))
}

/// ImageOps.pad(img, size, method, color=fill)  fill: 0=đen, 255=trắng
pub fn pad(img: &Img, size: (usize, usize), f: Filter, fill: u8) -> Img {
    let resized = contain(img, size, f);
    if (resized.w, resized.h) == size {
        return resized;
    }
    let mut out = Img::new(size.0, size.1, img.mode, fill);
    if resized.w != size.0 {
        let x = py_round((size.0 - resized.w) as f64 * 0.5);
        out.paste(&resized, x, 0);
    } else {
        let y = py_round((size.1 - resized.h) as f64 * 0.5);
        out.paste(&resized, 0, y);
    }
    out
}

/// Image.thumbnail(size, LANCZOS) – không dùng reducing_gap (box/draft = None) khi factor<=1
pub fn thumbnail(img: &Img, size: (usize, usize), f: Filter) -> Img {
    let (x, y) = size;
    if x >= img.w && y >= img.h {
        return img.clone();
    }
    let aspect = img.w as f64 / img.h as f64;
    let (mut nx, mut ny) = (x, y);
    let round_aspect = |number: f64, key: &dyn Fn(i64) -> f64| -> usize {
        let fl = number.floor() as i64;
        let ce = number.ceil() as i64;
        // min(floor, ceil, key=key) – tie => floor (đầu tiên)
        let best = if key(ce) < key(fl) { ce } else { fl };
        best.max(1) as usize
    };
    if x as f64 / y as f64 >= aspect {
        nx = round_aspect(y as f64 * aspect, &|n| (aspect - n as f64 / y as f64).abs());
    } else {
        ny = round_aspect(x as f64 / aspect, &|n| if n == 0 { 0.0 } else { (aspect - x as f64 / n as f64).abs() });
    }
    if (nx, ny) == (img.w, img.h) {
        return img.clone();
    }
    img.resize(nx, ny, f, None)
}

/// Image.quantize(palette=gray palette) trên ảnh RGB (R=G=B) với Floyd-Steinberg: port đúng topalette() của Pillow,
/// gồm cả quirk cuối hàng (e[0]=b0,e[1]=b1,e[2]=b2). Trả về chỉ số palette.
pub fn quantize_gray(img: &Img, pal: &[u8]) -> Vec<u8> {
    let l = img.to_l();
    let (w, h) = (l.w, l.h);
    // cache: gần nhất theo giá trị (v & ~3) trên 3 kênh, hoà -> chỉ số nhỏ nhất
    let nearest = |r: i32, g: i32, b: i32| -> usize {
        let (r, g, b) = (r & !3, g & !3, b & !3);
        let mut best = 0usize;
        let mut bd = i64::MAX;
        for (i, &p) in pal.iter().enumerate() {
            let p = p as i64;
            let d = (r as i64 - p).pow(2) + (g as i64 - p).pow(2) + (b as i64 - p).pow(2);
            if d < bd { bd = d; best = i; }
        }
        best
    };
    let mut out = vec![0u8; w * h];
    let mut e = vec![[0i32; 3]; w + 1];
    for y in 0..h {
        let (mut r, mut r0, mut r1) = (0i32, 0i32, 0i32);
        let (mut g, mut g0, mut g1) = (0i32, 0i32, 0i32);
        let (mut b, mut b0, mut b1, mut b2) = (0i32, 0i32, 0i32, 0i32);
        for x in 0..w {
            let v = l.data[y * w + x] as i32;
            r = (v + (r + e[x + 1][0]) / 16).clamp(0, 255);
            g = (v + (g + e[x + 1][1]) / 16).clamp(0, 255);
            b = (v + (b + e[x + 1][2]) / 16).clamp(0, 255);
            let idx = nearest(r, g, b);
            out[y * w + x] = idx as u8;
            let pv = pal[idx] as i32;
            r -= pv; g -= pv; b -= pv;
            let r2 = r; let d2 = r + r;
            r += d2; e[x][0] = r + r0; r += d2; r0 = r + r1; r1 = r2; r += d2;
            let g2 = g; let d2 = g + g;
            g += d2; e[x][1] = g + g0; g += d2; g0 = g + g1; g1 = g2; g += d2;
            b2 = b; let d2 = b + b;
            b += d2; e[x][2] = b + b0; b += d2; b0 = b + b1; b1 = b2; b += d2;
        }
        e[w] = [b0, b1, b2];
    }
    out
}
