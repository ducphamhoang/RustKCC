//! Xuất PDF như comic2ebook.buildPDF: mỗi ảnh = 1 trang cỡ (w,h) điểm, ảnh phủ kín trang.
//! JPEG nhúng nguyên bytes (DCTDecode) như PyMuPDF; ảnh khác giải mã rồi nén Flate.
use crate::{codec, pil::Mode};
use anyhow::Result;
use std::io::Write;

fn esc(s: &str) -> String {
    let mut o = String::from("(");
    for c in s.chars() {
        match c { '(' | ')' | '\\' => { o.push('\\'); o.push(c); } c if (c as u32) < 128 => o.push(c), _ => o.push('?') }
    }
    o.push(')');
    o
}

pub struct PdfPage<'a> { pub bytes: &'a [u8], pub name: &'a str }

pub fn write_pdf(path: &std::path::Path, title: &str, author: &str, pages: &[PdfPage]) -> Result<()> {
    let mut out: Vec<u8> = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offs: Vec<usize> = vec![0]; // đối tượng 0 (free)
    let n = pages.len();
    // 1: Catalog, 2: Pages, 3: Info, rồi mỗi trang 3 đối tượng: Page, Contents, Image
    let mut add = |out: &mut Vec<u8>, offs: &mut Vec<usize>, body: &[u8]| {
        offs.push(out.len());
        let id = offs.len() - 1;
        out.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    let kids: String = (0..n).map(|i| format!("{} 0 R", 4 + i * 3)).collect::<Vec<_>>().join(" ");
    add(&mut out, &mut offs, b"<< /Type /Catalog /Pages 2 0 R >>");
    add(&mut out, &mut offs, format!("<< /Type /Pages /Count {n} /Kids [{kids}] >>").as_bytes());
    add(&mut out, &mut offs, format!("<< /Title {} /Author {} /Producer (RustKCC) >>", esc(title), esc(author)).as_bytes());
    for (i, p) in pages.iter().enumerate() {
        let ld = codec::load_bytes(p.bytes, p.name.rsplit('.').next().unwrap_or(""))?;
        let (w, h) = (ld.img.w, ld.img.h);
        let mut ld = ld;
        // KCC: sau quantize (--forcepng) trang không màu được convertToGrayscale -> ảnh xám; PNG bảng màu xám giải mã ra RGB nên gộp lại
        if matches!(ld.img.mode, Mode::Rgb) && !p.bytes.starts_with(&[0xFF, 0xD8]) && ld.img.data.chunks_exact(3).all(|c| c[0] == c[1] && c[1] == c[2]) {
            ld.img.data = ld.img.data.chunks_exact(3).map(|c| c[0]).collect();
            ld.img.mode = Mode::L;
        }
        let gray = matches!(ld.img.mode, Mode::L);
        let cs = if gray { "/DeviceGray" } else { "/DeviceRGB" };
        let (pid, cid, iid) = (4 + i * 3, 5 + i * 3, 6 + i * 3);
        add(&mut out, &mut offs, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w} {h}] /Resources << /XObject << /Im{i} {iid} 0 R >> >> /Contents {cid} 0 R >>").as_bytes());
        let content = format!("q {w} 0 0 {h} 0 0 cm /Im{i} Do Q");
        let mut c = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        c.extend_from_slice(content.as_bytes()); c.extend_from_slice(b"\nendstream");
        add(&mut out, &mut offs, &c);
        let mut im;
        if p.bytes.starts_with(&[0xFF, 0xD8]) {
            im = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace {cs} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", p.bytes.len()).into_bytes();
            im.extend_from_slice(p.bytes);
        } else {
            let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            e.write_all(&ld.img.data)?;
            let z = e.finish()?;
            im = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace {cs} /BitsPerComponent 8 /Filter /FlateDecode /Length {} >>\nstream\n", z.len()).into_bytes();
            im.extend_from_slice(&z);
        }
        im.extend_from_slice(b"\nendstream");
        add(&mut out, &mut offs, &im);
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offs.len()).as_bytes());
    for o in &offs[1..] { out.extend_from_slice(format!("{o:010} 00000 n \n").as_bytes()); }
    out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n", offs.len()).as_bytes());
    std::fs::write(path, out)?;
    Ok(())
}

fn find(h: &[u8], pat: &[u8], start: usize, end: usize) -> Option<usize> {
    let end = end.min(h.len());
    if start >= end || pat.len() > end - start { return None; }
    h[start..end].windows(pat.len()).position(|w| w == pat).map(|p| p + start)
}

/// pdfjpgextract.PdfJpgExtract.extract: quét các stream JPEG trong PDF (bỏ ảnh < 300 byte); tên jpg{n}.jpg
pub fn legacy_extract(pdf: &[u8]) -> Result<Vec<(String, Vec<u8>)>> {
    let mut out = vec![];
    let mut i = 0usize;
    loop {
        let Some(istream) = find(pdf, b"stream", i, pdf.len()) else { break };
        let Some(istart) = find(pdf, b"\xff\xd8", istream, istream + 20) else { i = istream + 20; continue };
        let Some(iend0) = find(pdf, b"endstream", istart, pdf.len()) else { anyhow::bail!("Didn't find end of stream!") };
        let Some(iend1) = find(pdf, b"\xff\xd9", iend0.saturating_sub(20), pdf.len()) else { anyhow::bail!("Didn't find end of JPG!") };
        let iend = iend1 + 2;
        i = iend;
        if iend - istart < 300 { continue; }
        out.push((format!("jpg{}.jpg", out.len()), pdf[istart..iend].to_vec()));
    }
    Ok(out)
}
