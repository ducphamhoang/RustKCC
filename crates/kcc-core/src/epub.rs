//! Dựng EPUB / CBZ như comic2ebook.py (makeBook, buildHTML/NCX/NAV/OPF, makeZIP)
use crate::{codec, opts::Opts, page};
use anyhow::{anyhow, Result};
use rayon::prelude::*;
use std::io::Write;
use std::path::{Path, PathBuf};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#x27;")
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Tok { S(String), N(u64) }
pub fn nat_key(s: &str) -> Vec<Tok> {
    let s = s.to_lowercase();
    let mut v = vec![];
    let mut cur = String::new();
    let mut digit = false;
    for c in s.chars() {
        if c.is_ascii_digit() != digit && !cur.is_empty() {
            v.push(if digit { Tok::N(cur.parse().unwrap_or(0)) } else { Tok::S(cur.clone()) });
            cur.clear();
        }
        digit = c.is_ascii_digit();
        cur.push(c);
    }
    if !cur.is_empty() { v.push(if digit { Tok::N(cur.parse().unwrap_or(0)) } else { Tok::S(cur) }); }
    // luôn bắt đầu bằng S như re.split
    if matches!(v.first(), Some(Tok::N(_))) { v.insert(0, Tok::S(String::new())); }
    v
}

const IMG_EXT: [&str; 11] = ["png", "jpg", "jpeg", "gif", "webp", "jp2", "bmp", "tif", "tiff", "avif", "jxl"];

type Entry = (Vec<String>, String, Vec<u8>); // (thư mục tương đối, tên, bytes)

/// getWorkFolder (archive): nếu gốc chỉ có 1 thư mục (hoặc 1 thư mục + ComicInfo.xml) thì kéo nội dung thư mục đó lên gốc
fn unwrap_single_dir(files: &mut Vec<Entry>, cinfo: &mut Option<Vec<u8>>, top: &std::collections::BTreeSet<String>, nested_cinfo: Option<Vec<u8>>) {
    let mut t: Vec<&String> = top.iter().collect();
    if t.len() == 2 && top.contains("ComicInfo.xml") { t.retain(|n| n.as_str() != "ComicInfo.xml"); }
    if t.len() != 1 { return; }
    let w = t[0].clone();
    if !files.iter().any(|(d, _, _)| d.first() == Some(&w)) { return; } // phần tử duy nhất không phải thư mục chứa ảnh
    for (d, _, _) in files.iter_mut() { if d.first() == Some(&w) { d.remove(0); } }
    if cinfo.is_none() { *cinfo = nested_cinfo; }
}

fn is_junk_top(n: &str) -> bool { matches!(n.to_lowercase().as_str(), "__macosx" | ".ds_store" | "thumbs.db") }

/// Tìm 7-Zip: PATH (7z / 7zz) rồi các thư mục cài đặt mặc định trên Windows
fn find_7z() -> Option<PathBuf> {
    if std::env::var_os("KCC_NO_7Z").is_some() { return None; } // giả lập máy không có 7-Zip (kiểm thử)
    for name in ["7z", "7zz"] {
        if std::process::Command::new(name).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok() { return Some(PathBuf::from(name)); }
    }
    for p in ["C:\\Program Files\\7-Zip\\7z.exe", "C:\\Program Files (x86)\\7-Zip\\7z.exe"] {
        if Path::new(p).exists() { return Some(PathBuf::from(p)); }
    }
    None
}

/// rar/cbr/7z/cb7/cbt/tar: KCC (comicarchive.extract) gọi `7z x -y -xr!__MACOSX ...`; ta làm tương tự rồi đọc như thư mục
fn read_external_archive(input: &Path, o: &Opts) -> Result<(Vec<Entry>, Option<Vec<u8>>)> {
    let sz = find_7z();
    let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    // --tempdir: thư mục tạm đặt cạnh file nguồn (getWorkFolder mkdtemp(dir=dirname(afile)))
    let base = if o.tempdir { input.parent().map(|p| p.to_path_buf()).filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| PathBuf::from(".")) } else { std::env::temp_dir() };
    let tmp = base.join(format!("KCC-rs-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&tmp)?;
    let mut out_arg = std::ffi::OsString::from("-o");
    out_arg.push(&tmp);
    let ok: bool = if let Some(sz) = &sz {
        std::process::Command::new(sz)
            .args(["x", "-y", "-xr!__MACOSX", "-xr!.DS_Store", "-xr!thumbs.db", "-xr!Thumbs.db"]).arg(out_arg).arg(input)
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
    } else {
        // không có 7-Zip: dùng thư viện Rust thuần cho 7z/cb7 và tar/cbt
        let r: Result<()> = match ext.as_str() {
            "7z" | "cb7" => sevenz_rust::decompress_file(input, &tmp).map_err(|e| anyhow!("7z: {e}")),
            "rar" | "cbr" => rar_rs::ArchiveReader::open(input).and_then(|mut r| r.extract_all(&tmp)).map(|_| ()).map_err(|e| anyhow!("rar: {e}")),
            _ => std::fs::File::open(input).map_err(Into::into).and_then(|f| tar::Archive::new(f).unpack(&tmp).map_err(Into::into)),
        };
        r.is_ok()
    };
    let res = match ok {
        true => {
            let top: std::collections::BTreeSet<String> = std::fs::read_dir(&tmp)?.filter_map(|d| d.ok()).map(|d| d.file_name().to_string_lossy().to_string()).collect();
            read_input(&tmp, o).map(|(mut f, mut c)| {
                let nested = if top.len() == 1 || (top.len() == 2 && top.contains("ComicInfo.xml")) {
                    top.iter().find(|n| n.as_str() != "ComicInfo.xml").and_then(|w| std::fs::read(tmp.join(w).join("ComicInfo.xml")).ok())
                } else { None };
                unwrap_single_dir(&mut f, &mut c, &top, nested);
                (f, c)
            })
        }
        false => Err(anyhow!("Failed to extract archive: {}", input.display())),
    };
    let _ = std::fs::remove_dir_all(&tmp);
    res
}

fn read_input(input: &Path, o: &Opts) -> Result<(Vec<Entry>, Option<Vec<u8>>)> {
    if input.is_file() {
        let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if matches!(ext.as_str(), "cbr" | "rar" | "cb7" | "7z" | "cbt" | "tar") { return read_external_archive(input, o); }
    }
    let mut files: Vec<Entry> = vec![];
    let mut cinfo: Option<Vec<u8>> = None;
    let is_img = |n: &str| Path::new(n).extension().and_then(|e| e.to_str()).map(|e| IMG_EXT.contains(&e.to_lowercase().as_str())).unwrap_or(false);
    if input.is_dir() {
        fn walk(d: &Path, rel: &mut Vec<String>, out: &mut Vec<(Vec<String>, PathBuf)>) -> std::io::Result<()> {
            for e in std::fs::read_dir(d)? {
                let p = e?.path();
                let n = p.file_name().unwrap().to_string_lossy().to_string();
                if p.is_dir() { rel.push(n); walk(&p, rel, out)?; rel.pop(); } else { out.push((rel.clone(), p)); }
            }
            Ok(())
        }
        let mut ps = vec![];
        walk(input, &mut vec![], &mut ps)?;
        for (rel, p) in ps {
            let n = p.file_name().unwrap().to_string_lossy().to_string();
            if is_img(&n) && !n.starts_with("._") { files.push((rel, n, std::fs::read(&p)?)); }
            else if rel.is_empty() && n.eq_ignore_ascii_case("comicinfo.xml") { cinfo = Some(std::fs::read(&p)?); }
        }
    } else {
        let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if ext == "cbz" || ext == "zip" {
            let mut z = zip::ZipArchive::new(std::fs::File::open(input)?)?;
            let mut top: std::collections::BTreeSet<String> = Default::default();
            let mut nested_ci: Option<Vec<u8>> = None;
            for i in 0..z.len() {
                let mut f = z.by_index(i)?;
                let parts: Vec<String> = f.name().replace('\\', "/").split('/').filter(|s| !s.is_empty()).map(|s| s.to_string()).collect();
                if let Some(p0) = parts.first() { if !is_junk_top(p0) { top.insert(p0.clone()); } }
                if f.is_dir() { continue; }
                if parts.len() == 2 && parts[1].eq_ignore_ascii_case("comicinfo.xml") {
                    let mut b = vec![]; std::io::copy(&mut f, &mut b)?; nested_ci = Some(b); continue;
                }
                let n = parts.last().cloned().unwrap_or_default();
                if is_img(&n) && !n.starts_with("._") {
                    let mut b = vec![];
                    std::io::copy(&mut f, &mut b)?;
                    files.push((parts[..parts.len() - 1].to_vec(), n, b));
                } else if parts.len() == 1 && n.eq_ignore_ascii_case("comicinfo.xml") {
                    let mut b = vec![];
                    std::io::copy(&mut f, &mut b)?;
                    cinfo = Some(b);
                }
            }
            unwrap_single_dir(&mut files, &mut cinfo, &top, nested_ci);
        } else if ext == "pdf" && o.legacyextract {
            let v = crate::pdfout::legacy_extract(&std::fs::read(input)?)?;
            if v.is_empty() { return Err(anyhow!("Failed to extract images from PDF file.")); }
            for (n, b) in v { files.push((vec![], n, b)); }
        } else if ext == "pdf" {
            {
                let (mut tw, mut th) = (o.size.0 as f64, o.size.1 as f64);
                if o.cropping == 1 { th *= 1.2; tw *= 1.2; } else if o.cropping == 2 { th *= 1.25; tw *= 1.25; }
                for (n, b) in crate::pdf::pdf_pages(input, tw, th, o.pdfwidth)? { files.push((vec![], n, b)); }
            }
        } else {
            return Err(anyhow!("định dạng đầu vào chưa hỗ trợ: {}", ext));
        }
    }
    Ok((files, cinfo))
}

// ---------------------------------------------------------------- sanitizeTree
fn strip_diacritics(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    // python-slugify: NFKD rồi text-unidecode (Hán/kana/Hangul/Cyrillic → phiên âm ASCII)
    s.replace('đ', "d").replace('Đ', "D").nfkd()
        .map(|c| if c.is_ascii() { c.to_string() } else { deunicode::deunicode_char(c).unwrap_or("").to_string() }).collect()
}

/// slugify_ext(value, regex_pattern=r'[^-a-z0-9_\.]+') như python-slugify
fn slugify_ext(v: &str) -> String {
    let t: String = strip_diacritics(v).replace('\'', "").to_lowercase();
    let mut out = String::new();
    let mut in_bad = false;
    for c in t.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_' || c == '.' { out.push(c); in_bad = false; }
        else if !in_bad { out.push('-'); in_bad = true; }
    }
    let mut dd = String::new();
    for c in out.chars() { if !(c == '-' && dd.ends_with('-')) { dd.push(c); } }
    dd.trim_matches('-').to_string()
}

fn pad_numbers(v: &str) -> String {
    // sub(r'([0-9]+)', r'0000\1', v, count=2)
    let mut out = String::new();
    let cs: Vec<char> = v.chars().collect();
    let (mut i, mut n) = (0, 0);
    while i < cs.len() {
        if cs[i].is_ascii_digit() && n < 2 {
            out.push_str("0000");
            while i < cs.len() && cs[i].is_ascii_digit() { out.push(cs[i]); i += 1; }
            n += 1;
        } else { out.push(cs[i]); i += 1; }
    }
    // sub(r'0*([0-9]{4,})', r'\1')
    let cs: Vec<char> = out.chars().collect();
    let mut res = String::new();
    let mut i = 0;
    while i < cs.len() {
        if cs[i].is_ascii_digit() {
            let s = i;
            while i < cs.len() && cs[i].is_ascii_digit() { i += 1; }
            let run: String = cs[s..i].iter().collect();
            // 0*([0-9]{4,}) : lấy bỏ số 0 đầu nhưng giữ >=4 chữ số
            let mut z = 0;
            while z < run.len() && run.as_bytes()[z] == b'0' { z += 1; }
            let rest = run.len() - z;
            let keep_from = if rest >= 4 { z } else { run.len().saturating_sub(4).min(z) };
            res.push_str(&run[keep_from..]);
        } else { res.push(cs[i]); i += 1; }
    }
    res
}

fn slugify(v: &str, o: &Opts, natural: bool) -> String {
    if o.format == "CBZ" && natural { return v.to_string(); }
    let mut v = v.to_string();
    if o.format != "CBZ" { v = slugify_ext(&v).trim_matches('.').to_string(); }
    if !natural { v = pad_numbers(&v); }
    v
}

#[derive(Default)]
struct Node { files: Vec<(String, Vec<u8>)>, dirs: Vec<(String, Node)> }

struct Item { dirs: Vec<String>, name: String, data: Vec<u8> }

fn sanitize(entries: Vec<Entry>, o: &Opts) -> (Vec<Item>, std::collections::HashMap<String, String>) {
    let mut root = Node::default();
    for (dirs, name, data) in entries {
        let mut n = &mut root;
        for d in dirs {
            let idx = match n.dirs.iter().position(|x| x.0 == d) { Some(i) => i, None => { n.dirs.push((d, Node::default())); n.dirs.len() - 1 } };
            n = &mut n.dirs[idx].1;
        }
        n.files.push((name, data));
    }
    fn walk(node: Node, path: Vec<String>, page: &mut usize, items: &mut Vec<Item>, names: &mut std::collections::HashMap<String, String>, o: &Opts) {
        let mut present: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut files = node.files;
        files.sort_by(|a, b| nat_key(&a.0).cmp(&nat_key(&b.0)));
        for (n, d) in files {
            let ext = Path::new(&n).extension().unwrap().to_string_lossy().to_lowercase();
            let nn = format!("kcc-{:04}.{}", *page, ext);
            *page += 1;
            present.insert(nn.to_uppercase());
            items.push(Item { dirs: path.clone(), name: nn, data: d });
        }
        let mut dirs = node.dirs;
        dirs.sort_by(|a, b| nat_key(&a.0).cmp(&nat_key(&b.0)));
        let orig: Vec<String> = dirs.iter().map(|d| d.0.clone()).collect();
        let mut plain = orig.clone();
        plain.sort();
        let natural = orig == plain;
        for d in &orig { present.insert(d.to_uppercase()); }
        for (name, child) in dirs {
            let mut slug = slugify(&name, o, natural);
            while present.contains(&slug.to_uppercase()) && name.to_uppercase() != slug.to_uppercase() { slug.push('A'); }
            names.insert(slug.clone(), name.clone());
            present.remove(&name.to_uppercase());
            present.insert(slug.to_uppercase());
            let mut p = path.clone();
            p.push(slug);
            walk(child, p, page, items, names, o);
        }
    }
    let (mut items, mut names, mut page) = (vec![], std::collections::HashMap::new(), 1usize);
    walk(root, vec![], &mut page, &mut items, &mut names, o);
    (items, names)
}

/// walkSort: file trước, rồi thư mục con; mỗi cấp theo alphanum_key(lower)
fn walk_key(dirs: &[String], name: &str) -> Vec<(u8, Vec<Tok>)> {
    let mut k: Vec<(u8, Vec<Tok>)> = dirs.iter().map(|d| (1u8, nat_key(d))).collect();
    k.push((0, nat_key(name)));
    k
}

#[derive(Default)]
struct Meta { series: String, volume: String, number: String, summary: String, title: String, persons: Vec<String>, bookmarks: Vec<(usize, String)> }

fn parse_comicinfo(b: &[u8]) -> Option<Meta> {
    let s = String::from_utf8_lossy(b);
    let s = s.trim_start_matches('\u{feff}');
    let doc = roxmltree::Document::parse(s).ok()?;
    let first = |t: &str| -> String { doc.descendants().find(|n| n.has_tag_name(t)).and_then(|n| n.text()).unwrap_or("").to_string() };
    let mut m = Meta { series: first("Series"), volume: first("Volume"), number: first("Number"), summary: first("Summary"), title: first("Title"), ..Default::default() };
    let mut persons = vec![];
    for f in ["Writer", "Penciller", "Inker", "Colorist"] {
        let mut v: Vec<String> = first(f).split(", ").filter(|x| !x.is_empty()).map(|x| x.to_string()).collect();
        v.sort(); v.dedup();
        persons.extend(v);
    }
    persons.sort(); persons.dedup();
    m.persons = persons;
    for p in doc.descendants().filter(|n| n.has_tag_name("Page")) {
        if let (Some(b), Some(i)) = (p.attribute("Bookmark"), p.attribute("Image")) {
            if let Ok(i) = i.parse::<usize>() { m.bookmarks.push((i, b.to_string())); }
        }
    }
    Some(m)
}

struct Out { dir: Vec<String>, below: Option<(String, Vec<u8>)>, h2: usize, ext: &'static str, name: String, bytes: Vec<u8>, w: usize, h: usize, rotated: bool, black: bool }

fn out_path(input: &Path, o: &Opts, suffix: &str, ext: &str) -> PathBuf {
    let dir = o.output.as_ref().map(PathBuf::from).unwrap_or_else(|| input.parent().unwrap_or(Path::new(".")).to_path_buf());
    std::fs::create_dir_all(&dir).ok();
    let name = match &o.filename {
        Some(f) => f.chars().map(|c| if "/\\?%*:;|\"'><$!".contains(c) { '_' } else { c }).collect::<String>(),
        None => if input.is_file() { input.file_stem() } else { input.file_name() }.unwrap().to_string_lossy().to_string(),
    };
    let p = dir.join(format!("{name}{suffix}{ext}"));
    if !p.exists() { return p; }
    let base = format!("{name}{suffix}");
    let mut c = 0;
    while dir.join(format!("{base}_kcc{c}{ext}")).exists() { c += 1; }
    dir.join(format!("{base}_kcc{c}{ext}"))
}

fn out_size(f: &Out) -> u64 { (f.bytes.len() + f.below.as_ref().map(|b| b.1.len()).unwrap_or(0)) as u64 }

/// chunk_directory/chunk_process: chia thành các tập theo dung lượng (-b / --ts)
fn chunk_outs(mut outs: Vec<Out>, o: &Opts) -> Result<Vec<Vec<Out>>> {
    if o.batchsplit == 0 && o.targetsize.is_none() { return Ok(vec![outs]); }
    let target: u64 = if let Some(t) = o.targetsize { t * 1048576 } else if o.webtoon { 104857600 } else { 419430400 };
    let flatten = |outs: &mut Vec<Out>| { for f in outs.iter_mut() { f.dir.clear(); } outs.sort_by(|a, b| walk_key(&a.dir, &a.name).cmp(&walk_key(&b.dir, &b.name))); };
    let depth = |f: &Out| f.dir.len() + 1;
    let mut level = depth(&outs[0]);
    if outs.iter().any(|f| depth(f) != level) { flatten(&mut outs); level = 1; }
    let mut mode = level;
    if o.batchsplit == 2 && mode == 2 { mode = 3; }
    let dir_sizes = |outs: &Vec<Out>| -> Vec<(String, u64)> {
        let mut v: Vec<(String, u64)> = vec![];
        for f in outs { let d = f.dir[0].clone(); match v.last_mut() { Some(l) if l.0 == d => l.1 += out_size(f), _ => v.push((d, out_size(f))) } }
        v
    };
    if o.batchsplit == 1 && mode == 2 && dir_sizes(&outs).iter().any(|d| d.1 > target) { flatten(&mut outs); mode = 1; }
    let mut tomes: Vec<Vec<Out>> = vec![vec![]];
    if mode == 1 {
        let mut cur = 0u64;
        for f in outs {
            let s = out_size(&f);
            if cur + s > target { tomes.push(vec![]); cur = s; } else { cur += s; }
            tomes.last_mut().unwrap().push(f);
        }
    } else if mode == 2 {
        let sizes: std::collections::HashMap<String, u64> = dir_sizes(&outs).into_iter().collect();
        let mut cur = 0u64;
        let mut last: Option<String> = None;
        for f in outs {
            if last.as_deref() != Some(f.dir[0].as_str()) {
                let s = sizes[&f.dir[0]];
                if cur + s > target { tomes.push(vec![]); cur = s; } else { cur += s; }
                last = Some(f.dir[0].clone());
            }
            tomes.last_mut().unwrap().push(f);
        }
    } else {
        let mut last: Option<String> = None;
        for f in outs {
            if last.is_some() && last.as_deref() != Some(f.dir[0].as_str()) { tomes.push(vec![]); }
            last = Some(f.dir[0].clone());
            tomes.last_mut().unwrap().push(f);
        }
    }
    tomes.retain(|t| !t.is_empty());
    Ok(tomes)
}

fn find_kindlegen() -> Option<PathBuf> {
    let ok = |p: &Path| std::process::Command::new(p).arg("-locale").arg("en").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().is_ok();
    if std::env::var_os("KCC_NO_KINDLEGEN").is_some() { return None; }
    let mut cands = vec![PathBuf::from("kindlegen")];
    if let Some(la) = std::env::var_os("LOCALAPPDATA") { cands.push(Path::new(&la).join("Amazon").join("Kindle Previewer 3").join("lib").join("fc").join("bin").join("kindlegen.exe")); }
    cands.push(PathBuf::from("C:\\Tools\\kindlegen.exe"));
    cands.push(PathBuf::from("/usr/local/bin/kindlegen")); // KCC gốc trên Linux/macOS
    if let Some(h) = std::env::var_os("HOME") { cands.push(Path::new(&h).join(".local").join("bin").join("kindlegen")); }
    if cfg!(windows) {
        // Kindle Previewer cài từ winget/Store: C:\Program Files\WindowsApps\KindlePreviewerApp_4.i.j.k_x64__ek06e0aw29nma (không liệt kê được thư mục nên dò đúng tên như KCC)
        for i in 0..40 { for j in 0..10 { for k in 0..20 {
            let d = PathBuf::from(format!("C:\\Program Files\\WindowsApps\\KindlePreviewerApp_4.{i}.{j}.{k}_x64__ek06e0aw29nma"));
            if d.exists() { cands.push(d.join("KindlePreviewerApp").join("resources").join("KFXGen").join("bin").join("kindlegen.exe")); }
        } } }
    }
    cands.into_iter().find(|p| ok(p))
}

/// `-f MOBI`: KCC gốc thoát với "KindleGen is missing!" nếu thiếu kindlegen. Bản Rust vẫn dựng EPUB, rồi chạy kindlegen nếu có,
/// còn không thì báo lỗi rõ ràng kèm đường dẫn EPUB (makeMOBIFix – vá EBOK/PDOC trong .mobi – chưa port).
pub fn make_book(input: &Path, o: &Opts) -> Result<Vec<PathBuf>> {
    let outs = make_book_inner(input, o)?;
    if !o.mobi { return Ok(outs); }
    let Some(kg) = find_kindlegen() else {
        let list: Vec<String> = outs.iter().map(|p| p.display().to_string()).collect();
        return Err(anyhow!("KindleGen is missing: không tạo được MOBI. EPUB đã xuất tại: {}. Cài Kindle Previewer 3 (kindlegen) hoặc dùng -f EPUB.", list.join(", ")));
    };
    let mut res = vec![];
    for ep in outs {
        let st = std::process::Command::new(&kg).args(["-dont_append_source", "-locale", "en"]).arg(&ep)
            .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status()?;
        let mobi = ep.with_extension("mobi");
        // kindlegen trả 1 (cảnh báo) vẫn tạo file; chỉ coi là lỗi khi không có .mobi
        if !mobi.exists() { return Err(anyhow!("KindleGen failed to create MOBI (exit {:?}) cho {}", st.code(), ep.display())); }
        // asin = uuid trong content.opf của EPUB (KCC: options.covers[..][1])
        let uuid = zip::ZipArchive::new(std::fs::File::open(&ep)?).ok().and_then(|mut z| {
            let mut s = String::new();
            z.by_name("OEBPS/content.opf").ok().and_then(|mut f| { use std::io::Read; f.read_to_string(&mut s).ok() })?;
            let i = s.find("urn:uuid:")? + 9;
            Some(s[i..i + 36].to_string())
        }).ok_or_else(|| anyhow!("không đọc được uuid từ EPUB"))?;
        let is_pdoc = PDOC_PROFILES.contains(&o.profile.as_str()) && !o.ebok;
        mobi_meta_fix(&mobi, uuid.as_bytes(), is_pdoc).map_err(|e| anyhow!("Failed to tweak KindleGen output: {e}"))?;
        let _ = std::fs::remove_file(&ep);
        res.push(mobi);
    }
    Ok(res)
}

struct Guard(std::time::Instant, usize);
impl Drop for Guard { fn drop(&mut self) { if std::env::var_os("KCC_PROFILE").is_some() { eprintln!("[prof]   page {} took {:.3}s (thread {:?})", self.1, self.0.elapsed().as_secs_f64(), std::thread::current().id()); } } }

fn prof(label: &str) {
    use std::sync::OnceLock;
    static T0: OnceLock<std::time::Instant> = OnceLock::new();
    let t0 = T0.get_or_init(std::time::Instant::now);
    if std::env::var_os("KCC_PROFILE").is_some() { eprintln!("[prof] {:7.3}s {}", t0.elapsed().as_secs_f64(), label); }
}

fn make_book_inner(input: &Path, o: &Opts) -> Result<Vec<PathBuf>> {
    prof("start");
    let (entries, cinfo) = read_input(input, o)?;
    prof("read_input done");
    if o.lightnovel { return light_novel(input, entries, o); }
    make_book_entries(input, entries, cinfo, o)
}

/// --lightnovel (comic2ebook.makeBook): chỉ thu nhỏ ảnh quá khổ (ImageOps.contain, BICUBIC) rồi zip nguyên cây thư mục thành .cbz
fn light_novel(input: &Path, entries: Vec<Entry>, o: &Opts) -> Result<Vec<PathBuf>> {
    if entries.is_empty() { return Err(anyhow!("No images detected.")); }
    let path = out_path(input, o, "", ".cbz");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&path)?);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let (mut x, mut y) = o.size;
    if o.iskindle { x = x.min(1920); y = y.min(1920); }
    for (dirs, name, bytes) in entries {
        let ext = Path::new(&name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut data = bytes;
        if matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif") {
            let l = codec::load_bytes(&data, "")?;
            let mut img = l.img;
            if !o.forcecolor && l.orig_mode == "RGB" { img = img.to_l(); }
            // KCC chỉ ghi lại file khi ảnh lớn hơn kích thước thiết bị
            if img.w > x || img.h > y {
                img = crate::pil::contain(&img, (x, y), crate::pil::Filter::Bicubic);
                data = match ext.as_str() {
                    "jpg" | "jpeg" => codec::encode_jpeg(&img, o.jpegquality)?,
                    "png" => codec::encode_png(&img)?,
                    _ => return Err(anyhow!("--lightnovel: lưu lại ảnh .{ext} chưa hỗ trợ")),
                };
            }
        }
        z.start_file(&rel(&dirs, &name), opt)?;
        z.write_all(&data)?;
    }
    z.finish()?;
    Ok(vec![path])
}

/// ảnh trang JPEG; --mozjpeg thì tối ưu lossless thêm (image.py save_to_folder)
fn page_jpeg(img: &crate::pil::Img, o: &Opts) -> Result<Vec<u8>> {
    let b = codec::encode_jpeg(img, o.jpegquality)?;
    if o.mozjpeg { codec::optimize_lossless(&b) } else { Ok(b) }
}

fn src_name(p: &Path) -> String {
    (if p.is_file() { p.file_stem() } else { p.file_name() }).map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

/// --filefusion (makeFusion): gộp nhiều nguồn thành một sách, mỗi nguồn là một chương (thư mục phẳng)
pub fn make_fusion(inputs: &[String], o: &Opts) -> Result<Vec<PathBuf>> {
    if inputs.len() < 2 { return Err(anyhow!("Fusion requires at least 2 sources. Did you forget to uncheck fusion?")); }
    let names: Vec<String> = inputs.iter().map(|s| src_name(Path::new(s))).collect();
    let mut sorted = names.clone();
    sorted.sort_by(|a, b| nat_key(a).cmp(&nat_key(b)));
    let needs_prefix = sorted != names;
    let mut all: Vec<Entry> = vec![];
    for (i, s) in inputs.iter().enumerate() {
        let (entries, _) = read_input(Path::new(s), o)?;
        let prefix = if needs_prefix { format!("fusion_{:04}_", i + 1) } else { String::new() };
        // flattenTree: ảnh của mọi thư mục con dồn về thư mục của nguồn (giữ thứ tự duyệt)
        for (_d, n, b) in entries { all.push((vec![format!("{prefix}{}", names[i])], n, b)); }
    }
    let first = Path::new(&inputs[0]);
    let parent = first.parent().unwrap_or(Path::new(".")).to_path_buf();
    let fused = parent.join(format!("{} [fused]", names[0]));
    let mut o2 = o.clone();
    if o2.output.is_none() { o2.output = Some(parent.to_string_lossy().to_string()); }
    make_book_entries(&fused, all, None, &o2)
}

/// comic2ebook.py (options.kfx): độ phân giải "original-resolution" chung cho cả sách KFX
fn kfx_resolution(items: &[Item], o: &Opts) -> Result<(usize, usize)> {
    let sizes: Vec<(usize, usize)> = items.par_iter().map(|it| codec::load_bytes(&it.data, "").map(|l| (l.img.w, l.img.h))).collect::<Result<_>>()?;
    let norm: Vec<(usize, usize)> = sizes.iter().map(|&(w, h)| crate::pil::contain_size(w, h, o.size)).collect();
    let mut counts: Vec<((usize, usize), usize)> = vec![];
    for n in &norm { match counts.iter_mut().find(|c| c.0 == *n) { Some(c) => c.1 += 1, None => counts.push((*n, 1)) } }
    let (mut best, mut cnt) = (counts[0].0, counts[0].1);
    for c in &counts { if c.1 > cnt { best = c.0; cnt = c.1; } }
    if cnt as f64 / norm.len() as f64 > 0.6 { return Ok(best); }
    norm.iter().filter(|(w, h)| { let ar = *h as f64 / *w as f64; ar > 1.3 && ar < 1.7 }).max().copied()
        .ok_or_else(|| anyhow!("KFX: không có trang nào có tỉ lệ dạng trang sách (1.3–1.7)"))
}

fn make_book_entries(input: &Path, entries: Vec<Entry>, cinfo: Option<Vec<u8>>, o: &Opts) -> Result<Vec<PathBuf>> {
    if entries.is_empty() { return Err(anyhow!("No images detected.")); }
    let (mut items, mut chapter_names) = sanitize(entries, o);
    if o.filefusion {
        // KCC: chapterNames = sub(r'^fusion_\d{4}_', '', v)
        for v in chapter_names.values_mut() {
            let b = v.as_bytes();
            if b.len() >= 12 && v.starts_with("fusion_") && b[7..11].iter().all(|c| c.is_ascii_digit()) && b[11] == b'_' { *v = v[12..].to_string(); }
        }
    }
    // Cover từ ảnh đầu (trước khi xử lý)
    let cover_img = if !o.webtoon { Some(codec::load_bytes(&items[0].data, "")?.img) } else { None };
    if o.webtoon {
        let imgs: Vec<crate::pil::Img> = items.par_iter().map(|f| codec::load_bytes(&f.data, "").map(|l| l.img)).collect::<Result<_>>()?;
        prof("webtoon: decoded");
        let merged = crate::panel::merge(&imgs);
        prof("webtoon: merged");
        let first = stem(&items[0].name).to_string();
        let (w, h) = o.size;
        let split_r = crate::panel::split(&merged, w, h);
        prof("webtoon: split");
        items = match split_r {
            None => vec![Item { dirs: vec![], name: format!("{first}.png"), data: codec::encode_png_fast(&merged)? }],
            Some(pages) => pages.par_iter().enumerate()
                .map(|(i, p)| codec::encode_png_fast(p).map(|data| Item { dirs: vec![], name: format!("{first}-{:04}.png", i + 1), data }))
                .collect::<Result<Vec<_>>>()?,
        };
    }
    let o_kfx;
    let o = if o.kfx { let mut c = o.clone(); c.kfx_resolution = Some(kfx_resolution(&items, o)?); o_kfx = c; &o_kfx } else { o };
    prof("cover loaded / pre-process");
    let results: Vec<Result<Vec<Out>>> = items.par_iter().enumerate().map(|(i, it)| {
        let tp = std::time::Instant::now();
        let _g = Guard(tp, i);
        let (name, data) = (&it.name, &it.data);
        if o.noprocessing {
            // -n: giữ nguyên ảnh gốc (chỉ đổi tên theo sanitize), không xử lý
            let l = codec::load_bytes(data, "")?;
            let e = Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            let ext: &'static str = match e.as_str() { "png" => "png", "gif" => "gif", "webp" => "webp", _ => "jpg" };
            return Ok(vec![Out { dir: it.dirs.clone(), below: None, h2: 0, ext, name: name.clone(), bytes: data.clone(), w: l.img.w, h: l.img.h, rotated: false, black: false }]);
        }
        let l = codec::load_bytes(data, "")?;
        let (payloads, _bg, fill) = page::parse_page(&l.img, l.orig_mode, i == 0, o);
        let mut outs = vec![];
        for p in payloads {
            let pg = page::process_payload(p, l.orig_mode, fill, o);
            let kindle_azw3 = o.iskindle && o.format == "EPUB";
            let fp_color = o.forcepng && o.force_png_rgb && pg.color_output;
            let (bytes, ext) = if fp_color {
                // --force-png-rgb: trang màu cũng lưu PNG/WebP lossless (không quantize)
                if kindle_azw3 { return Err(anyhow!("--force-png-rgb với Kindle EPUB (GIF) chưa hỗ trợ")); }
                if o.webp_output { (codec::encode_webp(&pg.img, o.jpegquality as f32, true)?, "webp") } else { (codec::encode_png(&pg.img)?, "png") }
            } else if o.forcepng && !pg.color_output && o.webp_output {
                let src = if o.noquantize { pg.img.clone() } else {
                    let pal: Vec<u8> = (0..16u8).map(|i| i * 17).collect();
                    let idx = crate::pil::quantize_gray(&pg.img, &pal);
                    crate::pil::Img { w: pg.img.w, h: pg.img.h, mode: crate::pil::Mode::L, data: idx.iter().map(|&i| pal[i as usize]).collect() }
                };
                (codec::encode_webp(&src, o.jpegquality as f32, true)?, "webp")
            } else if o.forcepng && !pg.color_output {
                if kindle_azw3 {
                    // GIF: quantize (hoặc xám 256 khi --noquantize); Scribe cắt above/below trên chỉ số palette
                    let (idx, pal): (Vec<u8>, Vec<u8>) = if o.noquantize {
                        // Pillow optimize: chỉ giữ các màu đã dùng (giữ thứ tự), remap chỉ số
                        let l = pg.img.to_l().data;
                        let mut used = [false; 256];
                        for &v in &l { used[v as usize] = true; }
                        let pal: Vec<u8> = (0..=255u8).filter(|&v| used[v as usize]).collect();
                        if pal.len() < 256 {
                            let mut map = [0u8; 256];
                            for (i, &v) in pal.iter().enumerate() { map[v as usize] = i as u8; }
                            (l.iter().map(|&v| map[v as usize]).collect(), pal)
                        } else { (l, pal) }
                    } else {
                        let pal: Vec<u8> = (0..16u8).map(|i| i * 17).collect();
                        (crate::pil::quantize_gray(&pg.img, &pal), pal)
                    };
                    let (w, h) = (pg.img.w, pg.img.h);
                    let base = format!("{}{}", stem(name), pg.suffix);
                    if o.kindle_scribe && h > 1920 {
                        let top = codec::encode_gif_indexed(w, 1920, &idx[..1920 * w], &pal)?;
                        let bot = codec::encode_gif_indexed(w, h - 1920, &idx[1920 * w..], &pal)?;
                        outs.push(Out { dir: it.dirs.clone(), below: Some((format!("{base}-below.gif"), bot)), h2: h - 1920, ext: "gif", name: format!("{base}-above.gif"), bytes: top, w, h: 1920, rotated: pg.rotated, black: pg.black_bg });
                    } else {
                        let g = codec::encode_gif_indexed(w, h, &idx, &pal)?;
                        let name = if o.kindle_scribe { format!("{base}-whole.gif") } else { format!("{base}.gif") };
                        outs.push(Out { dir: it.dirs.clone(), below: None, h2: 0, ext: "gif", name, bytes: g, w, h, rotated: pg.rotated, black: pg.black_bg });
                    }
                    continue;
                }
                let png_ext = if kindle_azw3 { "gif" } else { "png" };
                if o.noquantize {
                    if kindle_azw3 { return Err(anyhow!("--noquantize với Kindle EPUB (GIF) chưa hỗ trợ")); }
                    (codec::encode_png(&pg.img.to_l())?, png_ext)
                } else {
                    let pal: Vec<u8> = (0..16u8).map(|i| i * 17).collect();
                    let idx = crate::pil::quantize_gray(&pg.img, &pal);
                    if kindle_azw3 { (codec::encode_gif_indexed(pg.img.w, pg.img.h, &idx, &pal)?, png_ext) }
                    else if o.pnglegacy {
                        // --pnglegacy: convertToGrayscale sau quantize -> PNG mode L thay vì palette
                        let g = crate::pil::Img { w: pg.img.w, h: pg.img.h, mode: crate::pil::Mode::L, data: idx.iter().map(|&i| pal[i as usize]).collect() };
                        (codec::encode_png(&g)?, png_ext)
                    }
                    else { (codec::encode_png_indexed(pg.img.w, pg.img.h, &idx, &pal)?, png_ext) }
                }
            } else if o.webp_output { (codec::encode_webp(&pg.img, o.jpegquality as f32, false)?, "webp") }
            else { (page_jpeg(&pg.img, o)?, "jpg") };
            let base = format!("{}{}", stem(name), pg.suffix);
            if o.kindle_scribe && ext == "jpg" && pg.img.h > 1920 {
                let (w, h) = (pg.img.w as i64, pg.img.h as i64);
                let top = pg.img.crop(0, 0, w, 1920);
                let bot = pg.img.crop(0, 1920, w, h);
                let tb = page_jpeg(&top, o)?;
                let bb = page_jpeg(&bot, o)?;
                outs.push(Out { dir: it.dirs.clone(), below: Some((format!("{base}-below.jpg"), bb)), h2: bot.h, ext, name: format!("{base}-above.jpg"), bytes: tb, w: top.w, h: top.h, rotated: pg.rotated, black: pg.black_bg });
            } else {
                let name = if o.kindle_scribe { format!("{base}-whole.{ext}") } else { format!("{base}.{ext}") };
                outs.push(Out { dir: it.dirs.clone(), below: None, h2: 0, ext, name, bytes, w: pg.img.w, h: pg.img.h, rotated: pg.rotated, black: pg.black_bg });
            }
        }
        Ok(outs)
    }).collect();
    prof("pages processed");
    let mut outs: Vec<Out> = vec![];
    for r in results { outs.extend(r?); }
    outs.sort_by(|a, b| walk_key(&a.dir, &a.name).cmp(&walk_key(&b.dir, &b.name)));

    let tomes = chunk_outs(outs, o)?;
    let n_tomes = tomes.len();
    let mut paths: Vec<PathBuf> = vec![];
    for (ti, outs) in tomes.into_iter().enumerate() {
    let tno = if n_tomes > 1 { ti + 1 } else { 0 };
    let suffix = if n_tomes > 1 { format!(" {tno}") } else { String::new() };
    // (cover mỗi tập: KCC vẽ chữ "n/N" bằng font Pillow – chưa tái hiện)
    let mut smartcover = false;
    let cover_bytes = match &cover_img {
        Some(c) => {
            let (mut cv, sm) = page::make_cover(c, o);
            smartcover = sm;
            if tno > 0 { crate::label::draw_tome_label(&mut cv, tno, n_tomes); }
            Some(codec::encode_jpeg(&cv, o.jpegquality)?)
        }
        None => None,
    };
    if o.format == "PDF" {
        let path = out_path(input, o, &suffix, ".pdf");
        let mut title = o.title.clone().unwrap_or_else(|| if input.is_file() { input.file_stem() } else { input.file_name() }.unwrap().to_string_lossy().to_string());
        if n_tomes > 9 { title += &format!(" [{:02}/{:02}]", tno, n_tomes); } else if n_tomes > 1 { title += &format!(" [{}/{}]", tno, n_tomes); }
        let author = o.author.clone().unwrap_or_else(|| "KCC".into());
        let mut pages: Vec<crate::pdfout::PdfPage> = outs.iter().map(|f| crate::pdfout::PdfPage { bytes: &f.bytes, name: &f.name }).collect();
        if smartcover { if let Some(cb) = &cover_bytes { pages.insert(0, crate::pdfout::PdfPage { bytes: cb, name: "cover.jpg" }); } }
        crate::pdfout::write_pdf(&path, &title, &author, &pages)?;
        paths.push(path);
        continue;
    }
    if o.format == "CBZ" {
        let path = out_path(input, o, &suffix, ".cbz");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&path)?);
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        if smartcover { if let Some(cb) = &cover_bytes { z.start_file("##cover.jpg", opt)?; z.write_all(cb)?; } }
        for f in &outs { z.start_file(&rel(&f.dir, &f.name), opt)?; z.write_all(&f.bytes)?; }
        if o.keepcomicinfo != 0 { if let Some(x) = &cinfo { z.start_file("ComicInfo.xml", opt)?; z.write_all(x)?; } }
        z.finish()?;
        paths.push(path);
        continue;
    }
    let ext = if o.profile.contains("Ko") && !o.no_kepub { ".kepub.epub" } else { ".epub" };
    let path = out_path(input, o, &suffix, ext);
    let default_title = if input.is_file() { input.file_stem() } else { input.file_name() }.unwrap().to_string_lossy().to_string();
    let mut meta = cinfo.as_deref().and_then(parse_comicinfo);
    // KCC chỉ ghi nhận volume/number trong nhánh tiêu đề mặc định (và metadatatitle != 2)
    if let Some(m) = meta.as_mut() { if o.metadatatitle == 2 || o.title.is_some() { m.volume.clear(); m.number.clear(); } }
    let mut title = o.title.clone().unwrap_or(default_title);
    let mut authors: Vec<String> = vec![o.author.clone().unwrap_or_else(|| "KCC".into())];
    let is_pdf = input.extension().map(|e| e.eq_ignore_ascii_case("pdf")).unwrap_or(false);
    if is_pdf {
        let (pt, pa) = crate::pdf::pdf_meta(input);
        if o.metadatatitle != 0 && !pt.is_empty() { title = pt; }
        if o.author.is_none() && !pa.is_empty() { authors = vec![pa]; }
    }
    if let Some(m) = &meta {
        if o.metadatatitle == 2 { title = m.title.clone(); }
        else if o.title.is_none() {
            if !m.series.is_empty() { title = m.series.clone(); }
            if !m.volume.is_empty() { title += &format!(" Vol. {:0>2}", m.volume); }
            if !m.number.is_empty() { title += &format!(" #{:0>3}", m.number); }
            if o.metadatatitle == 1 && !m.title.is_empty() { title += &format!(": {}", m.title); }
        }
        if o.author.is_none() && !m.persons.is_empty() { authors = m.persons.clone(); }
    }
    if n_tomes > 9 { title += &format!(" [{:02}/{:02}]", tno, n_tomes); } else if n_tomes > 1 { title += &format!(" [{}/{}]", tno, n_tomes); }
    let mut z = zip::ZipWriter::new(std::fs::File::create(&path)?);
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    // KCC gốc ghi file văn bản ở chế độ text của Python: trên Windows là CRLF (mimetype thì không). Giữ như vậy để giống hệt byte.
    let mut put = |n: &str, b: &[u8]| -> Result<()> {
        z.start_file(n, opt)?;
        let text = cfg!(windows) && n != "mimetype" && [".xml", ".xhtml", ".opf", ".ncx", ".css"].iter().any(|e| n.ends_with(e));
        if text { z.write_all(String::from_utf8_lossy(b).replace("\r\n", "\n").replace('\n', "\r\n").as_bytes())?; } else { z.write_all(b)?; }
        Ok(())
    };
    put("mimetype", b"application/epub+zip")?;
    put("META-INF/container.xml", "<?xml version=\"1.0\"?>\n<container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\">\n<rootfiles>\n<rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/>\n</rootfiles>\n</container>".as_bytes())?;
    let uuid = uuid::Uuid::new_v4().to_string();
    put("OEBPS/content.opf", opf(&outs, &title, &uuid, o, cover_bytes.is_some(), &authors, meta.as_ref(), is_pdf).as_bytes())?;
    let mut chapters = chapter_list(&outs);
    let mut bm: Option<Names> = None;
    if let Some(m) = meta.as_ref().filter(|m| !m.bookmarks.is_empty() && n_tomes == 1) {
        let delta = match o.splitter { 0 => 1, 2 => 2, _ => 0 };
        let (mut ch, mut names) = (vec![], Names::new());
        for (id, t) in &m.bookmarks {
            let mut pid = *id;
            let mut x = 0;
            while x < pid { if outs.get(x).map(|f| f.name.contains("-kcc-b")).unwrap_or(false) { pid += delta; } x += 1; }
            let f = outs.get(pid).ok_or_else(|| anyhow!("ComicInfo bookmark ngoài phạm vi: trang {}", id))?;
            ch.push((f.dir.clone(), f.name.clone()));
            names.insert(f.name.clone(), t.clone());
        }
        chapters = ch;
        bm = Some(names);
    }
    put("OEBPS/toc.ncx", ncx(&chapters, &chapter_names, bm.as_ref(), &title, &uuid, o).as_bytes())?;
    put("OEBPS/nav.xhtml", nav(&chapters, &chapter_names, bm.as_ref(), &title).as_bytes())?;
    put("OEBPS/Text/style.css", css(o).as_bytes())?;
    if let Some(c) = &cover_bytes { put("OEBPS/Images/cover.jpg", c)?; }
    for f in &outs {
        put(&format!("OEBPS/Images/{}", rel(&f.dir, &f.name)), &f.bytes)?;
        if let Some((n, b)) = &f.below { put(&format!("OEBPS/Images/{}", rel(&f.dir, n)), b)?; }
        put(&format!("OEBPS/Text/{}.xhtml", rel(&f.dir, stem(&f.name))), html(f, o).as_bytes())?;
    }
    z.finish()?;
    paths.push(path);
    }
    prof("epub written");
    Ok(paths)
}

fn rel(dir: &[String], name: &str) -> String { if dir.is_empty() { name.to_string() } else { format!("{}/{}", dir.join("/"), name) } }

/// (dir, tên file đầu tiên) của mỗi thư mục có ảnh, theo thứ tự duyệt
fn chapter_list(outs: &[Out]) -> Vec<(Vec<String>, String)> {
    let mut v: Vec<(Vec<String>, String)> = vec![];
    for f in outs { if v.last().map(|l| l.0 != f.dir).unwrap_or(true) { v.push((f.dir.clone(), f.name.clone())); } }
    v
}

fn stem(n: &str) -> &str { n.rsplit_once('.').map(|x| x.0).unwrap_or(n) }

fn css(o: &Opts) -> String {
    let mut s = String::from("@page {\nmargin: 0;\n}\nbody {\ndisplay: block;\nmargin: 0;\npadding: 0;\n}\n");
    if o.kindle_scribe { s += "img {\ndisplay: block;\n}\n"; }
    if o.iskindle && o.panelview {
        s += "#PV {\nposition: absolute;\nwidth: 100%;\nheight: 100%;\ntop: 0;\nleft: 0;\n}\n#PV-T {\ntop: 0;\nwidth: 100%;\nheight: 50%;\n}\n#PV-B {\nbottom: 0;\nwidth: 100%;\nheight: 50%;\n}\n#PV-L {\nleft: 0;\nwidth: 49.5%;\nheight: 100%;\nfloat: left;\n}\n#PV-R {\nright: 0;\nwidth: 49.5%;\nheight: 100%;\nfloat: right;\n}\n#PV-TL {\ntop: 0;\nleft: 0;\nwidth: 49.5%;\nheight: 50%;\nfloat: left;\n}\n#PV-TR {\ntop: 0;\nright: 0;\nwidth: 49.5%;\nheight: 50%;\nfloat: right;\n}\n#PV-BL {\nbottom: 0;\nleft: 0;\nwidth: 49.5%;\nheight: 50%;\nfloat: left;\n}\n#PV-BR {\nbottom: 0;\nright: 0;\nwidth: 49.5%;\nheight: 50%;\nfloat: right;\n}\n.PV-P {\nwidth: 100%;\nheight: 100%;\ntop: 0;\nposition: absolute;\ndisplay: none;\n}\n";
    }
    s
}

fn html(f: &Out, o: &Opts) -> String {
    let extra = if f.black { "background-color:#000000;" } else { "" };
    let (mut fw, mut fh) = (f.w, f.h + f.h2);
    if o.hq { fw = (fw as f64 / 1.5).floor() as usize; fh = (fh as f64 / 1.5).floor() as usize; }
    let mut s = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\">\n<head>\n<title>{}</title>\n<link href=\"{}style.css\" type=\"text/css\" rel=\"stylesheet\"/>\n<meta name=\"viewport\" content=\"width={}, height={}\"/>\n</head>\n<body style=\"{}\">\n<div style=\"text-align:center;\">\n", esc(stem(&f.name)), "../".repeat(f.dir.len()), fw, fh, extra);
    if o.iskindle { s += "<div style=\"display:none;\">.</div>\n"; }
    let up = "../".repeat(f.dir.len() + 1);
    let pf = if f.dir.is_empty() { String::new() } else { format!("{}/", f.dir.join("/")) };
    s += &format!("<img width=\"{}\" height=\"{}\" src=\"{}Images/{}{}\"/>\n", f.w, f.h, up, pf, f.name);
    if let Some((n, _)) = &f.below { s += &format!("<img style=\"top: 1920px\" width=\"{}\" height=\"{}\" src=\"{}Images/{}{}\"/>\n", f.w, f.h2, up, pf, n); }
    s += "</div>\n";
    if o.iskindle && o.panelview {
        let dev = o.size;
        let size = if o.autoscale { let sc = dev.0 as f64 / f.w as f64; (dev.0, (sc * f.h as f64) as usize) } else if o.hq { (f.w, f.h) } else { ((f.w as f64 * 1.5) as usize, (f.h as f64 * 1.5) as usize) };
        let no_h = (size.0 as f64 - dev.0 as f64) < dev.0 as f64 * 0.01;
        let no_v = (size.1 as f64 - dev.1 as f64) < dev.1 as f64 * 0.01;
        let x = (((dev.0 as f64 / 2.0 - size.0 as f64 / 2.0) as i64) as f64 / dev.0 as f64 * 100.0) as i64;
        let y = (((dev.1 as f64 / 2.0 - size.1 as f64 / 2.0) as i64) as f64 / dev.1 as f64 * 100.0) as i64;
        let box_style = |b: &str| -> String { match b {
            "PV-TL" => "position:absolute;left:0;top:0;".into(), "PV-TR" => "position:absolute;right:0;top:0;".into(),
            "PV-BL" => "position:absolute;left:0;bottom:0;".into(), "PV-BR" => "position:absolute;right:0;bottom:0;".into(),
            "PV-T" => format!("position:absolute;top:0;left:{x}%;"), "PV-B" => format!("position:absolute;bottom:0;left:{x}%;"),
            "PV-L" => format!("position:absolute;left:0;top:{y}%;"), _ => format!("position:absolute;right:0;top:{y}%;") } };
        let rot = f.rotated;
        let (order, boxes): (Vec<i32>, Vec<&str>) = if !no_h && !no_v {
            (if rot { if o.righttoleft { vec![1, 3, 2, 4] } else { vec![2, 4, 1, 3] } } else if o.righttoleft { vec![2, 1, 4, 3] } else { vec![1, 2, 3, 4] }, vec!["PV-TL", "PV-TR", "PV-BL", "PV-BR"])
        } else if no_h && !no_v {
            (if rot { if o.righttoleft { vec![1, 2] } else { vec![2, 1] } } else { vec![1, 2] }, vec!["PV-T", "PV-B"])
        } else if !no_h && no_v {
            (if rot { vec![1, 2] } else if o.righttoleft { vec![2, 1] } else { vec![1, 2] }, vec!["PV-L", "PV-R"])
        } else { (vec![], vec![]) };
        s += "<div id=\"PV\">\n";
        for (i, b) in boxes.iter().enumerate() {
            s += &format!("<div id=\"{b}\">\n<a style=\"display:inline-block;width:100%;height:100%;\" class=\"app-amzn-magnify\" data-app-amzn-magnify='{{\"targetId\":\"{b}-P\", \"ordinal\":{}}}'></a>\n</div>\n", order[i]);
        }
        s += "</div>\n";
        for b in &boxes {
            s += &format!("<div class=\"PV-P\" id=\"{b}-P\" style=\"{extra}\">\n<img style=\"{}\" src=\"{}Images/{}{}\" width=\"{}\" height=\"{}\"/>\n</div>\n", box_style(b), up, pf, f.name, size.0, size.1);
        }
    }
    s + "</body>\n</html>\n"
}

type Chapters = [(Vec<String>, String)];
type Names = std::collections::HashMap<String, String>;

fn chapter_titles(ch: &Chapters, names: &Names, bm: Option<&Names>, title: &str) -> Vec<String> {
    if let Some(b) = bm { return ch.iter().map(|(_, n)| b.get(n).cloned().unwrap_or_default()).collect(); }
    // KCC gán lại biến `title` trong vòng lặp: thư mục gốc giữ title hiện tại
    let mut t = title.to_string();
    ch.iter().map(|(d, _)| { if let Some(l) = d.last() { t = names.get(l).cloned().unwrap_or_else(|| l.clone()); } t.clone() }).collect()
}

fn ncx(ch: &Chapters, names: &Names, bm: Option<&Names>, title: &str, uuid: &str, o: &Opts) -> String {
    let mut pts = String::new();
    for ((d, n), t) in ch.iter().zip(chapter_titles(ch, names, bm, title)) {
        let nav_id = if bm.is_some() { format!("Text_{}", rel(d, stem(n)).replace('/', "_")) } else if d.is_empty() { "Text".to_string() } else { format!("Text_{}", d.join("_")) };
        pts += &format!("<navPoint id=\"{}\"><navLabel><text>{}</text></navLabel><content src=\"Text/{}.xhtml\"/></navPoint>\n", nav_id, esc(&t), rel(d, stem(n)));
    }
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ncx version=\"2005-1\" xml:lang=\"{}\" xmlns=\"http://www.daisy.org/z3986/2005/ncx/\">\n<head>\n<meta name=\"dtb:uid\" content=\"urn:uuid:{}\"/>\n<meta name=\"dtb:depth\" content=\"1\"/>\n<meta name=\"dtb:totalPageCount\" content=\"0\"/>\n<meta name=\"dtb:maxPageNumber\" content=\"0\"/>\n<meta name=\"generated\" content=\"true\"/>\n</head>\n<docTitle><text>{}</text></docTitle>\n<navMap>\n{}</navMap>\n</ncx>", o.language, uuid, esc(title), pts)
}

fn nav(ch: &Chapters, names: &Names, bm: Option<&Names>, title: &str) -> String {
    let mk = |t0: &str| -> (String, String) {
        let ts = chapter_titles(ch, names, bm, t0);
        let mut li = String::new();
        for ((d, n), t) in ch.iter().zip(&ts) { li += &format!("<li><a href=\"Text/{}.xhtml\">{}</a></li>\n", rel(d, stem(n)), esc(t)); }
        (li, ts.last().cloned().unwrap_or_else(|| t0.to_string()))
    };
    // KCC gán lại biến `title` ở vòng lặp đầu và dùng tiếp ở vòng page-list
    let (li, last) = mk(title);
    let (li2, _) = mk(&last);
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\">\n<head>\n<title>{}</title>\n<meta charset=\"utf-8\"/>\n</head>\n<body>\n<nav xmlns:epub=\"http://www.idpf.org/2007/ops\" epub:type=\"toc\" id=\"toc\">\n<ol>\n{}</ol>\n</nav>\n<nav epub:type=\"page-list\">\n<ol>\n{}</ol>\n</nav>\n</body>\n</html>", esc(title), li, li2)
}

fn opf(outs: &[Out], title: &str, uuid: &str, o: &Opts, cover: bool, authors: &[String], meta: Option<&Meta>, pdf_in: bool) -> String {
    let mut wm = String::from(if o.vertical4panel { "vertical" } else { "horizontal" });
    wm += if o.invertdirection != o.righttoleft { "-rl" } else { "-lr" };
    let mut s = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package version=\"3.0\" unique-identifier=\"BookID\" xmlns=\"http://www.idpf.org/2007/opf\">\n<metadata xmlns:opf=\"http://www.idpf.org/2007/opf\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\n<dc:title>{}</dc:title>\n<dc:language>{}</dc:language>\n<dc:identifier id=\"BookID\">urn:uuid:{}</dc:identifier>\n<dc:contributor id=\"contributor\">KindleComicConverter-13.0.4</dc:contributor>\n", esc(title), o.language, uuid);
    if let Some(m) = meta { if !m.summary.is_empty() { s += &format!("<dc:description>{}</dc:description>\n", esc(&m.summary)); } }
    for a in authors { s += &format!("<dc:creator>{}</dc:creator>\n", esc(a)); }
    if let Some(m) = meta {
        if !o.iskindle && !m.series.is_empty() {
            s += &format!("<meta property=\"belongs-to-collection\" id=\"c02\">{}</meta>\n<meta refines=\"#c02\" property=\"collection-type\">series</meta>\n", esc(&m.series));
            let gp = if !m.volume.is_empty() && !m.number.is_empty() { Some(format!("{}.{}", m.volume, m.number)) } else if !m.volume.is_empty() { Some(m.volume.clone()) } else if !m.number.is_empty() { Some(m.number.clone()) } else { None };
            if let Some(g) = gp { s += &format!("<meta refines=\"#c02\" property=\"group-position\">{}</meta>\n", esc(&g)); }
        }
    }
    s += &format!("<meta property=\"dcterms:modified\">{}</meta>\n", chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ"));
    if cover { s += "<meta name=\"cover\" content=\"cover\"/>\n"; }
    if o.iskindle && o.profile != "Custom" {
        s += &format!("<meta name=\"fixed-layout\" content=\"true\"/>\n<meta name=\"original-resolution\" content=\"{}x{}\"/>\n<meta name=\"book-type\" content=\"comic\"/>\n<meta name=\"primary-writing-mode\" content=\"{}\"/>\n<meta name=\"zero-gutter\" content=\"true\"/>\n<meta name=\"zero-margin\" content=\"true\"/>\n<meta name=\"ke-border-color\" content=\"#FFFFFF\"/>\n<meta name=\"ke-border-width\" content=\"0\"/>\n<meta name=\"orientation-lock\" content=\"none\"/>\n<meta name=\"region-mag\" content=\"{}\"/>\n", { let r = o.kfx_resolution.unwrap_or(o.size); r.0 }, { let r = o.kfx_resolution.unwrap_or(o.size); r.1 }, wm, if o.kfx { "false" } else { "true" });
    }
    s += "<meta property=\"rendition:spread\">landscape</meta>\n<meta property=\"rendition:layout\">pre-paginated</meta>\n</metadata>\n<manifest>\n<item id=\"ncx\" href=\"toc.ncx\" media-type=\"application/x-dtbncx+xml\"/>\n<item id=\"nav\" href=\"nav.xhtml\" properties=\"nav\" media-type=\"application/xhtml+xml\"/>\n";
    if cover { s += "<item id=\"cover\" href=\"Images/cover.jpg\" media-type=\"image/jpeg\" properties=\"cover-image\"/>\n"; }
    let mut reflist = vec![];
    for f in outs {
        let folder = if f.dir.is_empty() { "Images".to_string() } else { format!("Images/{}", f.dir.join("/")) };
        let uid = format!("{}/{}", folder, stem(&f.name)).replace('/', "_");
        let mt = match f.ext { "png" => "image/png", "gif" => "image/gif", "webp" => "image/webp", _ => "image/jpeg" };
        s += &format!("<item id=\"page_{uid}\" href=\"{}/{}.xhtml\" media-type=\"application/xhtml+xml\"/>\n<item id=\"img_{uid}\" href=\"{}/{}\" media-type=\"{mt}\"/>\n", folder.replacen("Images", "Text", 1), stem(&f.name), folder, f.name);
        if let Some((n, _)) = &f.below {
            s += &format!("<item id=\"img_{}\" href=\"{}/{}\" media-type=\"{mt}\"/>\n", uid.replace("above", "below"), folder, n);
        }
        reflist.push(uid);
    }
    s += "<item id=\"css\" href=\"Text/style.css\" media-type=\"text/css\"/>\n";
    let (dir, mut side) = if o.invertdirection { if o.righttoleft { ("ltr", "left") } else { ("rtl", "right") } } else if o.righttoleft { ("rtl", "right") } else { ("ltr", "left") };
    s += &format!("</manifest>\n<spine page-progression-direction=\"{dir}\" toc=\"ncx\">\n");
    if pdf_in { side = if side == "right" { "left" } else { "right" }; }
    if o.spreadshift { side = if side == "right" { "left" } else { "right" }; }
    let flip = |p: &str| if p == "right" { "left" } else { "right" };
    let mut props: Vec<&str> = vec![];
    for e in &reflist {
        let spread = e.contains("-kcc-a") || e.contains("-kcc-d");
        if o.righttoleft {
            if spread { props.push("center"); side = "right"; }
            else if e.contains("-kcc-b") { props.push("right"); side = "right"; }
            else if e.contains("-kcc-c") { props.push("left"); side = "right"; }
            else { props.push(if side == "right" { "right" } else { "left" }); side = flip(side); }
        } else {
            if spread { props.push("center"); side = "left"; }
            else if e.contains("-kcc-b") { props.push("left"); side = "left"; }
            else if e.contains("-kcc-c") { props.push("right"); side = "left"; }
            else { props.push(if side == "right" { "right" } else { "left" }); side = flip(side); }
        }
    }
    let mut spread_seen = false;
    let mut pside = "left";
    for i in (0..reflist.len()).rev() {
        if !reflist[i].contains("-kcc-x") {
            spread_seen = true;
            pside = if o.righttoleft { "left" } else { "right" };
        } else if spread_seen {
            props[i] = pside;
            pside = flip(pside);
        }
    }
    for (e, p) in reflist.iter().zip(props.iter()) {
        let p = if o.onepagelandscape { "center" } else { p };
        let prop = if o.iskindle { format!("linear=\"yes\" properties=\"page-spread-{p}\"") } else if o.is_kobo { format!("properties=\"rendition:page-spread-{p}\"") } else { String::new() };
        s += &format!("<itemref idref=\"page_{e}\" {prop}/>\n");
    }
    s + "</spine>\n</package>\n"
}

/// `--install-kindlegen`: Windows → winget (Amazon.KindlePreviewer); macOS → Homebrew cask; Linux → không có bản chính thức, in hướng dẫn
pub fn install_kindlegen() -> Result<()> {
    if find_kindlegen().is_some() { println!("kindlegen đã có sẵn, không cần cài."); return Ok(()); }
    let run = |prog: &str, args: &[&str]| -> Result<()> {
        println!("Chạy: {prog} {}", args.join(" "));
        let st = std::process::Command::new(prog).args(args).status().map_err(|e| anyhow!("không chạy được {prog}: {e}"))?;
        if st.success() { Ok(()) } else { Err(anyhow!("{prog} thoát với mã {:?}", st.code())) }
    };
    if cfg!(windows) {
        run("winget", &["install", "--id", "Amazon.KindlePreviewer", "-e", "--accept-package-agreements", "--accept-source-agreements"])?;
    } else if cfg!(target_os = "macos") {
        run("brew", &["install", "--cask", "kindle-previewer"])?;
    } else {
        return Err(anyhow!("Linux: Amazon không phát hành Kindle Previewer/kindlegen cho Linux nên không có gói để cài tự động.\n\
            Cách làm: (1) tự lấy binary `kindlegen` (từ nguồn bạn tin cậy) và đặt vào /usr/local/bin hoặc ~/.local/bin, rồi `chmod +x`; \
            (2) hoặc dùng `-f EPUB`/`-f CBZ` (EPUB gửi được qua Send to Kindle, không cần kindlegen)."));
    }
    match find_kindlegen() {
        Some(p) => { println!("Đã cài xong, kindlegen: {}", p.display()); Ok(()) }
        None => Err(anyhow!("Đã cài Kindle Previewer nhưng chưa tìm thấy kindlegen; mở lại terminal hoặc đặt kindlegen vào PATH rồi thử lại.")),
    }
}

// ---------------------------------------------------------------- dualmetafix (makeMOBIFix)
const PDOC_PROFILES: &[&str] = &["K1","K2","KDX","K34","K57","KPW","KV","KPW34","K810","KO","K11","KPW5","KPW6","K1920","KS1860","KS1920","KS1240","KS1324","KS","KCS","KS3","KSCS"];

fn be32(d: &[u8], o: usize) -> usize { u32::from_be_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]) as usize }
fn put32(d: &mut [u8], o: usize, n: usize) { d[o..o + 4].copy_from_slice(&(n as u32).to_be_bytes()); }

fn exth_params(rec0: &[u8]) -> Result<(usize, usize, usize)> {
    let ebase = 16 + be32(rec0, 20);
    if rec0.get(ebase..ebase + 4) != Some(b"EXTH") { return Err(anyhow!("EXTH tag not found where expected")); }
    Ok((ebase, be32(rec0, ebase + 4), be32(rec0, ebase + 8)))
}

fn del_exth(rec0: &[u8], num: usize) -> Result<Vec<u8>> {
    let (ebase, elen, enum_) = exth_params(rec0)?;
    let rlen = rec0.len();
    let mut idx = ebase + 12;
    for _ in 0..enum_ {
        let (id, size) = (be32(rec0, idx), be32(rec0, idx + 4));
        if id == num {
            let mut n = rec0.to_vec();
            let t = be32(&n, 84); put32(&mut n, 84, t - size);
            n.drain(idx..idx + size);
            put32(&mut n, ebase + 4, elen - size);
            put32(&mut n, ebase + 8, enum_ - 1);
            n.extend(std::iter::repeat(0u8).take(size));
            if n.len() != rlen { return Err(anyhow!("del_exth: incorrect section size change")); }
            return Ok(n);
        }
        idx += size;
    }
    Ok(rec0.to_vec())
}

fn add_exth(rec0: &[u8], num: usize, bytes: &[u8]) -> Result<Vec<u8>> {
    let (ebase, elen, enum_) = exth_params(rec0)?;
    let rlen = rec0.len();
    let nsz = 8 + bytes.len();
    let mut n = rec0[..ebase + 4].to_vec();
    n.extend((( elen + nsz) as u32).to_be_bytes());
    n.extend(((enum_ + 1) as u32).to_be_bytes());
    n.extend((num as u32).to_be_bytes());
    n.extend((nsz as u32).to_be_bytes());
    n.extend(bytes);
    n.extend(&rec0[ebase + 12..]);
    let t = be32(&n, 84); put32(&mut n, 84, t + nsz);
    if n[n.len() - nsz..].iter().any(|&b| b != 0) { return Err(anyhow!("add_exth: trimmed non-null bytes at end of section")); }
    n.truncate(rlen);
    Ok(n)
}

fn read_exth(rec0: &[u8], num: usize) -> Result<Vec<Vec<u8>>> {
    let (ebase, _, mut enum_) = exth_params(rec0)?;
    let mut idx = ebase + 12;
    let mut out = vec![];
    while enum_ > 0 {
        let (id, size) = (be32(rec0, idx), be32(rec0, idx + 4));
        if id == num { out.push(rec0[idx + 8..idx + size].to_vec()); }
        enum_ -= 1; idx += size;
    }
    Ok(out)
}

fn sec_addr(d: &[u8], secno: usize) -> Result<(usize, usize)> {
    let nsec = u16::from_be_bytes([d[76], d[77]]) as usize;
    if secno >= nsec { return Err(anyhow!("requested section number {secno} out of range (nsec={nsec})")); }
    let start = be32(d, 78 + secno * 8);
    let end = if secno == nsec - 1 { d.len() } else { be32(d, 78 + (secno + 1) * 8) };
    Ok((start, end))
}

/// dualmetafix.DualMobiMetaFix: ghi lại EXTH 501 (EBOK/PDOC) và 113 (ASIN = uuid) trong rec0 (và rec KF8 nếu file combo)
pub fn mobi_meta_fix(path: &Path, asin: &[u8], is_pdoc: bool) -> Result<()> {
    let cde: &[u8] = if is_pdoc { b"PDOC" } else { b"EBOK" };
    let mut d = std::fs::read(path)?;
    let fix = |rec0: &[u8]| -> Result<Vec<u8>> {
        let r = del_exth(rec0, 501)?; let r = del_exth(&r, 113)?;
        let r = add_exth(&r, 501, cde)?; add_exth(&r, 113, asin)
    };
    let (s0, e0) = sec_addr(&d, 0)?;
    let orig0 = d[s0..e0].to_vec();
    let new0 = fix(&orig0)?;
    if new0.len() != orig0.len() { return Err(anyhow!("section length change in replacesection")); }
    d[s0..e0].copy_from_slice(&new0);
    if be32(&orig0, 36) != 8 {
        let v121 = read_exth(&orig0, 121)?;
        if let Some(v) = v121.first() {
            let kf8 = be32(v, 0);
            if kf8 != 0xffff_ffff {
                let (s, e) = sec_addr(&d, kf8)?;
                let nk = fix(&d[s..e].to_vec())?;
                if nk.len() != e - s { return Err(anyhow!("section length change in replacesection")); }
                d[s..e].copy_from_slice(&nk);
            }
        }
    }
    std::fs::write(path, d)?;
    Ok(())
}
