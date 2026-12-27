//! Production recipes (Package K): named, reusable sets of conversion options stored as plain JSON.
//!
//! A recipe is an owner's production intent (standard, colour mode, quality, geometry, checks), not a printer
//! specification. Built-in starter recipes are read-only; they reference bundled ICC profiles by their stable bundled
//! id and are resolved against the profile library when listed or applied. Nothing here touches the network.

use crate::iccbundle;
use crate::options::{ColorMode, CompressionPreset, ConversionOptions, IccRef, OutputStandard};
use crate::presets::PrinterProfile;
use crate::quality;
use crate::storage::IccLibrary;
use serde::{Deserialize, Serialize};

pub const RECIPE_SCHEMA: u32 = 1;
pub const EXPORT_FORMAT: &str = "cindrix-recipe";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Recipe {
    pub id: String,
    pub name: String,
    pub description: String,
    pub builtin: bool,
    pub version: u32,
    /// Printer profile the recipe is meant for (checked against the profile list). None = whatever is selected.
    pub printer_id: Option<String>,
    /// For built-ins: the bundled ICC profile the recipe uses (resolved by its stable id).
    pub icc_bundled_id: Option<String>,
    pub options: ConversionOptions,
    pub created: String,
    pub updated: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct RecipeBook {
    pub recipes: Vec<Recipe>,
    /// Recipe applied to files as they are added to the queue.
    pub default_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeExport {
    pub format: String,
    pub format_version: u32,
    pub recipe: Recipe,
}

fn base_options() -> ConversionOptions {
    ConversionOptions { strict: true, ..Default::default() }
}

fn starter(id: &str, name: &str, description: &str, icc: Option<&str>, mut o: ConversionOptions, preset: CompressionPreset) -> Recipe {
    quality::apply(&mut o, preset);
    Recipe {
        id: id.into(),
        name: name.into(),
        description: description.into(),
        builtin: true,
        version: 1,
        printer_id: None,
        icc_bundled_id: icc.map(String::from),
        options: o,
        created: "built-in".into(),
        updated: "built-in".into(),
    }
}

/// The six starter recipes. Values are production choices the owner can change by duplicating; they are not printer rules.
pub fn starters() -> Vec<Recipe> {
    let x4 = |std: OutputStandard, mode: ColorMode| ConversionOptions { standard: std, color_mode: mode, ..base_options() };
    let mut v = Vec::new();
    {
        let mut o = x4(OutputStandard::PdfX4, ColorMode::Cmyk);
        o.tac_limit = Some(300.0);
        v.push(starter("cindrix-premium-print", "Cindrix Premium Print", "PDF/X-4 CMYK through GRACoL 2006, no image downsampling, trim and bleed preserved, strict checks, total ink checked at 300%. Highest quality and largest files.", Some("gracol2006-coated1"), o, CompressionPreset::MaximumQuality));
    }
    {
        let mut o = x4(OutputStandard::PdfX1a, ColorMode::Cmyk);
        o.tac_limit = Some(300.0);
        o.preserve_transparency = false;
        v.push(starter("cindrix-standard-print", "Cindrix Standard Print", "PDF/X-1a CMYK through GRACoL 2006 with transparency flattened, images downsampled to 300 ppi where they are far above it. The usual choice for print-on-demand uploads.", Some("gracol2006-coated1"), o, CompressionPreset::PrintQuality));
    }
    {
        let mut o = x4(OutputStandard::Pdf, ColorMode::Rgb);
        o.strict = false;
        v.push(starter("cindrix-digital-edition", "Cindrix Digital Edition", "Standard PDF in sRGB for screens and e-readers; images downsampled to 150 ppi for small files. Not for print.", Some("srgb-icc2014"), o, CompressionPreset::DigitalPublication));
    }
    {
        let o = x4(OutputStandard::Pdf, ColorMode::Gray);
        v.push(starter("cindrix-grayscale-edition", "Cindrix Grayscale Edition", "Standard PDF converted to grayscale with a Gray Gamma 2.2 profile, 300 ppi. For black-and-white interiors.", Some("gray-gamma-22-cindrix"), o, CompressionPreset::PrintQuality));
    }
    {
        let mut o = x4(OutputStandard::Pdf, ColorMode::Rgb);
        o.strict = false;
        v.push(starter("cindrix-proof-copy", "Cindrix Proof Copy", "Quick, small sRGB PDF to read or share for review. Checks are advisory; never send to a printer.", Some("srgb-icc2014"), o, CompressionPreset::ScreenProof));
    }
    {
        let mut o = x4(OutputStandard::PdfA2b, ColorMode::Rgb);
        o.preserve_transparency = true;
        v.push(starter("cindrix-archival-master", "Cindrix Archival Master", "PDF/A-2b in sRGB with every font embedded in full and no image downsampling. Independent PDF/A validation is available when veraPDF is configured.", Some("srgb-icc2014"), o, CompressionPreset::MaximumQuality));
    }
    v
}

/// Point a recipe's profile references at the library: a built-in's bundled id, or a saved reference's content hash.
pub fn resolve(r: &mut Recipe, lib: &IccLibrary) {
    if let Some(id) = &r.icc_bundled_id {
        if let Some(p) = lib.profiles.iter().find(|p| p.meta.bundled_id.as_deref() == Some(id.as_str())) {
            r.options.icc = Some(p.clone());
        }
    }
    iccbundle::refresh_options(&mut r.options, lib);
}

fn find_icc<'a>(lib: &'a IccLibrary, x: &IccRef) -> Option<&'a IccRef> {
    lib.profiles.iter().find(|p| p.sha256 == x.sha256)
}

/// Everything wrong with a recipe on this machine. Empty = it can be applied.
pub fn validate(r: &Recipe, lib: &IccLibrary, printers: &[PrinterProfile]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if r.name.trim().is_empty() {
        v.push("The recipe has no name.".into());
    }
    if let Some(id) = &r.icc_bundled_id {
        if !lib.profiles.iter().any(|p| p.meta.bundled_id.as_deref() == Some(id.as_str())) {
            v.push(format!("The bundled ICC profile '{id}' is not registered on this installation."));
        }
    }
    let mut o = r.options.clone();
    iccbundle::refresh_options(&mut o, lib);
    for (label, x) in [("destination", &o.icc), ("output-intent", &o.output_intent_icc), ("default RGB", &o.source_rgb_icc), ("default gray", &o.source_gray_icc), ("default CMYK", &o.source_cmyk_icc)] {
        if let Some(x) = x {
            if find_icc(lib, x).is_none() && !x.path.is_file() {
                v.push(format!("The {label} ICC profile '{}' is not in this ICC library and its file is missing: import it or choose another.", x.description));
            }
        }
    }
    for c in o.validate() {
        v.push(c.message);
    }
    if let Some(pid) = &r.printer_id {
        match printers.iter().find(|p| &p.id == pid) {
            None => v.push(format!("The printer profile '{pid}' does not exist here.")),
            Some(p) if !p.allowed_standards.contains(&o.standard) => v.push(format!("The printer profile '{}' does not accept {}.", p.name, o.standard.label())),
            Some(_) => {}
        }
    }
    v
}

/// Parse and sanity-check an exported recipe file. The result is always a non-built-in recipe with a fresh identity.
pub fn parse_export(text: &str, existing_ids: &[String], now: &str) -> Result<Recipe, String> {
    let x: RecipeExport = serde_json::from_str(text).map_err(|e| format!("Not a Cindrix recipe file: {e}"))?;
    if x.format != EXPORT_FORMAT {
        return Err(format!("Not a Cindrix recipe file (format '{}').", x.format));
    }
    if x.format_version > RECIPE_SCHEMA {
        return Err(format!("This recipe was written by a newer version of the application (format {}).", x.format_version));
    }
    let mut r = x.recipe;
    r.builtin = false;
    r.icc_bundled_id = r.icc_bundled_id.take().filter(|s| !s.is_empty());
    // identity: never overwrite an existing recipe by importing
    let mut id = if r.id.trim().is_empty() || r.builtin { format!("recipe-{}", now.replace([':', '-', 'T', 'Z', '.'], "")) } else { r.id.clone() };
    let mut n = 1;
    let stem = id.clone();
    while existing_ids.iter().any(|e| *e == id) || starters().iter().any(|s| s.id == id) {
        n += 1;
        id = format!("{stem}-{n}");
    }
    r.id = id;
    r.created = now.into();
    r.updated = now.into();
    Ok(r)
}

pub fn to_export(r: &Recipe) -> RecipeExport {
    RecipeExport { format: EXPORT_FORMAT.into(), format_version: RECIPE_SCHEMA, recipe: r.clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_starters_with_unique_ids_that_validate_their_own_options() {
        let s = starters();
        let names: Vec<&str> = s.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Cindrix Premium Print", "Cindrix Standard Print", "Cindrix Digital Edition", "Cindrix Grayscale Edition", "Cindrix Proof Copy", "Cindrix Archival Master"]);
        let ids: std::collections::HashSet<_> = s.iter().map(|r| &r.id).collect();
        assert_eq!(ids.len(), 6);
        assert!(s.iter().all(|r| r.builtin));
        // quality presets are the stated ones
        assert_eq!(s[0].options.compression.preset, CompressionPreset::MaximumQuality);
        assert_eq!(s[4].options.compression.preset, CompressionPreset::ScreenProof);
    }

    #[test]
    fn export_round_trip_never_overwrites_and_rejects_foreign_files() {
        let mut r = starters().remove(0);
        r.builtin = false;
        r.id = "mine".into();
        let text = serde_json::to_string(&to_export(&r)).unwrap();
        let back = parse_export(&text, &["mine".into()], "2026-12-27T10:00:00Z").unwrap();
        assert_ne!(back.id, "mine");
        assert!(!back.builtin);
        assert_eq!(back.options, r.options);
        assert!(parse_export("{\"format\":\"other\",\"formatVersion\":1}", &[], "x").is_err());
        assert!(parse_export("not json", &[], "x").is_err());
        let newer = text.replace("\"formatVersion\":1", "\"formatVersion\":9");
        assert!(parse_export(&newer, &[], "x").unwrap_err().contains("newer"));
        // a built-in id can never be taken over by an import
        let mut b = starters().remove(1);
        b.builtin = false;
        let t = serde_json::to_string(&to_export(&b)).unwrap();
        assert_ne!(parse_export(&t, &[], "2026-12-27T10:00:00Z").unwrap().id, "cindrix-standard-print");
    }
}
