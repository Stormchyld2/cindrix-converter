//! Output file naming (Package A03) and Windows path helpers (A02). Pure functions, unit tested on every platform.

/// Remove a trailing ` (N)` collision number (N >= 2), if present.
fn strip_number(s: &str) -> Option<&str> {
    let t = s.strip_suffix(')')?;
    let open = t.rfind(" (")?;
    let digits = &t[open + 2..];
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n: u32 = digits.parse().ok()?;
    if n < 2 {
        return None;
    }
    Some(&t[..open])
}

/// Reduce a file stem to its "original" form by removing the configured conversion suffix and collision
/// numbers that earlier conversions appended, however many times they were stacked
/// (`Doc_converted`, `Doc_converted (3)`, `Doc_converted_converted`, `Doc_converted (2)_converted`).
/// Text that merely resembles a number or suffix elsewhere in the name is left alone. An empty suffix
/// never changes anything, and the result is never empty.
pub fn normalize_stem(stem: &str, suffix: &str) -> String {
    if suffix.is_empty() {
        return stem.to_string();
    }
    let mut cur = stem.to_string();
    loop {
        let mut next = cur.clone();
        if let Some(b) = strip_number(&next) {
            // a number only counts when it follows the suffix
            if b.ends_with(suffix) && b.len() > suffix.len() {
                next = b.to_string();
            }
        }
        if next.ends_with(suffix) && next.len() > suffix.len() {
            next.truncate(next.len() - suffix.len());
        } else if next == cur {
            break;
        }
        if next == cur {
            break;
        }
        cur = next;
    }
    cur
}

/// Base file name (without extension) for an output: normalised stem plus one suffix.
pub fn output_base(stem: &str, suffix: &str) -> String {
    format!("{}{}", normalize_stem(stem, suffix), suffix)
}

/// `Base`, `Base (2)`, `Base (3)` ...
pub fn numbered(base: &str, n: u32) -> String {
    if n <= 1 { base.to_string() } else { format!("{base} ({n})") }
}

/// Windows: build the `/select,"path"` argument for explorer.exe. The path must be a plain absolute path
/// with backslashes and no `\\?\` prefix; quotes are part of the argument and must be passed raw.
pub fn explorer_select_arg(path: &str) -> String {
    format!("/select,\"{}\"", windows_display_path(path))
}

/// Strip the verbatim prefix and use backslashes (explorer.exe does not accept `\\?\` or `/`).
pub fn windows_display_path(path: &str) -> String {
    let p = if let Some(r) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{}", r)
    } else if let Some(r) = path.strip_prefix(r"\\?\") {
        r.to_string()
    } else {
        path.to_string()
    };
    p.replace('/', "\\")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_suffix_and_numbers_collapse() {
        let s = "_converted";
        assert_eq!(normalize_stem("Fantasy-Chapter-01", s), "Fantasy-Chapter-01");
        assert_eq!(normalize_stem("Fantasy-Chapter-01_converted", s), "Fantasy-Chapter-01");
        assert_eq!(normalize_stem("Fantasy-Chapter-01_converted_converted", s), "Fantasy-Chapter-01");
        assert_eq!(normalize_stem("Fantasy-Artwork-Sample_converted (2)", s), "Fantasy-Artwork-Sample");
        assert_eq!(normalize_stem("Doc_converted (4)_converted (2)", s), "Doc");
        assert_eq!(output_base("Fantasy-Chapter-01_converted (3)", s), "Fantasy-Chapter-01_converted");
    }

    #[test]
    fn legitimate_text_and_numbers_are_kept() {
        let s = "_converted";
        assert_eq!(normalize_stem("Report (2)", s), "Report (2)");
        assert_eq!(normalize_stem("Chapter 12 (3)", s), "Chapter 12 (3)");
        assert_eq!(normalize_stem("my_converted_notes", s), "my_converted_notes");
        assert_eq!(normalize_stem("_converted", s), "_converted");
        assert_eq!(normalize_stem("Doc (1)", s), "Doc (1)");
        assert_eq!(normalize_stem("Doc_converted (1)", s), "Doc_converted (1)");
    }

    #[test]
    fn custom_and_empty_suffixes() {
        assert_eq!(normalize_stem("Book-print", "-print"), "Book");
        assert_eq!(normalize_stem("Book-print (7)-print", "-print"), "Book");
        assert_eq!(normalize_stem("Book_converted", "-print"), "Book_converted");
        assert_eq!(normalize_stem("Book_converted (2)", ""), "Book_converted (2)");
        assert_eq!(numbered("A_converted", 1), "A_converted");
        assert_eq!(numbered("A_converted", 4), "A_converted (4)");
    }

    #[test]
    fn explorer_argument_is_quoted_and_normalised() {
        assert_eq!(explorer_select_arg(r"C:\Out Dir\Ü ber\a b.pdf"), "/select,\"C:\\Out Dir\\Ü ber\\a b.pdf\"");
        assert_eq!(windows_display_path(r"\\?\C:\x\y.pdf"), r"C:\x\y.pdf");
        assert_eq!(windows_display_path(r"\\?\UNC\srv\share\y.pdf"), r"\\srv\share\y.pdf");
        assert_eq!(windows_display_path("C:/a/b.pdf"), r"C:\a\b.pdf");
    }
}

/// What a report documents. The scope is part of the file name so that two different reports about one document can never be
/// mistaken for each other (CV-AT-027).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportKind {
    SourcePreflight,
    ConversionReport,
    OutputPreflight,
    Diagnostics,
}

/// `<Doc>_Source-Preflight.pdf`, `<Doc>_Conversion-Report.pdf`, `<Doc>_Output-Preflight.pdf`, `CindrixConverter_Diagnostics.pdf`
/// (same stems for .md and .json). Job ids and timestamps belong inside the report, not in the name.
pub fn report_file_name(kind: ReportKind, doc: &str, ext: &str) -> String {
    let stem = |d: &str| {
        let d = d.rsplit(['/', '\\']).next().unwrap_or(d);
        let d = d.trim().trim_end_matches(".pdf").trim_end_matches(".PDF");
        // a converted output is named after its source; the report is about the document, not the suffix
        let d = d.trim_end_matches("-UNVERIFIED").trim_end_matches("_converted");
        let clean: String = d.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
        let clean = clean.trim().trim_end_matches('.').trim().to_string();
        if clean.is_empty() { "Document".to_string() } else { clean }
    };
    match kind {
        ReportKind::SourcePreflight => format!("{}_Source-Preflight.{ext}", stem(doc)),
        ReportKind::ConversionReport => format!("{}_Conversion-Report.{ext}", stem(doc)),
        ReportKind::OutputPreflight => format!("{}_Output-Preflight.{ext}", stem(doc)),
        ReportKind::Diagnostics => format!("CindrixConverter_Diagnostics.{ext}"),
    }
}

/// The first of `Name.ext`, `Name (2).ext`, `Name (3).ext` ... that does not exist in `dir`: an existing report is never the
/// default target.
pub fn first_free(dir: &std::path::Path, file_name: &str) -> String {
    let (stem, ext) = match file_name.rsplit_once('.') {
        Some((s, e)) => (s.to_string(), format!(".{e}")),
        None => (file_name.to_string(), String::new()),
    };
    for n in 1..10_000u32 {
        let cand = format!("{}{ext}", numbered(&stem, n));
        if !dir.join(&cand).exists() {
            return cand;
        }
    }
    file_name.to_string()
}

#[cfg(test)]
mod report_name_tests {
    use super::*;
    #[test]
    fn report_names_carry_scope_and_collisions_are_numbered() {
        assert_eq!(report_file_name(ReportKind::SourcePreflight, "Fantasy-Chapter-01.pdf", "pdf"), "Fantasy-Chapter-01_Source-Preflight.pdf");
        assert_eq!(report_file_name(ReportKind::ConversionReport, "My: Book?.pdf", "md"), "My_ Book__Conversion-Report.md");
        assert_eq!(report_file_name(ReportKind::OutputPreflight, "Book_converted.pdf", "json"), "Book_Output-Preflight.json");
        assert_eq!(report_file_name(ReportKind::OutputPreflight, "Book_converted-UNVERIFIED.pdf", "pdf"), "Book_Output-Preflight.pdf");
        assert_eq!(report_file_name(ReportKind::SourcePreflight, "C:\\x\\My Book.pdf", "pdf"), "My Book_Source-Preflight.pdf");
        assert_eq!(report_file_name(ReportKind::Diagnostics, "", "pdf"), "CindrixConverter_Diagnostics.pdf");
        assert_eq!(report_file_name(ReportKind::SourcePreflight, "", "pdf"), "Document_Source-Preflight.pdf");
        let d = std::env::temp_dir().join(format!("cvrn{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let n = "A_Source-Preflight.pdf";
        assert_eq!(first_free(&d, n), n);
        std::fs::write(d.join(n), b"x").unwrap();
        assert_eq!(first_free(&d, n), "A_Source-Preflight (2).pdf");
        std::fs::write(d.join("A_Source-Preflight (2).pdf"), b"x").unwrap();
        assert_eq!(first_free(&d, n), "A_Source-Preflight (3).pdf");
        let _ = std::fs::remove_dir_all(&d);
    }
}
