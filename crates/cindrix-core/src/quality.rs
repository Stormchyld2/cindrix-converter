//! Conversion quality presets (Package F). Each preset is a complete, inspectable configuration: nothing is hidden behind a name.
//! Images are only ever downsampled (never upsampled); `Auto` lets Ghostscript keep JPEG-sourced images as JPEG and use
//! Flate for lossless sources.
use crate::options::{Compression, CompressionPreset, ConversionOptions, Downsample, ImageClass, ImageCodec};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityProfile {
    pub id: CompressionPreset,
    pub name: String,
    pub summary: String,
    pub compression: Compression,
    pub embed_all_fonts: bool,
    pub subset_fonts: bool,
    /// Resolution used when transparency has to be flattened.
    pub flatten_dpi: u32,
    /// Plain-language handling of transparency under this preset.
    pub transparency: String,
    pub notes: Vec<String>,
}

fn ic(down: bool, res: u32, codec: ImageCodec, q: f32) -> ImageClass {
    ImageClass { downsample: down, resolution: res, threshold: 1.5, method: Downsample::Bicubic, codec, qfactor: q }
}
fn comp(p: CompressionPreset, color: ImageClass, gray: ImageClass, mono: ImageClass) -> Compression {
    Compression { preset: p, color, gray, mono }
}

pub fn profile(p: CompressionPreset) -> QualityProfile {
    use CompressionPreset as P;
    let (name, summary, c, subset, flat, notes): (&str, &str, Compression, bool, u32, Vec<&str>) = match p {
        P::MaximumQuality => (
            "Maximum Quality",
            "No downsampling. Images are re-encoded losslessly (Flate): no further quality loss, largest files. Full fonts are embedded.",
            comp(p, ic(false, 300, ImageCodec::Flate, 0.15), ic(false, 300, ImageCodec::Flate, 0.15), ic(false, 1200, ImageCodec::Flate, 0.15)),
            false, 600,
            vec!["JPEG-sourced images become lossless Flate images: the pixels are kept exactly as decoded, but the file is larger than the source."],
        ),
        P::PrintQuality => (
            "Print Quality",
            "300 ppi colour/gray and 1200 ppi line art; only images above 450 ppi are downsampled. JPEG sources stay JPEG where Ghostscript can keep them; re-encoding uses very high JPEG quality.",
            comp(p, ic(true, 300, ImageCodec::Auto, 0.15), ic(true, 300, ImageCodec::Auto, 0.15), ic(true, 1200, ImageCodec::Flate, 0.15)),
            true, 600,
            vec!["The standard choice for press-ready PDFs."],
        ),
        P::Balanced => (
            "Balanced",
            "200 ppi colour/gray and 600 ppi line art; high JPEG quality. A smaller file for digital printing or review copies where 300 ppi is not required.",
            comp(p, ic(true, 200, ImageCodec::Auto, 0.25), ic(true, 200, ImageCodec::Auto, 0.25), ic(true, 600, ImageCodec::Flate, 0.25)),
            true, 300,
            vec!["Below the 300 ppi most printers ask for: check your printer's minimum before using it for print."],
        ),
        P::DigitalPublication => (
            "Digital Publication",
            "150 ppi colour/gray and 600 ppi line art; medium-high JPEG quality. For PDFs read on screens or tablets.",
            comp(p, ic(true, 150, ImageCodec::Auto, 0.4), ic(true, 150, ImageCodec::Auto, 0.4), ic(true, 600, ImageCodec::Flate, 0.4)),
            true, 150,
            vec!["Not for print."],
        ),
        P::ScreenProof => (
            "Screen / Proof",
            "100 ppi colour/gray and 300 ppi line art; medium JPEG quality. Small files for quick proofs and e-mail.",
            comp(p, ic(true, 100, ImageCodec::Jpeg, 0.76), ic(true, 100, ImageCodec::Jpeg, 0.76), ic(true, 300, ImageCodec::Flate, 0.76)),
            true, 150,
            vec!["Not for print. All colour/gray images are JPEG re-encoded."],
        ),
        P::Custom => (
            "Custom",
            "Your own image settings (edit them with the compression options). Starts from Print Quality.",
            comp(p, ic(true, 300, ImageCodec::Auto, 0.15), ic(true, 300, ImageCodec::Auto, 0.15), ic(true, 1200, ImageCodec::Flate, 0.15)),
            true, 600,
            vec![],
        ),
    };
    QualityProfile {
        id: p,
        name: name.into(),
        summary: summary.into(),
        compression: c,
        embed_all_fonts: true,
        subset_fonts: subset,
        flatten_dpi: flat,
        transparency: "Live transparency is kept where the output standard allows it (PDF, PDF/X-4, PDF/A-2b/3b); for PDF/X-1a, PDF/X-3 and PDF/A-1b only the affected pages are flattened at the resolution shown.".into(),
        notes: notes.into_iter().map(String::from).collect(),
    }
}

pub fn all() -> Vec<QualityProfile> {
    use CompressionPreset as P;
    [P::MaximumQuality, P::PrintQuality, P::Balanced, P::DigitalPublication, P::ScreenProof, P::Custom].into_iter().map(profile).collect()
}

/// Apply a preset's image, font and flattening settings. `Custom` keeps the current image settings.
pub fn apply(o: &mut ConversionOptions, p: CompressionPreset) {
    let q = profile(p);
    if p != CompressionPreset::Custom {
        o.compression = q.compression;
        o.embed_all_fonts = q.embed_all_fonts;
        o.subset_fonts = q.subset_fonts;
        o.flatten_dpi = q.flatten_dpi;
    } else {
        o.compression.preset = CompressionPreset::Custom;
    }
}

/// Name a stored compression by what it actually contains: if its numbers equal a preset the label is that preset,
/// otherwise it is Custom (older settings used the label "balanced" for what is now Print Quality).
pub fn detect(c: &Compression) -> CompressionPreset {
    use CompressionPreset as P;
    for p in [P::MaximumQuality, P::PrintQuality, P::Balanced, P::DigitalPublication, P::ScreenProof] {
        let mut want = profile(p).compression;
        want.preset = c.preset;
        if &want == c {
            return p;
        }
    }
    P::Custom
}

pub const LIMITATIONS: &[&str] = &[
    "Ghostscript pdfwrite downsamples an image only when its resolution exceeds the target multiplied by the threshold (1.5); images at or below that are not touched and are never upsampled.",
    "With 'Auto' Ghostscript keeps JPEG-sourced images as JPEG when it needs no colour conversion or resampling; any colour conversion or downsampling re-encodes them (a generation of JPEG loss at the stated quality).",
    "JPEG quality is Ghostscript's QFactor (smaller = better: 0.15 very high, 0.4 medium-high, 0.76 medium). It is not a percentage and cannot be compared 1:1 with other applications.",
    "Monochrome images use lossless Flate; their target resolution only matters above 1.5 times the target.",
    "Compression settings change image data only. Fonts, vector art and geometry are unaffected.",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_complete_ordered_by_quality_and_never_upsample_by_design() {
        let all = all();
        assert_eq!(all.len(), 6);
        let res = |p: CompressionPreset| profile(p).compression.color.resolution;
        assert!(res(CompressionPreset::PrintQuality) > res(CompressionPreset::Balanced));
        assert!(res(CompressionPreset::Balanced) > res(CompressionPreset::DigitalPublication));
        assert!(res(CompressionPreset::DigitalPublication) > res(CompressionPreset::ScreenProof));
        assert!(!profile(CompressionPreset::MaximumQuality).compression.color.downsample);
        for q in &all {
            assert!(q.embed_all_fonts, "{} must embed fonts", q.name);
            assert!(q.compression.color.threshold >= 1.0);
        }
    }

    #[test]
    fn detect_labels_by_content_and_old_balanced_becomes_print_quality() {
        let mut old = profile(CompressionPreset::PrintQuality).compression;
        old.preset = CompressionPreset::Balanced; // what an older settings file stored as "balanced"
        assert_eq!(detect(&old), CompressionPreset::PrintQuality);
        let mut edited = old.clone();
        edited.color.resolution = 250;
        assert_eq!(detect(&edited), CompressionPreset::Custom);
    }

    #[test]
    fn legacy_names_still_load() {
        let p: CompressionPreset = serde_json::from_str("\"lossless\"").unwrap();
        assert_eq!(p, CompressionPreset::MaximumQuality);
        let p: CompressionPreset = serde_json::from_str("\"small\"").unwrap();
        assert_eq!(p, CompressionPreset::ScreenProof);
    }
}
