//! Preflight checks. Every status is derived from measured values; anything
//! that cannot be measured reliably is `CannotVerify`, never a guessed pass.

use crate::analysis::{InkReport, PageCompare};
use crate::geometry::{self, BoxDiff};
use crate::gs::RunOutcome;
use crate::inspect::*;
use crate::options::*;
use crate::presets::PrinterProfile;
use crate::report::{Readiness, ValidatorResult};
use crate::types::{CheckResult, CheckStatus as S};
use std::collections::BTreeSet;

fn list_pages(p: &[u32]) -> String {
    let mut v: Vec<String> = p.iter().take(12).map(|x| x.to_string()).collect();
    if p.len() > 12 {
        v.push(format!("... (+{})", p.len() - 12));
    }
    v.join(",")
}

fn norm_font(n: &str) -> String {
    if n.len() > 7 && n.as_bytes()[6] == b'+' { n[7..].to_string() } else { n.to_string() }
}

pub fn is_rgb_space(cs: &str) -> bool {
    cs == "DeviceRGB" || cs.starts_with("CalRGB") || cs == "ICCBased(N=3)" || cs.starts_with("Indexed(DeviceRGB") || cs.starts_with("Indexed(ICCBased(N=3")
}
pub fn is_cmyk_space(cs: &str) -> bool {
    cs == "DeviceCMYK" || cs == "ICCBased(N=4)" || cs.starts_with("Indexed(DeviceCMYK")
}
pub fn is_gray_space(cs: &str) -> bool {
    cs == "DeviceGray" || cs == "ICCBased(N=1)" || cs == "CalGray" || cs.starts_with("Indexed(DeviceGray")
}

/// Checks of the source file (before conversion).
pub fn source_checks(src: &PdfInspection, o: &ConversionOptions, printer: Option<&PrinterProfile>) -> Vec<CheckResult> {
    let mut v = Vec::new();
    v.push(
        CheckResult::new("src.open", "Source parses", S::Pass, "PDF opened and page tree read")
            .measured(format!("{} pages, PDF {}", src.page_count, src.header_version))
            .tool("lopdf inspector"),
    );
    // the configuration that would actually be used (CV-AT-014): the same validation the engine applies before converting
    let mut conflicts = o.validate();
    if let Some(p) = printer {
        conflicts.extend(p.incompatibilities(o));
    }
    v.push(if conflicts.is_empty() {
        CheckResult::new("src.config", "Conversion configuration is valid", S::Pass, "the selected standard, colour mode, profiles and printer profile are compatible; the source can be converted with them").tool("configuration validation")
    } else {
        CheckResult::new("src.config", "Conversion configuration is valid", S::Fail, "the selected configuration would be rejected before any conversion starts; this is about the settings, not about the source file")
            .measured(format!("{} incompatibility(ies)", conflicts.len()))
            .evidence(conflicts.iter().map(|c| format!("{}: {}", c.field, c.message)).collect())
            .tool("configuration validation")
    });
    let missing_trim: Vec<u32> = src.pages.iter().filter(|p| p.trim.is_none() && p.art.is_none()).map(|p| p.index).collect();
    if missing_trim.is_empty() {
        v.push(CheckResult::new("src.trim", "TrimBox present on every page", S::Pass, "all pages define TrimBox/ArtBox").tool("lopdf inspector"));
    } else {
        let st = if o.standard.is_x() && !o.reconstruct_missing_trim { S::Fail } else { S::Warning };
        v.push(
            CheckResult::new(
                "src.trim",
                "TrimBox present on every page",
                st,
                if o.reconstruct_missing_trim {
                    "TrimBox missing; will be reconstructed from the configured bleed offset (explicit owner setting)"
                } else {
                    "TrimBox missing; PDF/X needs TrimBox or ArtBox and no geometry is invented from nothing"
                },
            )
            .measured(format!("missing on pages {}", list_pages(&missing_trim)))
            .tool("lopdf inspector"),
        );
    }
    let nonemb: Vec<&FontInfo> = src.fonts.iter().filter(|f| !f.embedded).collect();
    if nonemb.is_empty() {
        v.push(CheckResult::new("src.fonts", "Source fonts embedded", S::Pass, "all referenced fonts are embedded").tool("lopdf inspector"));
    } else {
        v.push(
            CheckResult::new("src.fonts", "Source fonts embedded", S::Warning, "some fonts are not embedded; the engine will substitute and embed other outlines")
                .measured(nonemb.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(", "))
                .tool("lopdf inspector"),
        );
    }
    let unknown = unknown_unembedded(src);
    if !unknown.is_empty() {
        let names = unknown.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(", ");
        v.push(if o.allow_font_substitution {
            CheckResult::new("src.fonts_unknown", "Fonts without a known equivalent", S::Warning, "substitution acknowledged by the owner; each replaced font is listed in the report").measured(names).tool("lopdf inspector")
        } else {
            CheckResult::new("src.fonts_unknown", "Fonts without a known equivalent", S::Fail, "not embedded and no metric-compatible built-in equivalent: the engine would have to guess; the conversion will not start without your acknowledgement").measured(names).tool("lopdf inspector")
        });
    }
    let rgb: BTreeSet<_> = src.pages.iter().flat_map(|p| p.color_spaces.iter()).filter(|c| is_rgb_space(c)).cloned().collect();
    let spots: BTreeSet<_> = src.pages.iter().flat_map(|p| p.spot_names.iter()).cloned().collect();
    v.push(
        CheckResult::new(
            "src.color",
            "Source colour spaces",
            if !rgb.is_empty() && matches!(o.color_mode, ColorMode::Cmyk | ColorMode::Gray) { S::Warning } else { S::Pass },
            "colour spaces found in content and images",
        )
        .measured(src.pages.iter().flat_map(|p| p.color_spaces.iter().cloned()).collect::<BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(", "))
        .evidence(if spots.is_empty() { vec![] } else { vec![format!("spot colours: {}", spots.iter().cloned().collect::<Vec<_>>().join(", "))] })
        .optional()
        .tool("lopdf inspector"),
    );
    let tp: Vec<u32> = src.pages.iter().filter(|p| p.uses_transparency()).map(|p| p.index).collect();
    v.push(
        CheckResult::new(
            "src.transparency",
            "Transparency in source",
            if tp.is_empty() { S::Pass } else if o.standard.allows_transparency() && o.preserve_transparency { S::Pass } else { S::Warning },
            if tp.is_empty() { "no live transparency found" } else { "pages use transparency; will be flattened if the target forbids it" },
        )
        .measured(if tp.is_empty() { "none".into() } else { format!("pages {}", list_pages(&tp)) })
        .optional()
        .tool("lopdf inspector"),
    );
    let annots: Vec<u32> = src.pages.iter().filter(|p| p.annot_subtypes.iter().any(|s| s != "Link")).map(|p| p.index).collect();
    v.push(
        CheckResult::new("src.annotations", "Annotations", if annots.is_empty() { S::Pass } else { S::Warning }, "non-link annotations (forms, comments, widgets) may be altered or dropped by conversion")
            .measured(if annots.is_empty() { "none".into() } else { format!("pages {}", list_pages(&annots)) })
            .optional()
            .tool("lopdf inspector"),
    );
    // image resolution at the placed size, by image class, against the minimum and maximum of the configuration
    v.push(effective_ppi_check("src.ppi", "Effective image resolution (source)", &src.images, o, false, "source"));
    v.push(
        CheckResult::new("src.marks", "Crop / registration marks", S::CannotVerify, "marks are ordinary page content; reliable automatic detection is not implemented")
            .optional()
            .tool("lopdf inspector"),
    );
    for c in v.iter_mut() {
        if matches!(c.id.as_str(), "src.config" | "src.trim" | "src.color" | "src.transparency" | "src.ppi" | "src.tac" | "src.printer" | "src.fonts") {
            c.against_config = true;
        }
    }
    if let Some(pr) = printer {
        v.push(CheckResult::new("src.printer", "Printer profile", S::Pass, format!("{} v{}", pr.name, pr.version)).optional());
    }
    v
}

pub struct OutputCtx<'a> {
    pub opts: &'a ConversionOptions,
    pub printer: Option<&'a PrinterProfile>,
    pub src: &'a PdfInspection,
    pub out: &'a PdfInspection,
    pub geometry: &'a [BoxDiff],
    pub geometry_notes: &'a [String],
    pub compare: Option<&'a [PageCompare]>,
    pub ink: Option<&'a InkReport>,
    pub run: &'a RunOutcome,
    pub validator: Option<&'a ValidatorResult>,
    /// Set when an independent validator was configured but could not produce a verdict.
    pub validator_error: Option<&'a str>,
    pub src_icc_sha: Option<&'a str>,
    pub substitutions: &'a [(String, String)],
}

pub fn parse_substitutions(stdout_and_err: &str) -> Vec<(String, String)> {
    let mut v = vec![];
    for l in stdout_and_err.lines() {
        if let Some(rest) = l.strip_prefix("Loading font ") {
            if let Some((name, tail)) = rest.split_once(" (or substitute) from ") {
                let base = tail.rsplit(['/', '\\']).next().unwrap_or(tail).trim();
                v.push((name.trim().to_string(), base.to_string()));
            }
        }
    }
    v
}

/// Warnings and errors Ghostscript printed, de-duplicated with a count, so the report can show what the engine
/// itself complained about (a clean exit code does not mean a quiet run).
pub fn engine_messages(stdout_and_err: &str) -> Vec<crate::report::EngineMessage> {
    let mut order: Vec<String> = vec![];
    let mut seen: std::collections::HashMap<String, (String, u32)> = Default::default();
    for l in stdout_and_err.lines() {
        let t = l.trim().trim_start_matches('*').trim();
        let low = t.to_lowercase();
        let level = if low.starts_with("error") || low.contains("**** error") || low.starts_with("fatal") || low.contains("unrecoverable error") {
            "error"
        } else if low.starts_with("warning") || l.contains("**** Warning") || low.starts_with("**** this file") || low.contains("substitut") && low.contains("font") || low.contains("not found") || low.contains("can't") || low.contains("cannot") {
            "warning"
        } else {
            continue;
        };
        if t.starts_with("Loading font") && !low.contains("substitute") {
            continue;
        }
        let key = t.to_string();
        match seen.get_mut(&key) {
            Some(e) => e.1 += 1,
            None => {
                order.push(key.clone());
                seen.insert(key, (level.to_string(), 1));
            }
        }
    }
    order.into_iter().map(|k| { let (level, count) = seen.remove(&k).unwrap(); crate::report::EngineMessage { level, text: k, count } }).collect()
}

/// Source fonts that are not embedded and have no metric-compatible built-in equivalent: the engine can only guess.
pub fn unknown_unembedded(src: &PdfInspection) -> Vec<&FontInfo> {
    src.fonts.iter().filter(|f| !f.embedded && !f.standard14).collect()
}

/// Per-font account of what happened to each source font (Package H).
pub fn font_outcomes(src: &PdfInspection, out: &PdfInspection, subs: &[(String, String)]) -> Vec<crate::report::FontOutcome> {
    src.fonts
        .iter()
        .map(|f| {
            let n = norm_font(&f.name);
            let in_out = out.fonts.iter().find(|g| norm_font(&g.name) == n && g.embedded);
            let sub = subs.iter().find(|(a, _)| *a == n || *a == f.name).map(|(_, w)| w.clone());
            let perm = f.embed_flags.map(crate::inspect::describe_embed_flags);
            let restricted = f.embed_flags.is_some_and(|x| x & 0x0002 != 0 && x & 0x000C == 0);
            let (outcome, note) = if f.embedded {
                if restricted {
                    ("prohibited", "The font's own licence flags forbid embedding. The converter keeps the program the source already contains but cannot confirm you hold the rights: check the font licence.".to_string())
                } else if in_out.is_some() {
                    ("retained", "Embedded in the source and embedded in the output.".to_string())
                } else {
                    ("missingInOutput", "Embedded in the source but no embedded font of this name exists in the output (text may have been converted to outlines or the font renamed). Check the text visually.".to_string())
                }
            } else if let Some(w) = &sub {
                if f.standard14 {
                    ("substituted", format!("Standard-14 face not embedded in the source; replaced by the metric-compatible outline from {w}. Letter shapes can differ slightly from the viewer's built-in face."))
                } else {
                    ("substituted", format!("NOT embedded in the source and no known equivalent: the engine used {w}. The original design is not preserved."))
                }
            } else if in_out.is_some() {
                ("embeddedByEngine", "Not embedded in the source; the engine embedded an outline for this font name.".to_string())
            } else {
                ("couldNotEmbed", "Not embedded in the source and no outline could be embedded in the output.".to_string())
            };
            crate::report::FontOutcome {
                name: f.name.clone(),
                subtype: f.subtype.clone(),
                pages: f.pages.clone(),
                source_embedded: f.embedded,
                source_subset: f.subset,
                font_file: f.font_file.clone(),
                outcome: outcome.into(),
                output_name: in_out.map(|g| g.name.clone()),
                output_subset: in_out.map(|g| g.subset),
                substituted_with: sub,
                embed_permission: perm,
                note,
            }
        })
        .collect()
}

const STD14_PREFIX: &[&str] = &["Helvetica", "Times", "Courier", "Symbol", "ZapfDingbats"];

/// Content-alignment check from the render comparison (pub so tests can exercise the wording).
pub fn visual_check(src: &PdfInspection, out: &PdfInspection, compare: Option<&[PageCompare]>) -> CheckResult {
    match compare {
        None => CheckResult::new("out.visual", "Content alignment (render comparison)", S::CannotVerify, "render comparison was not run").tool("Ghostscript pgmraw render"),
        Some(cmp) => {
            let worst = cmp.iter().map(|p| p.mismatch).fold(0.0f64, f64::max);
            let bad: Vec<&PageCompare> = cmp.iter().filter(|p| !p.same_size || p.mismatch > 0.05 || p.displaced()).collect();
            let r = if bad.is_empty() {
                CheckResult::new("out.visual", "Content alignment (render comparison)", S::Pass, format!("source and output renders agree ({} dpi first look; pages above 0.5% unmatched edges are re-checked at {} dpi with anti-aliasing and a displacement estimate; limit 5% unmatched edges per page and 2 pt uniform displacement)", crate::analysis::COMPARE_DPI, crate::analysis::REFINE_DPI))
            } else {
                let flattened = |pg: usize| src.pages.get(pg - 1).is_some_and(|p| p.uses_transparency()) && out.pages.get(pg - 1).is_some_and(|p| !p.uses_transparency());
                let ev: Vec<String> = bad
                    .iter()
                    .take(20)
                    .map(|p| {
                        let mut t = if p.same_size && p.mismatch <= 0.05 {
                            format!("p{}: edge match is {:.2}% unmatched (within the 5% limit)", p.page, p.mismatch * 100.0)
                        } else if !p.same_size {
                            format!("p{}: rendered size differs: source {}x{} px, output {}x{} px at {} dpi (a change of page size or of the visible page frame)", p.page, p.src_px.0, p.src_px.1, p.out_px.0, p.out_px.1, crate::analysis::COMPARE_DPI)
                        } else {
                            format!("p{}: {:.2}% of edge pixels have no counterpart within 1 px ({} dpi), limit 5%", p.page, p.mismatch * 100.0, if p.refined { crate::analysis::REFINE_DPI } else { crate::analysis::COMPARE_DPI })
                        };
                        if let Some(b) = p.unmatched_box_pt {
                            t.push_str(&format!("; unmatched edges lie within x {:.0}-{:.0} pt, y {:.0}-{:.0} pt", b[0], b[2], b[1], b[3]));
                        }
                        if let Some(se) = &p.shift_estimate {
                            if p.displaced() {
                                t.push_str(&format!("; the whole page content is displaced by {:+.1} pt horizontally and {:+.1} pt vertically (+x right, +y down; correlation {:.2} at that shift against {:.2} unshifted; failure from {:.0} pt)", se.dx_pt, se.dy_pt, se.corr_at_shift, se.corr_at_zero, crate::analysis::DISPLACEMENT_FAIL_PT));
                            } else if p.mismatch > 0.05 {
                                t.push_str(&format!("; no uniform displacement explains it (best shift {:+.1}/{:+.1} pt): content is clipped, missing, rescaled or redrawn", se.dx_pt, se.dy_pt));
                            }
                        }
                        if flattened(p.page) {
                            t.push_str("; this page contained transparency that was flattened, so it was re-drawn as raster");
                        }
                        t
                    })
                    .collect();
                CheckResult::new("out.visual", "Content alignment (render comparison)", S::Fail, "rendered pages differ in size or content position").evidence(ev)
            };
            let mut r = r;
            if r.status == S::Pass {
                // aligned, but report appearance changes the edge comparison deliberately ignores (flattening, blend space)
                let notes: Vec<String> = cmp
                    .iter()
                    .filter(|p| p.tone_change.is_some_and(|t| t > 0.02))
                    .take(20)
                    .map(|p| {
                        format!(
                            "p{}: edges aligned ({:.2}% unmatched, limit 5%, no displacement); tone differs by more than {:.0}/255 ink on {:.1}% of the inked area{}",
                            p.page,
                            p.mismatch * 100.0,
                            crate::analysis::TONE_DELTA,
                            p.tone_change.unwrap_or(0.0) * 100.0,
                            if src.pages.get(p.page - 1).is_some_and(|q| q.uses_transparency()) && out.pages.get(p.page - 1).is_some_and(|q| !q.uses_transparency()) { " (transparency was flattened into the output colour space; compare the page visually)" } else { "" }
                        )
                    })
                    .collect();
                r.evidence.extend(notes);
            }
            r.measured(format!("worst unmatched-edge fraction {:.3}%", worst * 100.0)).expected("<= 5.000% unmatched edges per page").tool("Ghostscript pgmraw render")
        }
    }
}

pub fn output_checks(c: &OutputCtx) -> Vec<CheckResult> {
    let (o, src, out) = (c.opts, c.src, c.out);
    let mut v = Vec::new();
    let std = o.standard;
    let tool = "lopdf inspector";

    v.push(CheckResult::new("out.open", "Output parses", S::Pass, "output opened by independent parser").measured(format!("{} pages, PDF {}", out.page_count, out.header_version)).tool(tool));

    // page count
    v.push(if src.page_count == out.page_count {
        CheckResult::new("out.pages", "Page count preserved", S::Pass, "same number of pages").measured(out.page_count.to_string()).expected(src.page_count.to_string()).tool(tool)
    } else {
        CheckResult::new("out.pages", "Page count preserved", S::Fail, "page count differs from source").measured(out.page_count.to_string()).expected(src.page_count.to_string()).tool(tool)
    });

    // geometry
    let mut g = if c.geometry.is_empty() {
        CheckResult::new("out.geometry", if o.geometry.enabled { "Page boxes match the intended geometry" } else { "Page boxes preserved (Media/Crop/Trim/Bleed/Art)" }, S::Pass, if o.geometry.enabled { "every output box equals its authorised target (the source box, or the geometry you specified) in the visual frame (origin-normalised, rotation applied)" } else { "every output box equals its authorised target, the source box (or the reconstruction you enabled), in the visual frame (origin-normalised, rotation applied)" })
            .measured(format!("{} pages compared, tolerance {} pt", src.page_count, geometry::TOLERANCE_PT))
    } else {
        CheckResult::new("out.geometry", "Page boxes preserved (Media/Crop/Trim/Bleed/Art)", S::Fail, "output boxes differ from their authorised targets")
            .measured(format!("{} differences", c.geometry.len()))
            .evidence(c.geometry.iter().take(30).map(|d| d.describe()).collect())
    };
    g.tool = "lopdf inspector".into();
    if !c.geometry_notes.is_empty() {
        g.evidence.extend(c.geometry_notes.iter().take(20).cloned());
    }
    v.push(g);

    // visual alignment
    v.push(visual_check(c.src, c.out, c.compare));

    // standard identification (label only)
    if let Some(label) = std.gts_pdfx_version() {
        let got = out.gts_pdfx_version.clone();
        let st = if got.as_deref() == Some(label) { S::Pass } else { S::Fail };
        v.push(
            CheckResult::new("out.xlabel", "PDF/X identifier present", st, "GTS_PDFXVersion in the Info dictionary. A label only: it is NOT proof of compliance.")
                .measured(got.unwrap_or_else(|| "absent".into()))
                .expected(label)
                .tool(tool),
        );
        if let Some(maxv) = std.max_pdf_version() {
            let ok = out.header_version.as_str() <= maxv;
            v.push(
                CheckResult::new("out.xversion", "PDF version limit", if ok { S::Pass } else { S::Fail }, format!("{} files are based on PDF {}", std.label(), maxv))
                    .measured(out.header_version.clone())
                    .expected(format!("<= {}", maxv))
                    .tool(tool),
            );
        }
        // TrimBox xor ArtBox
        let bad: Vec<u32> = out.pages.iter().filter(|p| p.trim.is_some() == p.art.is_some()).map(|p| p.index).collect();
        v.push(
            CheckResult::new("out.xboxes", "TrimBox or ArtBox (exactly one)", if bad.is_empty() { S::Pass } else { S::Fail }, "PDF/X requires one of TrimBox/ArtBox per page, not both")
                .measured(if bad.is_empty() { "ok".into() } else { format!("violations on pages {}", list_pages(&bad)) })
                .tool(tool),
        );
        // Trapped
        let tr = out.trapped.clone();
        v.push(
            CheckResult::new("out.xtrapped", "Trapped key", if matches!(tr.as_deref(), Some("False") | Some("True")) { S::Pass } else { S::Fail }, "PDF/X requires Trapped True or False")
                .measured(tr.unwrap_or_else(|| "absent".into()))
                .tool(tool),
        );
    }
    if std.is_a() {
        let want = match std {
            OutputStandard::PdfA1b => "1",
            OutputStandard::PdfA2b => "2",
            _ => "3",
        };
        let got = out.xmp_pdfa_part.clone();
        v.push(
            CheckResult::new("out.alabel", "PDF/A identifier present", if got.as_deref() == Some(want) { S::Pass } else { S::Fail }, "pdfaid:part in XMP. A label only: it is NOT proof of compliance.")
                .measured(got.unwrap_or_else(|| "absent".into()))
                .expected(want)
                .tool(tool),
        );
    }

    // output intent
    if std.is_x() || std.is_a() {
        let want_n = match (&o.output_intent_icc, o.color_mode) {
            (Some(i), _) => i.components,
            (None, ColorMode::Cmyk) => 4,
            (None, ColorMode::Rgb) => 3,
            (None, ColorMode::Gray) => 1,
            (None, ColorMode::Preserve) => 0,
        };
        let oi = out.output_intents.first();
        let r = match oi {
            None => CheckResult::new("out.intent", "Output intent with ICC profile", S::Fail, "no OutputIntents entry in the catalog").tool(tool),
            Some(oi) => {
                let mut ev = vec![format!("S={} OutputConditionIdentifier={} Registry={}", oi.subtype, oi.condition_identifier, oi.registry)];
                match (&oi.profile, &oi.profile_error) {
                    (Some(p), _) => {
                        let same = c.src_icc_sha.is_some_and(|s| s == p.sha256);
                        ev.push(format!("embedded profile '{}' {} components, sha256 {}", p.description, p.components, p.sha256));
                        let n_ok = want_n == 0 || p.components == want_n;
                        let st = if !n_ok || !same || oi.subtype.is_empty() { S::Fail } else { S::Pass };
                        CheckResult::new(
                            "out.intent",
                            "Output intent with ICC profile",
                            st,
                            if st == S::Pass { "embedded profile bytes are identical to the selected profile and match the colour mode" } else if !same { "embedded profile bytes differ from the selected profile" } else { "profile component count does not match the colour mode" },
                        )
                        .measured(format!("{} ({} components)", p.description, p.components))
                        .expected(format!("sha256 {}", c.src_icc_sha.unwrap_or("?")))
                        .evidence(ev)
                        .tool(tool)
                    }
                    (None, Some(e)) => CheckResult::new("out.intent", "Output intent with ICC profile", S::Fail, format!("profile unreadable: {e}")).evidence(ev).tool(tool),
                    (None, None) => CheckResult::new("out.intent", "Output intent with ICC profile", S::Fail, "output intent has no DestOutputProfile").evidence(ev).tool(tool),
                }
            }
        };
        v.push(r);
    }

    // colour
    let spaces: BTreeSet<String> = out.pages.iter().flat_map(|p| p.color_spaces.iter().cloned()).collect();
    let src_spaces: BTreeSet<String> = src.pages.iter().flat_map(|p| p.color_spaces.iter().cloned()).collect();
    let offending: Vec<String> = spaces
        .iter()
        .filter(|s| match o.color_mode {
            ColorMode::Cmyk => !(is_cmyk_space(s) || is_gray_space(s) || s.starts_with("Separation") || s.starts_with("DeviceN") || s.starts_with("Indexed(Device") && s.contains("CMYK") || s.as_str() == "Pattern" || s.as_str() == "ImageMask" || s.starts_with("inline")),
            ColorMode::Gray => !(is_gray_space(s) || s.as_str() == "ImageMask" || s.as_str() == "Pattern" || s.starts_with("inline")),
            ColorMode::Rgb => !(is_rgb_space(s) || is_gray_space(s) || s.starts_with("Separation") || s.as_str() == "Pattern" || s.as_str() == "ImageMask" || s.starts_with("inline")),
            ColorMode::Preserve => false,
        })
        .cloned()
        .collect();
    v.push(if o.color_mode == ColorMode::Preserve {
        CheckResult::new("out.color", "Colour spaces match selected mode", S::NotApplicable, "colours preserved by request").measured(spaces.iter().cloned().collect::<Vec<_>>().join(", ")).tool(tool)
    } else if offending.is_empty() {
        CheckResult::new("out.color", "Colour spaces match selected mode", S::Pass, "no content colour space outside the selected mode")
            .measured(spaces.iter().cloned().collect::<Vec<_>>().join(", "))
            .tool(tool)
    } else {
        CheckResult::new("out.color", "Colour spaces match selected mode", S::Fail, "content still uses colour spaces outside the selected mode")
            .measured(offending.join(", "))
            .evidence(vec![format!("source used: {}", src_spaces.iter().cloned().collect::<Vec<_>>().join(", "))])
            .tool(tool)
    });
    // spot colours
    let src_spots: BTreeSet<&String> = src.pages.iter().flat_map(|p| p.spot_names.iter()).collect();
    let out_spots: BTreeSet<&String> = out.pages.iter().flat_map(|p| p.spot_names.iter()).collect();
    if !src_spots.is_empty() || !out_spots.is_empty() {
        let (st, why) = if o.convert_spot_colors {
            if out_spots.is_empty() { (S::Pass, "spot colours converted to process as requested") } else { (S::Fail, "spot colours remain although conversion was requested") }
        } else if out_spots.len() < src_spots.len() {
            (S::Warning, "some spot colours no longer present (converted by the engine); verify separations")
        } else {
            (S::Pass, "spot colours preserved")
        };
        v.push(
            CheckResult::new("out.spot", "Spot colour policy", st, why)
                .measured(format!("source {:?} -> output {:?}", src_spots, out_spots))
                .optional()
                .tool(tool),
        );
    }

    // fonts
    let nonemb_out: Vec<&FontInfo> = out.fonts.iter().filter(|f| !f.embedded).collect();
    let need_embed = o.embed_all_fonts || std.is_x() || std.is_a();
    v.push(if nonemb_out.is_empty() {
        CheckResult::new("out.fonts", "All fonts embedded", S::Pass, "every font referenced by the output is embedded").measured(format!("{} fonts", out.fonts.len())).tool(tool)
    } else {
        CheckResult::new("out.fonts", "All fonts embedded", if need_embed { S::Fail } else { S::Warning }, "fonts without embedded outlines remain")
            .measured(nonemb_out.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(", "))
            .tool(tool)
    });
    // substitution
    let src_nonemb: Vec<&FontInfo> = src.fonts.iter().filter(|f| !f.embedded).collect();
    let mut subs = vec![];
    let mut hard = false;
    for f in &src_nonemb {
        if let Some((_, with)) = c.substitutions.iter().find(|(n, _)| *n == norm_font(&f.name) || *n == f.name) {
            let metric_clone = STD14_PREFIX.iter().any(|p| f.name.starts_with(p)) && f.standard14;
            if !metric_clone && !o.allow_font_substitution {
                hard = true;
            }
            subs.push(format!("{} -> {} ({})", f.name, with, if metric_clone { "standard-14 face replaced by metric-compatible URW outline" } else if o.allow_font_substitution { "NOT a known equivalent: substitution acknowledged by the owner" } else { "NOT a known equivalent" }));
        }
    }
    v.push(if src_nonemb.is_empty() {
        CheckResult::new("out.subst", "No silent font substitution", S::Pass, "all source fonts were embedded; nothing to substitute").tool(tool)
    } else if subs.is_empty() {
        CheckResult::new("out.subst", "No silent font substitution", S::CannotVerify, "source has non-embedded fonts but the engine log named no substitution; verify visually")
            .measured(src_nonemb.iter().map(|f| f.name.clone()).collect::<Vec<_>>().join(", "))
            .tool("Ghostscript log + lopdf inspector")
    } else {
        CheckResult::new("out.subst", "No silent font substitution", if hard { S::Fail } else { S::Warning }, "non-embedded source fonts were substituted; substituted text is not the original font")
            .evidence(subs)
            .tool("Ghostscript log + lopdf inspector")
    });

    // embedding rights flagged by the font programs themselves
    let restricted: Vec<String> = src.fonts.iter().filter(|f| f.embed_flags.is_some_and(|x| x & 0x0002 != 0 && x & 0x000C == 0)).map(|f| format!("{}: {}", f.name, f.embed_flags.map(crate::inspect::describe_embed_flags).unwrap_or_default())).collect();
    if !restricted.is_empty() {
        v.push(CheckResult::new("out.font_rights", "Font embedding permissions", S::Warning, "a font program's own flags forbid embedding; the converter cannot judge your licence").evidence(restricted).tool("lopdf inspector (OS/2 fsType)"));
    }

    // transparency
    let out_tp: Vec<u32> = out.pages.iter().filter(|p| p.uses_transparency()).map(|p| p.index).collect();
    let src_tp: Vec<u32> = src.pages.iter().filter(|p| p.uses_transparency()).map(|p| p.index).collect();
    let must_flat = !std.allows_transparency() || !o.preserve_transparency;
    if must_flat {
        v.push(
            CheckResult::new("out.trans", "Transparency flattened", if out_tp.is_empty() { S::Pass } else { S::Fail }, "target forbids or was asked not to keep live transparency")
                .measured(if out_tp.is_empty() { "none remaining".into() } else { format!("remains on pages {}", list_pages(&out_tp)) })
                .tool(tool),
        );
        let flattened: Vec<u32> = src_tp.clone();
        let unaffected_rast: Vec<u32> = out
            .pages
            .iter()
            .filter(|p| {
                let sp = src.pages.get(p.index as usize - 1);
                sp.is_some_and(|sp| !sp.uses_transparency() && sp.image_count == 0 && p.image_count > 0)
            })
            .map(|p| p.index)
            .collect();
        v.push(
            CheckResult::new(
                "out.flatten_scope",
                "Flattening limited to affected pages",
                if unaffected_rast.is_empty() { S::Pass } else { S::Warning },
                "pages without transparency should keep vector/text content",
            )
            .measured(format!("affected {}, unexpectedly rasterised {}", list_pages(&flattened), list_pages(&unaffected_rast)))
            .evidence(if flattened.is_empty() { vec![] } else { vec![format!("flattened pages {} may have become images (text/vector fidelity): inspect manually", list_pages(&flattened))] })
            .optional()
            .tool(tool),
        );
    } else {
        v.push(
            CheckResult::new(
                "out.trans",
                "Transparency preserved",
                if src_tp.iter().all(|p| out_tp.contains(p)) { S::Pass } else { S::Warning },
                "target permits transparency and it was requested to be kept",
            )
            .measured(format!("source pages {} | output pages {}", list_pages(&src_tp), list_pages(&out_tp)))
            .optional()
            .tool(tool),
        );
    }

    // images / ppi
    v.push(image_check(o, src, out));
    v.push(effective_ppi_check("out.ppi_range", "Effective image resolution (output)", &out.images, o, true, "output"));

    // ink coverage
    if let Some(limit) = o.tac_limit {
        v.push(match c.ink {
            None => CheckResult::new("out.tac", "Total area coverage", S::CannotVerify, "ink analysis did not run").tool("Ghostscript pamcmyk32 render"),
            Some(ink) => {
                let st = if ink.pages_over_limit.is_empty() { S::Pass } else { S::Fail };
                CheckResult::new("out.tac", "Total area coverage (local maximum)", st, "maximum over rendered pixels, not the page average")
                    .measured(format!("max {:.1}% on page {}", ink.max_tac, ink.max_tac_page))
                    .expected(format!("<= {:.0}%", limit))
                    .evidence({
                        let mut e = vec![ink.method.clone()];
                        for p in ink.pages.iter().filter(|p| p.over_limit_pixels > 0).take(20) {
                            e.push(format!("p{}: max {:.1}% at ({:.0},{:.0}) pt, {:.3}% of area above limit", p.page, p.max_tac, p.max_at_pt.0, p.max_at_pt.1, p.over_limit_pct.unwrap_or(0.0)));
                        }
                        e
                    })
                    .tool("Ghostscript pamcmyk32 render")
            }
        });
    }

    // black text
    if o.check_black_text {
        v.push(black_text_check(o, out));
    }

    // encryption
    v.push(CheckResult::new("out.encrypt", "Not encrypted", if out.encrypted { S::Fail } else { S::Pass }, "output must not be password protected").tool(tool));

    // engine log: the same classifier as the report's message list, so the counts here and the entries listed there agree
    let msgs = engine_messages(&format!("{}\n{}", c.run.stdout, c.run.stderr));
    let (n_warn, n_err) = (msgs.iter().filter(|m| m.level == "warning").map(|m| m.count).sum::<u32>(), msgs.iter().filter(|m| m.level == "error").map(|m| m.count).sum::<u32>());
    let (d_warn, d_err) = (msgs.iter().filter(|m| m.level == "warning").count(), msgs.iter().filter(|m| m.level == "error").count());
    v.push(
        CheckResult::new("out.engine", "Engine messages", if msgs.is_empty() { S::Pass } else { S::Warning }, "warnings and errors printed by Ghostscript, identical lines grouped with a count")
            .measured(format!("exit {:?}: {} warning line(s) in {} distinct message(s); {} error line(s) in {} distinct message(s)", c.run.exit_code, n_warn, d_warn, n_err, d_err))
            .evidence(msgs.iter().map(|m| format!("[{}] {}{}", m.level, m.text, if m.count > 1 { format!(" (x{})", m.count) } else { String::new() })).collect())
            .optional()
            .tool("Ghostscript log"),
    );

    // printer profile
    if let Some(p) = c.printer {
        v.extend(printer_checks(p, o, out));
    }

    // independent validation
    if std.is_x() || std.is_a() {
        v.push(match c.validator {
            Some(val) => CheckResult::new(
                "out.independent",
                "Independent standards validation",
                if val.compliant { S::Pass } else { S::Fail },
                val.summary.clone(),
            )
            .measured(format!("{} {} ({})", val.tool, val.version, val.flavour))
            .optional()
            .tool(val.tool.clone()),
            None => CheckResult::new(
                "out.independent",
                "Independent standards validation",
                S::CannotVerify,
                match c.validator_error {
                    Some(e) => format!("The independent validator was found but could not run ({e}); {} is NOT verified.", std.label()),
                    None if std.is_a() => format!("Independent validation was not performed: no PDF/A validator (veraPDF with its Java runtime) was found in the application's validators folder or at the path set in Settings. {} is NOT verified.", std.label()),
                    None => format!("Independent validation was not performed: no independent validator exists in this application for {} (veraPDF validates PDF/A only). The identifiers and structure above are not a certification.", std.label()),
                },
            )
            .optional()
            .tool("none"),
        });
    }
    v
}

fn image_check(o: &ConversionOptions, src: &PdfInspection, out: &PdfInspection) -> CheckResult {
    let tool = "lopdf inspector";
    if src.images_truncated || out.images_truncated {
        return CheckResult::new("out.ppi", "Image resolution and no upsampling", S::CannotVerify, "too many images to record individually").tool(tool);
    }
    let class_of = |i: &ImageInfo| -> (&str, &ImageClass) {
        if i.bpc == 1 || i.is_mask {
            ("mono", &o.compression.mono)
        } else if is_gray_space(&i.color_space) {
            ("gray", &o.compression.gray)
        } else {
            ("color", &o.compression.color)
        }
    };
    let mut ev = vec![];
    let mut fail = false;
    // above-target check
    for i in out.images.iter().filter(|i| i.color_space != "inline") {
        let (nm, cls) = class_of(i);
        if let Some(p) = i.ppi_x {
            if cls.downsample && p > cls.resolution as f64 * cls.threshold as f64 + 1.0 {
                // Rasters generated by transparency flattening are produced at the separately configured flatten resolution
                let flat = o.flatten_dpi as f64;
                let flattened_page = src.pages.iter().any(|q| q.index == i.page && q.uses_transparency()) && !out.pages.iter().any(|q| q.index == i.page && q.uses_transparency());
                if flattened_page && (p - flat).abs() <= flat * 0.02 + 1.0 {
                    ev.push(format!(
                        "p{} {} {:.0} ppi exceeds the {} downsampling limit ({} ppi target x {} threshold) but is a raster generated by transparency flattening at the configured flatten resolution of {:.0} ppi (a separate setting)",
                        i.page, i.name, p, nm, cls.resolution, cls.threshold, flat
                    ));
                    continue;
                }
                fail = true;
                ev.push(format!("p{} {} {:.0} ppi exceeds {} limit ({} ppi target x {} threshold) [expected at most {:.0} ppi]", i.page, i.name, p, nm, cls.resolution, cls.threshold, cls.resolution as f64 * cls.threshold as f64));
            }
        }
    }
    // Upsampling. Images are paired by their placed rectangle (an output image drawn where a source image was drawn), not by
    // order. When the page's transparency was flattened, the output raster is generated by the flattener at the flatten
    // resolution; that is not a resampling of the original image and is reported separately, never as upsampling.
    let mut up = 0;
    let mut generated = 0;
    let flat_dpi = o.flatten_dpi as f64;
    for pg in 1..=src.page_count {
        let a: Vec<&ImageInfo> = src.images.iter().filter(|i| i.page == pg && i.color_space != "inline").collect();
        let b: Vec<&ImageInfo> = out.images.iter().filter(|i| i.page == pg && i.color_space != "inline").collect();
        let src_trans = src.pages.iter().any(|p| p.index == pg && p.uses_transparency());
        let out_trans = out.pages.iter().any(|p| p.index == pg && p.uses_transparency());
        let flattened = src_trans && !out_trans;
        let mut used = vec![false; b.len()];
        let mut unmatched_src = 0;
        for x in &a {
            let m = match x.placed {
                Some(r) => b.iter().enumerate().filter(|(k, y)| !used[*k] && y.placed.is_some_and(|q| iou(r, q) >= 0.8)).max_by(|l, r2| {
                    iou(r, l.1.placed.unwrap()).partial_cmp(&iou(r, r2.1.placed.unwrap())).unwrap_or(std::cmp::Ordering::Equal)
                }),
                None => None,
            };
            // legacy pairing for inspections without placement data: same position in an equally long list
            let m = m.or_else(|| {
                if x.placed.is_none() && a.len() == b.len() {
                    let pos = a.iter().position(|z| std::ptr::eq(*z, *x))?;
                    Some((pos, &b[pos])).filter(|(k, _)| !used[*k])
                } else {
                    None
                }
            });
            let Some((k, y)) = m else {
                unmatched_src += 1;
                continue;
            };
            used[k] = true;
            let (Some(px), Some(py)) = (x.ppi_x, y.ppi_x) else { continue };
            if py > px * 1.02 + 1.0 {
                let size = match (x.placed_w_pt, x.placed_h_pt) {
                    (Some(w), Some(h)) => format!(" placed {:.1} x {:.1} pt,", w, h),
                    _ => String::new(),
                };
                let from_flatten = flattened && (py - flat_dpi).abs() <= flat_dpi * 0.02 + 1.0 && y.width as f64 > x.width as f64;
                if from_flatten {
                    generated += 1;
                    ev.push(format!(
                        "p{} {} -> {}:{} source {:.0} ppi ({}x{} px), output {:.0} ppi ({}x{} px): raster generated by transparency flattening at the configured {:.0} ppi; the original image was not resampled (not counted as upsampling)",
                        pg, x.name, y.name, size, px, x.width, x.height, py, y.width, y.height, flat_dpi
                    ));
                } else {
                    up += 1;
                    ev.push(format!(
                        "p{} {} -> {}:{} source {:.0} ppi ({}x{} px), output {:.0} ppi ({}x{} px), expected at most {:.0} ppi: upsampled{}",
                        pg, x.name, y.name, size, px, x.width, x.height, py, y.width, y.height, px * 1.02 + 1.0,
                        if flattened { format!(" (page was flattened but the output resolution is not the flatten resolution of {:.0} ppi)", flat_dpi) } else { String::new() }
                    ));
                }
            }
        }
        let unmatched_out = used.iter().filter(|u| !**u).count();
        if (unmatched_src > 0 || unmatched_out > 0) && (!a.is_empty() || !b.is_empty()) {
            let why = if flattened { "transparency was flattened, so output images are generated rasters" } else { "images were merged, split or rasterised" };
            ev.push(format!("p{}: {} source / {} output images; {} source and {} output images have no counterpart ({}); only paired images are compared", pg, a.len(), b.len(), unmatched_src, unmatched_out, why));
        }
    }
    let st = if fail || up > 0 { S::Fail } else { S::Pass };
    CheckResult::new("out.ppi", "Image resolution and no upsampling", st, "output images respect the downsampling targets and are never upsampled")
        .measured(format!("{} source images, {} output images, {} upsampled, {} raster(s) generated by transparency flattening", src.images.len(), out.images.len(), up, generated))
        .evidence(ev)
        .tool(tool)
}


/// Class used for resolution limits: monochrome (1-bit or mask), grayscale or colour.
fn ppi_class(i: &ImageInfo) -> &'static str {
    if i.bpc == 1 || i.is_mask {
        "monochrome"
    } else if is_gray_space(&i.color_space) {
        "grayscale"
    } else {
        "colour"
    }
}

/// Effective resolution (pixels per inch at the PLACED size, measured on the file itself) against the configured minimum per
/// class and the maximum. Conversion never raises resolution, so a low image is reported, not repaired. Nothing here claims
/// publisher compliance: it compares the measurement with the numbers in the active configuration.
fn effective_ppi_check(id: &str, title: &str, images: &[ImageInfo], o: &ConversionOptions, is_output: bool, what: &str) -> CheckResult {
    let tool = "lopdf inspector (placed size from the content-stream matrix)";
    let min_of = |c: &str| -> u32 {
        match c {
            "colour" => o.min_effective_ppi_warn,
            "grayscale" => o.min_effective_ppi_gray,
            _ => o.min_effective_ppi_mono,
        }
    };
    let max = o.max_effective_ppi_warn;
    let mut low = vec![];
    let mut high = vec![];
    let mut measured_n = 0usize;
    let mut unknown = 0usize;
    for i in images.iter().filter(|i| !(i.color_space == "inline" && i.ppi_x.is_none())) {
        let Some(px) = i.ppi_x else {
            unknown += 1;
            continue;
        };
        measured_n += 1;
        let py = i.ppi_y.unwrap_or(px);
        let eff = px.min(py);
        let cls = ppi_class(i);
        let size = match (i.placed_w_pt, i.placed_h_pt) {
            (Some(w), Some(h)) => format!(", placed {:.2} x {:.2} in", w / 72.0, h / 72.0),
            _ => String::new(),
        };
        let m = min_of(cls);
        if m > 0 && eff < m as f64 - 0.5 {
            low.push(format!("p{} {} ({cls}) {}x{} px{size}: {:.1} ppi, minimum {} ppi", i.page, i.name, i.width, i.height, eff, m));
        }
        if max > 0 && px.max(py) > max as f64 + 0.5 {
            high.push(format!("p{} {} ({cls}) {}x{} px{size}: {:.1} ppi, maximum {} ppi", i.page, i.name, i.width, i.height, px.max(py), max));
        }
    }
    let high_fails = is_output && o.max_effective_ppi_enforced && !high.is_empty();
    let low_fails = is_output && o.min_effective_ppi_enforced && !low.is_empty();
    let st = if high_fails || low_fails { S::Fail } else if low.is_empty() && high.is_empty() { S::Pass } else { S::Warning };
    let req = |on: bool| if on { "required" } else { "advisory" };
    let mut ev: Vec<String> = low.iter().take(200).map(|e| format!("below minimum ({}) - {e}", req(o.min_effective_ppi_enforced))).collect();
    if low.len() > 200 {
        ev.push(format!("... and {} more below the minimum", low.len() - 200));
    }
    ev.extend(high.iter().take(200).map(|e| format!("above maximum ({}) - {e}", req(o.max_effective_ppi_enforced))));
    if high.len() > 200 {
        ev.push(format!("... and {} more above the maximum", high.len() - 200));
    }
    if unknown > 0 {
        ev.push(format!("{unknown} image(s) have no determinable placed size and are not measured"));
    }
    let limits = format!(
        "minimum {} / {} / {} ppi (colour / grayscale / monochrome; 0 = not checked; {}), maximum {}",
        o.min_effective_ppi_warn,
        o.min_effective_ppi_gray,
        o.min_effective_ppi_mono,
        req(o.min_effective_ppi_enforced),
        if max == 0 { "not checked".to_string() } else { format!("{max} ppi ({})", if o.max_effective_ppi_enforced { "required by the profile" } else { "advisory" }) }
    );
    let mut r = CheckResult::new(
        id,
        title,
        st,
        format!("effective resolution of {what} images at their placed size against the configured limits: {limits}. Conversion cannot raise resolution; this is a measurement, not a statement that a publisher accepts the file"),
    )
    .measured(format!("{measured_n} images measured, {} below minimum, {} above maximum", low.len(), high.len()))
    .evidence(ev)
    .tool(tool);
    if !is_output {
        r = r.optional();
    } else if !(high_fails || low_fails) {
        r = r.optional();
    }
    if low_fails {
        r = r.measured(format!("{measured_n} images measured, {} below the REQUIRED minimum, {} above maximum; conversion never raises resolution, so the source images themselves are below the minimum", low.len(), high.len()));
    }
    r
}

fn iou(a: [f64; 4], b: [f64; 4]) -> f64 {
    let w = (a[2].min(b[2]) - a[0].max(b[0])).max(0.0);
    let h = (a[3].min(b[3]) - a[1].max(b[1])).max(0.0);
    let inter = w * h;
    let ua = (a[2] - a[0]).max(0.0) * (a[3] - a[1]).max(0.0) + (b[2] - b[0]).max(0.0) * (b[3] - b[1]).max(0.0) - inter;
    if ua <= 1e-9 { 0.0 } else { inter / ua }
}

fn black_text_check(o: &ConversionOptions, out: &PdfInspection) -> CheckResult {
    let tool = "lopdf inspector (content-stream operators)";
    let mut bad_rich = 0u32;
    let mut bad_rgb = 0u32;
    let mut ok = 0u32;
    let mut unk = 0u32;
    let mut ev = vec![];
    let mut unscanned = false;
    for p in &out.pages {
        if !p.unscanned.is_empty() {
            unscanned = true;
        }
        for b in &p.text_buckets {
            if b.size > o.small_text_pt as f64 {
                continue;
            }
            match b.class.as_str() {
                CLASS_K_ONLY | CLASS_GRAY_BLACK => ok += b.count,
                CLASS_RICH => {
                    bad_rich += b.count;
                    ev.push(format!("p{}: {}x rich black at {} pt", p.index, b.count, b.size));
                }
                CLASS_RGB_BLACK => {
                    bad_rgb += b.count;
                    ev.push(format!("p{}: {}x RGB black at {} pt", p.index, b.count, b.size));
                }
                CLASS_UNKNOWN => unk += b.count,
                _ => {}
            }
        }
    }
    let (st, why) = if bad_rich + bad_rgb > 0 {
        (S::Fail, "small black text is not K-only")
    } else if unk == 0 && !unscanned && ok == 0 {
        (S::NotApplicable, "not applicable: no text drawn with text operators at or below the limit was found, so there was nothing to classify (text that was converted to outlines or images cannot be seen by this check)")
    } else if unk > 0 || unscanned {
        (S::CannotVerify, "some small text uses colour spaces or content that cannot be classified (ICC/separation/pattern/unparsed)")
    } else {
        (S::Pass, "all small text drawn with text operators is K-only (or DeviceGray black)")
    };
    ev.push("Limit: text converted to outlines/images or drawn in patterns cannot be classified.".into());
    CheckResult::new("out.blacktext", format!("Small black text is K-only (<= {} pt)", o.small_text_pt).as_str(), st, why)
        .measured(if ok + bad_rich + bad_rgb + unk == 0 { "0 small-text runs found".to_string() } else { format!("{} small-text runs: K-only {}, rich {}, RGB {}, unclassified {}", ok + bad_rich + bad_rgb + unk, ok, bad_rich, bad_rgb, unk) })
        .evidence(ev)
        .tool(tool)
}

fn printer_checks(p: &PrinterProfile, o: &ConversionOptions, out: &PdfInspection) -> Vec<CheckResult> {
    let mut v = vec![];
    let tool = format!("printer profile {} v{} (not a printer approval)", p.id, p.version);
    let allowed = p.allowed_standards.contains(&o.standard);
    v.push(
        CheckResult::new("prn.standard", "Printer: output standard allowed", if allowed { S::Pass } else { S::Fail }, format!("{} accepts: {}", p.printer, p.allowed_standards.iter().map(|s| s.label()).collect::<Vec<_>>().join(", ")))
            .measured(o.standard.label())
            .tool(tool.clone()),
    );
    if !p.allowed_color_modes.contains(&o.color_mode) {
        v.push(CheckResult::new("prn.color", "Printer: colour mode allowed", S::Fail, "colour mode not accepted by this profile").measured(format!("{:?}", o.color_mode)).tool(tool.clone()));
    }
    if let Some(b) = p.bleed_outer_in {
        let need = b as f64 * 72.0 - geometry::TOLERANCE_PT - 0.01;
        let mut bad = vec![];
        let mut cannot = false;
        for pg in &out.pages {
            let (Some(t), Some(bl)) = (pg.trim, pg.bleed) else {
                cannot = true;
                continue;
            };
            let left = t[0] - bl[0];
            let right = bl[2] - t[2];
            let bottom = t[1] - bl[1];
            let top = bl[3] - t[3];
            // Interiors: odd pages (1-based, left-to-right) bind on the left.
            let (outer_l, outer_r) = if p.product == crate::presets::Product::Interior && p.bleed_binding_in.is_some() {
                if pg.index % 2 == 1 { (false, true) } else { (true, false) }
            } else {
                (true, true)
            };
            let mut edges = vec![("top", top), ("bottom", bottom)];
            if outer_l {
                edges.push(("left", left));
            }
            if outer_r {
                edges.push(("right", right));
            }
            for (n, e) in edges {
                if e < need {
                    bad.push(format!("p{} {} bleed {:.2} pt < {:.2} pt", pg.index, n, e, b as f64 * 72.0));
                }
            }
        }
        v.push(if !bad.is_empty() {
            CheckResult::new("prn.bleed", "Printer: bleed", S::Fail, format!("required {} in on outside/top/bottom edges", b)).evidence(bad.into_iter().take(20).collect()).tool(tool.clone())
        } else if cannot {
            CheckResult::new("prn.bleed", "Printer: bleed", S::CannotVerify, "TrimBox or BleedBox missing on some pages; bleed cannot be measured").tool(tool.clone())
        } else {
            CheckResult::new("prn.bleed", "Printer: bleed", S::Pass, format!("{} in bleed present on outside/top/bottom edges (odd pages bind left)", b)).tool(tool.clone())
        });
    }
    if let Some((w, h)) = p.trim_size_in {
        let bad: Vec<String> = out
            .pages
            .iter()
            .filter_map(|pg| {
                let t = pg.trim?;
                let (tw, th) = ((t[2] - t[0]) / 72.0, (t[3] - t[1]) / 72.0);
                ((tw - w as f64).abs() > 0.01 || (th - h as f64).abs() > 0.01).then(|| format!("p{} trim {:.3}x{:.3} in", pg.index, tw, th))
            })
            .collect();
        v.push(if bad.is_empty() {
            CheckResult::new("prn.trim", "Printer: trim size", S::Pass, format!("{}x{} in", w, h)).tool(tool.clone())
        } else {
            CheckResult::new("prn.trim", "Printer: trim size", S::Fail, "trim size differs").evidence(bad.into_iter().take(20).collect()).tool(tool.clone())
        });
    }
    // ppi minima
    let mut low = vec![];
    for i in out.images.iter().filter(|i| i.color_space != "inline") {
        let (min, cls) = if i.bpc == 1 || i.is_mask { (p.min_ppi_mono, "mono") } else if is_gray_space(&i.color_space) { (p.min_ppi_gray, "gray") } else { (p.min_ppi_color, "color") };
        if let (Some(m), Some(ppi)) = (min, i.ppi_x) {
            if ppi + 1.0 < m as f64 {
                low.push(format!("p{} {} {} {:.0} ppi < {}", i.page, i.name, cls, ppi, m));
            }
        }
        if let (Some(mx), Some(ppi)) = (p.max_ppi, i.ppi_x) {
            if ppi > mx as f64 * 1.02 {
                low.push(format!("p{} {} {:.0} ppi > recommended maximum {}", i.page, i.name, ppi, mx));
            }
        }
    }
    if p.min_ppi_color.is_some() || p.min_ppi_gray.is_some() || p.min_ppi_mono.is_some() {
        v.push(if low.is_empty() {
            CheckResult::new("prn.ppi", "Printer: image resolution", S::Pass, "all images within the printer's resolution limits").tool(tool.clone())
        } else {
            CheckResult::new("prn.ppi", "Printer: image resolution", S::Fail, "images outside the printer's resolution limits (conversion cannot add detail)").evidence(low.into_iter().take(25).collect()).tool(tool.clone())
        });
    }
    if p.forbid_encryption {
        v.push(CheckResult::new("prn.security", "Printer: no password/security", if out.encrypted { S::Fail } else { S::Pass }, "no encryption").tool(tool.clone()));
    }
    if p.forbid_marks {
        v.push(CheckResult::new("prn.marks", "Printer: no crop/registration marks", S::CannotVerify, "automatic mark detection is not implemented; inspect the preview").tool(tool.clone()));
    }
    if p.forbid_spot_colors {
        let spots: BTreeSet<&String> = out.pages.iter().flat_map(|pg| pg.spot_names.iter()).collect();
        v.push(CheckResult::new("prn.spot", "Printer: no spot colours", if spots.is_empty() { S::Pass } else { S::Fail }, "spot colours are converted by the printer").measured(format!("{:?}", spots)).tool(tool.clone()));
    }
    for u in &p.unautomatable {
        v.push(CheckResult::new("prn.manual", "Printer: manual requirement", S::CannotVerify, u.clone()).optional().tool(tool.clone()));
    }
    v
}

/// Readiness from final checks (see report::Readiness).
pub fn readiness(checks: &[CheckResult], std: OutputStandard) -> Readiness {
    let mut unverified = false;
    for c in checks {
        match c.status {
            S::Fail if c.required => return Readiness::NotReady,
            S::Fail => return Readiness::NotReady, // an informational check that fails still blocks readiness
            S::CannotVerify if c.required => unverified = true,
            _ => {}
        }
    }
    // independent validation must have passed for a standard to be called verified
    if std.is_x() || std.is_a() {
        let indep = checks.iter().find(|c| c.id == "out.independent");
        if indep.is_none_or(|c| c.status != S::Pass) {
            unverified = true;
        }
    }
    // manual printer items are information, but any printer cannot-verify means a human must still look
    if checks.iter().any(|c| c.id.starts_with("prn.") && c.status == S::CannotVerify) {
        unverified = true;
    }
    if unverified { Readiness::Unverified } else { Readiness::Verified }
}

/// Strict gating: which checks block publication of the output.
pub fn blocking(checks: &[CheckResult], strict: bool) -> Vec<&CheckResult> {
    checks
        .iter()
        .filter(|c| c.status == S::Fail && !c.id.starts_with("prn.manual") || strict && c.required && c.status == S::CannotVerify && !c.id.starts_with("prn."))
        .collect()
}

/// Preflight of a single file against the selected standard and printer profile
/// (no source to compare with): comparisons against a source are omitted.
pub fn standalone_checks(
    insp: &PdfInspection,
    o: &ConversionOptions,
    printer: Option<&PrinterProfile>,
    ink: Option<&InkReport>,
    src_icc_sha: Option<&str>,
) -> Vec<CheckResult> {
    let run = RunOutcome::default();
    let mut v = output_checks(&OutputCtx {
        opts: o,
        printer,
        src: insp,
        out: insp,
        geometry: &[],
        geometry_notes: &[],
        compare: None,
        ink,
        run: &run,
        validator: None,
        validator_error: None,
        src_icc_sha,
        substitutions: &[],
    });
    const DROP: &[&str] = &["out.pages", "out.geometry", "out.visual", "out.subst", "out.flatten_scope", "out.source_intact", "out.engine", "out.spot"];
    v.retain(|c| !DROP.contains(&c.id.as_str()));
    // without a selected profile we cannot compare the embedded profile bytes
    if src_icc_sha.is_none() {
        for c in v.iter_mut().filter(|c| c.id == "out.intent") {
            if c.status == S::Fail && c.reason.contains("differ") {
                c.status = S::Warning;
                c.reason = "output intent present; no reference profile selected to compare its bytes with".into();
            }
        }
    }
    v
}

#[cfg(test)]
mod image_check_tests {
    use super::*;
    use crate::inspect::PageInfo;

    fn img(page: u32, name: &str, w: i64, ppi: f64, rect: [f64; 4]) -> ImageInfo {
        ImageInfo {
            page,
            name: name.into(),
            width: w,
            height: w,
            bpc: 8,
            color_space: "DeviceRGB".into(),
            filters: vec![],
            is_mask: false,
            has_smask: false,
            ppi_x: Some(ppi),
            ppi_y: Some(ppi),
            placed: Some(rect),
            placed_w_pt: Some(rect[2] - rect[0]),
            placed_h_pt: Some(rect[3] - rect[1]),
        }
    }

    fn insp(images: Vec<ImageInfo>, transparent: bool) -> PdfInspection {
        let page = PageInfo { index: 1, transparency_reasons: if transparent { vec!["image with soft mask".into()] } else { vec![] }, ..Default::default() };
        PdfInspection { page_count: 1, pages: vec![page], images, ..Default::default() }
    }

    const R1: [f64; 4] = [10.0, 10.0, 45.0, 45.0];
    const R2: [f64; 4] = [60.0, 10.0, 95.0, 45.0];

    #[test]
    fn flatten_generated_raster_is_not_upsampling() {
        let o = ConversionOptions::default();
        let src = insp(vec![img(1, "Im1", 160, 328.0, R1), img(1, "Im2", 144, 288.0, R2)], true);
        let out = insp(vec![img(1, "Im7", 292, 600.0, R1), img(1, "Im8", 292, 600.0, R2)], false);
        let r = image_check(&o, &src, &out);
        assert_ne!(r.status, S::Fail, "{:?}", r.evidence);
        assert!(r.evidence.iter().any(|e| e.contains("generated by transparency flattening")), "{:?}", r.evidence);
    }

    #[test]
    fn genuine_upsampling_on_a_flattened_page_still_fails() {
        let o = ConversionOptions::default();
        let src = insp(vec![img(1, "Im1", 160, 328.0, R1)], true);
        // 450 ppi is neither the source resolution nor the 600 ppi flatten resolution
        let out = insp(vec![img(1, "Im7", 219, 450.0, R1)], false);
        let r = image_check(&o, &src, &out);
        assert_eq!(r.status, S::Fail, "{:?}", r.evidence);
        let e = r.evidence.join("\n");
        assert!(e.contains("p1 Im1 -> Im7") && e.contains("source 328 ppi") && e.contains("output 450 ppi") && e.contains("upsampled"), "{e}");
    }

    #[test]
    fn upsampling_on_a_page_without_transparency_fails_even_at_the_flatten_resolution() {
        let o = ConversionOptions::default();
        let src = insp(vec![img(1, "Im1", 160, 328.0, R1)], false);
        let out = insp(vec![img(1, "Im7", 292, 600.0, R1)], false);
        let r = image_check(&o, &src, &out);
        assert_eq!(r.status, S::Fail, "{:?}", r.evidence);
    }

    #[test]
    fn pairing_uses_the_placed_rectangle_not_the_order() {
        let o = ConversionOptions::default();
        let src = insp(vec![img(1, "Im1", 160, 328.0, R1), img(1, "Im2", 144, 288.0, R2)], false);
        // output lists the images in the opposite order, unchanged resolution
        let out = insp(vec![img(1, "Im9", 144, 288.0, R2), img(1, "Im8", 160, 328.0, R1)], false);
        let r = image_check(&o, &src, &out);
        assert_eq!(r.status, S::Pass, "{:?}", r.evidence);
    }

    fn plain(page: u32, name: &str, w: i64, ppi: f64, bpc: i64, cs: &str) -> ImageInfo {
        ImageInfo { bpc, color_space: cs.into(), ..img(page, name, w, ppi, R1) }
    }

    #[test]
    fn effective_resolution_is_judged_per_class_at_the_placed_size_with_page_and_image_listed() {
        let mut o = ConversionOptions::default();
        o.min_effective_ppi_warn = 300;
        o.min_effective_ppi_gray = 300;
        o.min_effective_ppi_mono = 600;
        o.max_effective_ppi_warn = 400;
        let imgs = vec![
            plain(3, "Im1", 160, 327.68, 8, "DeviceRGB"),
            plain(17, "Im2", 144, 288.0, 8, "DeviceRGB"),
            plain(17, "Im3", 100, 450.0, 8, "DeviceGray"),
            plain(5, "Im4", 100, 590.0, 1, "DeviceGray"),
        ];
        let r = effective_ppi_check("src.ppi", "t", &imgs, &o, false, "source");
        assert_eq!(r.status, S::Warning);
        let e = r.evidence.join("\n");
        assert!(e.contains("below minimum (advisory) - p17 Im2 (colour)") && e.contains("288.0 ppi, minimum 300"), "{e}");
        assert!(e.contains("below minimum (advisory) - p5 Im4 (monochrome)") && e.contains("minimum 600"), "{e}");
        assert!(e.contains("above maximum (advisory) - p17 Im3 (grayscale)") && e.contains("maximum 400"), "{e}");
        assert!(!e.contains("Im1"), "327.68 ppi satisfies a 300 ppi minimum: {e}");
    }

    #[test]
    fn a_maximum_fails_the_output_only_when_the_profile_requires_it() {
        let mut o = ConversionOptions::default();
        o.max_effective_ppi_warn = 600;
        let imgs = vec![plain(1, "Im1", 700, 700.0, 8, "DeviceCMYK")];
        assert_eq!(effective_ppi_check("out.ppi_range", "t", &imgs, &o, true, "output").status, S::Warning);
        o.max_effective_ppi_enforced = true;
        assert_eq!(effective_ppi_check("out.ppi_range", "t", &imgs, &o, true, "output").status, S::Fail);
        // the source is never failed by the maximum: conversion can downsample it
        assert_eq!(effective_ppi_check("src.ppi", "t", &imgs, &o, false, "source").status, S::Warning);
    }

    #[test]
    fn a_required_minimum_fails_the_output_naming_page_image_actual_and_threshold_and_never_the_source() {
        let mut o = ConversionOptions::default();
        o.min_effective_ppi_warn = 300;
        let imgs = vec![plain(17, "Im2", 144, 288.0, 8, "DeviceRGB"), plain(3, "Im1", 160, 327.68, 8, "DeviceRGB")];
        // advisory (default): a warning, never a failure
        let r = effective_ppi_check("out.ppi_range", "t", &imgs, &o, true, "output");
        assert_eq!(r.status, S::Warning);
        o.min_effective_ppi_enforced = true;
        let r = effective_ppi_check("out.ppi_range", "t", &imgs, &o, true, "output");
        assert_eq!(r.status, S::Fail);
        assert!(r.required, "a required minimum takes part in strict output acceptance");
        let e = r.evidence.join("\n");
        assert!(e.contains("below minimum (required) - p17 Im2 (colour)") && e.contains("288.0 ppi, minimum 300 ppi") && !e.contains("Im1"), "{e}");
        // the source is only ever reported: conversion cannot repair it
        assert_eq!(effective_ppi_check("src.ppi", "t", &imgs, &o, false, "source").status, S::Warning);
    }

    #[test]
    fn black_text_distinguishes_compliant_not_applicable_and_cannot_inspect() {
        let o = ConversionOptions::default();
        // no small text at all: not applicable, never a pass with "K-only 0 runs"
        let none = insp(vec![], false);
        let r = black_text_check(&o, &none);
        assert_eq!(r.status, S::NotApplicable, "{r:?}");
        assert!(r.measured.as_deref().unwrap().contains("0 small-text runs"));
        // compliant text
        let mut ok = insp(vec![], false);
        ok.pages[0].text_buckets.push(crate::inspect::TextBucket { class: CLASS_K_ONLY.into(), size: 8.0, count: 12 });
        assert_eq!(black_text_check(&o, &ok).status, S::Pass);
        // content that could not be scanned: cannot inspect
        let mut un = insp(vec![], false);
        un.pages[0].unscanned.push("form nesting deeper than 8".into());
        assert_eq!(black_text_check(&o, &un).status, S::CannotVerify);
    }
}
