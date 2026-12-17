//! Decode/encode ảnh. JPEG/WebP dùng thư viện C (libjpeg-turbo/libwebp) để giống Pillow.
use crate::pil::{Img, Mode};
use anyhow::{anyhow, Result};
use std::path::Path;

/// Ảnh sau khi tải + mode gốc theo Pillow ("L","1","P","RGB","RGBA","LA","I;16", ...)
pub struct Loaded {
    pub img: Img,
    pub orig_mode: &'static str,
}

pub fn load(path: &Path) -> Result<Loaded> {
    let data = std::fs::read(path)?;
    load_bytes(&data, path.extension().and_then(|e| e.to_str()).unwrap_or(""))
}

pub fn load_bytes(data: &[u8], ext: &str) -> Result<Loaded> {
    // Pillow đoán theo nội dung, không theo đuôi
    if data.starts_with(&[0xFF, 0xD8]) {
        return load_jpeg(data);
    }
    if data.starts_with(&[0x89, b'P', b'N', b'G']) {
        return load_png(data);
    }
    if data.starts_with(b"GIF8") {
        return load_gif(data);
    }
    if data.len() > 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return load_webp(data);
    }
    let _ = ext;
    load_other(data)
}

fn load_jpeg(data: &[u8]) -> Result<Loaded> {
    let d = mozjpeg::Decompress::new_mem(data).map_err(|e| anyhow!("jpeg: {e}"))?;
    let (w, h) = (d.width(), d.height());
    let gray = d.color_space() == mozjpeg::ColorSpace::JCS_GRAYSCALE;
    if gray {
        let mut s = d.grayscale().map_err(|e| anyhow!("jpeg: {e}"))?;
        let px = s.read_scanlines_flat().map_err(|e| anyhow!("jpeg: {e}"))?;
        Ok(Loaded { img: Img { w, h, mode: Mode::L, data: px }, orig_mode: "L" })
    } else {
        let mut s = d.rgb().map_err(|e| anyhow!("jpeg: {e}"))?;
        let px = s.read_scanlines_flat().map_err(|e| anyhow!("jpeg: {e}"))?;
        Ok(Loaded { img: Img { w, h, mode: Mode::Rgb, data: px }, orig_mode: "RGB" })
    }
}

fn load_png(data: &[u8]) -> Result<Loaded> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(data));
    dec.set_transformations(png::Transformations::IDENTITY);
    let mut r = dec.read_info()?;
    let mut buf = vec![0u8; r.output_buffer_size().ok_or_else(|| anyhow!("png size"))?];
    let info = r.next_frame(&mut buf)?;
    let (w, h) = (info.width as usize, info.height as usize);
    let bytes = &buf[..info.buffer_size()];
    let depth = info.bit_depth as u8;
    // đọc 1 sample/pixel theo bit depth
    let unpack = |row: &[u8], n: usize| -> Vec<u16> {
        match depth {
            1 | 2 | 4 => {
                let mut v = Vec::with_capacity(n);
                let per = 8 / depth as usize;
                for i in 0..n {
                    let b = row[i / per];
                    let shift = 8 - depth as usize * (i % per + 1);
                    v.push(((b >> shift) & ((1 << depth) - 1)) as u16);
                }
                v
            }
            8 => row[..n].iter().map(|&x| x as u16).collect(),
            _ => (0..n).map(|i| u16::from_be_bytes([row[i * 2], row[i * 2 + 1]])).collect(),
        }
    };
    let ct = info.color_type;
    let chn = match ct {
        png::ColorType::Grayscale | png::ColorType::Indexed => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
    };
    let row_bytes = info.line_size;
    let to8 = |v: u16| -> u8 { if depth == 16 { (v / 256) as u8 } else { v as u8 } };
    let scale = |v: u16| -> u8 {
        match depth {
            1 => if v != 0 { 255 } else { 0 },
            2 => (v * 85) as u8,
            4 => (v * 17) as u8,
            _ => to8(v),
        }
    };
    let palette = r.info().palette.as_ref().map(|p| p.to_vec());
    let (mut out, mode, orig): (Vec<u8>, Mode, &'static str);
    match ct {
        png::ColorType::Indexed => {
            let pal = palette.ok_or_else(|| anyhow!("png: no palette"))?;
            let mut o = Vec::with_capacity(w * h * 3);
            for y in 0..h {
                let row = unpack(&bytes[y * row_bytes..(y + 1) * row_bytes], w);
                for i in row {
                    let i = i as usize * 3;
                    o.extend_from_slice(&pal[i..i + 3]);
                }
            }
            out = o;
            mode = Mode::Rgb;
            orig = "P";
        }
        _ => {
            let mut o = Vec::with_capacity(w * h * chn);
            for y in 0..h {
                let row = unpack(&bytes[y * row_bytes..(y + 1) * row_bytes], w * chn);
                o.extend(row.into_iter().map(scale));
            }
            out = o;
            match (ct, depth) {
                (png::ColorType::Grayscale, 1) => { mode = Mode::L; orig = "1"; }
                (png::ColorType::Grayscale, 16) => { mode = Mode::L; orig = "I;16"; }
                (png::ColorType::Grayscale, _) => { mode = Mode::L; orig = "L"; }
                (png::ColorType::GrayscaleAlpha, _) => {
                    out = out.chunks_exact(2).map(|p| p[0]).collect();
                    mode = Mode::L; orig = "LA";
                }
                (png::ColorType::Rgb, _) => { mode = Mode::Rgb; orig = "RGB"; }
                (png::ColorType::Rgba, _) => {
                    out = out.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
                    mode = Mode::Rgb; orig = "RGBA";
                }
                _ => unreachable!(),
            }
        }
    }
    Ok(Loaded { img: Img { w, h, mode, data: out }, orig_mode: orig })
}

fn load_gif(data: &[u8]) -> Result<Loaded> {
    let mut opts = gif::DecodeOptions::new();
    opts.set_color_output(gif::ColorOutput::Indexed);
    let mut dec = opts.read_info(std::io::Cursor::new(data))?;
    let (sw, sh) = (dec.width() as usize, dec.height() as usize);
    let gpal = dec.global_palette().map(|p| p.to_vec());
    let frame = dec.read_next_frame()?.ok_or_else(|| anyhow!("gif: no frame"))?.clone();
    let pal = frame.palette.clone().or(gpal).ok_or_else(|| anyhow!("gif: no palette"))?;
    let bg = dec.bg_color().unwrap_or(0);
    // canvas = index nền; chép frame vào vị trí của nó
    let mut idx = vec![bg as u8; sw * sh];
    for y in 0..frame.height as usize {
        for x in 0..frame.width as usize {
            let (dx, dy) = (frame.left as usize + x, frame.top as usize + y);
            if dx < sw && dy < sh {
                idx[dy * sw + dx] = frame.buffer[y * frame.width as usize + x];
            }
        }
    }
    let mut o = Vec::with_capacity(sw * sh * 3);
    for i in idx {
        let i = i as usize * 3;
        o.extend_from_slice(&pal[i..i + 3]);
    }
    Ok(Loaded { img: Img { w: sw, h: sh, mode: Mode::Rgb, data: o }, orig_mode: "P" })
}

fn load_webp(data: &[u8]) -> Result<Loaded> {
    let dec = webp::Decoder::new(data);
    let im = dec.decode().ok_or_else(|| anyhow!("webp decode failed"))?;
    let (w, h) = (im.width() as usize, im.height() as usize);
    let raw: &[u8] = &im;
    if im.is_alpha() {
        let o: Vec<u8> = raw.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
        Ok(Loaded { img: Img { w, h, mode: Mode::Rgb, data: o }, orig_mode: "RGBA" })
    } else {
        Ok(Loaded { img: Img { w, h, mode: Mode::Rgb, data: raw.to_vec() }, orig_mode: "RGB" })
    }
}

fn load_other(data: &[u8]) -> Result<Loaded> {
    let im = image::load_from_memory(data)?;
    let (w, h) = (im.width() as usize, im.height() as usize);
    if im.color().has_color() {
        Ok(Loaded { img: Img { w, h, mode: Mode::Rgb, data: im.to_rgb8().into_raw() }, orig_mode: "RGB" })
    } else {
        Ok(Loaded { img: Img { w, h, mode: Mode::L, data: im.to_luma8().into_raw() }, orig_mode: "L" })
    }
}

/// Pillow: image.save(path,'JPEG',optimize=1,quality=q)
pub fn encode_jpeg(img: &Img, quality: u8) -> Result<Vec<u8>> {
    let cs = match img.mode {
        Mode::L => mozjpeg::ColorSpace::JCS_GRAYSCALE,
        Mode::Rgb => mozjpeg::ColorSpace::JCS_RGB,
    };
    let mut c = mozjpeg::Compress::new(cs);
    c.set_fastest_defaults();
    c.set_size(img.w, img.h);
    c.set_quality(quality as f32);
    c.set_optimize_coding(true);
    let mut started = c.start_compress(Vec::new())?;
    started.write_scanlines(&img.data)?;
    Ok(started.finish()?)
}

/// PNG (cho --forcepng / webtoon trung gian); mode L hoặc RGB
/// PNG trung gian (chỉ để giải mã lại ngay, vd. các lát webtoon): nén nhanh, không ảnh hưởng output cuối.
pub fn encode_png_fast(img: &Img) -> Result<Vec<u8>> { encode_png_with(img, png::Compression::Fast) }

pub fn encode_png(img: &Img) -> Result<Vec<u8>> { encode_png_with(img, png::Compression::default()) }

fn encode_png_with(img: &Img, comp: png::Compression) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, img.w as u32, img.h as u32);
        enc.set_color(match img.mode {
            Mode::L => png::ColorType::Grayscale,
            Mode::Rgb => png::ColorType::Rgb,
        });
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(comp);
        let mut w = enc.write_header()?;
        w.write_image_data(&img.data)?;
    }
    Ok(out)
}

/// PNG indexed (mode P) với palette xám cho trước
pub fn encode_png_indexed(w: usize, h: usize, idx: &[u8], pal_gray: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        enc.set_color(png::ColorType::Indexed);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_palette(pal_gray.iter().flat_map(|&g| [g, g, g]).collect::<Vec<u8>>());
        let mut wr = enc.write_header()?;
        wr.write_image_data(idx)?;
    }
    Ok(out)
}

/// GIF 1 frame (Kindle EPUB + --forcepng), palette xám cho trước
pub fn encode_gif_indexed(w: usize, h: usize, idx: &[u8], pal_gray: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let pal: Vec<u8> = pal_gray.iter().flat_map(|&g| [g, g, g]).collect();
        let mut enc = gif::Encoder::new(&mut out, w as u16, h as u16, &pal)?;
        let mut fr = gif::Frame::default();
        fr.width = w as u16;
        fr.height = h as u16;
        fr.buffer = std::borrow::Cow::Borrowed(idx);
        enc.write_frame(&fr)?;
    }
    Ok(out)
}

/// WebP (Pillow: L -> RGB, method 4). lossless=true cho --forcepng
pub fn encode_webp(img: &Img, quality: f32, lossless: bool) -> Result<Vec<u8>> {
    let rgb = img.to_rgb();
    let enc = webp::Encoder::from_rgb(&rgb.data, rgb.w as u32, rgb.h as u32);
    let m = if lossless { enc.encode_lossless() } else { enc.encode(quality) };
    Ok(m.to_vec())
}

/// mozjpeg_lossless_optimization.optimize(): đọc hệ số DCT rồi ghi lại với optimize_coding + progressive (jpeg_simple_progression), không đổi pixel
pub fn optimize_lossless(input: &[u8]) -> Result<Vec<u8>> {
    use mozjpeg_sys as ffi;
    unsafe {
        let mut serr: ffi::jpeg_error_mgr = std::mem::zeroed();
        let mut derr: ffi::jpeg_error_mgr = std::mem::zeroed();
        let mut src: ffi::jpeg_decompress_struct = std::mem::zeroed();
        let mut dst: ffi::jpeg_compress_struct = std::mem::zeroed();
        src.common.err = ffi::jpeg_std_error(&mut serr);
        dst.common.err = ffi::jpeg_std_error(&mut derr);
        ffi::jpeg_CreateDecompress(&mut src, ffi::JPEG_LIB_VERSION, std::mem::size_of_val(&src));
        ffi::jpeg_CreateCompress(&mut dst, ffi::JPEG_LIB_VERSION, std::mem::size_of_val(&dst));
        dst.optimize_coding = 1;
        ffi::jpeg_simple_progression(&mut dst);
        ffi::jpeg_mem_src(&mut src, input.as_ptr(), input.len() as _);
        ffi::jpeg_read_header(&mut src, 1);
        let coefs = ffi::jpeg_read_coefficients(&mut src);
        let mut buf: *mut u8 = std::ptr::null_mut();
        let mut len: std::os::raw::c_ulong = 0;
        ffi::jpeg_mem_dest(&mut dst, &mut buf, &mut len);
        ffi::jpeg_copy_critical_parameters(&src, &mut dst);
        ffi::jpeg_write_coefficients(&mut dst, coefs);
        ffi::jpeg_finish_compress(&mut dst);
        let out = std::slice::from_raw_parts(buf, len as usize).to_vec();
        ffi::jpeg_destroy_compress(&mut dst);
        ffi::jpeg_finish_decompress(&mut src);
        ffi::jpeg_destroy_decompress(&mut src);
        libc_free(buf);
        Ok(out)
    }
}

extern "C" { #[link_name = "free"] fn libc_free(p: *mut u8); }
