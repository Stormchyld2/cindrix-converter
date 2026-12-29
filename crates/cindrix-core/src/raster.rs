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
    base_args_aa(device, dpi, pdf, 1)
}

fn base_args_aa(device: &str, dpi: u32, pdf: &Path, alpha: u32) -> Vec<OsString> {
    let mut a: Vec<OsString> = vec![
        "-q".into(),
        "-dBATCH".into(),
        "-dNOPAUSE".into(),
        "-dSAFER".into(),
        format!("-sDEVICE={}", device).into(),
        format!("-r{}", dpi).into(),
        "-dUseMediaBox".into(),
        format!("-dTextAlphaBits={alpha}").into(),
        format!("-dGraphicsAlphaBits={alpha}").into(),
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
    render_stream_aa(engine, pdf, device, dpi, 1, cancel, on_page)
}

/// Like `render_stream` with Ghostscript anti-aliasing (`alpha` = 1 none, 4 = 4x4 sub-samples). Anti-aliased renders of vector
/// text and of the same text rasterised by transparency flattening look alike; aliased (alpha 1) renders do not.
pub fn render_stream_aa(
    engine: &GsEngine,
    pdf: &Path,
    device: &str,
    dpi: u32,
    alpha: u32,
    cancel: &AtomicBool,
    on_page: &mut dyn FnMut(usize, Raster) -> Result<()>,
) -> Result<()> {
    render_pages_aa(engine, pdf, device, dpi, alpha, None, cancel, on_page)
}

/// Render only `pages` (1-based, ascending) when given; `on_page` receives the 1-based position within that list.
#[allow(clippy::too_many_arguments)]
pub fn render_pages_aa(
    engine: &GsEngine,
    pdf: &Path,
    device: &str,
    dpi: u32,
    alpha: u32,
    pages: Option<&[usize]>,
    cancel: &AtomicBool,
    on_page: &mut dyn FnMut(usize, Raster) -> Result<()>,
) -> Result<()> {
    let mut args = base_args_aa(device, dpi, pdf, alpha);
    if let Some(p) = pages {
        args.insert(1, format!("-sPageList={}", p.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",")).into());
    }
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

/// Supersampling factor for screen previews. Ghostscript's direct anti-aliasing (4x4 bits) is clearly softer/noisier than
/// rendering at a multiple of the target resolution and box-filtering down (`-dDownScaleFactor`); measured against a 4x
/// supersampled reference the RMS error fell from ~23 to ~10 grey levels at a fit-page resolution. High target resolutions
/// already have enough pixels, so they are rendered directly.
pub fn preview_supersample(dpi: f64) -> u32 {
    if dpi <= 100.0 {
        4
    } else if dpi <= 150.0 {
        3
    } else if dpi <= 250.0 {
        2
    } else {
        1
    }
}

/// Render a single page to PNG bytes (RGB; a screen preview, not a proof).
pub fn render_png(engine: &GsEngine, pdf: &Path, page: u32, dpi: u32, cancel: &AtomicBool) -> Result<Vec<u8>> {
    render_png_dpi(engine, pdf, page, dpi as f64, cancel)
}

/// Like `render_png` with a fractional resolution: the caller picks the dpi so that the PNG's pixel size equals the displayed
/// size in device pixels, which lets the viewer show it 1:1 without resampling.
pub fn render_png_dpi(engine: &GsEngine, pdf: &Path, page: u32, dpi: f64, cancel: &AtomicBool) -> Result<Vec<u8>> {
    let f = preview_supersample(dpi);
    let mut args = base_args("png16m", 72, pdf);
    args.retain(|a| {
        let s = a.to_string_lossy();
        !s.starts_with("-dTextAlphaBits") && !s.starts_with("-dGraphicsAlphaBits") && !s.starts_with("-r")
    });
    args.insert(1, "-dTextAlphaBits=4".into());
    args.insert(1, "-dGraphicsAlphaBits=4".into());
    if f > 1 {
        args.insert(1, format!("-dDownScaleFactor={f}").into());
    }
    args.insert(1, format!("-r{:.3}", dpi * f as f64).into());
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

/// Render ONE page with a raster device (pamcmyk32 / pgmraw) and return it.
pub fn render_page_raster(engine: &GsEngine, pdf: &Path, device: &str, dpi: u32, page: u32, cancel: &AtomicBool) -> Result<Raster> {
    let mut args = base_args(device, dpi, pdf);
    args.insert(1, format!("-dFirstPage={}", page).into());
    args.insert(1, format!("-dLastPage={}", page).into());
    let mut got: Option<Raster> = None;
    let mut err: Option<String> = None;
    let o = gs::run_binary_stream(engine, &args, cancel, &mut |src: &mut dyn Read| {
        let mut br = BufReader::with_capacity(1 << 20, src);
        match read_next(&mut br) {
            Ok(r) => {
                got = r;
                // let Ghostscript finish writing so it exits normally instead of failing on a closed pipe
                let _ = std::io::copy(&mut br, &mut std::io::sink());
                Ok(())
            }
            Err(e) => {
                err = Some(e.clone());
                Err(e)
            }
        }
    })?;
    if o.canceled {
        return Err("canceled".into());
    }
    if o.exit_code != Some(0) && got.is_none() {
        return Err(format!("Ghostscript render failed (exit {:?}): {}", o.exit_code, o.stderr.lines().take(3).collect::<Vec<_>>().join(" | ")));
    }
    got.ok_or_else(|| err.unwrap_or_else(|| format!("page {page} produced no raster")))
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

/// Minimal PNG encoder (8-bit RGBA) so no image crate is needed.
pub fn encode_rgba_png(width: usize, height: usize, rgba: &[u8]) -> Result<Vec<u8>> {
    use flate2::{Compression, write::ZlibEncoder};
    use std::io::Write;
    if rgba.len() != width * height * 4 {
        return Err("PNG encoder: buffer size does not match the dimensions".into());
    }
    let mut raw = Vec::with_capacity(height * (width * 4 + 1));
    for row in rgba.chunks_exact(width * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
    z.write_all(&raw).map_err(|e| e.to_string())?;
    let idat = z.finish().map_err(|e| e.to_string())?;
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    };
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IDAT", &idat);
    chunk(b"IEND", &[]);
    Ok(out)
}
