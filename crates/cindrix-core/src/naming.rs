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
