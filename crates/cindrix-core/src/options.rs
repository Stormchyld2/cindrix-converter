//! Conversion options, compatibility rules and Ghostscript argument planning.
//!
//! Incompatible combinations are rejected (fail closed) in the backend; UI
//! disabling is only a convenience. Every flag below was exercised against
//! Ghostscript 10.08.1 (see docs/GHOSTSCRIPT-RESEARCH.md and the
//! integration tests in crates/cindrix-core/tests).

use crate::gs::ps_string;
use crate::icc::IccInfo;
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum OutputStandard {
    Pdf,
    PdfX1a,
    PdfX3,
    #[default]
    PdfX4,
    PdfA1b,
    PdfA2b,
    PdfA3b,
}

impl OutputStandard {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pdf => "PDF (no standard)",
            Self::PdfX1a => "PDF/X-1a:2001",
            Self::PdfX3 => "PDF/X-3:2002",
            Self::PdfX4 => "PDF/X-4",
            Self::PdfA1b => "PDF/A-1b",
            Self::PdfA2b => "PDF/A-2b",
            Self::PdfA3b => "PDF/A-3b",
        }
    }
    pub fn is_x(self) -> bool {
        matches!(self, Self::PdfX1a | Self::PdfX3 | Self::PdfX4)
    }
    pub fn is_a(self) -> bool {
        matches!(self, Self::PdfA1b | Self::PdfA2b | Self::PdfA3b)
    }
    /// Does the standard permit live transparency?
    pub fn allows_transparency(self) -> bool {
        matches!(self, Self::Pdf | Self::PdfX4 | Self::PdfA2b | Self::PdfA3b)
    }
    pub fn gts_pdfx_version(self) -> Option<&'static str> {
        match self {
            Self::PdfX1a => Some("PDF/X-1a:2001"),
            Self::PdfX3 => Some("PDF/X-3:2002"),
            Self::PdfX4 => Some("PDF/X-4"),
            _ => None,
        }
    }
    pub fn max_pdf_version(self) -> Option<&'static str> {
        match self {
            Self::PdfX1a | Self::PdfX3 => Some("1.3"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ColorMode {
    Preserve,
    #[default]
    Cmyk,
    Rgb,
    Gray,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum RenderingIntent {
    #[default]
    Perceptual,
    RelativeColorimetric,
    Saturation,
    AbsoluteColorimetric,
}

impl RenderingIntent {
    pub fn gs_value(self) -> u8 {
        match self {
            Self::Perceptual => 0,
            Self::RelativeColorimetric => 1,
            Self::Saturation => 2,
            Self::AbsoluteColorimetric => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum CompressionPreset {
    /// No downsampling, lossless re-encoding of images (see `quality.rs`).
    #[serde(alias = "lossless")]
    MaximumQuality,
    /// 300 ppi above 450 ppi, JPEG sources stay JPEG, high-quality re-encode (the former "Balanced").
    #[default]
    PrintQuality,
    /// 200 ppi.
    Balanced,
    /// 150 ppi for on-screen reading.
    DigitalPublication,
    /// 100 ppi screen proof; not for print.
    #[serde(alias = "small")]
    ScreenProof,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Downsample {
    #[default]
    Bicubic,
    Average,
    Subsample,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ImageCodec {
    /// Let Ghostscript choose Flate or JPEG per image.
    #[default]
    Auto,
    Flate,
    Jpeg,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ImageClass {
    pub downsample: bool,
    pub resolution: u32,
    /// Only downsample if source ppi > resolution * threshold.
    pub threshold: f32,
    pub method: Downsample,
    pub codec: ImageCodec,
    /// JPEG QFactor (lower = higher quality). 0.15 high, 0.4 medium, 0.76 low.
    pub qfactor: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Compression {
    pub preset: CompressionPreset,
    pub color: ImageClass,
    pub gray: ImageClass,
    pub mono: ImageClass,
}

fn default_min_gray_ppi() -> u32 {
    150
}

impl Compression {
    pub fn for_preset(p: CompressionPreset) -> Compression {
        crate::quality::profile(p).compression
    }
}

impl Default for Compression {
    fn default() -> Self {
        Self::for_preset(CompressionPreset::PrintQuality)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum BlackPreservation {
    /// No K preservation requested.
    #[default]
    Off,
    /// `-dKPreserve=1` (littleCMS PRESERVE_K_ONLY) for CMYK to CMYK.
    KOnly,
    /// `-dKPreserve=2` (PRESERVE_K_PLANE).
    KPlane,
}

/// Reference to a profile in the local library (copied bytes are verified by hash).
/// Library metadata of a registered profile (Package C04). All optional so that older settings/recipes still load.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct IccMeta {
    /// `bundled` (shipped with the app or Ghostscript), `imported` (owner added), `system` (imported from the OS colour folder).
    pub origin: String,
    pub bundled_id: Option<String>,
    /// Human-readable name.
    pub name: String,
    /// ICC device class: prtr, mntr, scnr, spac, abst, link, nmcl.
    pub class: String,
    pub version: String,
    pub intended_use: String,
    pub printing_condition: Option<String>,
    pub source: String,
    pub license: String,
    pub essential: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct IccRef {
    pub path: PathBuf,
    pub sha256: String,
    pub description: String,
    pub color_space: String,
    pub components: u8,
    #[serde(default)]
    pub meta: IccMeta,
}

impl IccRef {
    pub fn from_info(path: PathBuf, i: &IccInfo) -> IccRef {
        IccRef {
            path,
            sha256: i.sha256.clone(),
            description: i.description.clone(),
            color_space: i.color_space.clone(),
            components: i.components,
            meta: IccMeta { origin: "imported".into(), name: i.description.clone(), class: i.class.clone(), version: i.version.clone(), ..Default::default() },
        }
    }
    /// Name to show: the human name, else the embedded description.
    pub fn display_name(&self) -> &str {
        if self.meta.name.is_empty() { &self.description } else { &self.meta.name }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConversionOptions {
    pub standard: OutputStandard,
    pub color_mode: ColorMode,
    /// Destination/output-intent profile.
    /// Optional separate printing condition for the output intent (Package C05). Only meaningful when the content is
    /// converted to grayscale: DeviceGray content is valid under a CMYK (or RGB for PDF/A) output intent, so the
    /// intent profile need not have the content's component count. `icc` stays the content-conversion profile.
    #[serde(default)]
    pub output_intent_icc: Option<IccRef>,
    pub icc: Option<IccRef>,
    /// Profiles assumed for untagged DeviceRGB / DeviceGray / DeviceCMYK source content (R03). None = engine defaults.
    #[serde(default)]
    pub source_rgb_icc: Option<IccRef>,
    #[serde(default)]
    pub source_gray_icc: Option<IccRef>,
    #[serde(default)]
    pub source_cmyk_icc: Option<IccRef>,
    pub rendering_intent: RenderingIntent,
    pub black_point_compensation: bool,
    pub black_preservation: BlackPreservation,
    pub compression: Compression,
    pub embed_all_fonts: bool,
    pub subset_fonts: bool,
    pub preserve_transparency: bool,
    /// dpi used when Ghostscript must rasterise transparency to flatten.
    pub flatten_dpi: u32,
    pub convert_spot_colors: bool,
    /// Maximum total area coverage in percent (e.g. 300). None = do not check.
    pub tac_limit: Option<f32>,
    /// Text at or below this size (pt) must be K-only when checking (printer rule).
    pub small_text_pt: f32,
    pub check_black_text: bool,
    /// Preserve trim & bleed: always on for print standards; the offset is the
    /// owner-configured bleed (inches) used ONLY to reconstruct a TrimBox when
    /// the source has none and `reconstruct_missing_trim` is set.
    pub preserve_trim_bleed: bool,
    pub bleed_inches: f32,
    pub reconstruct_missing_trim: bool,
    /// Strict: any failed/unverified required check makes the job fail.
    pub strict: bool,
    /// Non-strict only: publish an output marked unverified when checks fail.
    pub allow_unverified_output: bool,
    /// Maximum effective resolution (ppi at the placed size) before images are reported; 0 = not checked.
    pub max_effective_ppi_warn: u32,
    /// Minimum effective resolution of colour images (ppi at the placed size); below it the image is reported.
    pub min_effective_ppi_warn: u32,
    /// Minimum effective resolution of grayscale images.
    #[serde(default = "default_min_gray_ppi")]
    pub min_effective_ppi_gray: u32,
    /// Minimum effective resolution of monochrome (1-bit) images; 0 = not checked (no publisher-independent default exists).
    #[serde(default)]
    pub min_effective_ppi_mono: u32,
    /// True when the maximum comes from a publisher requirement (an exceeding image fails the output check);
    /// false = advisory (reported as a warning only).
    #[serde(default)]
    pub max_effective_ppi_enforced: bool,
    /// True when the minimum resolutions are a requirement: an output image below its minimum fails the output check (strict
    /// mode then blocks the output). False = advisory (a warning only). The converter never raises resolution to meet a minimum.
    #[serde(default)]
    pub min_effective_ppi_enforced: bool,
    /// Owner acknowledgement that a font which is not embedded in the source and has no known equivalent may be
    /// replaced by the engine. Without it such a conversion does not start (no silent substitution).
    #[serde(default)]
    pub allow_font_substitution: bool,
    /// Owner-specified page geometry (Package E). Disabled by default: source boxes are preserved.
    #[serde(default)]
    pub geometry: GeometryEdit,
}

impl Default for ConversionOptions {
    fn default() -> Self {
        ConversionOptions {
            standard: OutputStandard::PdfX4,
            color_mode: ColorMode::Cmyk,
            icc: None,
            output_intent_icc: None,
            source_rgb_icc: None,
            source_gray_icc: None,
            source_cmyk_icc: None,
            rendering_intent: RenderingIntent::Perceptual,
            black_point_compensation: true,
            black_preservation: BlackPreservation::KOnly,
            compression: Compression::default(),
            embed_all_fonts: true,
            subset_fonts: true,
            preserve_transparency: true,
            flatten_dpi: 600,
            convert_spot_colors: false,
            tac_limit: None,
            small_text_pt: 12.0,
            check_black_text: true,
            preserve_trim_bleed: true,
            bleed_inches: 0.125,
            reconstruct_missing_trim: false,
            strict: true,
            allow_unverified_output: false,
            max_effective_ppi_warn: 0,
            min_effective_ppi_warn: 150,
            min_effective_ppi_gray: 150,
            min_effective_ppi_mono: 0,
            max_effective_ppi_enforced: false,
            min_effective_ppi_enforced: false,
            allow_font_substitution: false,
            geometry: GeometryEdit::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum Units {
    #[default]
    Inches,
    Millimetres,
    Points,
}

impl Units {
    pub fn to_pt(self, v: f64) -> f64 {
        match self {
            Units::Inches => v * 72.0,
            Units::Millimetres => v * 72.0 / 25.4,
            Units::Points => v,
        }
    }
}

/// What the CropBox is set to. Anything but Keep changes what viewers show (visible-content change, E-authorisation).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum CropTarget {
    #[default]
    Keep,
    Trim,
    Bleed,
}

/// Owner-specified page geometry (Package E). Metadata only: boxes are written, artwork is never scaled, cropped,
/// moved or generated. The MediaBox is never changed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct GeometryEdit {
    pub enabled: bool,
    /// Units of every number below.
    pub units: Units,
    /// Page selection, e.g. "1-3,5,8-". Empty = all pages.
    pub pages: String,
    /// Final trimmed size [width, height] centred on each selected page's visual MediaBox. None = keep source TrimBox.
    pub trim_size: Option<[f64; 2]>,
    /// Shift of the centred trim box [dx, dy] (right/up positive), e.g. for a spine-offset interior.
    pub trim_offset: [f64; 2],
    /// Bleed beyond the trim edge [left, bottom, right, top] used for the BleedBox. None = keep source BleedBox.
    pub bleed: Option<[f64; 4]>,
    pub crop: CropTarget,
    /// Remove an existing ArtBox from the selected pages.
    pub remove_art: bool,
    /// Explicit owner authorisation to change what viewers display (CropBox). Required for crop != Keep.
    pub authorize_visible_change: bool,
}

impl Default for GeometryEdit {
    fn default() -> Self {
        GeometryEdit { enabled: false, units: Units::Inches, pages: String::new(), trim_size: None, trim_offset: [0.0, 0.0], bleed: None, crop: CropTarget::Keep, remove_art: false, authorize_visible_change: false }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub field: String,
    pub message: String,
}

fn c(field: &str, msg: impl Into<String>) -> Conflict {
    Conflict { field: field.into(), message: msg.into() }
}

impl ConversionOptions {
    /// Returns every incompatibility. Empty means the combination is allowed.
    pub fn validate(&self) -> Vec<Conflict> {
        let mut v = Vec::new();
        for (field, want, r) in [("sourceRgbIcc", 3u8, &self.source_rgb_icc), ("sourceGrayIcc", 1u8, &self.source_gray_icc), ("sourceCmykIcc", 4u8, &self.source_cmyk_icc)] {
            if let Some(r) = r {
                if r.components != want {
                    v.push(c(field, format!("The default source profile for this colour space must have {want} components, but '{}' has {}.", r.description, r.components)));
                }
            }
        }
        v.extend(crate::geometry::validate_edit(self));
        let s = self.standard;
        if s.is_x() || s.is_a() {
            if self.icc.is_none() && self.output_intent_icc.is_none() && s.is_x() {
                v.push(c("icc", format!("{} requires an output-intent ICC profile. Import or choose a profile; no default printing condition is invented.", s.label())));
            }
            if self.color_mode == ColorMode::Preserve && s.is_x() {
                v.push(c("colorMode", format!("{} cannot use 'preserve colours': a real conversion to the output condition is required.", s.label())));
            }
        }
        match s {
            OutputStandard::PdfX1a | OutputStandard::PdfX3 => {
                if self.color_mode == ColorMode::Rgb {
                    v.push(c("colorMode", format!("{} does not permit RGB output (CMYK or grayscale only).", s.label())));
                }
            }
            _ => {}
        }
        if let Some(p) = &self.icc {
            let need = match self.color_mode {
                ColorMode::Cmyk => Some(4),
                ColorMode::Rgb => Some(3),
                ColorMode::Gray => Some(1),
                ColorMode::Preserve => None,
            };
            if let Some(n) = need {
                if p.components != n {
                    v.push(c("icc", format!("Profile '{}' has {} components but the selected colour mode needs {}.", p.description, p.components, n)));
                }
            }
        }
        if let Some(oi) = &self.output_intent_icc {
            if !(s.is_x() || s.is_a()) {
                v.push(c("outputIntentIcc", "A separate output-intent profile only applies to PDF/X and PDF/A output."));
            } else if self.color_mode != ColorMode::Gray {
                v.push(c("outputIntentIcc", "A separate output-intent profile is only used when content is converted to grayscale. For CMYK or RGB output the content profile is the output intent: clear the separate output intent."));
            } else {
                let ok_n = match s {
                    OutputStandard::PdfX1a => oi.components == 4,
                    _ => oi.components == 4 || oi.components == 3,
                };
                if !ok_n {
                    v.push(c("outputIntentIcc", format!("{} needs a {} output-intent profile, but '{}' has {} components.", s.label(), if s == OutputStandard::PdfX1a { "CMYK" } else { "CMYK or RGB" }, oi.description, oi.components)));
                }
                if matches!(oi.meta.class.as_str(), "link" | "abst" | "nmcl" | "spac") {
                    v.push(c("outputIntentIcc", format!("'{}' is a '{}' profile and cannot be an output intent.", oi.description, oi.meta.class)));
                }
            }
        }
        if self.preserve_transparency && !s.allows_transparency() {
            v.push(c("preserveTransparency", format!("{} does not permit live transparency; transparency will have to be flattened. Turn off 'Preserve Transparency' to flatten explicitly.", s.label())));
        }
        if s.is_a() && self.color_mode == ColorMode::Gray && self.icc.is_none() && self.output_intent_icc.is_none() {
            v.push(c("icc", "PDF/A with grayscale output needs a gray profile."));
        }
        if s.is_a() && self.icc.is_none() && self.output_intent_icc.is_none() && self.color_mode != ColorMode::Preserve {
            v.push(c("icc", "PDF/A output needs an output-intent ICC profile matching the colour mode."));
        }
        if s.is_a() && self.color_mode == ColorMode::Preserve {
            v.push(c("colorMode", "PDF/A requires device-independent or converted colour; choose RGB, CMYK or Gray with a matching profile."));
        }
        if (s.is_x() || s.is_a()) && !self.embed_all_fonts {
            v.push(c("embedAllFonts", format!("{} requires all fonts to be embedded.", s.label())));
        }
        if self.strict && self.allow_unverified_output {
            v.push(c("allowUnverifiedOutput", "Strict mode cannot be combined with publishing unverified output."));
        }
        if let Some(t) = self.tac_limit {
            if !(100.0..=400.0).contains(&t) {
                v.push(c("tacLimit", "Total area coverage limit must be between 100% and 400%."));
            }
        }
        if self.flatten_dpi < 72 || self.flatten_dpi > 1200 {
            v.push(c("flattenDpi", "Transparency flattening resolution must be 72-1200 dpi."));
        }
        for (n, k) in [("color", &self.compression.color), ("gray", &self.compression.gray), ("mono", &self.compression.mono)] {
            if k.downsample && !(36..=2400).contains(&k.resolution) {
                v.push(c("compression", format!("{n} image resolution must be 36-2400 ppi.")));
            }
            if k.threshold < 1.0 || k.threshold > 10.0 {
                v.push(c("compression", format!("{n} downsample threshold must be 1.0-10.0.")));
            }
        }
        if self.preserve_trim_bleed && self.reconstruct_missing_trim && !(0.0..=2.0).contains(&self.bleed_inches) {
            v.push(c("bleedInches", "Bleed offset must be between 0 and 2 inches."));
        }
        v
    }
}

/// Fully planned invocation (pure function of options + paths; unit tested).
#[derive(Debug, Clone)]
pub struct Plan {
    pub args: Vec<OsString>,
    pub prefix_ps: String,
    pub prefix_name: &'static str,
    pub effective_compat: String,
    pub flattens: bool,
}

pub struct PlanPaths<'a> {
    pub input: &'a Path,
    pub output: &'a Path,
    /// Directory (ASCII-safe temp) holding `profile.icc` and the prefix file.
    pub job_dir: &'a Path,
    pub prefix_file: &'a Path,
    pub profile_copy: Option<&'a Path>,
    /// Staged copy of the separate output-intent profile, when one is selected (otherwise `profile_copy` is the intent).
    pub intent_copy: Option<&'a Path>,
    /// Staged ASCII-path copies of the default source profiles: (Ghostscript switch, path).
    pub source_profiles: &'a [(&'static str, PathBuf)],
    pub title: &'a str,
}

fn d(name: &str, v: impl std::fmt::Display) -> OsString {
    OsString::from(format!("-d{}={}", name, v))
}
fn s(name: &str, v: impl std::fmt::Display) -> OsString {
    OsString::from(format!("-s{}={}", name, v))
}

pub fn filter_name(c: ImageCodec) -> &'static str {
    match c {
        ImageCodec::Auto => "/FlateEncode",
        ImageCodec::Flate => "/FlateEncode",
        ImageCodec::Jpeg => "/DCTEncode",
    }
}

fn dsm(m: Downsample) -> &'static str {
    match m {
        Downsample::Bicubic => "/Bicubic",
        Downsample::Average => "/Average",
        Downsample::Subsample => "/Subsample",
    }
}

pub fn build_plan(o: &ConversionOptions, p: &PlanPaths) -> Plan {
    let std = o.standard;
    let mut a: Vec<OsString> = vec![
        "-dBATCH".into(),
        "-dNOPAUSE".into(),
        "-dSAFER".into(),
        "-sDEVICE=pdfwrite".into(),
        // geometry/orientation: never let the engine crop to another box or auto-rotate
        "-dUseMediaBox".into(),
        "-dAutoRotatePages=/None".into(),
        d("DetectDuplicateImages", "true"),
        d("EmbedAllFonts", o.embed_all_fonts),
        d("SubsetFonts", o.subset_fonts),
        d("MaxSubsetPct", 100),
        d("CannotEmbedFontPolicy", if o.strict { "/Error" } else { "/Warning" }),
    ];
    // output file
    let mut of = OsString::from("-sOutputFile=");
    of.push(p.output);
    a.push(of);

    // colour
    let strategy = match o.color_mode {
        ColorMode::Preserve => "LeaveColorUnchanged",
        ColorMode::Cmyk => "CMYK",
        ColorMode::Rgb => "RGB",
        ColorMode::Gray => "Gray",
    };
    a.push(s("ColorConversionStrategy", strategy));
    if let Some(pc) = p.profile_copy {
        let mut x = OsString::from("-sOutputICCProfile=");
        x.push(pc);
        a.push(x);
        let mut perm = OsString::from("--permit-file-read=");
        perm.push(pc);
        a.push(perm);
    }
    if let Some(ic) = p.intent_copy {
        let mut perm = OsString::from("--permit-file-read=");
        perm.push(ic);
        a.push(perm);
    }
    for (sw, path) in p.source_profiles {
        let mut x = OsString::from(format!("-s{sw}="));
        x.push(path);
        a.push(x);
        let mut perm = OsString::from("--permit-file-read=");
        perm.push(path);
        a.push(perm);
    }
    if o.color_mode != ColorMode::Preserve {
        a.push(d("RenderIntent", o.rendering_intent.gs_value()));
        a.push(d("BlackPtComp", if o.black_point_compensation { 1 } else { 0 }));
        match o.black_preservation {
            BlackPreservation::Off => {}
            BlackPreservation::KOnly => a.push(d("KPreserve", 1)),
            BlackPreservation::KPlane => a.push(d("KPreserve", 2)),
        }
    }
    if o.convert_spot_colors {
        a.push(d("PreserveSeparation", "false"));
        a.push(d("PreserveDeviceN", "false"));
    }

    // standard
    let mut compat = "1.7".to_string();
    match std {
        OutputStandard::Pdf => {
            if !o.preserve_transparency {
                compat = "1.3".into();
            }
        }
        OutputStandard::PdfX1a => {
            a.push(d("PDFX", 1));
            compat = "1.3".into();
        }
        OutputStandard::PdfX3 => {
            a.push(d("PDFX", 3));
            compat = "1.3".into();
        }
        OutputStandard::PdfX4 => {
            a.push(d("PDFX", 4));
            compat = "1.6".into();
        }
        OutputStandard::PdfA1b => {
            a.push(d("PDFA", 1));
            compat = "1.4".into();
        }
        OutputStandard::PdfA2b => {
            a.push(d("PDFA", 2));
            a.push(s("BlendConversionStrategy", "Simple"));
        }
        OutputStandard::PdfA3b => {
            a.push(d("PDFA", 3));
            a.push(s("BlendConversionStrategy", "Simple"));
        }
    }
    if std.is_x() || std.is_a() {
        a.push(d("PDFACompatibilityPolicy", if o.strict { 2 } else { 1 }));
    }
    if matches!(std, OutputStandard::Pdf) {
        a.push(d("CompatibilityLevel", &compat));
    }
    let flattens = !std.allows_transparency() || (std == OutputStandard::Pdf && !o.preserve_transparency);
    if flattens {
        a.push(OsString::from(format!("-r{}", o.flatten_dpi)));
    }

    // images
    let cc = &o.compression;
    for (nm, k) in [("Color", &cc.color), ("Gray", &cc.gray), ("Mono", &cc.mono)] {
        a.push(d(&format!("Downsample{}Images", nm), k.downsample));
        a.push(d(&format!("{}ImageResolution", nm), k.resolution));
        a.push(d(&format!("{}ImageDownsampleType", nm), dsm(k.method)));
        a.push(d(&format!("{}ImageDownsampleThreshold", nm), format!("{:.2}", k.threshold)));
        if nm != "Mono" {
            a.push(d(&format!("AutoFilter{}Images", nm), k.codec == ImageCodec::Auto));
        }
        a.push(d(&format!("{}ImageFilter", nm), filter_name(k.codec)));
    }

    // prefix file + input
    let mut perm = OsString::from("--permit-file-read=");
    perm.push(p.prefix_file);
    a.push(perm);
    a.push(p.prefix_file.as_os_str().to_owned());
    a.push("-f".into());
    a.push(p.input.as_os_str().to_owned());

    // PostScript prefix: distiller dictionaries that cannot be set on the CLI
    let mut ps = String::from("%!PS-Adobe-3.0\n% Generated by Cindrix Converter. Do not edit.\n");
    let q = |k: &ImageClass| format!("<< /QFactor {:.2} /Blend 1 /HSamples [1 1 1 1] /VSamples [1 1 1 1] >>", k.qfactor);
    ps.push_str(&format!(
        "<< /ColorImageDict {} /GrayImageDict {} >> setdistillerparams\n",
        q(&cc.color),
        q(&cc.gray)
    ));
    if o.embed_all_fonts {
        // Ghostscript does not embed the standard-14 faces unless told to.
        ps.push_str("<< /NeverEmbed [ ] /AlwaysEmbed [ /Helvetica /Helvetica-Bold /Helvetica-Oblique /Helvetica-BoldOblique /Times-Roman /Times-Bold /Times-Italic /Times-BoldItalic /Courier /Courier-Bold /Courier-Oblique /Courier-BoldOblique /Symbol /ZapfDingbats ] >> setdistillerparams\n");
    }
    let name = if std.is_x() {
        ps.push_str(&x_def(o, p));
        "pdfx_def.ps"
    } else if std.is_a() {
        ps.push_str(&a_def(o, p));
        "pdfa_def.ps"
    } else {
        "prefix.ps"
    };
    Plan { args: a, prefix_ps: ps, prefix_name: name, effective_compat: compat, flattens }
}

fn x_def(o: &ConversionOptions, p: &PlanPaths) -> String {
    let std = o.standard;
    let icc = o.output_intent_icc.as_ref().or(o.icc.as_ref());
    let intent_file = p.intent_copy.or(p.profile_copy);
    let n = icc.map(|i| i.components).unwrap_or(4);
    let desc = icc.map(|i| i.description.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| "custom".into());
    let mut s = String::new();
    s.push_str(&format!(
        "[ /GTS_PDFXVersion {} /Title {} /Trapped /False /DOCINFO pdfmark\n",
        ps_string(std.gts_pdfx_version().unwrap()),
        ps_string(p.title)
    ));
    if let Some(pc) = intent_file {
        s.push_str("[/_objdef {icc_PDFX} /type /stream /OBJ pdfmark\n");
        s.push_str(&format!("[{{icc_PDFX}} << /N {} >> /PUT pdfmark\n", n));
        s.push_str(&format!("[{{icc_PDFX}} {} (r) file /PUT pdfmark\n", ps_string(&pc.to_string_lossy())));
    }
    s.push_str("[/_objdef {OutputIntent_PDFX} /type /dict /OBJ pdfmark\n");
    // OutputConditionIdentifier names the user's own profile; no registered
    // printing condition is claimed unless the owner wrote one into the profile description.
    s.push_str(&format!(
        "[{{OutputIntent_PDFX}} << /Type /OutputIntent /S /GTS_PDFX /OutputCondition {} /Info {} /OutputConditionIdentifier {} /RegistryName (http://www.color.org) {} >> /PUT pdfmark\n",
        ps_string(&desc),
        ps_string(&desc),
        ps_string(&desc),
        if intent_file.is_some() { "/DestOutputProfile {icc_PDFX}" } else { "" }
    ));
    s.push_str("[{Catalog} <</OutputIntents [ {OutputIntent_PDFX} ]>> /PUT pdfmark\n");
    s
}

fn a_def(o: &ConversionOptions, p: &PlanPaths) -> String {
    let icc = o.output_intent_icc.as_ref().or(o.icc.as_ref());
    let intent_file = p.intent_copy.or(p.profile_copy);
    let n = icc.map(|i| i.components).unwrap_or(3);
    let desc = icc.map(|i| i.description.clone()).filter(|d| !d.is_empty()).unwrap_or_else(|| "custom".into());
    let mut s = String::new();
    s.push_str(&format!("[ /Title {} /DOCINFO pdfmark\n", ps_string(p.title)));
    if let Some(pc) = intent_file {
        s.push_str("[/_objdef {icc_PDFA} /type /stream /OBJ pdfmark\n");
        s.push_str(&format!("[{{icc_PDFA}} << /N {} >> /PUT pdfmark\n", n));
        s.push_str(&format!("[{{icc_PDFA}} {} (r) file /PUT pdfmark\n", ps_string(&pc.to_string_lossy())));
    }
    s.push_str("[/_objdef {OutputIntent_PDFA} /type /dict /OBJ pdfmark\n");
    s.push_str(&format!(
        "[{{OutputIntent_PDFA}} << /Type /OutputIntent /S /GTS_PDFA1 /DestOutputProfile {{icc_PDFA}} /OutputConditionIdentifier {} /Info {} /RegistryName (http://www.color.org) >> /PUT pdfmark\n",
        ps_string(&desc),
        ps_string(&desc)
    ));
    s.push_str("[{Catalog} <</OutputIntents [ {OutputIntent_PDFA} ]>> /PUT pdfmark\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icc(n: u8) -> IccRef {
        IccRef { meta: Default::default(), path: "/x.icc".into(), sha256: "00".into(), description: "Test".into(), color_space: "CMYK".into(), components: n }
    }

    #[test]
    fn x1a_rejects_rgb_and_transparency() {
        let mut o = ConversionOptions { standard: OutputStandard::PdfX1a, color_mode: ColorMode::Rgb, icc: Some(icc(3)), ..Default::default() };
        let v = o.validate();
        assert!(v.iter().any(|c| c.field == "colorMode"));
        assert!(v.iter().any(|c| c.field == "preserveTransparency"));
        o.color_mode = ColorMode::Cmyk;
        o.icc = Some(icc(4));
        o.preserve_transparency = false;
        assert!(o.validate().is_empty(), "{:?}", o.validate());
    }

    #[test]
    fn x_requires_profile_and_matching_components() {
        let mut o = ConversionOptions::default();
        assert!(o.validate().iter().any(|c| c.field == "icc"));
        o.icc = Some(icc(3));
        assert!(o.validate().iter().any(|c| c.message.contains("components")));
        o.icc = Some(icc(4));
        assert!(o.validate().is_empty());
    }

    #[test]
    fn strict_and_unverified_conflict() {
        let o = ConversionOptions { icc: Some(icc(4)), strict: true, allow_unverified_output: true, ..Default::default() };
        assert!(o.validate().iter().any(|c| c.field == "allowUnverifiedOutput"));
    }

    #[test]
    fn plan_has_safe_geometry_flags_and_no_nosafer() {
        let o = ConversionOptions { icc: Some(icc(4)), ..Default::default() };
        let p = build_plan(
            &o,
            &PlanPaths {
                input: Path::new("in (1).pdf"),
                output: Path::new("out.pdf"),
                job_dir: Path::new("/tmp/j"),
                prefix_file: Path::new("/tmp/j/pdfx_def.ps"),
                profile_copy: Some(Path::new("/tmp/j/profile.icc")),
                intent_copy: None,
                source_profiles: &[],
                title: "T (x)",
            },
        );
        let s: Vec<String> = p.args.iter().map(|a| a.to_string_lossy().to_string()).collect();
        assert!(s.contains(&"-dSAFER".to_string()));
        assert!(!s.iter().any(|a| a.contains("NOSAFER")));
        assert!(s.contains(&"-dUseMediaBox".to_string()));
        assert!(s.contains(&"-dAutoRotatePages=/None".to_string()));
        assert!(s.contains(&"-dPDFX=4".to_string()));
        assert!(!s.iter().any(|a| a.contains("UseTrimBox") || a.contains("UseCropBox")));
        assert!(s.last().unwrap() == "in (1).pdf");
        assert!(p.prefix_ps.contains("GTS_PDFXVersion (PDF/X-4)"));
        assert!(p.prefix_ps.contains("T \\(x\\)"));
    }
}
