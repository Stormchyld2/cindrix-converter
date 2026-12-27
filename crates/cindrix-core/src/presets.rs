//! Printer / destination profiles. Built-in profiles are SOURCE-BACKED SNAPSHOTS
//! of the printers' published guides (see `sources`, `verified_on`); they are not
//! printer approvals and the printers can change their requirements at any time.
//! Users can duplicate and edit profiles; built-ins stay read-only.

use crate::options::{ColorMode, ConversionOptions, OutputStandard};
use serde::{Deserialize, Serialize};

pub const PRESET_SCHEMA: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub title: String,
    pub url: String,
    pub verified_on: String,
    /// "full" (page read on verified_on), "partial" (only some fields confirmed).
    pub coverage: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Product {
    Interior,
    Cover,
    Any,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PrinterProfile {
    pub id: String,
    pub name: String,
    pub printer: String,
    pub product: Product,
    pub color_kind: String, // "color" | "grayscale" | "any"
    pub version: u32,
    pub builtin: bool,
    pub sources: Vec<Source>,
    pub allowed_standards: Vec<OutputStandard>,
    pub recommended_standard: OutputStandard,
    pub allowed_color_modes: Vec<ColorMode>,
    /// Name of the ICC condition the printer specifies. The profile file itself is
    /// NOT bundled: the owner supplies it.
    pub icc_hint: Option<String>,
    /// Required bleed in inches on outer/top/bottom edges.
    pub bleed_outer_in: Option<f32>,
    /// Required bleed on the binding edge (interiors only). Some(0.0) = none.
    pub bleed_binding_in: Option<f32>,
    pub min_ppi_color: Option<u32>,
    pub min_ppi_gray: Option<u32>,
    pub min_ppi_mono: Option<u32>,
    pub max_ppi: Option<u32>,
    pub tac_limit: Option<f32>,
    pub small_text_k_only_pt: Option<f32>,
    pub embed_fonts: bool,
    pub flatten_transparency: bool,
    pub forbid_marks: bool,
    pub forbid_encryption: bool,
    pub forbid_spot_colors: bool,
    /// Optional exact trim size in inches (w, h) the owner wants enforced.
    pub trim_size_in: Option<(f32, f32)>,
    pub notes: Vec<String>,
    /// Requirements that cannot be verified automatically (reported as "cannot verify").
    pub unautomatable: Vec<String>,
}

impl PrinterProfile {
    /// Options this profile implies (caller keeps ICC choice, strictness, naming).
    pub fn apply_to(&self, o: &mut ConversionOptions) {
        o.standard = self.recommended_standard;
        o.color_mode = if self.allowed_color_modes.contains(&ColorMode::Cmyk) && self.color_kind != "grayscale" {
            ColorMode::Cmyk
        } else {
            *self.allowed_color_modes.first().unwrap_or(&ColorMode::Cmyk)
        };
        if self.color_kind == "grayscale" {
            o.color_mode = ColorMode::Gray;
        }
        o.embed_all_fonts = self.embed_fonts;
        o.preserve_transparency = !self.flatten_transparency && o.standard.allows_transparency();
        o.tac_limit = self.tac_limit;
        o.check_black_text = self.small_text_k_only_pt.is_some();
        if let Some(p) = self.small_text_k_only_pt {
            o.small_text_pt = p;
        }
        o.convert_spot_colors = self.forbid_spot_colors;
        if let Some(r) = self.min_ppi_color {
            o.min_effective_ppi_warn = r;
        }
        o.preserve_trim_bleed = true;
        if let Some(b) = self.bleed_outer_in {
            o.bleed_inches = b;
        }
    }
}

/// How the app treats one printer requirement.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Level {
    /// Checked automatically; a violation fails the check and blocks readiness.
    Enforced,
    /// Shown to the owner (settings warning or note); never decides the result.
    Advisory,
    /// Cannot be verified by software: the owner must confirm it with the printer's template or support.
    Manual,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Requirement {
    pub label: String,
    pub value: String,
    pub level: Level,
    /// Where the value comes from: the printer document and date it was read, or "owner-defined" for custom profiles.
    pub source: String,
}

impl PrinterProfile {
    /// Every requirement of the profile classified by how the application treats it (Package J).
    pub fn requirements(&self) -> Vec<Requirement> {
        let from = if self.builtin {
            match self.sources.first() {
                Some(s) => format!("{} (verified {})", s.title, s.verified_on),
                None => "generic profile: no printer document".into(),
            }
        } else {
            "owner-defined".into()
        };
        let mut v = Vec::new();
        let mut add = |label: &str, value: String, level: Level| v.push(Requirement { label: label.into(), value, level, source: from.clone() });
        add("Output standard", format!("{} (recommended {})", self.allowed_standards.iter().map(|s| s.label()).collect::<Vec<_>>().join(", "), self.recommended_standard.label()), Level::Enforced);
        add("Colour mode", self.allowed_color_modes.iter().map(|m| format!("{m:?}")).collect::<Vec<_>>().join(", "), Level::Enforced);
        if let Some(h) = &self.icc_hint {
            add("Printing condition / ICC", format!("{h}. The profile is not supplied by the printer through this app; a mismatch with your selection is warned about, never decided for you."), Level::Advisory);
        }
        if let Some(b) = self.bleed_outer_in {
            add("Bleed (outside, top, bottom)", format!("{b} in"), Level::Enforced);
        }
        if let Some(b) = self.bleed_binding_in {
            add("Bleed (binding edge)", format!("{b} in"), Level::Enforced);
        }
        if let Some((w, h)) = self.trim_size_in {
            add("Trim size", format!("{w} × {h} in"), Level::Enforced);
        }
        for (l, x) in [("colour", self.min_ppi_color), ("grayscale", self.min_ppi_gray), ("monochrome", self.min_ppi_mono)] {
            if let Some(x) = x {
                add(&format!("Minimum image resolution ({l})"), format!("{x} ppi"), Level::Enforced);
            }
        }
        if let Some(x) = self.max_ppi {
            add("Maximum image resolution", format!("{x} ppi"), Level::Enforced);
        }
        if let Some(t) = self.tac_limit {
            add("Total area coverage", format!("{t}% (measured as a local maximum, not an average)"), Level::Enforced);
        }
        if let Some(t) = self.small_text_k_only_pt {
            add("Small black text", format!("K only at {t} pt and below"), Level::Enforced);
        }
        if self.embed_fonts {
            add("Fonts", "all fonts embedded".into(), Level::Enforced);
        }
        if self.flatten_transparency {
            add("Transparency", "flattened".into(), Level::Enforced);
        }
        if self.forbid_encryption {
            add("Security", "no password or encryption".into(), Level::Enforced);
        }
        if self.forbid_spot_colors {
            add("Spot colours", "none (converted)".into(), Level::Enforced);
        }
        if self.forbid_marks {
            add("Printer marks", "no crop or registration marks (automatic detection is not implemented: look at the preview)".into(), Level::Manual);
        }
        for u in &self.unautomatable {
            add("Cannot be machine-checked", u.clone(), Level::Manual);
        }
        for n in &self.notes {
            add("Note", n.clone(), Level::Advisory);
        }
        v
    }
}

fn src(title: &str, url: &str, on: &str, cov: &str) -> Source {
    Source { title: title.into(), url: url.into(), verified_on: on.into(), coverage: cov.into() }
}

#[allow(clippy::too_many_arguments)]
fn base(id: &str, name: &str, printer: &str, product: Product, kind: &str, sources: Vec<Source>) -> PrinterProfile {
    PrinterProfile {
        id: id.into(),
        name: name.into(),
        printer: printer.into(),
        product,
        color_kind: kind.into(),
        version: 1,
        builtin: true,
        sources,
        allowed_standards: vec![OutputStandard::Pdf],
        recommended_standard: OutputStandard::Pdf,
        allowed_color_modes: vec![ColorMode::Cmyk, ColorMode::Gray, ColorMode::Rgb, ColorMode::Preserve],
        icc_hint: None,
        bleed_outer_in: None,
        bleed_binding_in: None,
        min_ppi_color: None,
        min_ppi_gray: None,
        min_ppi_mono: None,
        max_ppi: None,
        tac_limit: None,
        small_text_k_only_pt: None,
        embed_fonts: true,
        flatten_transparency: false,
        forbid_marks: false,
        forbid_encryption: true,
        forbid_spot_colors: false,
        trim_size_in: None,
        notes: vec![],
        unautomatable: vec![],
    }
}

pub fn builtin() -> Vec<PrinterProfile> {
    let dtrpg_src = vec![src(
        "DriveThru Partners: Quick Specifications for Print Books",
        "https://help.drivethrupartners.com/hc/en-us/articles/12780800178583-Quick-Specifications-for-Print-Books",
        "2026-12-26",
        "full",
    )];
    let ingram_src = vec![src("IngramSpark File Creation Guide", "https://www.ingramspark.com/hubfs/downloads/file-creation-guide.pdf", "2026-12-26", "full")];
    let kdp_src = vec![
        src("Amazon KDP: Set trim size, bleed, and margins", "https://kdp.amazon.com/en_US/help/topic/G201857950", "2026-12-26", "full"),
        src("Amazon KDP: Format a manuscript", "https://kdp.amazon.com/en_US/help/topic/G202145060", "2026-12-26", "not re-read (guide pages from research baseline)"),
    ];
    let lulu_src = vec![src("Lulu Book Creation Guide", "https://assets.lulu.com/media/guides/en/lulu-book-creation-guide.pdf", "2026-12-26", "full")];
    let mixam_src = vec![
        src("Mixam: How to set up your files (file setup)", "https://www.mixam.com/support/filesetup", "2026-12-27", "full for the items listed in the notes; the page gives no PDF/X version, resolution or ink limit"),
        src("Mixam: Do your artwork files match your quote? (checklist)", "https://www.mixam.com/support/checklist", "2026-12-27", "full for the items listed in the notes; gives resolution, bleed, quiet area and page-count rule, no PDF version, ICC, fonts or ink limit"),
    ];
    let x13 = vec![OutputStandard::PdfX1a, OutputStandard::PdfX3];
    let mut v = Vec::new();

    // DriveThruRPG / Lightning Source
    for (id, name, product, kind) in [
        ("dtrpg-interior-color", "DriveThruRPG / Lightning Source - Interior (color)", Product::Interior, "color"),
        ("dtrpg-interior-bw", "DriveThruRPG / Lightning Source - Interior (B&W)", Product::Interior, "grayscale"),
        ("dtrpg-cover", "DriveThruRPG / Lightning Source - Cover", Product::Cover, "color"),
    ] {
        let mut p = base(id, name, "DriveThruRPG / Lightning Source", product, kind, dtrpg_src.clone());
        p.allowed_standards = x13.clone();
        p.recommended_standard = OutputStandard::PdfX1a;
        p.allowed_color_modes = if kind == "grayscale" { vec![ColorMode::Gray] } else { vec![ColorMode::Cmyk] };
        p.icc_hint = Some("CGATS21_CRPC1.icc (printer-specified; supply your own copy)".into());
        p.bleed_outer_in = Some(0.125);
        p.bleed_binding_in = if product == Product::Interior { Some(0.0) } else { None };
        p.min_ppi_color = Some(300);
        p.min_ppi_gray = Some(300);
        p.min_ppi_mono = Some(600);
        p.tac_limit = Some(240.0);
        p.small_text_k_only_pt = Some(24.0);
        p.flatten_transparency = true;
        p.forbid_marks = product == Product::Interior;
        p.forbid_spot_colors = true;
        p.notes.push("Text 24 pt or below should be 100% K only; rich black 60/40/40/100 suggested for large black.".into());
        if product == Product::Cover {
            p.notes.push("Covers must be built from the printer's Template Generator; template marks must stay.".into());
            p.unautomatable.push("Cover template geometry, spine width, barcode box and template crop marks".into());
        } else {
            p.unautomatable.push("Page count versus cover template; 0.5 in text safety margins; line-art vs continuous-tone image typing".into());
        }
        v.push(p);
    }

    // IngramSpark
    for (id, name, product, kind) in [
        ("ingram-interior-color", "IngramSpark - Interior (color)", Product::Interior, "color"),
        ("ingram-interior-bw", "IngramSpark - Interior (B&W)", Product::Interior, "grayscale"),
        ("ingram-cover", "IngramSpark - Cover", Product::Cover, "color"),
    ] {
        let mut p = base(id, name, "IngramSpark", product, kind, ingram_src.clone());
        p.allowed_standards = x13.clone();
        p.recommended_standard = OutputStandard::PdfX1a;
        p.allowed_color_modes = if kind == "grayscale" { vec![ColorMode::Gray] } else { vec![ColorMode::Cmyk] };
        p.bleed_outer_in = Some(0.125);
        p.bleed_binding_in = if product == Product::Interior { Some(0.0) } else { None };
        p.min_ppi_color = Some(300);
        p.min_ppi_gray = Some(300);
        p.min_ppi_mono = Some(600);
        p.tac_limit = Some(240.0);
        p.small_text_k_only_pt = Some(24.0);
        p.forbid_marks = product == Product::Interior;
        p.forbid_spot_colors = true;
        p.notes.push("Guide: keep total ink at or under 240%; confirm applicability for your stock/product before relying on the threshold.".into());
        p.notes.push("Images under 72 ppi are rejected; cover images under 200 ppi may be rejected.".into());
        if product == Product::Cover {
            p.unautomatable.push("Cover template (board/spine/fold formulas), simplex/duplex page structure".into());
        } else {
            p.unautomatable.push("Single-page (non-spread) layout intent, even page count, installed ICC profiles in interior".into());
        }
        v.push(p);
    }

    // Amazon KDP
    for (id, name, product) in [("kdp-interior", "Amazon KDP - Interior (with bleed)", Product::Interior), ("kdp-cover", "Amazon KDP - Cover", Product::Cover)] {
        let mut p = base(id, name, "Amazon KDP", product, "any", kdp_src.clone());
        p.allowed_standards = vec![OutputStandard::Pdf, OutputStandard::PdfX1a, OutputStandard::PdfX3, OutputStandard::PdfX4];
        p.recommended_standard = OutputStandard::Pdf;
        p.bleed_outer_in = Some(0.125);
        p.min_ppi_color = Some(300);
        p.min_ppi_gray = Some(300);
        p.min_ppi_mono = Some(300);
        p.max_ppi = Some(600);
        p.flatten_transparency = true;
        p.forbid_marks = true;
        p.notes.push("KDP states no PDF/X or colour-profile requirement in the pages read; this profile does not force CMYK.".into());
        p.notes.push("Bleed PDF: page 0.125 in wider and 0.25 in taller than trim. Maximum upload 650 MB, spreads not accepted for interiors.".into());
        p.unautomatable.push("Margins by page count, cover calculator dimensions, minimum 7 pt font size".into());
        v.push(p);
    }

    // Lulu
    for (id, name, product) in [("lulu-interior", "Lulu - Interior", Product::Interior), ("lulu-cover", "Lulu - Cover", Product::Cover)] {
        let mut p = base(id, name, "Lulu", product, "any", lulu_src.clone());
        p.allowed_standards = vec![OutputStandard::Pdf, OutputStandard::PdfX1a, OutputStandard::PdfX3, OutputStandard::PdfX4];
        p.recommended_standard = OutputStandard::Pdf;
        p.icc_hint = Some("sRGB IEC61966-2.1 (RGB) or Coated GRACoL 2006 (CMYK); one colour space throughout".into());
        p.bleed_outer_in = Some(0.125);
        p.min_ppi_color = Some(300);
        p.min_ppi_gray = Some(300);
        p.min_ppi_mono = Some(300);
        p.max_ppi = Some(600);
        p.tac_limit = Some(270.0);
        p.flatten_transparency = true;
        p.forbid_marks = true;
        p.notes.push("Guide: total area coverage should not exceed 270%.".into());
        if product == Product::Cover {
            p.unautomatable.push("Spine width and cover template geometry".into());
        } else {
            p.unautomatable.push("Gutter margins by page count, 0.5 in safety margin, gamma of grayscale images".into());
        }
        v.push(p);
    }

    // Mixam (authoritative pages read 2026-12-27: filesetup and checklist). Mixam does NOT state a PDF/X version.
    for (id, name, product) in [("mixam-interior", "Mixam - Interior", Product::Interior), ("mixam-cover", "Mixam - Cover", Product::Cover)] {
        let mut p = base(id, name, "Mixam", product, "color", mixam_src.clone());
        p.allowed_standards = vec![OutputStandard::Pdf, OutputStandard::PdfX4, OutputStandard::PdfX1a, OutputStandard::PdfX3];
        p.recommended_standard = OutputStandard::Pdf;
        p.allowed_color_modes = vec![ColorMode::Cmyk];
        p.icc_hint = Some("GRACoL2006_Coated1v2".into());
        p.bleed_outer_in = Some(0.125);
        p.min_ppi_color = Some(300);
        p.min_ppi_gray = Some(300);
        p.max_ppi = Some(400);
        p.embed_fonts = false;
        p.notes.push("Stated by Mixam: export as print-ready PDF in CMYK using the GRACoL2006_Coated1v2 profile; 0.125 in bleed on all edges for most products (hardcover and layflat: 0.8 in); TrimBox must match the final page size and must not include bleed; 300 dpi images (nothing above 400 dpi improves quality); keep important content 0.25 in inside the trim.".into());
        p.notes.push("Mixam does not state a PDF/X version, an ink limit or a font-embedding rule (it recommends outlining text), so none is enforced; PDF/X-4 is offered but not required. Font embedding is not required by this profile.".into());
        p.notes.push("The checks use the bleed and resolution values above; the 0.8 in hardcover/layflat bleed and hinge geometry depend on the product ordered and must be confirmed manually.".into());
        p.unautomatable.push("Page count must be a multiple of 4 and match the quote (depends on the order)".into());
        p.unautomatable.push("Hardcover/layflat 0.8 in bleed, hinge, spine width, glue gap and binding-gutter margins (depend on product)".into());
        p.unautomatable.push("Quiet area 0.25 in from trim: content position is not machine-checked".into());
        p.unautomatable.push("Spot UV or other finishing layers".into());
        v.push(p);
    }

    // Generic
    let mut g = base("generic-x4", "Generic - PDF/X-4 CMYK", "Generic / Custom", Product::Any, "color", vec![]);
    g.allowed_standards = vec![OutputStandard::PdfX4, OutputStandard::PdfX3, OutputStandard::PdfX1a, OutputStandard::Pdf];
    g.recommended_standard = OutputStandard::PdfX4;
    g.notes.push("No printer requirements: only the selected standard's structural checks apply.".into());
    v.push(g);
    let mut g = base("generic-x1a", "Generic - PDF/X-1a CMYK", "Generic / Custom", Product::Any, "color", vec![]);
    g.allowed_standards = vec![OutputStandard::PdfX1a, OutputStandard::PdfX3];
    g.recommended_standard = OutputStandard::PdfX1a;
    g.flatten_transparency = true;
    g.allowed_color_modes = vec![ColorMode::Cmyk, ColorMode::Gray];
    v.push(g);
    let g = base("generic-pdf", "Generic - Standard PDF", "Generic / Custom", Product::Any, "any", vec![]);
    v.push(g);
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn covers_all_six_printers_with_sources() {
        let v = builtin();
        for pr in ["DriveThruRPG / Lightning Source", "IngramSpark", "Amazon KDP", "Lulu", "Mixam", "Generic / Custom"] {
            assert!(v.iter().any(|p| p.printer == pr), "missing {pr}");
        }
        for p in v.iter().filter(|p| p.printer != "Generic / Custom") {
            assert!(!p.sources.is_empty(), "{} lacks sources", p.id);
            assert!(p.sources.iter().all(|s| s.verified_on == "2026-12-26" || s.verified_on == "2026-12-27"));
        }
        let ids: std::collections::HashSet<_> = v.iter().map(|p| &p.id).collect();
        assert_eq!(ids.len(), v.len());
    }
    #[test]
    fn requirements_are_classified_and_sourced() {
        for p in builtin() {
            let r = p.requirements();
            assert!(!r.is_empty());
            assert!(r.iter().all(|x| !x.source.is_empty()));
            if p.printer != "Generic / Custom" {
                assert!(r.iter().all(|x| x.source.contains("verified 2026-")), "{}: {:?}", p.id, r.iter().find(|x| !x.source.contains("verified")));
            }
            // everything the profile lists as unautomatable is Manual, never Enforced
            for u in &p.unautomatable {
                assert!(r.iter().any(|x| x.level == Level::Manual && &x.value == u));
            }
        }
        let ing = builtin().into_iter().find(|p| p.id == "ingram-cover").unwrap().requirements();
        assert!(ing.iter().any(|x| x.label == "Total area coverage" && x.level == Level::Enforced && x.value.contains("240")));
        assert!(ing.iter().any(|x| x.label == "Cannot be machine-checked" && x.value.contains("Cover template")));
        let lulu = builtin().into_iter().find(|p| p.id == "lulu-interior").unwrap().requirements();
        assert!(lulu.iter().any(|x| x.level == Level::Advisory && x.label.contains("ICC")));
        let mut custom = builtin().into_iter().find(|p| p.id == "mixam-interior").unwrap();
        custom.builtin = false;
        assert!(custom.requirements().iter().all(|x| x.source == "owner-defined"));
    }

    #[test]
    fn apply_sets_standard_and_tac() {
        let p = builtin().into_iter().find(|p| p.id == "ingram-interior-bw").unwrap();
        let mut o = ConversionOptions::default();
        p.apply_to(&mut o);
        assert_eq!(o.standard, OutputStandard::PdfX1a);
        assert_eq!(o.color_mode, ColorMode::Gray);
        assert_eq!(o.tac_limit, Some(240.0));
        assert!(!o.preserve_transparency);
    }
}
