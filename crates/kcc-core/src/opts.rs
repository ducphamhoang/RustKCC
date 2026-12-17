//! Profile + options (image.py ProfileData, comic2ebook.checkOptions)
pub fn profile_size(p: &str) -> Option<(usize, usize)> {
    Some(match p {
        "K1" | "K2" => (600, 670),
        "KDX" => (824, 1000),
        "K34" | "K57" | "K810" | "KoMT" => (600, 800),
        "KPW" | "KoA" | "KoN" => (758, 1024),
        "KV" | "KPW34" | "K11" | "KoGHD" | "KoC" | "KoCC" | "1072x1448" => (1072, 1448),
        "KO" | "KoL" | "KoLC" | "1264x1680" => (1264, 1680),
        "KPW5" => (1236, 1648),
        "KPW6" | "KCS" => (1272, 1696),
        "K1920" | "KoF" | "KoS" => (1440, 1920),
        "KS1860" => (1860, 1920),
        "KS1920" => (1920, 1920),
        "KS1240" => (1240, 1860),
        "KS1324" => (1324, 1986),
        "KS" | "1860x2480" => (1860, 2480),
        "KS3" | "KSCS" => (1986, 2648),
        "KoG" => (768, 1024),
        "KoAHD" => (1080, 1440),
        "KoAH2O" => (1080, 1430),
        "KoAO" | "KoE" | "Rmk1" | "Rmk2" | "1404x1872" => (1404, 1872),
        "RmkPP" => (1620, 2160),
        "RmkPPMove" => (954, 1696),
        "1536x2048" => (1536, 2048),
        "1650x2200" => (1650, 2200),
        "2400x3200" => (2400, 3200),
        "OTHER" => (0, 0),
        _ => return None,
    })
}
pub fn is_kindle(p: &str) -> bool {
    matches!(p, "K1"|"K2"|"KDX"|"K34"|"K57"|"KPW"|"KV"|"KPW34"|"K810"|"KO"|"K11"|"KPW5"|"KPW6"|"K1920"|"KS1860"|"KS1920"|"KS1240"|"KS1324"|"KS"|"KCS"|"KS3"|"KSCS")
}

#[derive(Clone, Debug)]
pub struct Opts {
    pub profile: String,
    pub format: String, // EPUB | CBZ
    pub righttoleft: bool,
    pub hq: bool,
    pub upscale: bool,
    pub stretch: bool,
    pub splitter: i32,
    pub cropping: i32,
    pub croppingp: f64,
    pub croppingm: f64,
    pub preservemargin: i32,
    pub gamma: f64,
    pub forcecolor: bool,
    pub webtoon: bool,
    pub autoscale: bool,
    pub legacypanelview: bool,
    pub noautocontrast: bool,
    pub colorautocontrast: bool,
    pub norotate: bool,
    pub rotateright: bool,
    pub rotatefirst: bool,
    pub white_borders: bool,
    pub black_borders: bool,
    pub jpegquality: u8,
    pub title: Option<String>,
    pub author: Option<String>,
    pub language: String,
    pub spreadshift: bool,
    pub onepagelandscape: bool,
    pub invertdirection: bool,
    pub vertical4panel: bool,
    pub no_kepub: bool,
    pub forcepng: bool,
    pub noprocessing: bool,
    pub smartcovercrop: bool,
    pub wallpaper: bool,
    pub ebok: bool,
    pub mobi: bool,
    /// -f KFX: EPUB đặc biệt cho plugin KFX Output của calibre (KCC không tự tạo .kfx)
    pub kfx: bool,
    pub kfx_resolution: Option<(usize, usize)>,
    pub mozjpeg: bool,
    pub tempdir: bool,
    pub legacyextract: bool,
    pub lightnovel: bool,
    pub filefusion: bool,
    pub pnglegacy: bool,
    pub force_png_rgb: bool,
    pub maximizestrips: bool,
    pub coverfill: bool,
    pub customwidth: u32,
    pub customheight: u32,
    pub filename: Option<String>,
    pub pdfwidth: bool,
    pub webp: bool,
    pub keepcomicinfo: i32,
    pub webp_output: bool,
    pub eraserainbow: bool,
    pub batchsplit: i32,
    pub targetsize: Option<u64>,
    pub metadatatitle: i32,
    pub interpanelcrop: i32,
    pub autolevel: bool,
    pub noquantize: bool,
    pub output: Option<String>,
    // dẫn xuất (checkOptions)
    pub panelview: bool,
    pub iskindle: bool,
    pub is_kobo: bool,
    pub kindle_scribe: bool,
    pub size: (usize, usize),
    pub borders_color: Option<&'static str>,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { profile: "KV".into(), format: "Auto".into(), righttoleft: false, hq: false, upscale: false, stretch: false, splitter: 0,
            cropping: 2, croppingp: 1.0, croppingm: 0.0, preservemargin: 0, gamma: 0.0, forcecolor: false, webtoon: false, autoscale: false,
            legacypanelview: false, noautocontrast: false, colorautocontrast: false, norotate: false, rotateright: false, rotatefirst: false,
            white_borders: false, black_borders: false, jpegquality: 0, title: None, author: None, language: "en-US".into(), spreadshift: false,
            onepagelandscape: false, invertdirection: false, vertical4panel: false, no_kepub: false, forcepng: false, noprocessing: false, smartcovercrop: false, wallpaper: false, ebok: false, mobi: false, kfx: false, kfx_resolution: None, mozjpeg: false, tempdir: false, legacyextract: false, lightnovel: false, filefusion: false, pnglegacy: false, force_png_rgb: false, maximizestrips: false, coverfill: false, customwidth: 0, customheight: 0, filename: None, pdfwidth: false, webp: false, keepcomicinfo: 0, webp_output: false, eraserainbow: false, batchsplit: 0, targetsize: None, metadatatitle: 0, interpanelcrop: 0, autolevel: false, noquantize: false, output: None, panelview: true,
            iskindle: false, is_kobo: false, kindle_scribe: false, size: (0, 0), borders_color: None }
    }
}

impl Opts {
    /// comic2ebook.checkOptions (phần cần cho EPUB/CBZ)
    pub fn check(&mut self) -> anyhow::Result<()> {
        if self.format == "PDF-200MB" {
            self.targetsize = Some(195);
            self.format = "PDF".into();
            if self.batchsplit != 2 { self.batchsplit = 1; }
        }
        if self.lightnovel { self.no_kepub = true; }
        let kf7 = matches!(self.profile.as_str(), "K1" | "K2" | "K34" | "KDX");
        self.iskindle = is_kindle(&self.profile);
        self.is_kobo = !self.iskindle;
        if self.format == "Auto" {
            self.format = if kf7 { "CBZ" } else if self.iskindle { "MOBI" } else if self.profile.starts_with("Rmk") { "PDF" } else { "EPUB" }.into();
        }
        if !self.iskindle && self.format == "KFX" { anyhow::bail!("MOBI/Send to Kindle not supported for non-Kindle profiles"); }
        if self.format == "KFX" { self.targetsize = Some(195); self.format = "EPUB".into(); self.kfx = true; self.panelview = false; if self.batchsplit != 2 { self.batchsplit = 1; } }
        if self.format == "MOBI" { self.mobi = true; self.format = "EPUB".into(); if self.batchsplit != 2 { self.batchsplit = 1; } } // dựng EPUB rồi kindlegen; KCC: "Splitting MOBI is not optional"
        if self.format != "EPUB" && self.format != "CBZ" && self.format != "PDF" {
            anyhow::bail!("format {} chưa hỗ trợ (EPUB/CBZ/PDF/MOBI)", self.format);
        }
        self.borders_color = None;
        if self.white_borders { self.borders_color = Some("white"); }
        if self.black_borders { self.borders_color = Some("black"); }
        if kf7 { self.panelview = false; self.hq = false; }
        if !self.hq && !self.autoscale && !self.legacypanelview { self.panelview = false; }
        if self.webtoon {
            self.panelview = false; self.righttoleft = false; self.upscale = false; self.hq = false;
            self.white_borders = true; self.borders_color = Some("white");
        }
        if self.profile == "OTHER" || self.profile.contains('x') && profile_size(&self.profile).is_some() { self.panelview = false; self.hq = false; }
        if self.profile.contains("Ko") { self.panelview = false; self.hq = false; }
        self.size = profile_size(&self.profile).ok_or_else(|| anyhow::anyhow!("profile không hợp lệ: {}", self.profile))?;
        // --customwidth/--customheight: KCC thay profile bằng "Custom" (kích thước tuỳ chỉnh, gamma giữ nguyên);
        // mọi kiểm tra theo tên profile phía sau (jpegquality KS/KCS, KDX CBZ, kindle_scribe) coi như không khớp
        if self.customwidth != 0 || self.customheight != 0 {
            if self.customwidth != 0 { self.size.0 = self.customwidth as usize; }
            if self.customheight != 0 { self.size.1 = self.customheight as usize; }
            self.profile = "Custom".into();
        }
        if self.jpegquality == 0 {
            self.jpegquality = if self.profile.starts_with("KS") || self.profile == "KCS" { 90 } else { 85 };
        }
        if self.profile == "KDX" && self.format == "CBZ" { self.size.1 = 1200; }
        let kindle_azw3 = self.iskindle && (self.format == "EPUB" || self.format == "MOBI");
        self.webp_output = self.format != "PDF" && !kindle_azw3 && self.webp;
        self.kindle_scribe = self.profile.starts_with("KS") && self.iskindle && self.format == "EPUB";
        if self.kindle_scribe { self.size.0 = self.size.0.min(1920); }
        Ok(())
    }
}
