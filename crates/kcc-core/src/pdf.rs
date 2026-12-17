//! PDF đầu vào như comic2ebook.py (render_page / extract_page) bằng thư viện thuần Rust:
//! lopdf (cấu trúc, ảnh nhúng, phát hiện chữ) + hayro (rasterizer).
use crate::{codec, pil::{Img, Mode}};
use anyhow::{anyhow, Result};
use lopdf::{Dictionary, Document, Object, ObjectId};
#[cfg(feature = "pdf-render")]
use hayro::{hayro_interpret::util::TransformExt, kurbo::Affine, vello_cpu::color::palette::css::WHITE, vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit}};
use std::path::Path;

struct Emb { cs_ok: bool, filter: String, stream: lopdf::Stream }

fn deref<'a>(doc: &'a Document, o: &'a Object) -> &'a Object {
    doc.dereference(o).map(|(_, o)| o).unwrap_or(o)
}

fn last_filter(doc: &Document, d: &Dictionary) -> String {
    match d.get(b"Filter").ok().map(|f| deref(doc, f)) {
        Some(Object::Name(n)) => String::from_utf8_lossy(n).into_owned(),
        Some(Object::Array(a)) => a.last().map(|f| match deref(doc, f) { Object::Name(n) => String::from_utf8_lossy(n).into_owned(), _ => String::new() }).unwrap_or_default(),
        _ => String::new(),
    }
}

/// ảnh XObject trực tiếp của trang (tương đương page.get_images)
fn page_images(doc: &Document, pid: ObjectId) -> Vec<Emb> {
    let mut out = vec![];
    let Ok((res, ids)) = doc.get_page_resources(pid) else { return out };
    // Resources inline -> `res`; Resources là tham chiếu -> nằm trong `ids`
    let dict: Option<&Dictionary> = res.or_else(|| ids.iter().find_map(|id| doc.get_dictionary(*id).ok()));
    let Some(res) = dict else { return out };
    let Some(Object::Dictionary(xo)) = res.get(b"XObject").ok().map(|o| deref(doc, o)) else { return out };
    for (_, v) in xo.iter() {
        if let Object::Stream(s) = deref(doc, v) {
            let is_img = matches!(s.dict.get(b"Subtype").ok().map(|o| deref(doc, o)), Some(Object::Name(n)) if n == b"Image");
            if is_img {
                let cs_ok = s.dict.get(b"ColorSpace").ok().map(|c| !matches!(deref(doc, c), Object::Null)).unwrap_or(false);
                out.push(Emb { cs_ok, filter: last_filter(doc, &s.dict), stream: s.clone() });
            }
        }
    }
    out
}

/// trang có chữ hiển thị? (toán tử Tj/TJ/'/" với chuỗi khác rỗng; tương đương to_text().trim() của MuPDF)
fn page_has_text(doc: &Document, pid: ObjectId) -> bool {
    let Ok(content) = doc.get_and_decode_page_content(pid) else { return false };
    content.operations.iter().any(|op| {
        let strs = |o: &Object| -> bool {
            match o {
                Object::String(b, _) => b.iter().any(|c| !c.is_ascii_whitespace() && *c != 0),
                Object::Array(a) => a.iter().any(|x| matches!(x, Object::String(b, _) if b.iter().any(|c| !c.is_ascii_whitespace() && *c != 0))),
                _ => false,
            }
        };
        matches!(op.operator.as_str(), "Tj" | "TJ" | "'" | "\"") && op.operands.iter().any(strs)
    })
}

/// (tên p-N.ext, bytes)
pub fn pdf_pages(path: &Path, target_w: f64, target_h: f64, pdfwidth: bool) -> Result<Vec<(String, Vec<u8>)>> {
    let bytes = std::fs::read(path)?;
    let doc = Document::load_mem(&bytes).map_err(|e| anyhow!("PDF: {e}"))?;
    let pages: Vec<ObjectId> = doc.get_pages().into_values().collect();
    let mut render = false;
    for &pid in &pages {
        if page_has_text(&doc, pid) { render = true; break; }
        let im = page_images(&doc, pid);
        if im.len() > 1 { render = true; break; }
        if im.len() == 1 && (!im[0].cs_ok || im[0].filter.contains("CCITTFaxDecode")) { render = true; break; }
    }
    let mut out = vec![];
    if !render {
        for (i, &pid) in pages.iter().enumerate() {
            let im = page_images(&doc, pid);
            if im.is_empty() { continue; }
            let (ext, data) = extract_image(&doc, &im[0]).map_err(|e| anyhow!("trích ảnh PDF trang {i}: {e}"))?;
            out.push((format!("p-{i}.{ext}"), data));
        }
        return Ok(out);
    }
    render_pages(bytes, target_w, target_h, pdfwidth)
}

enum Cs { Gray, Rgb, Cmyk, Indexed { base_n: usize, pal: Vec<u8> } }

fn cs_of(doc: &Document, o: &Object) -> Option<Cs> {
    match deref(doc, o) {
        Object::Name(n) => match n.as_slice() {
            b"DeviceGray" | b"CalGray" | b"G" => Some(Cs::Gray),
            b"DeviceRGB" | b"CalRGB" | b"RGB" => Some(Cs::Rgb),
            b"DeviceCMYK" | b"CMYK" => Some(Cs::Cmyk),
            _ => None,
        },
        Object::Array(a) => {
            let name = match a.first().map(|x| deref(doc, x)) { Some(Object::Name(n)) => n.clone(), _ => return None };
            match name.as_slice() {
                b"CalGray" => Some(Cs::Gray),
                b"CalRGB" => Some(Cs::Rgb),
                b"ICCBased" => match a.get(1).map(|x| deref(doc, x)) {
                    Some(Object::Stream(st)) => match st.dict.get(b"N").ok().and_then(|n| n.as_i64().ok()) { Some(1) => Some(Cs::Gray), Some(3) => Some(Cs::Rgb), Some(4) => Some(Cs::Cmyk), _ => None },
                    _ => None,
                },
                b"Indexed" | b"I" => {
                    let base = cs_of(doc, a.get(1)?)?;
                    let base_n = match base { Cs::Gray => 1, Cs::Rgb => 3, _ => return None };
                    let pal = match a.get(3).map(|x| deref(doc, x)) {
                        Some(Object::String(b, _)) => b.clone(),
                        Some(Object::Stream(st)) => st.decompressed_content().ok()?,
                        _ => return None,
                    };
                    Some(Cs::Indexed { base_n, pal })
                }
                _ => None,
            }
        }
        _ => None,
    }
}

/// như doc.extract_image của PyMuPDF: JPEG nhúng giữ nguyên bytes; ảnh Flate/không nén -> PNG (pixel y hệt)
fn extract_image(doc: &Document, e: &Emb) -> Result<(&'static str, Vec<u8>)> {
    let d = &e.stream.dict;
    let cs = d.get(b"ColorSpace").ok().and_then(|c| cs_of(doc, c)).ok_or_else(|| anyhow!("không hỗ trợ không gian màu này"))?;
    if e.filter.contains("DCTDecode") {
        if matches!(cs, Cs::Cmyk) { return Err(anyhow!("JPEG CMYK chưa hỗ trợ (cần render, chưa hỗ trợ)")); }
        return Ok(("jpg", e.stream.content.clone()));
    }
    if !(e.filter.is_empty() || e.filter.contains("FlateDecode") || e.filter.contains("LZWDecode") || e.filter.contains("ASCII85Decode") || e.filter.contains("ASCIIHexDecode") || e.filter.contains("RunLengthDecode")) {
        return Err(anyhow!("bộ lọc {} chưa hỗ trợ (cần render, chưa hỗ trợ)", e.filter));
    }
    let geti = |k: &[u8]| d.get(k).ok().and_then(|v| deref(doc, v).as_i64().ok());
    let (w, h) = (geti(b"Width").ok_or_else(|| anyhow!("thiếu Width"))? as usize, geti(b"Height").ok_or_else(|| anyhow!("thiếu Height"))? as usize);
    let bpc = geti(b"BitsPerComponent").unwrap_or(8) as usize;
    let raw = if e.filter.is_empty() { e.stream.content.clone() } else { e.stream.decompressed_content().map_err(|e| anyhow!("giải nén: {e}"))? };
    let ncomp = match &cs { Cs::Gray | Cs::Indexed { .. } => 1, Cs::Rgb => 3, Cs::Cmyk => return Err(anyhow!("ảnh CMYK chưa hỗ trợ")) };
    let stride = (w * ncomp * bpc + 7) / 8;
    if raw.len() < stride * h { return Err(anyhow!("dữ liệu ảnh thiếu ({} < {})", raw.len(), stride * h)); }
    // lấy mẫu thứ k của hàng y (đã chuẩn về 0..2^bpc-1; 16 bit lấy byte cao)
    let sample = |y: usize, k: usize| -> u32 {
        let row = &raw[y * stride..(y + 1) * stride];
        match bpc {
            8 => row[k] as u32,
            16 => row[k * 2] as u32,
            1 | 2 | 4 => { let bit = k * bpc; ((row[bit / 8] >> (8 - bpc - bit % 8)) & ((1u8 << bpc) - 1)) as u32 }
            _ => 0,
        }
    };
    if !matches!(bpc, 1 | 2 | 4 | 8 | 16) { return Err(anyhow!("BitsPerComponent {bpc} chưa hỗ trợ")); }
    let maxv = if bpc == 16 { 255 } else { (1u32 << bpc) - 1 };
    let invert = matches!(d.get(b"Decode").ok().map(|v| deref(doc, v)), Some(Object::Array(a)) if a.len() >= 2 && a[0].as_float().unwrap_or(0.0) > a[1].as_float().unwrap_or(1.0));
    let (mode, data): (Mode, Vec<u8>) = match &cs {
        Cs::Gray => {
            let mut v = Vec::with_capacity(w * h);
            for y in 0..h { for x in 0..w { let s = sample(y, x) * 255 / maxv; v.push(if invert { 255 - s as u8 } else { s as u8 }); } }
            (Mode::L, v)
        }
        Cs::Rgb => {
            let mut v = Vec::with_capacity(w * h * 3);
            for y in 0..h { for x in 0..w * 3 { let s = (sample(y, x) * 255 / maxv) as u8; v.push(if invert { 255 - s } else { s }); } }
            (Mode::Rgb, v)
        }
        Cs::Indexed { base_n, pal } => {
            let gray = *base_n == 1;
            let mut v = Vec::with_capacity(w * h * if gray { 1 } else { 3 });
            for y in 0..h { for x in 0..w {
                let i = sample(y, x) as usize * base_n;
                for c in 0..*base_n { v.push(*pal.get(i + c).unwrap_or(&0)); }
            } }
            (if gray { Mode::L } else { Mode::Rgb }, v)
        }
        Cs::Cmyk => unreachable!(),
    };
    Ok(("png", codec::encode_png(&Img { w, h, mode, data })?))
}

#[cfg(not(feature = "pdf-render"))]
fn render_pages(_bytes: Vec<u8>, _tw: f64, _th: f64, _pdfwidth: bool) -> Result<Vec<(String, Vec<u8>)>> {
    Err(anyhow!("PDF này cần render trang (có chữ, nhiều ảnh trên một trang, ảnh mask hoặc CCITT). Bản này chỉ tách ảnh nhúng; thử --legacyextract."))
}

#[cfg(feature = "pdf-render")]
fn render_pages(bytes: Vec<u8>, target_w: f64, target_h: f64, pdfwidth: bool) -> Result<Vec<(String, Vec<u8>)>> {
    let mut out = vec![];
    let pdf = hayro::hayro_syntax::Pdf::new(bytes).map_err(|e| anyhow!("PDF render: {e:?}"))?;
    let cache = hayro::RenderCache::new();
    let isettings = hayro::hayro_interpret::InterpreterSettings::default();
    let rsettings = hayro::RenderSettings::default();
    for (i, page) in pdf.pages().iter().enumerate() {
        let (pw, ph) = page.render_dimensions();
        let (pw, ph) = (pw as f64, ph as f64);
        let zoom = if !pdfwidth || pw > ph { target_h / ph } else { target_w / pw } as f32;
        // như PyMuPDF get_pixmap: kích thước = ceil(rect * zoom) (hayro::render cắt cụt nên tự dựng)
        let (w, h) = (((pw * zoom as f64) - 0.001).ceil().max(1.0) as usize, ((ph * zoom as f64) - 0.001).ceil().max(1.0) as usize);
        let mut ctx = RenderContext::new(w as u16, h as u16);
        let transform = Affine::scale(zoom as f64) * page.initial_transform(true).to_kurbo();
        hayro::render_into(page, &cache, &isettings, &rsettings, &mut ctx, transform);
        ctx.flush();
        let mut pm = Pixmap::new(ctx.width(), ctx.height());
        ctx.render_with(&mut pm, &mut Resources::default(), RasterizerSettings { target_init: TargetInit::Clear(WHITE), ..Default::default() });
        let rgba = pm.data_as_u8_slice();
        let mut data = Vec::with_capacity(w * h * 3);
        for px in rgba.chunks_exact(4) { data.extend_from_slice(&px[..3]); }
        out.push((format!("p-{i}.png"), codec::encode_png(&Img { w, h, mode: Mode::Rgb, data })?));
    }
    Ok(out)
}

/// (title, author) từ metadata PDF
pub fn pdf_meta(path: &Path) -> (String, String) {
    let Ok(doc) = Document::load(path) else { return (String::new(), String::new()) };
    let info = doc.trailer.get(b"Info").ok().map(|o| deref(&doc, o));
    let get = |k: &[u8]| -> String {
        match info {
            Some(Object::Dictionary(d)) => match d.get(k).ok().map(|o| deref(&doc, o)) { Some(Object::String(b, _)) => pdf_text(b), _ => String::new() },
            _ => String::new(),
        }
    };
    (get(b"Title"), get(b"Author"))
}

/// chuỗi PDF: UTF-16BE (BOM FE FF) hoặc xấp xỉ PDFDocEncoding (Latin-1)
fn pdf_text(b: &[u8]) -> String {
    if b.len() >= 2 && b[0] == 0xFE && b[1] == 0xFF {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u)
    } else if let Ok(s) = std::str::from_utf8(b) { s.to_string() } else { b.iter().map(|&c| c as char).collect() }
}
