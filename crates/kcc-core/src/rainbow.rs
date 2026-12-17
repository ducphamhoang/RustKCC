//! rainbow_artifacts_eraser.py (numpy rfft2 float32 → rustfft f32)
use crate::pil::{Img, Mode};
use rustfft::{num_complex::Complex, FftPlanner};

type C = Complex<f32>;

/// numpy.fft.rfft2 trên mảng f32 (h x w) → (h x (w/2+1)) hàng-chính
fn rfft2(data: &[f32], h: usize, w: usize) -> Vec<C> {
    let wc = w / 2 + 1;
    let mut planner = FftPlanner::<f32>::new();
    let fw = planner.plan_fft_forward(w);
    let fh = planner.plan_fft_forward(h);
    let mut out = vec![C::new(0.0, 0.0); h * wc];
    let mut row = vec![C::new(0.0, 0.0); w];
    for y in 0..h {
        for x in 0..w { row[x] = C::new(data[y * w + x], 0.0); }
        fw.process(&mut row);
        out[y * wc..(y + 1) * wc].copy_from_slice(&row[..wc]);
    }
    let mut col = vec![C::new(0.0, 0.0); h];
    for x in 0..wc {
        for y in 0..h { col[y] = out[y * wc + x]; }
        fh.process(&mut col);
        for y in 0..h { out[y * wc + x] = col[y]; }
    }
    out
}

/// numpy.fft.irfft2(spec, s=(h,w))
fn irfft2(spec: &mut [C], h: usize, w: usize) -> Vec<f32> {
    let wc = w / 2 + 1;
    let mut planner = FftPlanner::<f32>::new();
    let ih = planner.plan_fft_inverse(h);
    let iw = planner.plan_fft_inverse(w);
    let mut col = vec![C::new(0.0, 0.0); h];
    for x in 0..wc {
        for y in 0..h { col[y] = spec[y * wc + x]; }
        ih.process(&mut col);
        for y in 0..h { spec[y * wc + x] = col[y]; }
    }
    let scale = 1.0f32 / (h * w) as f32;
    let mut out = vec![0f32; h * w];
    let mut full = vec![C::new(0.0, 0.0); w];
    for y in 0..h {
        for x in 0..wc { full[x] = spec[y * wc + x]; }
        full[0].im = 0.0;
        if w % 2 == 0 { full[w / 2].im = 0.0; }
        for j in 1..w.div_ceil(2) { full[w - j] = full[j].conj(); }
        iw.process(&mut full);
        for x in 0..w { out[y * w + x] = full[x].re * scale; }
    }
    out
}

fn attenuate(spec: &mut [C], h: usize, wc: usize) {
    let n = ((wc - 1) * 2) as f64; // KCC dùng (width_rfft-1)*2 (lẻ → w-1)
    let thr_sq = 0.30f64 * 0.30f64;
    let ranges = [(125.0, 145.0), (305.0, 325.0), (215.0, 235.0), (35.0, 55.0)];
    let k = 0.10f32;
    for y in 0..h {
        let fy = if y < (h + 1) / 2 { y as f64 / h as f64 } else { (y as f64 - h as f64) / h as f64 };
        for x in 0..wc {
            let fx = x as f64 / n;
            if fx * fx + fy * fy < thr_sq { continue; }
            let ang = (fy.atan2(fx).to_degrees()).rem_euclid(360.0);
            if ranges.iter().any(|&(a, b)| ang >= a && ang <= b) {
                let c = &mut spec[y * wc + x];
                c.re *= k; c.im *= k;
            }
        }
    }
}

fn clean_plane(d: &[f32], h: usize, w: usize) -> Vec<f32> {
    let mut s = rfft2(d, h, w);
    attenuate(&mut s, h, w / 2 + 1);
    irfft2(&mut s, h, w)
}

pub fn erase(img: &Img, is_color: bool) -> Img {
    let (w, h) = (img.w, img.h);
    if is_color && img.mode == Mode::Rgb {
        let n = w * h;
        let mut yv = vec![0f64; n]; let mut u = vec![0f64; n]; let mut v = vec![0f64; n];
        for i in 0..n {
            let (r, g, b) = (img.data[i * 3] as f64, img.data[i * 3 + 1] as f64, img.data[i * 3 + 2] as f64);
            yv[i] = r * 0.299 + g * 0.587 + b * 0.114;
            u[i] = r * -0.14713 + g * -0.28886 + b * 0.436;
            v[i] = r * 0.615 + g * -0.51499 + b * -0.10001;
        }
        let lum: Vec<f32> = yv.iter().map(|&x| x as f32).collect();
        let cl = clean_plane(&lum, h, w);
        let mut out = Vec::with_capacity(n * 3);
        for i in 0..n {
            let y = (cl[i] as f64).clamp(0.0, 255.0);
            let r = y + 1.13983 * v[i];
            let g = y - 0.39465 * u[i] - 0.58060 * v[i];
            let b = y + 2.03211 * u[i];
            out.push(r.clamp(0.0, 255.0) as u8); out.push(g.clamp(0.0, 255.0) as u8); out.push(b.clamp(0.0, 255.0) as u8);
        }
        Img { w, h, mode: Mode::Rgb, data: out }
    } else {
        let l = img.to_l();
        let d: Vec<f32> = l.data.iter().map(|&p| p as f32).collect();
        let c = clean_plane(&d, h, w);
        Img { w, h, mode: Mode::L, data: c.iter().map(|&x| x.clamp(0.0, 255.0) as u8).collect() }
    }
}
