use clap::Parser;
use kcc_core::{epub, opts::Opts};
use std::path::Path;

/// Rust port của KCC (comic2ebook) — chưa có UI
#[derive(Parser)]
#[command(name = "kcc-cli", version)]
struct A {
    input: Vec<String>,
    /// Cài kindlegen (Windows: winget, macOS: brew; Linux: hướng dẫn) rồi thoát
    #[arg(long = "install-kindlegen")] install_kindlegen: bool,
    #[arg(short = 'p', long, default_value = "KV")] profile: String,
    #[arg(short = 'f', long, default_value = "Auto")] format: String,
    #[arg(short = 'o', long)] output: Option<String>,
    #[arg(short = 't', long)] title: Option<String>,
    #[arg(short = 'a', long)] author: Option<String>,
    #[arg(long, default_value = "en-US")] language: String,
    #[arg(short = 'm', long = "manga-style")] manga: bool,
    #[arg(short = 'q', long)] hq: bool,
    #[arg(short = '2', long = "two-panel")] autoscale: bool,
    #[arg(short = 'w', long)] webtoon: bool,
    #[arg(short = 'u', long)] upscale: bool,
    #[arg(short = 's', long)] stretch: bool,
    #[arg(short = 'r', long, default_value_t = 0)] splitter: i32,
    #[arg(short = 'g', long, default_value_t = 0.0)] gamma: f64,
    #[arg(short = 'c', long, default_value_t = 2)] cropping: i32,
    #[arg(long = "cp", default_value_t = 1.0)] croppingp: f64,
    #[arg(long = "cm", default_value_t = 0.0)] croppingm: f64,
    #[arg(long, default_value_t = 0)] preservemargin: i32,
    #[arg(long)] forcecolor: bool,
    #[arg(long)] noautocontrast: bool,
    #[arg(long)] colorautocontrast: bool,
    #[arg(long)] norotate: bool,
    #[arg(long)] rotateright: bool,
    #[arg(long)] rotatefirst: bool,
    #[arg(long)] whiteborders: bool,
    #[arg(long)] blackborders: bool,
    #[arg(long)] spreadshift: bool,
    #[arg(long)] onepagelandscape: bool,
    #[arg(long)] invertdirection: bool,
    #[arg(long)] vertical4panel: bool,
    #[arg(long)] legacypanelview: bool,
    #[arg(long)] nokepub: bool,
    #[arg(long)] forcepng: bool,
    #[arg(short = 'n', long)] noprocessing: bool,
    #[arg(long)] smartcovercrop: bool,
    #[arg(long)] wallpaper: bool,
    #[arg(long)] lightnovel: bool,
    #[arg(long)] filefusion: bool,
    #[arg(long)] pnglegacy: bool,
    #[arg(long = "force-png-rgb")] force_png_rgb: bool,
    #[arg(long)] mozjpeg: bool,
    #[arg(long)] ebok: bool,
    #[arg(long)] tempdir: bool,
    #[arg(long)] legacyextract: bool,
    #[arg(long)] maximizestrips: bool,
    #[arg(long)] coverfill: bool,
    #[arg(long, default_value_t = 0)] customwidth: u32,
    #[arg(long, default_value_t = 0)] customheight: u32,
    #[arg(long)] filename: Option<String>,
    #[arg(long)] pdfwidth: bool,
    #[arg(long)] webp: bool,
    #[arg(long, default_value_t = 0)] keepcomicinfo: i32,
    #[arg(long)] eraserainbow: bool,
    #[arg(short = 'b', long, default_value_t = 0)] batchsplit: i32,
    #[arg(long = "ts", visible_alias = "targetsize")] targetsize: Option<u64>,
    #[arg(long, default_value_t = 0)] metadatatitle: i32,
    #[arg(long = "interpanelcrop", visible_alias = "ipc", default_value_t = 0)] interpanelcrop: i32,
    #[arg(long)] autolevel: bool,
    #[arg(long)] noquantize: bool,
    #[arg(long = "jpeg-quality", default_value_t = 0)] jpegquality: u8,
}

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    if a.get(1).map(|s| s.as_str()) == Some("dbg") { return dbg(&a); }
    let a = A::parse();
    if a.install_kindlegen { return epub::install_kindlegen(); }
    let mut o = Opts { profile: a.profile, format: a.format, output: a.output, title: a.title, author: a.author, language: a.language,
        righttoleft: a.manga, hq: a.hq, autoscale: a.autoscale, webtoon: a.webtoon, upscale: a.upscale, stretch: a.stretch,
        splitter: a.splitter, gamma: a.gamma, cropping: a.cropping, croppingp: a.croppingp, croppingm: a.croppingm,
        preservemargin: a.preservemargin, forcecolor: a.forcecolor, noautocontrast: a.noautocontrast, colorautocontrast: a.colorautocontrast,
        norotate: a.norotate, rotateright: a.rotateright, rotatefirst: a.rotatefirst, white_borders: a.whiteborders, black_borders: a.blackborders,
        spreadshift: a.spreadshift, onepagelandscape: a.onepagelandscape, invertdirection: a.invertdirection, vertical4panel: a.vertical4panel,
        legacypanelview: a.legacypanelview, no_kepub: a.nokepub, forcepng: a.forcepng, noprocessing: a.noprocessing, smartcovercrop: a.smartcovercrop, wallpaper: a.wallpaper, ebok: a.ebok, mozjpeg: a.mozjpeg, tempdir: a.tempdir, legacyextract: a.legacyextract, lightnovel: a.lightnovel, filefusion: a.filefusion, pnglegacy: a.pnglegacy, force_png_rgb: a.force_png_rgb, maximizestrips: a.maximizestrips, coverfill: a.coverfill, customwidth: a.customwidth, customheight: a.customheight, filename: a.filename, pdfwidth: a.pdfwidth, webp: a.webp, keepcomicinfo: a.keepcomicinfo, eraserainbow: a.eraserainbow, batchsplit: a.batchsplit, targetsize: a.targetsize, metadatatitle: a.metadatatitle, interpanelcrop: a.interpanelcrop, autolevel: a.autolevel, noquantize: a.noquantize, jpegquality: a.jpegquality, ..Opts::default() };
    o.check()?;
    if o.filefusion {
        println!("Running Fusion");
        for out in epub::make_fusion(&a.input, &o)? { println!("Output: {}", out.display()); }
        return Ok(());
    }
    for i in &a.input {
        println!("Working on {i}...");
        for out in epub::make_book(Path::new(i), &o)? { println!("Output: {}", out.display()); }
    }
    Ok(())
}

fn dbg(a: &[String]) -> anyhow::Result<()> {
    use kcc_core::{codec, pil};
    let l = codec::load(Path::new(&a[2]))?;
    let mut im = if a[4] == "L" { l.img.to_l() } else { l.img.to_rgb() };
    match a.get(5).map(|s| s.as_str()) {
        Some("lanczos") => im = im.resize(a[6].parse()?, a[7].parse()?, pil::Filter::Lanczos, None),
        Some("fit") => im = pil::fit(&im, (a[6].parse()?, a[7].parse()?), pil::Filter::Lanczos),
        _ => {}
    }
    std::fs::write(&a[3], codec::encode_jpeg(&im, 85)?)?;
    Ok(())
}
