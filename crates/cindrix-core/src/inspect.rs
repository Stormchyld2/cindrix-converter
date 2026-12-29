//! Independent PDF inspection adapter (lopdf based).
//!
//! This parser is independent of Ghostscript: output files are examined with
//! a different implementation than the one that produced them. It is a
//! structural inspector, NOT a PDF/X or PDF/A validator.

use crate::icc;
use crate::types::{BoxRect, Result};
use lopdf::{Dictionary, Document, Object, ObjectId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

pub const MAX_IMAGES_RECORDED: usize = 20_000;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub index: u32,
    pub media: BoxRect,
    pub crop: Option<BoxRect>,
    pub trim: Option<BoxRect>,
    pub bleed: Option<BoxRect>,
    pub art: Option<BoxRect>,
    pub rotate: i64,
    pub user_unit: f64,
    pub annot_subtypes: Vec<String>,
    pub transparency_reasons: Vec<String>,
    pub page_group: bool,
    pub color_spaces: BTreeSet<String>,
    pub spot_names: BTreeSet<String>,
    pub text_buckets: Vec<TextBucket>,
    pub unscanned: Vec<String>,
    pub image_count: u32,
}

impl PageInfo {
    pub fn uses_transparency(&self) -> bool {
        !self.transparency_reasons.is_empty()
    }
    /// Effective crop (CropBox defaults to MediaBox) clipped to the media box.
    pub fn effective_crop(&self) -> BoxRect {
        self.crop.unwrap_or(self.media)
    }
}

/// Text fill-colour classes. See `classify_fill`.
pub const CLASS_K_ONLY: &str = "kOnly";
pub const CLASS_RICH: &str = "richBlack";
pub const CLASS_RGB_BLACK: &str = "rgbBlack";
pub const CLASS_GRAY_BLACK: &str = "grayBlack";
pub const CLASS_COLOR: &str = "color";
pub const CLASS_WHITE: &str = "white";
pub const CLASS_UNKNOWN: &str = "unknown";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextBucket {
    pub class: String,
    /// Effective size in points after text matrix and CTM scaling (rounded to 0.1).
    pub size: f64,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontInfo {
    pub name: String,
    pub subtype: String,
    pub embedded: bool,
    pub subset: bool,
    pub standard14: bool,
    pub pages: Vec<u32>,
    /// Format of the embedded font program (TrueType, OpenType/CFF, Type 1, CID CFF...). None when not embedded.
    #[serde(default)]
    pub font_file: Option<String>,
    /// OS/2 fsType embedding flags of an embedded TrueType/OpenType program. None when the format has no such field
    /// or the table is absent (typical for subsets): the licence is then unknown, not permitted.
    #[serde(default)]
    pub embed_flags: Option<u16>,
}

/// Human description of OS/2 fsType (Microsoft OpenType spec).
pub fn describe_embed_flags(f: u16) -> String {
    let base = if f & 0x0002 != 0 {
        "restricted licence: embedding not permitted"
    } else if f & 0x0004 != 0 {
        "preview & print embedding only"
    } else if f & 0x0008 != 0 {
        "editable embedding"
    } else {
        "installable embedding"
    };
    let mut s = base.to_string();
    if f & 0x0100 != 0 {
        s.push_str("; no subsetting");
    }
    if f & 0x0200 != 0 {
        s.push_str("; bitmap embedding only");
    }
    s
}

pub fn fs_type_of(sfnt: &[u8]) -> Option<u16> {
    if sfnt.len() < 12 || !(sfnt.starts_with(&[0, 1, 0, 0]) || sfnt.starts_with(b"true") || sfnt.starts_with(b"OTTO")) {
        return None;
    }
    let n = u16::from_be_bytes([sfnt[4], sfnt[5]]) as usize;
    for i in 0..n {
        let e = 12 + i * 16;
        let rec = sfnt.get(e..e + 16)?;
        if &rec[0..4] == b"OS/2" {
            let off = u32::from_be_bytes([rec[8], rec[9], rec[10], rec[11]]) as usize;
            let b = sfnt.get(off + 8..off + 10)?;
            return Some(u16::from_be_bytes([b[0], b[1]]));
        }
    }
    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageInfo {
    pub page: u32,
    pub name: String,
    pub width: i64,
    pub height: i64,
    pub bpc: i64,
    pub color_space: String,
    pub filters: Vec<String>,
    pub is_mask: bool,
    pub has_smask: bool,
    /// Effective pixels per inch along the placed width / height.
    pub ppi_x: Option<f64>,
    pub ppi_y: Option<f64>,
    /// Placed rectangle in default user space points [x0, y0, x1, y1] (bounding box of the transformed unit square).
    #[serde(default)]
    pub placed: Option<[f64; 4]>,
    /// Placed width / height in points (length of the transformed unit axes).
    #[serde(default)]
    pub placed_w_pt: Option<f64>,
    #[serde(default)]
    pub placed_h_pt: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputIntentInfo {
    pub subtype: String,
    pub condition_identifier: String,
    pub condition: String,
    pub registry: String,
    pub has_profile: bool,
    pub profile: Option<icc::IccInfo>,
    pub profile_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PdfInspection {
    pub path: String,
    pub size_bytes: u64,
    pub header_version: String,
    pub page_count: u32,
    pub encrypted: bool,
    pub title: Option<String>,
    pub producer: Option<String>,
    pub gts_pdfx_version: Option<String>,
    pub gts_pdfx_conformance: Option<String>,
    pub trapped: Option<String>,
    pub xmp_pdfx_version: Option<String>,
    pub xmp_pdfa_part: Option<String>,
    pub xmp_pdfa_conformance: Option<String>,
    pub output_intents: Vec<OutputIntentInfo>,
    pub pages: Vec<PageInfo>,
    pub fonts: Vec<FontInfo>,
    pub images: Vec<ImageInfo>,
    pub images_truncated: bool,
    pub warnings: Vec<String>,
}

fn num(o: &Object) -> Option<f64> {
    match o {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(r) => Some(*r),
        _ => None,
    }
}

fn r2(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

pub fn text_of(o: &Object) -> Option<String> {
    match o {
        Object::String(b, _) => {
            if b.len() >= 2 && b[0] == 0xFE && b[1] == 0xFF {
                let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
                Some(String::from_utf16_lossy(&u))
            } else {
                Some(String::from_utf8_lossy(b).to_string())
            }
        }
        Object::Name(n) => Some(String::from_utf8_lossy(n).to_string()),
        _ => None,
    }
}

struct Ctx<'a> {
    doc: &'a Document,
}

impl<'a> Ctx<'a> {
    fn deref(&self, o: &'a Object) -> &'a Object {
        self.doc.dereference(o).map(|(_, o)| o).unwrap_or(o)
    }
    fn dict_of(&self, o: &'a Object) -> Option<&'a Dictionary> {
        match self.deref(o) {
            Object::Dictionary(d) => Some(d),
            Object::Stream(s) => Some(&s.dict),
            _ => None,
        }
    }
    fn get(&self, d: &'a Dictionary, k: &[u8]) -> Option<&'a Object> {
        d.get(k).ok().map(|o| self.deref(o))
    }
    fn rect(&self, d: &'a Dictionary, k: &[u8]) -> Option<BoxRect> {
        let a = match self.get(d, k)? {
            Object::Array(a) => a,
            _ => return None,
        };
        if a.len() != 4 {
            return None;
        }
        let v: Vec<f64> = a.iter().filter_map(|o| num(self.deref(o))).collect();
        if v.len() != 4 {
            return None;
        }
        Some([r2(v[0].min(v[2])), r2(v[1].min(v[3])), r2(v[0].max(v[2])), r2(v[1].max(v[3]))])
    }
    /// Inheritable page attribute lookup.
    fn inherited(&self, page: ObjectId, key: &[u8]) -> Option<&'a Object> {
        let mut cur = Some(page);
        let mut guard = 0;
        while let Some(id) = cur {
            guard += 1;
            if guard > 64 {
                return None;
            }
            let d = self.doc.get_dictionary(id).ok()?;
            if let Ok(o) = d.get(key) {
                return Some(self.deref(o));
            }
            cur = d.get(b"Parent").ok().and_then(|p| p.as_reference().ok());
        }
        None
    }
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
enum Fill {
    Gray(f64),
    Rgb(f64, f64, f64),
    Cmyk(f64, f64, f64, f64),
    /// Separation/ICC/DeviceN/Pattern etc. with an optional named interpretation.
    Other(String),
}

fn classify_fill(f: &Fill) -> &'static str {
    const E: f64 = 0.001;
    match f {
        Fill::Gray(g) if *g < E => CLASS_GRAY_BLACK,
        Fill::Gray(g) if *g > 1.0 - E => CLASS_WHITE,
        Fill::Gray(_) => CLASS_COLOR,
        Fill::Rgb(r, g, b) if *r < E && *g < E && *b < E => CLASS_RGB_BLACK,
        Fill::Rgb(r, g, b) if *r > 1.0 - E && *g > 1.0 - E && *b > 1.0 - E => CLASS_WHITE,
        Fill::Rgb(..) => CLASS_COLOR,
        Fill::Cmyk(c, m, y, k) => {
            if *c < E && *m < E && *y < E && *k > E {
                CLASS_K_ONLY
            } else if *c < E && *m < E && *y < E && *k < E {
                CLASS_WHITE
            } else if *k > 0.9 && (*c > E || *m > E || *y > E) {
                CLASS_RICH
            } else {
                CLASS_COLOR
            }
        }
        Fill::Other(_) => CLASS_UNKNOWN,
    }
}

type Mat = [f64; 6];
const IDENT: Mat = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn mul(a: &Mat, b: &Mat) -> Mat {
    // result = a x b (apply a first, then b), PDF row-vector convention
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

struct Scan<'a> {
    ctx: &'a Ctx<'a>,
    page: PageInfo,
    fonts: &'a mut BTreeMap<String, FontInfo>,
    images: &'a mut Vec<ImageInfo>,
    images_truncated: &'a mut bool,
    buckets: BTreeMap<(String, i64), u32>,
    seen_forms: HashSet<ObjectId>,
    warnings: &'a mut Vec<String>,
}

fn color_space_name(ctx: &Ctx, o: &Object, depth: u8, spots: &mut BTreeSet<String>) -> String {
    let o = ctx.deref(o);
    if depth > 4 {
        return "?".into();
    }
    match o {
        Object::Name(n) => String::from_utf8_lossy(n).to_string(),
        Object::Array(a) if !a.is_empty() => {
            let kind = match ctx.deref(&a[0]) {
                Object::Name(n) => String::from_utf8_lossy(n).to_string(),
                _ => return "?".into(),
            };
            match kind.as_str() {
                "ICCBased" => {
                    let n = a
                        .get(1)
                        .and_then(|s| ctx.dict_of(s))
                        .and_then(|d| ctx.get(d, b"N"))
                        .and_then(num)
                        .unwrap_or(0.0) as i64;
                    format!("ICCBased(N={})", n)
                }
                "Separation" => {
                    let name = a.get(1).map(|o| text_of(ctx.deref(o)).unwrap_or_default()).unwrap_or_default();
                    if name != "None" {
                        spots.insert(name.clone());
                    }
                    format!("Separation({})", name)
                }
                "DeviceN" => {
                    let names: Vec<String> = match a.get(1).map(|o| ctx.deref(o)) {
                        Some(Object::Array(n)) => n.iter().filter_map(|x| text_of(ctx.deref(x))).collect(),
                        _ => vec![],
                    };
                    for n in &names {
                        if n != "None" && !["Cyan", "Magenta", "Yellow", "Black"].contains(&n.as_str()) {
                            spots.insert(n.clone());
                        }
                    }
                    format!("DeviceN({})", names.join(","))
                }
                "Indexed" | "I" => {
                    let base = a.get(1).map(|o| color_space_name(ctx, o, depth + 1, spots)).unwrap_or_default();
                    format!("Indexed({})", base)
                }
                other => other.to_string(),
            }
        }
        _ => "?".into(),
    }
}

fn is_black_separation(name: &str) -> bool {
    name == "Separation(Black)"
}

impl<'a> Scan<'a> {
    fn resolve_cs(&mut self, res: Option<&'a Dictionary>, name: &[u8]) -> String {
        let n = String::from_utf8_lossy(name).to_string();
        if ["DeviceGray", "DeviceRGB", "DeviceCMYK", "Pattern", "G", "RGB", "CMYK"].contains(&n.as_str()) {
            return match n.as_str() {
                "G" => "DeviceGray".into(),
                "RGB" => "DeviceRGB".into(),
                "CMYK" => "DeviceCMYK".into(),
                _ => n,
            };
        }
        if let Some(r) = res {
            if let Some(cs) = self.ctx.get(r, b"ColorSpace").and_then(|o| self.ctx.dict_of(o)) {
                if let Some(o) = cs.get(name).ok() {
                    let mut spots = std::mem::take(&mut self.page.spot_names);
                    let s = color_space_name(self.ctx, o, 0, &mut spots);
                    self.page.spot_names = spots;
                    return s;
                }
            }
        }
        format!("?{}", n)
    }

    fn note_cs(&mut self, cs: &str) {
        self.page.color_spaces.insert(cs.to_string());
    }

    fn scan_stream(&mut self, content: &[u8], res: Option<&'a Dictionary>, base: Mat, depth: u8) {
        let ops = match lopdf::content::Content::decode(content) {
            Ok(c) => c.operations,
            Err(_) => {
                self.warnings.push(format!("p{}: content stream could not be parsed", self.page.index));
                self.page.unscanned.push("content stream parse error".into());
                return;
            }
        };
        let mut ctm = base;
        let mut stack: Vec<(Mat, Fill, Fill, f64, i64)> = vec![];
        let mut fill = Fill::Gray(0.0);
        let mut stroke = Fill::Gray(0.0);
        let mut tm: Mat = IDENT;
        let mut font_size = 0.0f64;
        let mut render_mode = 0i64;
        let mut fill_cs_name = "DeviceGray".to_string();
        let mut stroke_cs_name = "DeviceGray".to_string();
        let f = |o: &Object| num(o).unwrap_or(0.0);
        for op in ops {
            let a = &op.operands;
            match op.operator.as_str() {
                "q" => stack.push((ctm, fill.clone(), stroke.clone(), font_size, render_mode)),
                "Q" => {
                    if let Some((m, fl, st, fs, rm)) = stack.pop() {
                        ctm = m;
                        fill = fl;
                        stroke = st;
                        font_size = fs;
                        render_mode = rm;
                    }
                }
                "cm" if a.len() == 6 => {
                    let m = [f(&a[0]), f(&a[1]), f(&a[2]), f(&a[3]), f(&a[4]), f(&a[5])];
                    ctm = mul(&m, &ctm);
                }
                "g" if a.len() == 1 => {
                    fill = Fill::Gray(f(&a[0]));
                    self.note_cs("DeviceGray");
                }
                "G" if a.len() == 1 => {
                    stroke = Fill::Gray(f(&a[0]));
                    self.note_cs("DeviceGray");
                }
                "rg" if a.len() == 3 => {
                    fill = Fill::Rgb(f(&a[0]), f(&a[1]), f(&a[2]));
                    self.note_cs("DeviceRGB");
                }
                "RG" if a.len() == 3 => {
                    stroke = Fill::Rgb(f(&a[0]), f(&a[1]), f(&a[2]));
                    self.note_cs("DeviceRGB");
                }
                "k" if a.len() == 4 => {
                    fill = Fill::Cmyk(f(&a[0]), f(&a[1]), f(&a[2]), f(&a[3]));
                    self.note_cs("DeviceCMYK");
                }
                "K" if a.len() == 4 => {
                    stroke = Fill::Cmyk(f(&a[0]), f(&a[1]), f(&a[2]), f(&a[3]));
                    self.note_cs("DeviceCMYK");
                }
                "cs" | "CS" if a.len() == 1 => {
                    let name = match &a[0] {
                        Object::Name(n) => n.clone(),
                        _ => vec![],
                    };
                    let cs = self.resolve_cs(res, &name);
                    self.note_cs(&cs);
                    // initial colour of a newly selected space
                    let init = match cs.as_str() {
                        "DeviceGray" => Fill::Gray(0.0),
                        "DeviceRGB" => Fill::Rgb(0.0, 0.0, 0.0),
                        "DeviceCMYK" => Fill::Cmyk(0.0, 0.0, 0.0, 1.0),
                        s => Fill::Other(s.to_string()),
                    };
                    if op.operator == "cs" {
                        fill = init;
                        fill_cs_name = cs;
                    } else {
                        stroke = init;
                        stroke_cs_name = cs;
                    }
                }
                "sc" | "scn" | "SC" | "SCN" => {
                    let is_fill = op.operator.starts_with('s');
                    let csn = if is_fill { fill_cs_name.clone() } else { stroke_cs_name.clone() };
                    let nums: Vec<f64> = a.iter().filter_map(num).collect();
                    let newc = match (csn.as_str(), nums.len()) {
                        ("DeviceGray", 1) => Fill::Gray(nums[0]),
                        ("DeviceRGB", 3) => Fill::Rgb(nums[0], nums[1], nums[2]),
                        ("DeviceCMYK", 4) => Fill::Cmyk(nums[0], nums[1], nums[2], nums[3]),
                        (s, 1) if is_black_separation(s) && nums[0] > 0.0 => Fill::Cmyk(0.0, 0.0, 0.0, nums[0]),
                        (s, _) => Fill::Other(s.to_string()),
                    };
                    if is_fill {
                        fill = newc
                    } else {
                        stroke = newc
                    }
                }
                "BT" => tm = IDENT,
                "Tm" if a.len() == 6 => tm = [f(&a[0]), f(&a[1]), f(&a[2]), f(&a[3]), f(&a[4]), f(&a[5])],
                "Tf" if a.len() == 2 => font_size = f(&a[1]),
                "Tr" if a.len() == 1 => render_mode = f(&a[0]) as i64,
                "Tj" | "TJ" | "'" | "\"" => {
                    let m = mul(&tm, &ctm);
                    let scale = (m[2] * m[2] + m[3] * m[3]).sqrt();
                    let size = r2((font_size.abs() * scale * 10.0).round() / 10.0);
                    let base_mode = render_mode % 4;
                    if base_mode != 3 {
                        let col = if base_mode == 1 { &stroke } else { &fill };
                        let class = classify_fill(col).to_string();
                        *self.buckets.entry((class, (size * 10.0).round() as i64)).or_insert(0) += 1;
                    }
                }
                "sh" => {
                    if let Some(r) = res {
                        if let (Some(n), Some(sd)) =
                            (a.first().and_then(|o| if let Object::Name(n) = o { Some(n) } else { None }), self.ctx.get(r, b"Shading").and_then(|o| self.ctx.dict_of(o)))
                        {
                            if let Some(s) = sd.get(n).ok().and_then(|o| self.ctx.dict_of(o)) {
                                if let Some(cs) = s.get(b"ColorSpace").ok() {
                                    let mut spots = std::mem::take(&mut self.page.spot_names);
                                    let csn = color_space_name(self.ctx, cs, 0, &mut spots);
                                    self.page.spot_names = spots;
                                    self.note_cs(&csn);
                                }
                            }
                        }
                    }
                }
                "gs" => {
                    if let (Some(r), Some(Object::Name(n))) = (res, a.first()) {
                        if let Some(egs) = self.ctx.get(r, b"ExtGState").and_then(|o| self.ctx.dict_of(o)) {
                            if let Some(g) = egs.get(n).ok().and_then(|o| self.ctx.dict_of(o)) {
                                self.check_gstate(g);
                            }
                        }
                    }
                }
                "Do" => {
                    if let (Some(r), Some(Object::Name(n))) = (res, a.first()) {
                        self.do_xobject(r, n, &ctm, depth);
                    }
                }
                "BI" => {
                    if let Some(Object::Stream(s)) = a.first() {
                        let w = s.dict.get(b"W").ok().and_then(num).unwrap_or(0.0) as i64;
                        let h = s.dict.get(b"H").ok().and_then(num).unwrap_or(0.0) as i64;
                        let (ppi_x, ppi_y) = ppi(w, h, &ctm);
                        self.page.image_count += 1;
                        self.note_cs("inline image");
                        self.push_image(ImageInfo {
                            page: self.page.index,
                            name: "inline".into(),
                            width: w,
                            height: h,
                            bpc: s.dict.get(b"BPC").ok().and_then(num).unwrap_or(0.0) as i64,
                            color_space: "inline".into(),
                            filters: vec![],
                            is_mask: false,
                            has_smask: false,
                            ppi_x,
                            ppi_y,
                            placed: placed_rect(&ctm),
                            placed_w_pt: placed_len(&ctm).0,
                            placed_h_pt: placed_len(&ctm).1,
                        });
                    }
                }
                _ => {}
            }
        }
    }

    fn push_image(&mut self, i: ImageInfo) {
        if self.images.len() < MAX_IMAGES_RECORDED {
            self.images.push(i);
        } else {
            *self.images_truncated = true;
        }
    }

    fn check_gstate(&mut self, g: &'a Dictionary) {
        let ctx = self.ctx;
        for k in [&b"ca"[..], &b"CA"[..]] {
            if let Some(v) = ctx.get(g, k).and_then(num) {
                if v < 0.999 {
                    self.add_trans(format!("constant alpha {}={}", String::from_utf8_lossy(k), v));
                }
            }
        }
        if let Some(bm) = ctx.get(g, b"BM") {
            let name = match bm {
                Object::Name(n) => String::from_utf8_lossy(n).to_string(),
                Object::Array(a) => a.first().and_then(|o| text_of(ctx.deref(o))).unwrap_or_default(),
                _ => String::new(),
            };
            if !name.is_empty() && name != "Normal" && name != "Compatible" {
                self.add_trans(format!("blend mode {}", name));
            }
        }
        match ctx.get(g, b"SMask") {
            Some(Object::Name(n)) if n == b"None" => {}
            Some(Object::Dictionary(_)) | Some(Object::Stream(_)) => self.add_trans("soft mask in ExtGState".into()),
            _ => {}
        }
    }

    fn add_trans(&mut self, r: String) {
        if !self.page.transparency_reasons.contains(&r) {
            self.page.transparency_reasons.push(r);
        }
    }

    fn do_xobject(&mut self, res: &'a Dictionary, name: &[u8], ctm: &Mat, depth: u8) {
        let ctx = self.ctx;
        let Some(xd) = ctx.get(res, b"XObject").and_then(|o| ctx.dict_of(o)) else { return };
        let Some(raw) = xd.get(name).ok() else { return };
        let id = raw.as_reference().ok();
        let obj = ctx.deref(raw);
        let Object::Stream(s) = obj else { return };
        let subtype = ctx.get(&s.dict, b"Subtype").and_then(|o| text_of(o)).unwrap_or_default();
        match subtype.as_str() {
            "Image" => {
                self.page.image_count += 1;
                let d = &s.dict;
                let w = ctx.get(d, b"Width").and_then(num).unwrap_or(0.0) as i64;
                let h = ctx.get(d, b"Height").and_then(num).unwrap_or(0.0) as i64;
                let is_mask = matches!(ctx.get(d, b"ImageMask"), Some(Object::Boolean(true)));
                let bpc = if is_mask { 1 } else { ctx.get(d, b"BitsPerComponent").and_then(num).unwrap_or(0.0) as i64 };
                let mut spots = std::mem::take(&mut self.page.spot_names);
                let cs = if is_mask {
                    "ImageMask".to_string()
                } else {
                    d.get(b"ColorSpace").ok().map(|o| color_space_name(ctx, o, 0, &mut spots)).unwrap_or_else(|| "?".into())
                };
                self.page.spot_names = spots;
                if !is_mask {
                    self.note_cs(&cs);
                }
                let filters = match ctx.get(d, b"Filter") {
                    Some(Object::Name(n)) => vec![String::from_utf8_lossy(n).to_string()],
                    Some(Object::Array(a)) => a.iter().filter_map(|o| text_of(ctx.deref(o))).collect(),
                    _ => vec![],
                };
                let has_smask = ctx.get(d, b"SMask").is_some_and(|o| !matches!(o, Object::Name(_)));
                if has_smask {
                    self.add_trans("image with soft mask".into());
                }
                let (ppi_x, ppi_y) = ppi(w, h, ctm);
                self.push_image(ImageInfo {
                    page: self.page.index,
                    name: String::from_utf8_lossy(name).to_string(),
                    width: w,
                    height: h,
                    bpc,
                    color_space: cs,
                    filters,
                    is_mask,
                    has_smask,
                    ppi_x,
                    ppi_y,
                    placed: placed_rect(ctm),
                    placed_w_pt: placed_len(ctm).0,
                    placed_h_pt: placed_len(ctm).1,
                });
            }
            "Form" => {
                if depth >= 8 {
                    self.page.unscanned.push("form nesting deeper than 8".into());
                    return;
                }
                if let Some(i) = id {
                    // A form may legitimately be drawn at different matrices;
                    // only prevent infinite recursion (cycle) here.
                    if self.seen_forms.contains(&i) {
                        return;
                    }
                    self.seen_forms.insert(i);
                }
                if let Some(g) = ctx.get(&s.dict, b"Group").and_then(|o| ctx.dict_of(o)) {
                    if ctx.get(g, b"S").and_then(text_of).as_deref() == Some("Transparency") {
                        // group alone is not an effect, record for info
                        self.page.unscanned.retain(|x| x != "form transparency group");
                    }
                }
                let m = ctx
                    .get(&s.dict, b"Matrix")
                    .and_then(|o| if let Object::Array(a) = o { Some(a) } else { None })
                    .map(|a| {
                        let v: Vec<f64> = a.iter().map(|x| num(ctx.deref(x)).unwrap_or(0.0)).collect();
                        if v.len() == 6 { [v[0], v[1], v[2], v[3], v[4], v[5]] } else { IDENT }
                    })
                    .unwrap_or(IDENT);
                let new_ctm = mul(&m, ctm);
                let fres = ctx.get(&s.dict, b"Resources").and_then(|o| ctx.dict_of(o)).or(Some(res));
                if let Ok(data) = s.decompressed_content() {
                    self.scan_stream(&data, fres, new_ctm, depth + 1);
                } else {
                    self.page.unscanned.push("form XObject stream undecodable".into());
                }
                if let Some(i) = id {
                    self.seen_forms.remove(&i);
                }
            }
            _ => {}
        }
    }
}

fn placed_rect(m: &Mat) -> Option<[f64; 4]> {
    let pts = [(m[4], m[5]), (m[0] + m[4], m[1] + m[5]), (m[2] + m[4], m[3] + m[5]), (m[0] + m[2] + m[4], m[1] + m[3] + m[5])];
    if pts.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) {
        return None;
    }
    let x0 = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let x1 = pts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let y0 = pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let y1 = pts.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    Some([r2(x0), r2(y0), r2(x1), r2(y1)])
}

fn placed_len(m: &Mat) -> (Option<f64>, Option<f64>) {
    let w = (m[0] * m[0] + m[1] * m[1]).sqrt();
    let h = (m[2] * m[2] + m[3] * m[3]).sqrt();
    (Some(r2(w)).filter(|_| w > 1e-6), Some(r2(h)).filter(|_| h > 1e-6))
}

fn ppi(w: i64, h: i64, ctm: &Mat) -> (Option<f64>, Option<f64>) {
    let wpt = (ctm[0] * ctm[0] + ctm[1] * ctm[1]).sqrt();
    let hpt = (ctm[2] * ctm[2] + ctm[3] * ctm[3]).sqrt();
    let px = if wpt > 1e-6 && w > 0 { Some(r2(w as f64 / (wpt / 72.0))) } else { None };
    let py = if hpt > 1e-6 && h > 0 { Some(r2(h as f64 / (hpt / 72.0))) } else { None };
    (px, py)
}

const STD14: &[&str] = &[
    "Courier", "Courier-Bold", "Courier-Oblique", "Courier-BoldOblique", "Helvetica", "Helvetica-Bold", "Helvetica-Oblique",
    "Helvetica-BoldOblique", "Times-Roman", "Times-Bold", "Times-Italic", "Times-BoldItalic", "Symbol", "ZapfDingbats",
];

trait IntoPair {
    fn into_pair(self) -> (Option<String>, Option<u16>);
}
impl IntoPair for (String, Option<u16>) {
    fn into_pair(self) -> (Option<String>, Option<u16>) {
        (Some(self.0), self.1)
    }
}

fn is_subset_name(n: &str) -> bool {
    n.len() > 7 && n.as_bytes()[6] == b'+' && n.as_bytes()[..6].iter().all(|c| c.is_ascii_uppercase())
}

fn collect_fonts(ctx: &Ctx, res: &Dictionary, page: u32, fonts: &mut BTreeMap<String, FontInfo>, seen: &mut HashSet<ObjectId>, depth: u8) {
    if let Some(fd) = ctx.get(res, b"Font").and_then(|o| ctx.dict_of(o)) {
        for (_, v) in fd.iter() {
            let key_id = v.as_reference().ok();
            let Some(d) = ctx.dict_of(v) else { continue };
            let subtype = ctx.get(d, b"Subtype").and_then(text_of).unwrap_or_default();
            let mut base = ctx.get(d, b"BaseFont").and_then(text_of).unwrap_or_else(|| "(unnamed)".into());
            let mut desc_holder = d;
            if subtype == "Type0" {
                if let Some(Object::Array(a)) = ctx.get(d, b"DescendantFonts") {
                    if let Some(dd) = a.first().and_then(|o| ctx.dict_of(o)) {
                        desc_holder = dd;
                    }
                }
            }
            let embedded = if subtype == "Type3" {
                true
            } else if let Some(desc) = ctx.get(desc_holder, b"FontDescriptor").and_then(|o| ctx.dict_of(o)) {
                desc.has(b"FontFile") || desc.has(b"FontFile2") || desc.has(b"FontFile3")
            } else {
                false
            };
            if base == "(unnamed)" {
                if let Some(n) = ctx.get(desc_holder, b"BaseFont").and_then(text_of) {
                    base = n;
                }
            }
            let (font_file, embed_flags) = if subtype == "Type3" || !embedded {
                (None, None)
            } else if let Some(desc) = ctx.get(desc_holder, b"FontDescriptor").and_then(|o| ctx.dict_of(o)) {
                let prog = |k: &[u8]| desc.get(k).ok().map(|o| ctx.deref(o)).and_then(|o| if let Object::Stream(st) = o { Some(st) } else { None });
                if let Some(st) = prog(b"FontFile2") {
                    ("TrueType".to_string(), st.decompressed_content().ok().and_then(|d| fs_type_of(&d))).into_pair()
                } else if let Some(st) = prog(b"FontFile3") {
                    let sub = ctx.get(&st.dict, b"Subtype").and_then(text_of).unwrap_or_default();
                    let flags = if sub == "OpenType" { st.decompressed_content().ok().and_then(|d| fs_type_of(&d)) } else { None };
                    (Some(if sub.is_empty() { "CFF".to_string() } else { sub }), flags)
                } else if prog(b"FontFile").is_some() {
                    (Some("Type 1".to_string()), None)
                } else {
                    (None, None)
                }
            } else {
                (None, None)
            };
            let std14 = STD14.contains(&base.as_str()) && !embedded;
            let key = format!("{}|{}|{}", base, subtype, embedded);
            if let Some(i) = key_id {
                if !seen.insert(i) {
                    if let Some(f) = fonts.get_mut(&key) {
                        if !f.pages.contains(&page) {
                            f.pages.push(page);
                        }
                    }
                    continue;
                }
            }
            let e = fonts.entry(key).or_insert(FontInfo {
                name: base.clone(),
                subtype,
                embedded,
                subset: is_subset_name(&base),
                standard14: std14,
                pages: vec![],
                font_file,
                embed_flags,
            });
            if !e.pages.contains(&page) {
                e.pages.push(page);
            }
        }
    }
    if depth < 6 {
        if let Some(xd) = ctx.get(res, b"XObject").and_then(|o| ctx.dict_of(o)) {
            for (_, v) in xd.iter() {
                if let Some(Object::Stream(s)) = Some(ctx.deref(v)) {
                    if ctx.get(&s.dict, b"Subtype").and_then(text_of).as_deref() == Some("Form") {
                        if let Some(r) = ctx.get(&s.dict, b"Resources").and_then(|o| ctx.dict_of(o)) {
                            if let Some(i) = v.as_reference().ok() {
                                if !seen.insert(i) {
                                    continue;
                                }
                            }
                            collect_fonts(ctx, r, page, fonts, seen, depth + 1);
                        }
                    }
                }
            }
        }
    }
}

fn xmp_value(xmp: &str, tag: &str) -> Option<String> {
    // handles <ns:tag>value</ns:tag> and ns:tag="value"
    let open = format!(":{}>", tag);
    if let Some(i) = xmp.find(&open) {
        let rest = &xmp[i + open.len()..];
        return rest.find('<').map(|e| rest[..e].trim().to_string());
    }
    for q in ['"', '\''] {
        let attr = format!(":{}={}", tag, q);
        if let Some(i) = xmp.find(&attr) {
            let rest = &xmp[i + attr.len()..];
            if let Some(e) = rest.find(q) {
                return Some(rest[..e].to_string());
            }
        }
    }
    None
}

/// Inspect a PDF. Content streams are scanned; heavy image/font stream bodies
/// are dropped at load time to bound memory on very large files.
pub fn inspect_pdf(path: &Path) -> Result<PdfInspection> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Cannot read {}: {}", path.display(), e))?;
    let mut head = [0u8; 1024];
    {
        use std::io::Read;
        let mut f = std::fs::File::open(path).map_err(|e| format!("Cannot open {}: {}", path.display(), e))?;
        let n = f.read(&mut head).map_err(|e| e.to_string())?;
        if !head[..n].windows(5).any(|w| w == b"%PDF-") {
            return Err("Not a PDF file (no %PDF- header).".into());
        }
    }
    let doc = match Document::load_with_options(path, lopdf::LoadOptions { filter: Some(drop_heavy_streams), ..Default::default() }) {
        Ok(d) => d,
        Err(e) => {
            let raw_has_encrypt = std::fs::read(path).map(|b| b.windows(8).any(|w| w == b"/Encrypt")).unwrap_or(false);
            if raw_has_encrypt {
                return Err(format!("Encrypted/protected PDF cannot be processed ({e})."));
            }
            return Err(format!("PDF is corrupt or unreadable: {e}"));
        }
    };
    if doc.trailer.has(b"Encrypt") {
        return Err("Encrypted/protected PDF is not supported; remove protection first.".into());
    }
    inspect_document(&doc, path, meta.len())
}

fn drop_heavy_streams(id: ObjectId, o: &mut Object) -> Option<(ObjectId, Object)> {
    if let Object::Stream(s) = o {
        let heavy = s.dict.get(b"Subtype").ok().is_some_and(|v| matches!(v, Object::Name(n) if n == b"Image"))
            || s.dict.has(b"Length1")
            || s.dict.get(b"Subtype").ok().is_some_and(|v| matches!(v, Object::Name(n) if n == b"Type1C" || n == b"CIDFontType0C" || n == b"OpenType"));
        if heavy {
            s.content = Vec::new();
        }
    }
    Some((id, o.clone()))
}

pub fn inspect_document(doc: &Document, path: &Path, size: u64) -> Result<PdfInspection> {
    let ctx = Ctx { doc };
    let mut out = PdfInspection {
        path: path.display().to_string(),
        size_bytes: size,
        header_version: doc.version.clone(),
        ..Default::default()
    };
    let pages = doc.get_pages();
    out.page_count = pages.len() as u32;
    if pages.is_empty() {
        return Err("PDF contains no pages.".into());
    }
    // Info dictionary
    if let Ok(info) = doc.trailer.get(b"Info").and_then(|o| doc.dereference(o)).map(|(_, o)| o) {
        if let Some(d) = ctx.dict_of(info) {
            let s = |k: &[u8]| ctx.get(d, k).and_then(text_of);
            out.title = s(b"Title");
            out.producer = s(b"Producer");
            out.gts_pdfx_version = s(b"GTS_PDFXVersion");
            out.gts_pdfx_conformance = s(b"GTS_PDFXConformance");
            out.trapped = s(b"Trapped");
        }
    }
    if let Ok(cat) = doc.catalog() {
        // XMP
        if let Some(Object::Stream(s)) = cat.get(b"Metadata").ok().map(|o| ctx.deref(o)) {
            if let Ok(data) = s.decompressed_content() {
                let xmp = String::from_utf8_lossy(&data).to_string();
                out.xmp_pdfx_version = xmp_value(&xmp, "GTS_PDFXVersion");
                out.xmp_pdfa_part = xmp_value(&xmp, "part");
                out.xmp_pdfa_conformance = xmp_value(&xmp, "conformance");
            }
        }
        // Output intents
        if let Some(Object::Array(a)) = ctx.get(cat, b"OutputIntents") {
            for oi in a {
                let Some(d) = ctx.dict_of(oi) else { continue };
                let t = |k: &[u8]| ctx.get(d, k).and_then(text_of).unwrap_or_default();
                let mut info = OutputIntentInfo {
                    subtype: t(b"S"),
                    condition_identifier: t(b"OutputConditionIdentifier"),
                    condition: t(b"OutputCondition"),
                    registry: t(b"RegistryName"),
                    has_profile: false,
                    profile: None,
                    profile_error: None,
                };
                if let Some(Object::Stream(s)) = d.get(b"DestOutputProfile").ok().map(|o| ctx.deref(o)) {
                    info.has_profile = true;
                    match s.decompressed_content() {
                        Ok(b) => match icc::parse(&b) {
                            Ok(mut i) => {
                                let n = ctx.get(&s.dict, b"N").and_then(num).unwrap_or(0.0) as u8;
                                if n != i.components {
                                    i.warnings.push(format!("Stream /N={} does not match profile components {}", n, i.components));
                                }
                                info.profile = Some(i)
                            }
                            Err(e) => info.profile_error = Some(e),
                        },
                        Err(e) => info.profile_error = Some(format!("profile stream undecodable: {e}")),
                    }
                }
                out.output_intents.push(info);
            }
        }
    }
    let mut fonts: BTreeMap<String, FontInfo> = BTreeMap::new();
    let mut font_seen: HashSet<ObjectId> = HashSet::new();
    let mut images = Vec::new();
    let mut truncated = false;
    let mut warnings = Vec::new();
    for (idx, pid) in pages.iter() {
        let page_dict = doc.get_dictionary(*pid).map_err(|e| format!("page {idx}: {e}"))?;
        let media = ctx
            .inherited(*pid, b"MediaBox")
            .and_then(|o| if let Object::Array(_) = o { Some(o) } else { None })
            .and_then(|o| {
                let mut d = Dictionary::new();
                d.set("X", o.clone());
                ctx.rect(&d, b"X")
            })
            .unwrap_or([0.0, 0.0, 612.0, 792.0]);
        let crop = ctx.inherited(*pid, b"CropBox").and_then(|o| {
            let mut d = Dictionary::new();
            d.set("X", o.clone());
            ctx.rect(&d, b"X")
        });
        let rotate = ctx.inherited(*pid, b"Rotate").and_then(num).unwrap_or(0.0) as i64;
        let mut page = PageInfo {
            index: *idx,
            media,
            crop,
            trim: ctx.rect(page_dict, b"TrimBox"),
            bleed: ctx.rect(page_dict, b"BleedBox"),
            art: ctx.rect(page_dict, b"ArtBox"),
            rotate: ((rotate % 360) + 360) % 360,
            user_unit: ctx.get(page_dict, b"UserUnit").and_then(num).unwrap_or(1.0),
            ..Default::default()
        };
        if let Some(g) = ctx.get(page_dict, b"Group").and_then(|o| ctx.dict_of(o)) {
            if ctx.get(g, b"S").and_then(text_of).as_deref() == Some("Transparency") {
                page.page_group = true;
            }
        }
        if let Some(Object::Array(a)) = ctx.get(page_dict, b"Annots") {
            for an in a {
                if let Some(d) = ctx.dict_of(an) {
                    page.annot_subtypes.push(ctx.get(d, b"Subtype").and_then(text_of).unwrap_or_else(|| "?".into()));
                }
            }
        }
        let res_obj = ctx.inherited(*pid, b"Resources");
        let res = res_obj.and_then(|o| ctx.dict_of(o));
        if let Some(r) = res {
            collect_fonts(&ctx, r, *idx, &mut fonts, &mut font_seen, 0);
        }
        let content = doc.get_page_content(*pid);
        let mut scan = Scan {
            ctx: &ctx,
            page,
            fonts: &mut fonts,
            images: &mut images,
            images_truncated: &mut truncated,
            buckets: BTreeMap::new(),
            seen_forms: HashSet::new(),
            warnings: &mut warnings,
        };
        let _ = &scan.fonts;
        let user_unit = scan.page.user_unit;
        scan.scan_stream(&content, res, [user_unit, 0.0, 0.0, user_unit, 0.0, 0.0], 0);
        // tiling patterns are not scanned
        if let Some(r) = res {
            if ctx.get(r, b"Pattern").and_then(|o| ctx.dict_of(o)).is_some_and(|p| !p.is_empty()) {
                scan.page.unscanned.push("pattern resources not scanned".into());
            }
        }
        let mut page = scan.page;
        page.text_buckets = scan
            .buckets
            .into_iter()
            .map(|((class, s), count)| TextBucket { class, size: s as f64 / 10.0, count })
            .collect();
        out.pages.push(page);
    }
    out.fonts = fonts.into_values().collect();
    out.images = images;
    out.images_truncated = truncated;
    out.warnings = warnings;
    Ok(out)
}

/// Rewrite page boxes in `path` in place (atomic by caller). `edits[i]` is the
/// complete box set to write for page i+1; `None` entries are removed.
/// Used only after Ghostscript conversion to restore verified source geometry.
pub struct BoxEdit {
    pub crop: Option<BoxRect>,
    pub trim: Option<BoxRect>,
    pub bleed: Option<BoxRect>,
    pub art: Option<BoxRect>,
}

pub fn rewrite_boxes(src: &Path, dst: &Path, edits: &[BoxEdit]) -> Result<()> {
    let mut doc = Document::load(src).map_err(|e| format!("box repair: cannot load output: {e}"))?;
    let pages = doc.get_pages();
    if pages.len() != edits.len() {
        return Err(format!("box repair: page count {} != edits {}", pages.len(), edits.len()));
    }
    for ((_, pid), e) in pages.iter().zip(edits.iter()) {
        let d = doc.get_dictionary_mut(*pid).map_err(|e| e.to_string())?;
        let setb = |d: &mut Dictionary, k: &str, v: Option<BoxRect>| match v {
            Some(b) => d.set(k, Object::Array(b.iter().map(|x| Object::Real(*x)).collect())),
            None => {
                d.remove(k.as_bytes());
            }
        };
        setb(d, "CropBox", e.crop);
        setb(d, "TrimBox", e.trim);
        setb(d, "BleedBox", e.bleed);
        setb(d, "ArtBox", e.art);
    }
    let mut f = std::io::BufWriter::new(std::fs::File::create(dst).map_err(|e| e.to_string())?);
    doc.save_to(&mut f).map_err(|e| format!("box repair: cannot save: {e}"))?;
    use std::io::Write;
    f.flush().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod font_tests {
    use super::*;

    fn sfnt(fs_type: u16, with_os2: bool) -> Vec<u8> {
        let mut b = vec![0, 1, 0, 0, 0, if with_os2 { 1 } else { 0 }, 0, 0, 0, 0, 0, 0];
        if with_os2 {
            b.extend_from_slice(b"OS/2");
            b.extend_from_slice(&[0; 4]);
            b.extend_from_slice(&28u32.to_be_bytes()); // offset
            b.extend_from_slice(&16u32.to_be_bytes());
            let mut t = vec![0u8; 16];
            t[8..10].copy_from_slice(&fs_type.to_be_bytes());
            b.extend_from_slice(&t);
        }
        b
    }

    #[test]
    fn reads_fs_type_and_describes_it() {
        assert_eq!(fs_type_of(&sfnt(0, true)), Some(0));
        assert_eq!(fs_type_of(&sfnt(2, true)), Some(2));
        assert_eq!(fs_type_of(&sfnt(0x0104, true)), Some(0x0104));
        assert_eq!(fs_type_of(&sfnt(0, false)), None, "no OS/2 table = unknown, not permitted");
        assert_eq!(fs_type_of(b"not a font at all"), None);
        assert!(describe_embed_flags(0).contains("installable"));
        assert!(describe_embed_flags(2).contains("not permitted"));
        assert!(describe_embed_flags(0x0104).contains("preview & print") && describe_embed_flags(0x0104).contains("no subsetting"));
    }
}
