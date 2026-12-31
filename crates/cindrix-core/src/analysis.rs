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
/// Resolution of the source/output alignment comparison (first pass, no anti-aliasing; suspicious pages are refined with
/// anti-aliasing). History: 40 dpi with no anti-aliasing
/// (CV-AT-020) compared aliased vector text against smoothly rasterised flattened text and reported 4-32% unmatched edges for
/// content that had not moved, while a genuine 3.6 pt shift of a text page stayed below 5%.
pub const COMPARE_DPI: u32 = 40;
/// Resolution of the anti-aliased second look at suspicious pages; displacement and unmatched-region diagnostics are measured here.
pub const REFINE_DPI: u32 = 72;
pub const COMPARE_ALPHA: u32 = 1;
/// Pages whose first-pass mismatch exceeds this are re-rendered with 4x4 anti-aliasing before any verdict (vector text rendered
/// aliased differs from the same text rasterised by flattening).
pub const TONE_DELTA: f32 = 40.0;
pub const REFINE_ABOVE: f64 = 0.005;
pub const REFINE_ALPHA: u32 = 4;
const HINT_MIN_GAIN: f64 = 0.03;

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

/// Total-area-coverage heatmap of one page. Colour bands are relative to the reference limit:
/// transparent below 80 % of it, yellow 80–100 %, red above it, dark red 30 points or more above it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Heatmap {
    pub png: Vec<u8>,
    pub width_px: usize,
    pub height_px: usize,
    pub reference: f32,
    /// True when the reference came from the configured limit; false when the 300 % default was used for display.
    pub configured: bool,
    pub max_tac: f64,
    pub pixels_over: u64,
    pub pixels_near: u64,
    pub pct_over: f64,
}

pub const HEAT_DEFAULT_REFERENCE: f32 = 300.0;

pub fn heat_pixels(r: &Raster, reference: f32) -> (Vec<u8>, u64, u64, f64) {
    let lim = (f64::from(reference) / 100.0 * 255.0).round() as u32;
    let near = (f64::from(reference) * 0.8 / 100.0 * 255.0).round() as u32;
    let hard = lim + (30.0_f64 / 100.0 * 255.0).round() as u32;
    let mut out = Vec::with_capacity(r.width * r.height * 4);
    let (mut over, mut nr, mut mx) = (0u64, 0u64, 0u32);
    for px in r.data.chunks_exact(4) {
        let t = px.iter().map(|v| u32::from(*v)).sum::<u32>();
        mx = mx.max(t);
        // strictly above the limit, matching `ink_of_raster`
        if t > lim {
            over += 1;
            out.extend_from_slice(if t >= hard { &[150, 0, 0, 215] } else { &[235, 30, 30, 200] });
        } else if t > near {
            nr += 1;
            out.extend_from_slice(&[245, 205, 40, 150]);
        } else {
            out.extend_from_slice(&[0, 0, 0, 0]);
        }
    }
    (out, over, nr, f64::from(mx) / 255.0 * 100.0)
}

pub fn ink_heatmap(engine: &GsEngine, pdf: &Path, page: u32, limit: Option<f32>, cancel: &AtomicBool) -> Result<Heatmap> {
    let r = raster::render_page_raster(engine, pdf, "pamcmyk32", INK_DPI, page, cancel)?;
    let reference = limit.unwrap_or(HEAT_DEFAULT_REFERENCE);
    let (rgba, over, near, mx) = heat_pixels(&r, reference);
    let png = raster::encode_rgba_png(r.width, r.height, &rgba)?;
    Ok(Heatmap { png, width_px: r.width, height_px: r.height, reference, configured: limit.is_some(), max_tac: mx, pixels_over: over, pixels_near: near, pct_over: over as f64 / (r.width * r.height) as f64 * 100.0 })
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
    /// Bounding box (points, PDF user space from the page origin, y up) of the edge pixels that have no counterpart.
    #[serde(default)]
    pub unmatched_box_pt: Option<[f64; 4]>,
    /// Best whole-pixel shift of the output relative to the source (points; +x right, +y down) found by search, and the mismatch it leaves.
    #[serde(default)]
    pub best_shift_pt: Option<(f64, f64)>,
    #[serde(default)]
    pub mismatch_after_shift: Option<f64>,
    /// Uniform displacement of the whole output page relative to the source, estimated by correlating blurred darkness maps:
    /// (dx, dy) in points (+x right, +y down), correlation at that shift and at zero shift. `None` for pages without enough content.
    #[serde(default)]
    pub shift_estimate: Option<ShiftEstimate>,
    /// True when the page was re-rendered with anti-aliasing because the first pass was inconclusive; `mismatch` is then the refined value.
    #[serde(default)]
    pub refined: bool,
    #[serde(default)]
    pub mismatch_first_pass: Option<f64>,
    #[serde(default)]
    pub mismatch_refined: Option<f64>,
    /// Share (0..1) of the inked area of the anti-aliased render whose total ink differs by more than `TONE_DELTA` levels
    /// (0-255) between source and output. Informational: edges can be aligned while a flattened or recoloured area looks
    /// different. Only measured for pages that got the second look.
    #[serde(default)]
    pub tone_change: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShiftEstimate {
    pub dx_pt: f64,
    pub dy_pt: f64,
    pub corr_at_shift: f64,
    pub corr_at_zero: f64,
}

/// A uniform displacement of at least this many points (2 px at the comparison resolution) that the correlation supports is a
/// content-alignment failure even when the edge-match metric stays under its limit (dense text hides small shifts from it).
pub const DISPLACEMENT_FAIL_PT: f64 = 2.0;
/// Minimum correlation gain of the best shift over zero shift for the displacement to be trusted.
pub const DISPLACEMENT_MIN_GAIN: f64 = 0.05;

impl PageCompare {
    /// True when the page is uniformly displaced by a trustworthy, significant amount.
    pub fn displaced(&self) -> bool {
        self.shift_estimate.as_ref().is_some_and(|s| s.dx_pt.abs().max(s.dy_pt.abs()) >= DISPLACEMENT_FAIL_PT - 1e-9 && s.corr_at_shift - s.corr_at_zero >= DISPLACEMENT_MIN_GAIN && s.corr_at_shift > 0.5)
    }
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
    raster::render_stream_aa(engine, src, "pgmraw", COMPARE_DPI, COMPARE_ALPHA, cancel, &mut |_, r| {
        src_pages.push(r);
        Ok(())
    })?;
    let mut res = Vec::new();
    let mut hinted: std::collections::HashSet<usize> = Default::default();
    raster::render_stream_aa(engine, out, "pgmraw", COMPARE_DPI, COMPARE_ALPHA, cancel, &mut |i, r| {
        progress(i);
        let Some(s) = src_pages.get(i - 1) else {
            res.push(PageCompare { page: i, same_size: false, src_px: (0, 0), out_px: (r.width, r.height), mismatch: 1.0, mean_abs_diff: 255.0, unmatched_box_pt: None, best_shift_pt: None, mismatch_after_shift: None, shift_estimate: None, refined: false, mismatch_first_pass: None, mismatch_refined: None, tone_change: None });
            return Ok(());
        };
        let same = s.width == r.width && s.height == r.height;
        if !same {
            // allow +-1 px rounding differences by comparing the overlapping area
            let dw = s.width.abs_diff(r.width);
            let dh = s.height.abs_diff(r.height);
            if dw > 1 || dh > 1 {
                res.push(PageCompare { page: i, same_size: false, src_px: (s.width, s.height), out_px: (r.width, r.height), mismatch: 1.0, mean_abs_diff: 255.0, unmatched_box_pt: None, best_shift_pt: None, mismatch_after_shift: None, shift_estimate: None, refined: false, mismatch_first_pass: None, mismatch_refined: None, tone_change: None });
                return Ok(());
            }
        }
        let w = s.width.min(r.width);
        let h = s.height.min(r.height);
        let (mism, edges) = edge_mismatch(s, &r, w, h);
        // diagnostics (unmatched region, displacement) come from the anti-aliased second look, only for suspicious pages
        let (shift_estimate, ubox, bshift, after) = (None, None, None, None);
        // a cheap displacement hint at the coarse resolution decides whether the page needs the second look even when its
        // edge mismatch is tiny (a small uniform shift of dense text stays within the 1 px edge tolerance)
        let hint = estimate_shift(s, &r, w, h, COMPARE_DPI).is_some_and(|e| e.dx_pt.abs().max(e.dy_pt.abs()) >= 72.0 / COMPARE_DPI as f64 - 1e-9 && e.corr_at_shift - e.corr_at_zero >= HINT_MIN_GAIN);
        if hint {
            hinted.insert(i);
        }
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
            unmatched_box_pt: ubox,
            best_shift_pt: bshift,
            mismatch_after_shift: after,
            shift_estimate,
            refined: false,
            mismatch_first_pass: None,
            mismatch_refined: None,
            tone_change: None,
        });
        Ok(())
    })?;
    if res.len() != src_pages.len() {
        return Err(format!("visual comparison: source rendered {} pages, output {}", src_pages.len(), res.len()));
    }
    // second pass: anti-aliased re-render of the suspicious pages only
    let suspicious: Vec<usize> = res.iter().filter(|p| p.same_size && (p.mismatch > REFINE_ABOVE || hinted.contains(&p.page))).map(|p| p.page).collect();
    if !suspicious.is_empty() {
        drop(src_pages);
        let mut refined_src: Vec<Raster> = Vec::new();
        raster::render_pages_aa(engine, src, "pamcmyk32", REFINE_DPI, REFINE_ALPHA, Some(&suspicious), cancel, &mut |_, r| {
            refined_src.push(r);
            Ok(())
        })?;
        raster::render_pages_aa(engine, out, "pamcmyk32", REFINE_DPI, REFINE_ALPHA, Some(&suspicious), cancel, &mut |i, r| {
            let Some(s) = refined_src.get(i - 1) else { return Ok(()) };
            let page = suspicious[i - 1];
            let (w, h) = (s.width.min(r.width), s.height.min(r.height));
            if s.width.abs_diff(r.width) > 1 || s.height.abs_diff(r.height) > 1 {
                return Ok(());
            }
            let (mism, _) = edge_mismatch(s, &r, w, h);
            let mut absd = 0u64;
            let ch = s.channels.min(r.channels);
            for y in 0..h {
                for x in 0..w {
                    for c in 0..ch {
                        absd += s.data[(y * s.width + x) * s.channels + c].abs_diff(r.data[(y * r.width + x) * r.channels + c]) as u64;
                    }
                }
            }
            let absd = absd / ch.max(1) as u64;
            let shift = estimate_shift(s, &r, w, h, REFINE_DPI);
            let d = diagnose(s, &r, w, h);
            if let Some(pc) = res.iter_mut().find(|p| p.page == page) {
                // A page is judged on the LOWER of the two metrics: vector text vs flattened raster differs in the aliased first
                // pass but not in the anti-aliased one, while resampled/recompressed image detail differs in the anti-aliased
                // pass but not in the coarse one. Real movement or clipping shows in both, and the displacement estimate
                // (from the anti-aliased render) catches uniform shifts the edge metric under-reports.
                pc.mismatch_first_pass = Some(pc.mismatch);
                pc.mismatch_refined = Some(mism);
                pc.mismatch = pc.mismatch.min(mism);
                pc.mean_abs_diff = absd as f64 / (w * h) as f64;
                let m = pc.mismatch;
                pc.unmatched_box_pt = if m > DIAG_MIN_MISMATCH { d.0 } else { None };
                pc.best_shift_pt = if m > DIAG_MIN_MISMATCH { d.1 } else { None };
                pc.mismatch_after_shift = if m > DIAG_MIN_MISMATCH { d.2 } else { None };
                pc.shift_estimate = shift;
                pc.refined = true;
                pc.tone_change = Some(tone_change(s, &r, w, h));
            }
            Ok(())
        })?;
    }
    Ok(res)
}


const EDGE_LEVEL: i32 = 24;

fn edge_map(r: &Raster, w: usize, h: usize) -> Vec<bool> {
    let mut e = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            // an edge exists where ANY channel changes: a tone change that leaves two regions equally bright in grey
            // (or makes a faint boundary strong) must not create or remove edges (owner fixture page 17, CV-AT-020)
            let ch = r.channels;
            let at = |xx: usize, yy: usize, c: usize| r.data[(yy * r.width + xx) * ch + c] as i32;
            let mut is_edge = false;
            for c in 0..ch {
                let v = at(x, y, c);
                let right = if x + 1 < w { at(x + 1, y, c) } else { v };
                let down = if y + 1 < h { at(x, y + 1, c) } else { v };
                if (v - right).abs() > EDGE_LEVEL || (v - down).abs() > EDGE_LEVEL {
                    is_edge = true;
                    break;
                }
            }
            e[y * w + x] = is_edge;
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

const DIAG_MIN_MISMATCH: f64 = 0.02;
const CORR_SEARCH_PX: i32 = 6;

/// Fraction of the inked pixels (ink in either render) whose total ink differs by more than `TONE_DELTA`.
fn tone_change(a: &Raster, b: &Raster, w: usize, h: usize) -> f64 {
    let ink = |r: &Raster, x: usize, y: usize| -> f32 {
        let ch = r.channels;
        let base = (y * r.width + x) * ch;
        let sum: f32 = r.data[base..base + ch].iter().map(|&v| v as f32).sum();
        if ch == 1 { 255.0 - sum } else { sum.min(255.0) }
    };
    let (mut inked, mut changed) = (0u64, 0u64);
    for y in 0..h {
        for x in 0..w {
            let (va, vb) = (ink(a, x, y), ink(b, x, y));
            if va > 8.0 || vb > 8.0 {
                inked += 1;
                if (va - vb).abs() > TONE_DELTA {
                    changed += 1;
                }
            }
        }
    }
    if inked == 0 { 0.0 } else { changed as f64 / inked as f64 }
}

fn blurred_structure(r: &Raster, w: usize, h: usize) -> Vec<f32> {
    let mut d = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let ch = r.channels;
            let base = (y * r.width + x) * ch;
            let sum: f32 = r.data[base..base + ch].iter().map(|&v| v as f32).sum::<f32>();
            // grey rasters store brightness, CMYK rasters store ink (total ink, capped, so black text keeps full contrast)
            d[y * w + x] = if ch == 1 { 255.0 - sum } else { sum.min(255.0) };
        }
    }
    // Structure, not tone: the gradient magnitude. A page that is mostly one smooth image (owner fixture page 17) has
    // almost no correlation change when shifted if raw darkness is used, so a 2 pt displacement was invisible there.
    let mut g = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let v = d[y * w + x];
            let rx = if x + 1 < w { (d[y * w + x + 1] - v).abs() } else { 0.0 };
            let dy = if y + 1 < h { (d[(y + 1) * w + x] - v).abs() } else { 0.0 };
            g[y * w + x] = rx.max(dy);
        }
    }
    let mut d = g;
    // 3x3 box blur (separable)
    let mut t = d.clone();
    for y in 0..h {
        for x in 0..w {
            let l = if x > 0 { d[y * w + x - 1] } else { d[y * w + x] };
            let rr = if x + 1 < w { d[y * w + x + 1] } else { d[y * w + x] };
            t[y * w + x] = (l + d[y * w + x] + rr) / 3.0;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let u = if y > 0 { t[(y - 1) * w + x] } else { t[y * w + x] };
            let dn = if y + 1 < h { t[(y + 1) * w + x] } else { t[y * w + x] };
            d[y * w + x] = (u + t[y * w + x] + dn) / 3.0;
        }
    }
    d
}

/// Zero-mean normalised correlation of `a` with `b` moved by (dx, dy) pixels, over the area both cover (margin excluded).
fn corr_at(a: &[f32], b: &[f32], w: usize, h: usize, dx: i32, dy: i32, step: usize) -> f64 {
    let m = CORR_SEARCH_PX as usize;
    if w <= 2 * m + 4 || h <= 2 * m + 4 {
        return 0.0;
    }
    let (mut sa, mut sb, mut saa, mut sbb, mut sab, mut n) = (0f64, 0f64, 0f64, 0f64, 0f64, 0f64);
    for y in (m..h - m).step_by(step) {
        let by = (y as i32 - dy) as usize;
        for x in (m..w - m).step_by(step) {
            let bx = (x as i32 - dx) as usize;
            let (va, vb) = (a[y * w + x] as f64, b[by * w + bx] as f64);
            sa += va;
            sb += vb;
            saa += va * va;
            sbb += vb * vb;
            sab += va * vb;
            n += 1.0;
        }
    }
    let (ca, cb) = (saa - sa * sa / n, sbb - sb * sb / n);
    if ca < 1e-6 || cb < 1e-6 {
        return 0.0;
    }
    (sab - sa * sb / n) / (ca * cb).sqrt()
}

/// Estimate a uniform page displacement (output relative to source) by correlating blurred darkness maps (x search, then y,
/// then a local refinement). Insensitive to anti-aliasing and tone changes, sensitive to position.
pub fn estimate_shift(a: &Raster, b: &Raster, w: usize, h: usize, dpi: u32) -> Option<ShiftEstimate> {
    let (da, db) = (blurred_structure(a, w, h), blurred_structure(b, w, h));
    let c0 = corr_at(&da, &db, w, h, 0, 0, 1);
    let c0c = corr_at(&da, &db, w, h, 0, 0, 3);
    let k = CORR_SEARCH_PX;
    // coarse search on every 3rd pixel (x, then y), then an exact refinement around the winner
    let mut best = (0, 0, c0c);
    for dx in -k..=k {
        let c = corr_at(&da, &db, w, h, dx, 0, 3);
        if c > best.2 {
            best = (dx, 0, c);
        }
    }
    for dy in -k..=k {
        let c = corr_at(&da, &db, w, h, best.0, dy, 3);
        if c > best.2 {
            best = (best.0, dy, c);
        }
    }
    let coarse = (best.0, best.1);
    best = (0, 0, c0);
    for dx in coarse.0 - 1..=coarse.0 + 1 {
        for dy in coarse.1 - 1..=coarse.1 + 1 {
            if dx.abs() <= k && dy.abs() <= k {
                let c = corr_at(&da, &db, w, h, dx, dy, 1);
                if c > best.2 {
                    best = (dx, dy, c);
                }
            }
        }
    }
    if c0 == 0.0 && best.2 == 0.0 {
        return None;
    }
    let pt = 72.0 / dpi as f64;
    // `b` moved by (dx, dy) matches `a`: the output content sits at (-dx, -dy) relative to the source
    Some(ShiftEstimate { dx_pt: -(best.0 as f64) * pt, dy_pt: -(best.1 as f64) * pt, corr_at_shift: best.2, corr_at_zero: c0 })
}
const SHIFT_SEARCH_PX: i32 = 4;

/// For a page that does not match well: where are the unmatched edges, and does a simple shift of the output explain them?
/// Returns (unmatched bounding box in points, best shift in points, mismatch left after that shift).
#[allow(clippy::type_complexity)]
fn diagnose(a: &Raster, b: &Raster, w: usize, h: usize) -> (Option<[f64; 4]>, Option<(f64, f64)>, Option<f64>) {
    let pt = 72.0 / REFINE_DPI as f64;
    let ea = edge_map(a, w, h);
    let eb = edge_map(b, w, h);
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
    for y in 0..h {
        for x in 0..w {
            let (pa, pb) = (ea[y * w + x], eb[y * w + x]);
            if (pa && !near(&eb, w, h, x, y)) || (pb && !near(&ea, w, h, x, y)) {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
        }
    }
    let ubox = if x0 == usize::MAX { None } else { Some([x0 as f64 * pt, (h - 1 - y1) as f64 * pt, (x1 + 1) as f64 * pt, (h - y0) as f64 * pt]) };
    let mut best = (0i32, 0i32, f64::MAX);
    for dy in -SHIFT_SEARCH_PX..=SHIFT_SEARCH_PX {
        for dx in -SHIFT_SEARCH_PX..=SHIFT_SEARCH_PX {
            let m = shifted_mismatch(&ea, &eb, w, h, dx, dy);
            if m < best.2 {
                best = (dx, dy, m);
            }
        }
    }
    (ubox, Some((best.0 as f64 * pt, best.1 as f64 * pt)), Some(best.2))
}

/// Unmatched fraction when `eb` is moved by (dx, dy) pixels (edges falling outside are dropped).
fn shifted_mismatch(ea: &[bool], eb: &[bool], w: usize, h: usize, dx: i32, dy: i32) -> f64 {
    let mut sb = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            if eb[y * w + x] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h {
                    sb[ny as usize * w + nx as usize] = true;
                }
            }
        }
    }
    let (mut union, mut bad) = (0usize, 0usize);
    for y in 0..h {
        for x in 0..w {
            let (pa, pb) = (ea[y * w + x], sb[y * w + x]);
            if pa || pb {
                union += 1;
                if (pa && !near(&sb, w, h, x, y)) || (pb && !near(ea, w, h, x, y)) {
                    bad += 1;
                }
            }
        }
    }
    if union == 0 { 0.0 } else { bad as f64 / union as f64 }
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
