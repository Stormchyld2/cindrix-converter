//! Raster-based analysis: ink coverage / total area coverage (TAC) and
//! source-vs-output visual comparison.
//!
//! Method and limits (reported with every result):
//! * Pages are rendered by Ghostscript `pamcmyk32` at `INK_DPI` (default 100).
//!   Coverage is measured per rendered pixel; features smaller than one pixel
//!   (0.25 mm at 100 dpi) can be missed or diluted by anti-aliasing-free
//!   sampling. The reported maximum is the maximum over sampled pixels, NOT the
//!   page average. Average coverage is reported separately.
//! * DeviceCMYK values are passed through by Ghostscript; ICCBased or RGB
//!   content is converted by Ghostscript's default CMYK profile, so the TAC of
//!   not-yet-converted sources is an estimate only.

use crate::gs::GsEngine;
use crate::raster::{self, Raster};
use crate::types::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::AtomicBool;

pub const INK_DPI: u32 = 100;
pub const COMPARE_DPI: u32 = 40;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInk {
    pub page: usize,
    pub width_px: usize,
    pub height_px: usize,
    /// Average coverage per colorant over the whole page, percent.
    pub avg_c: f64,
    pub avg_m: f64,
    pub avg_y: f64,
    pub avg_k: f64,
    pub avg_total: f64,
    /// Maximum per-pixel total (C+M+Y+K), percent (0..400).
    pub max_tac: f64,
    /// Location of the first maximum, in points from the page's lower-left (visual frame).
    pub max_at_pt: (f64, f64),
    /// Percentage of page area (pixels) above the limit, when a limit was given.
    pub over_limit_pct: Option<f64>,
    pub over_limit_pixels: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InkReport {
    pub dpi: u32,
    pub limit: Option<f32>,
    pub pages: Vec<PageInk>,
    pub max_tac: f64,
    pub max_tac_page: usize,
    pub pages_over_limit: Vec<usize>,
    pub method: String,
}

pub const INK_METHOD: &str = "Ghostscript pamcmyk32 render at 100 dpi; max over rendered pixels (not an average); features smaller than ~0.25 mm may be missed; non-CMYK sources are estimated through Ghostscript's default CMYK profile.";

pub fn ink_of_raster(idx: usize, r: &Raster, dpi: u32, limit: Option<f32>) -> PageInk {
    assert_eq!(r.channels, 4);
    let n = (r.width * r.height) as f64;
    let mut sums = [0u64; 4];
    let mut max_t = 0u32;
    let mut max_at = (0usize, 0usize);
    let mut over = 0u64;
    let lim_raw = limit.map(|l| (l as f64 / 100.0 * 255.0).round() as u32 + 1); // strictly above limit
    for (i, px) in r.data.chunks_exact(4).enumerate() {
        let t = px[0] as u32 + px[1] as u32 + px[2] as u32 + px[3] as u32;
        for k in 0..4 {
            sums[k] += px[k] as u64;
        }
        if t > max_t {
            max_t = t;
            max_at = (i % r.width, i / r.width);
        }
        if let Some(l) = lim_raw {
            if t >= l {
                over += 1;
            }
        }
    }
    let pct = |s: u64| s as f64 / (n * 255.0) * 100.0;
    let pt = 72.0 / dpi as f64;
    PageInk {
        page: idx,
        width_px: r.width,
        height_px: r.height,
        avg_c: pct(sums[0]),
        avg_m: pct(sums[1]),
        avg_y: pct(sums[2]),
        avg_k: pct(sums[3]),
        avg_total: pct(sums[0] + sums[1] + sums[2] + sums[3]),
        max_tac: max_t as f64 / 255.0 * 100.0,
        max_at_pt: (
            max_at.0 as f64 * pt,
            (r.height - 1 - max_at.1) as f64 * pt,
        ),
        over_limit_pct: limit.map(|_| over as f64 / n * 100.0),
        over_limit_pixels: over,
    }
}

pub fn analyze_ink(
    engine: &GsEngine,
    pdf: &Path,
    limit: Option<f32>,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(usize),
) -> Result<InkReport> {
    let mut pages = Vec::new();
    raster::render_stream(engine, pdf, "pamcmyk32", INK_DPI, cancel, &mut |i, r| {
        pages.push(ink_of_raster(i, &r, INK_DPI, limit));
        progress(i);
        Ok(())
    })?;
    let (mut mt, mut mp) = (0.0, 0);
    let mut over = vec![];
    for p in &pages {
        if p.max_tac > mt {
            mt = p.max_tac;
            mp = p.page;
        }
        if limit.is_some() && p.over_limit_pixels > 0 {
            over.push(p.page);
        }
    }
    Ok(InkReport { dpi: INK_DPI, limit, pages, max_tac: mt, max_tac_page: mp, pages_over_limit: over, method: INK_METHOD.into() })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageCompare {
    pub page: usize,
    pub same_size: bool,
    pub src_px: (usize, usize),
    pub out_px: (usize, usize),
    /// Fraction (0..1) of edge pixels in either render that have no counterpart
    /// within one pixel in the other render (position/clipping sensitive,
    /// tolerant of uniform colour shifts).
    pub mismatch: f64,
    pub mean_abs_diff: f64,
}

/// Compare luminance renders of source and output. Colour conversion shifts
/// grey levels, so the primary metric is the dark/light mask mismatch which is
/// sensitive to position/clipping changes but tolerant of colour shifts.
pub fn compare_visual(
    engine: &GsEngine,
    src: &Path,
    out: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(usize),
) -> Result<Vec<PageCompare>> {
    let mut src_pages: Vec<Raster> = Vec::new();
    // Rendering the source page-by-page and comparing streaming would need two
    // concurrent pipes; the rasters at 40 dpi are small, so hold them in memory.
    raster::render_stream(engine, src, "pgmraw", COMPARE_DPI, cancel, &mut |_, r| {
        src_pages.push(r);
        Ok(())
    })?;
    let mut res = Vec::new();
    raster::render_stream(engine, out, "pgmraw", COMPARE_DPI, cancel, &mut |i, r| {
        progress(i);
        let Some(s) = src_pages.get(i - 1) else {
            res.push(PageCompare { page: i, same_size: false, src_px: (0, 0), out_px: (r.width, r.height), mismatch: 1.0, mean_abs_diff: 255.0 });
            return Ok(());
        };
        let same = s.width == r.width && s.height == r.height;
        if !same {
            // allow +-1 px rounding differences by comparing the overlapping area
            let dw = s.width.abs_diff(r.width);
            let dh = s.height.abs_diff(r.height);
            if dw > 1 || dh > 1 {
                res.push(PageCompare { page: i, same_size: false, src_px: (s.width, s.height), out_px: (r.width, r.height), mismatch: 1.0, mean_abs_diff: 255.0 });
                return Ok(());
            }
        }
        let w = s.width.min(r.width);
        let h = s.height.min(r.height);
        let (mism, edges) = edge_mismatch(s, &r, w, h);
        let mut absd = 0u64;
        for y in 0..h {
            for x in 0..w {
                absd += s.data[y * s.width + x].abs_diff(r.data[y * r.width + x]) as u64;
            }
        }
        let n = (w * h) as f64;
        let _ = edges;
        res.push(PageCompare {
            page: i,
            same_size: same,
            src_px: (s.width, s.height),
            out_px: (r.width, r.height),
            mismatch: mism,
            mean_abs_diff: absd as f64 / n,
        });
        Ok(())
    })?;
    if res.len() != src_pages.len() {
        return Err(format!("visual comparison: source rendered {} pages, output {}", src_pages.len(), res.len()));
    }
    Ok(res)
}


const EDGE_LEVEL: i32 = 24;

fn edge_map(r: &Raster, w: usize, h: usize) -> Vec<bool> {
    let mut e = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let v = r.data[y * r.width + x] as i32;
            let right = if x + 1 < w { r.data[y * r.width + x + 1] as i32 } else { v };
            let down = if y + 1 < h { r.data[(y + 1) * r.width + x] as i32 } else { v };
            e[y * w + x] = (v - right).abs() > EDGE_LEVEL || (v - down).abs() > EDGE_LEVEL;
        }
    }
    e
}

fn near(e: &[bool], w: usize, h: usize, x: usize, y: usize) -> bool {
    for dy in -1i32..=1 {
        for dx in -1i32..=1 {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h && e[ny as usize * w + nx as usize] {
                return true;
            }
        }
    }
    false
}

/// Returns (unmatched edge fraction, edge pixel count in the union).
pub fn edge_mismatch(a: &Raster, b: &Raster, w: usize, h: usize) -> (f64, usize) {
    let ea = edge_map(a, w, h);
    let eb = edge_map(b, w, h);
    let (mut union, mut bad) = (0usize, 0usize);
    for y in 0..h {
        for x in 0..w {
            let (pa, pb) = (ea[y * w + x], eb[y * w + x]);
            if pa || pb {
                union += 1;
                if (pa && !near(&eb, w, h, x, y)) || (pb && !near(&ea, w, h, x, y)) {
                    bad += 1;
                }
            }
        }
    }
    if union == 0 { (0.0, 0) } else { (bad as f64 / union as f64, union) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ink_math() {
        // 2x2 page: one pixel 400%, rest white
        let r = Raster { width: 2, height: 2, channels: 4, data: vec![255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0] };
        let p = ink_of_raster(1, &r, 100, Some(300.0));
        assert!((p.max_tac - 400.0).abs() < 1e-9);
        assert!((p.avg_total - 100.0).abs() < 1e-9);
        assert_eq!(p.over_limit_pixels, 1);
        assert!((p.over_limit_pct.unwrap() - 25.0).abs() < 1e-9);
        assert_eq!(p.max_at_pt, (0.0, 0.72));
    }
}
