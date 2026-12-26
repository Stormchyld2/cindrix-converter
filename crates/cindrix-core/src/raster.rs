//! Rendering helpers built on Ghostscript raster devices: multi-page PNM/PAM
//! streams for comparison and ink analysis, single-page PNG previews.

use crate::gs::{self, GsEngine};
use crate::types::Result;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub struct Raster {
    pub width: usize,
    pub height: usize,
    pub channels: usize,
    pub data: Vec<u8>,
}

fn read_token<R: BufRead>(r: &mut R) -> std::io::Result<Option<String>> {
    // whitespace separated header token, '#' comments skipped
    let mut tok = String::new();
    loop {
        let buf = r.fill_buf()?;
        if buf.is_empty() {
            return Ok(if tok.is_empty() { None } else { Some(tok) });
        }
        let b = buf[0];
        if b == b'#' && tok.is_empty() {
            let mut skip = String::new();
            r.read_line(&mut skip)?;
            continue;
        }
        r.consume(1);
        if b.is_ascii_whitespace() {
            if tok.is_empty() {
                continue;
            }
            return Ok(Some(tok));
        }
        tok.push(b as char);
        if tok.len() > 32 {
            return Err(std::io::Error::other("PNM header token too long"));
        }
    }
}

/// Read the next raster (P5 gray or P7 PAM) from the stream. None at EOF.
pub fn read_next<R: BufRead>(r: &mut R) -> Result<Option<Raster>> {
    let magic = match read_token(r).map_err(|e| e.to_string())? {
        None => return Ok(None),
        Some(m) => m,
    };
    let (w, h, ch);
    match magic.as_str() {
        "P5" => {
            let t = |r: &mut R| -> Result<usize> {
                read_token(r)
                    .map_err(|e| e.to_string())?
                    .ok_or("truncated PNM header")?
                    .parse::<usize>()
                    .map_err(|_| "bad PNM header".to_string())
            };
            w = t(r)?;
            h = t(r)?;
            let maxv = t(r)?;
            if maxv != 255 {
                return Err("unsupported PNM maxval".into());
            }
            ch = 1;
        }
        "P7" => {
            let (mut ww, mut hh, mut dd) = (0, 0, 0);
            loop {
                let mut line = String::new();
                r.read_line(&mut line).map_err(|e| e.to_string())?;
                let line = line.trim();
                if line == "ENDHDR" {
                    break;
                }
                if line.is_empty() && ww == 0 && hh == 0 {
                    continue;
                }
                let mut it = line.split_whitespace();
                match (it.next(), it.next()) {
                    (Some("WIDTH"), Some(v)) => ww = v.parse().map_err(|_| "bad PAM")?,
                    (Some("HEIGHT"), Some(v)) => hh = v.parse().map_err(|_| "bad PAM")?,
                    (Some("DEPTH"), Some(v)) => dd = v.parse().map_err(|_| "bad PAM")?,
                    (None, _) if line.is_empty() => {}
                    _ => {}
                }
            }
            w = ww;
            h = hh;
            ch = dd;
        }
        other => return Err(format!("unexpected raster stream data ({other})")),
    }
    if w == 0 || h == 0 || ch == 0 || w.checked_mul(h).and_then(|x| x.checked_mul(ch)).is_none_or(|x| x > 800_000_000) {
        return Err("implausible raster dimensions".into());
    }
    let mut data = vec![0u8; w * h * ch];
    r.read_exact(&mut data).map_err(|e| format!("truncated raster: {e}"))?;
    Ok(Some(Raster { width: w, height: h, channels: ch, data }))
}

fn base_args(device: &str, dpi: u32, pdf: &Path) -> Vec<OsString> {
    let mut a: Vec<OsString> = vec![
        "-q".into(),
        "-dBATCH".into(),
        "-dNOPAUSE".into(),
        "-dSAFER".into(),
        format!("-sDEVICE={}", device).into(),
        format!("-r{}", dpi).into(),
        "-dUseMediaBox".into(),
        "-dTextAlphaBits=1".into(),
        "-dGraphicsAlphaBits=1".into(),
        "-sOutputFile=-".into(),
    ];
    a.push("-f".into());
    a.push(pdf.as_os_str().to_owned());
    a
}

/// Stream every page of `pdf` rendered with `device` (pgmraw, pamcmyk32) at `dpi`.
pub fn render_stream(
    engine: &GsEngine,
    pdf: &Path,
    device: &str,
    dpi: u32,
    cancel: &AtomicBool,
    on_page: &mut dyn FnMut(usize, Raster) -> Result<()>,
) -> Result<()> {
    let args = base_args(device, dpi, pdf);
    let mut idx = 0usize;
    let mut stream_err: Option<String> = None;
    let outcome = gs::run_binary_stream(engine, &args, cancel, &mut |src: &mut dyn Read| {
        let mut br = BufReader::with_capacity(1 << 20, src);
        loop {
            match read_next(&mut br) {
                Ok(Some(r)) => {
                    idx += 1;
                    on_page(idx, r)?;
                }
                Ok(None) => break,
                Err(e) => {
                    stream_err = Some(e.clone());
                    return Err(e);
                }
            }
        }
        Ok(())
    });
    match outcome {
        Ok(o) => {
            if o.canceled {
                return Err("canceled".into());
            }
            if o.exit_code != Some(0) {
                return Err(format!("Ghostscript render failed (exit {:?}): {}", o.exit_code, o.stderr.lines().take(5).collect::<Vec<_>>().join(" | ")));
            }
            Ok(())
        }
        Err(e) => Err(stream_err.unwrap_or(e)),
    }
}

/// Render a single page to PNG bytes (RGB; a screen preview, not a proof).
pub fn render_png(engine: &GsEngine, pdf: &Path, page: u32, dpi: u32, cancel: &AtomicBool) -> Result<Vec<u8>> {
    let mut args = base_args("png16m", dpi, pdf);
    // replace text/graphics alpha bits for nicer previews
    args.retain(|a| {
        let s = a.to_string_lossy();
        !s.starts_with("-dTextAlphaBits") && !s.starts_with("-dGraphicsAlphaBits")
    });
    args.insert(1, "-dTextAlphaBits=4".into());
    args.insert(1, "-dGraphicsAlphaBits=4".into());
    args.insert(1, format!("-dFirstPage={}", page).into());
    args.insert(1, format!("-dLastPage={}", page).into());
    let mut out = Vec::new();
    let o = gs::run_binary_stream(engine, &args, cancel, &mut |src: &mut dyn Read| {
        src.read_to_end(&mut out).map(|_| ()).map_err(|e| e.to_string())
    })?;
    if o.canceled {
        return Err("canceled".into());
    }
    if o.exit_code != Some(0) || out.is_empty() {
        return Err(format!("Preview render failed (exit {:?}): {}", o.exit_code, o.stderr.lines().take(3).collect::<Vec<_>>().join(" | ")));
    }
    Ok(out)
}
