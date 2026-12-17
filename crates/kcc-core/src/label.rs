//! Nhãn "n/N" trên cover mỗi tập (Cover.save_to_folder của KCC):
//! draw.text(xy=(w/2, h*.85), anchor='ms', font_size=h//7, fill=255, stroke_fill=0, stroke_width=25)
//! Phông mặc định của Pillow (Aileron Regular). FreeType của Pillow và ab_glyph rasterize hơi khác nhau
//! nên đây là bản gần đúng (chỉ là trang trí trên cover; không nằm trong các trang đọc).
use crate::pil::{Img, Mode};
use ab_glyph::{Font, FontRef, PxScale, ScaleFont};

static TTF: &[u8] = include_bytes!("../assets/Aileron-Regular.ttf");

pub fn draw_tome_label(img: &mut Img, tomeid: usize, len_tomes: usize) {
    let Ok(font) = FontRef::try_from_slice(TTF) else { return };
    let (w, h) = (img.w, img.h);
    let size = (h / 7) as f32;
    let scale = PxScale::from(size * font.height_unscaled() / font.units_per_em().unwrap_or(1000.0));
    let sf = font.as_scaled(scale);
    let text = format!("{tomeid}/{len_tomes}");
    let width: f32 = text.chars().map(|c| sf.h_advance(font.glyph_id(c))).sum();
    let (mut x, base) = (w as f32 / 2.0 - width / 2.0, h as f32 * 0.85);
    // mặt nạ độ phủ của chữ
    let mut cov = vec![0f32; w * h];
    for c in text.chars() {
        let g = font.glyph_id(c).with_scale_and_position(scale, ab_glyph::point(x, base));
        x += sf.h_advance(g.id);
        if let Some(og) = font.outline_glyph(g) {
            let b = og.px_bounds();
            og.draw(|gx, gy, v| {
                let (px, py) = (b.min.x as i64 + gx as i64, b.min.y as i64 + gy as i64);
                if px >= 0 && py >= 0 && (px as usize) < w && (py as usize) < h {
                    let i = py as usize * w + px as usize;
                    cov[i] = cov[i].max(v);
                }
            });
        }
    }
    // viền: giãn nở đĩa bán kính 25
    let r = 25i64;
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
    for y in 0..h { for x in 0..w { if cov[y * w + x] > 0.0 { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); } } }
    if x1 < x0 { return; }
    let mut offs: Vec<(i64, i64)> = vec![];
    for dy in -r..=r { for dx in -r..=r { if dx * dx + dy * dy <= r * r { offs.push((dx, dy)); } } }
    let (bx0, by0) = (x0.saturating_sub(r as usize), y0.saturating_sub(r as usize));
    let (bx1, by1) = ((x1 + r as usize).min(w - 1), (y1 + r as usize).min(h - 1));
    let nc = if matches!(img.mode, Mode::L) { 1 } else { 3 };
    for y in by0..=by1 {
        for x in bx0..=bx1 {
            let mut m = 0f32;
            for &(dx, dy) in &offs {
                let (sx, sy) = (x as i64 + dx, y as i64 + dy);
                if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h { m = m.max(cov[sy as usize * w + sx as usize]); if m >= 1.0 { break; } }
            }
            let f = cov[y * w + x];
            let i = (y * w + x) * nc;
            for k in 0..nc {
                let mut v = img.data[i + k] as f32;
                v = v * (1.0 - m);                       // viền đen (0)
                let fillc = if nc == 1 || k == 0 { 255.0 } else { 0.0 }; // fill=255: L → trắng, RGB → (255,0,0)
                v = v * (1.0 - f) + fillc * f;
                img.data[i + k] = v.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}
