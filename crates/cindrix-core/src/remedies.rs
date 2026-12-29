//! Preflight correction workflow (Package D): turns findings into honest, actionable remedies.
//! Nothing here modifies a PDF. A remedy is either an explicit owner setting the conversion can honour,
//! something the conversion does automatically (and reports), or a statement that the source document has to be fixed.
use crate::options::{ColorMode, ConversionOptions};
use crate::types::{CheckResult, CheckStatus};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RemedyCategory {
    /// The conversion corrects this by itself with the current settings and reports it.
    Automatic,
    /// Correctable once the owner explicitly enables a setting (offered as an action).
    OwnerSetting,
    /// Needs a fix in the originating document/application.
    SourceFix,
    /// The application cannot reliably verify or correct this.
    CannotVerify,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum RemedyAction {
    /// Set one option on the current settings, e.g. `reconstructMissingTrim = true`.
    SetOption { field: String, value: serde_json::Value, label: String },
    /// Take the owner to a screen (`icc`, `profiles`, `settings`).
    Open { screen: String, label: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Remedy {
    pub check_id: String,
    pub category: RemedyCategory,
    pub title: String,
    /// What was found, in words.
    pub finding: String,
    /// Why it matters and what the remedy does and does NOT do.
    pub explanation: String,
    pub action: Option<RemedyAction>,
    /// True when the effect can be previewed in the preview panel (geometry overlays).
    pub previewable: bool,
}

fn set(field: &str, v: serde_json::Value, label: &str) -> Option<RemedyAction> {
    Some(RemedyAction::SetOption { field: field.into(), value: v, label: label.into() })
}
fn open(screen: &str, label: &str) -> Option<RemedyAction> {
    Some(RemedyAction::Open { screen: screen.into(), label: label.into() })
}

/// Remedies for the non-passing findings of a SOURCE or OUTPUT check list under the given options.
pub fn remedies(checks: &[CheckResult], o: &ConversionOptions) -> Vec<Remedy> {
    let mut out = vec![];
    for c in checks {
        if matches!(c.status, CheckStatus::Pass | CheckStatus::NotApplicable) {
            continue;
        }
        let finding = format!("{}{}", c.reason, c.measured.as_ref().map(|m| format!(" ({m})")).unwrap_or_default());
        let mut push = |category, title: &str, explanation: &str, action: Option<RemedyAction>, previewable: bool| {
            out.push(Remedy { check_id: c.id.clone(), category, title: title.into(), finding: finding.clone(), explanation: explanation.into(), action, previewable });
        };
        match c.id.as_str() {
            "src.trim" => {
                if o.reconstruct_missing_trim {
                    push(RemedyCategory::Automatic, "TrimBox will be reconstructed",
                        "The TrimBox is rebuilt as the MediaBox inset by the configured bleed offset. This changes page-boundary metadata only: it does not crop, scale or move artwork and it does not create bleed artwork. Check the trim overlay in the preview.",
                        None, true);
                } else {
                    push(RemedyCategory::OwnerSetting, "Missing TrimBox",
                        "No TrimBox or ArtBox is defined, so the finished size is unknown. If the MediaBox is the page including bleed and the bleed amount is known, you can authorise reconstruction from the configured bleed offset (metadata only, no artwork change). Otherwise re-export with a TrimBox from the layout application.",
                        set("reconstructMissingTrim", serde_json::json!(true), "Reconstruct TrimBox from bleed offset"), true);
                }
            }
            "src.fonts_unknown" => push(RemedyCategory::OwnerSetting, "Fonts not embedded and without a known equivalent",
                "Without your acknowledgement the conversion will not start, because the engine would have to guess a replacement font. You can acknowledge the substitution (the report then lists each replaced font), or re-export the document with the fonts embedded, which is the correct fix.",
                if o.allow_font_substitution { None } else { set("allowFontSubstitution", serde_json::json!(true), "Acknowledge font substitution") }, false),
            "src.fonts" => push(RemedyCategory::SourceFix, "Fonts not embedded in the source",
                "The engine cannot embed a font it does not have; it substitutes a different font, which can change letter shapes and line breaks. Re-export the document with fonts embedded (or supply the authorised font files to the layout application). Substitution never happens silently: it is reported per font.",
                None, false),
            "src.color" if matches!(o.color_mode, ColorMode::Cmyk | ColorMode::Gray) => push(RemedyCategory::Automatic, "RGB/other colour will be converted",
                "Content is converted to the selected colour mode through the selected ICC profile. Colours can shift; check the converted preview. The preview is an RGB rendering, not a certified colour proof.",
                None, true),
            "src.transparency" if !o.standard.allows_transparency() || !o.preserve_transparency => push(RemedyCategory::Automatic, "Transparency will be flattened",
                "The target standard forbids live transparency, so affected pages are flattened at the configured resolution. Unaffected pages stay vector. Text on flattened pages may stop being selectable.",
                None, false),
            "src.transparency" => {}
            "src.ppi" | "out.ppi" | "prn.ppi" => push(RemedyCategory::SourceFix, "Low image resolution",
                "Images below the target resolution cannot be repaired by the converter: upsampling would only add pixels, not detail, and is never done. Replace the artwork with higher-resolution originals in the layout application.",
                None, false),
            "src.annotations" => push(RemedyCategory::CannotVerify, "Annotations / form fields",
                "Non-link annotations may be altered or removed by conversion and the effect cannot be fully verified. Flatten or remove them in the source application and compare the output.",
                None, false),
            "out.spot" | "prn.spot" => push(RemedyCategory::OwnerSetting, "Spot colours present",
                "Spot colours can be converted to process colours (appearance may shift) or kept if the printer allows them.",
                set("convertSpotColors", serde_json::json!(true), "Convert spot colours to process"), false),
            "out.intent" | "src.printer" => push(RemedyCategory::OwnerSetting, "Output intent / ICC profile",
                "The selected standard needs an output-intent ICC profile that matches the printing condition. Choose a compatible profile; the app will not substitute a generic one for a printer-mandated condition.",
                open("icc", "Choose an ICC profile"), false),
            "out.tac" => push(RemedyCategory::SourceFix, "Total ink coverage above the limit",
                "The converter measures ink coverage but cannot reduce it reliably with the current engine and profiles. Reduce the ink limit in the layout application (or convert with a profile whose ink limit matches) and re-export; the report lists the affected pages.",
                None, false),
            "src.open" | "out.open" => push(RemedyCategory::SourceFix, "File cannot be opened or is restricted",
                "Encrypted or damaged files are not bypassed or repaired. Ask the originator for an unrestricted export.",
                None, false),
            "out.encrypt" | "prn.security" => push(RemedyCategory::SourceFix, "Encryption / access restrictions",
                "Printers generally require an unencrypted PDF. Remove the restrictions in the originating application with the owner's authorisation; this app never bypasses protection.",
                None, false),
            "out.independent" => push(RemedyCategory::CannotVerify, "Independent standards validation unavailable",
                "Independent validation did not produce a result: PDF/X has no validator in this application, and for PDF/A the report states why the bundled veraPDF did not run. Treat the output as unverified and, for PDF/X, validate it in Acrobat Preflight or the printer's checker.",
                open("settings", "Validator status"), false),
            "prn.bleed" | "prn.trim" => push(RemedyCategory::SourceFix, "Page size or bleed does not match the printer requirement",
                "Setting a BleedBox only records a boundary; it does not create bleed artwork. Re-export at the printer's trim size with real bleed extended into the margins.",
                None, true),
            "prn.manual" => push(RemedyCategory::CannotVerify, "Manual printer requirements", "These requirements cannot be checked automatically; verify them against the printer's instructions.", None, false),
            _ => push(
                if c.status == CheckStatus::CannotVerify { RemedyCategory::CannotVerify } else { RemedyCategory::SourceFix },
                &c.title,
                if c.status == CheckStatus::CannotVerify { "This condition cannot be verified automatically." } else { "No reliable automatic correction exists. Correct it in the source document and re-run." },
                None,
                false,
            ),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn failing(id: &str) -> CheckResult {
        CheckResult::new(id, "t", CheckStatus::Fail, "bad")
    }

    #[test]
    fn missing_trim_offers_explicit_setting_then_reports_automatic() {
        let mut o = ConversionOptions::default();
        let r = remedies(&[failing("src.trim")], &o);
        assert_eq!(r[0].category, RemedyCategory::OwnerSetting);
        assert!(matches!(r[0].action, Some(RemedyAction::SetOption { .. })));
        o.reconstruct_missing_trim = true;
        let r = remedies(&[failing("src.trim")], &o);
        assert_eq!(r[0].category, RemedyCategory::Automatic);
        assert!(r[0].explanation.contains("does not create bleed"));
    }

    #[test]
    fn unfixable_findings_never_promise_a_repair() {
        let o = ConversionOptions::default();
        for id in ["src.ppi", "out.tac", "src.fonts", "out.encrypt", "prn.bleed"] {
            let r = remedies(&[failing(id)], &o);
            assert_eq!(r[0].category, RemedyCategory::SourceFix, "{id}");
            assert!(r[0].action.is_none(), "{id}");
        }
    }

    #[test]
    fn passing_checks_have_no_remedy() {
        let c = CheckResult::new("src.trim", "t", CheckStatus::Pass, "ok");
        assert!(remedies(&[c], &ConversionOptions::default()).is_empty());
    }
}
