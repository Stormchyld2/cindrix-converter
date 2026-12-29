//! Page geometry model, source→output comparison and box restoration planning.
//!
//! Boxes are compared in the *visual frame*: translated so the MediaBox
//! origin is (0,0) and rotated by /Rotate. Ghostscript normalises non-zero
//! origins and bakes rotation into the page (with `-dAutoRotatePages=/None`),
//! so raw coordinates differ even when the printed geometry is identical.

use crate::inspect::{BoxEdit, PageInfo};
use crate::options::{ConversionOptions, CropTarget, OutputStandard};
use crate::types::BoxRect;
use serde::{Deserialize, Serialize};

pub const TOLERANCE_PT: f64 = 0.02;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VisualBoxes {
    pub width: f64,
    pub height: f64,
    pub crop: Option<BoxRect>,
    pub trim: Option<BoxRect>,
    pub bleed: Option<BoxRect>,
    pub art: Option<BoxRect>,
}

fn r3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

/// Map a point from user space (relative to media origin) to the visual frame.
fn fwd(x: f64, y: f64, w: f64, h: f64, rot: i64) -> (f64, f64) {
    match rot {
        90 => (y, w - x),
        180 => (w - x, h - y),
        270 => (h - y, x),
        _ => (x, y),
    }
}

fn inv(u: f64, v: f64, w: f64, h: f64, rot: i64) -> (f64, f64) {
    match rot {
        90 => (w - v, u),
        180 => (w - u, h - v),
        270 => (v, h - u),
        _ => (u, v),
    }
}

fn map_box(b: BoxRect, media: BoxRect, rot: i64, f: fn(f64, f64, f64, f64, i64) -> (f64, f64)) -> BoxRect {
    let w = media[2] - media[0];
    let h = media[3] - media[1];
    let (x0, y0) = (b[0] - media[0], b[1] - media[1]);
    let (x1, y1) = (b[2] - media[0], b[3] - media[1]);
    let p = [f(x0, y0, w, h, rot), f(x1, y0, w, h, rot), f(x0, y1, w, h, rot), f(x1, y1, w, h, rot)];
    let minx = p.iter().map(|q| q.0).fold(f64::MAX, f64::min);
    let maxx = p.iter().map(|q| q.0).fold(f64::MIN, f64::max);
    let miny = p.iter().map(|q| q.1).fold(f64::MAX, f64::min);
    let maxy = p.iter().map(|q| q.1).fold(f64::MIN, f64::max);
    [r3(minx), r3(miny), r3(maxx), r3(maxy)]
}

pub fn visual(p: &PageInfo) -> VisualBoxes {
    let w = p.media[2] - p.media[0];
    let h = p.media[3] - p.media[1];
    let (vw, vh) = if p.rotate == 90 || p.rotate == 270 { (h, w) } else { (w, h) };
    let m = |b: Option<BoxRect>| b.map(|b| map_box(b, p.media, p.rotate, fwd));
    VisualBoxes { width: r3(vw), height: r3(vh), crop: m(p.crop), trim: m(p.trim), bleed: m(p.bleed), art: m(p.art) }
}

/// Convert visual-frame boxes back to the user space of an output page.
pub fn to_user_space(v: &VisualBoxes, out_page: &PageInfo) -> BoxEdit {
    let m = |b: Option<BoxRect>| {
        b.map(|b| {
            let w = out_page.media[2] - out_page.media[0];
            let h = out_page.media[3] - out_page.media[1];
            // inverse mapping, then translate back to the page's media origin
            let r = map_box_inv(b, w, h, out_page.rotate);
            [
                r3(r[0] + out_page.media[0]),
                r3(r[1] + out_page.media[1]),
                r3(r[2] + out_page.media[0]),
                r3(r[3] + out_page.media[1]),
            ]
        })
    };
    BoxEdit { crop: m(v.crop), trim: m(v.trim), bleed: m(v.bleed), art: m(v.art) }
}

fn map_box_inv(b: BoxRect, w: f64, h: f64, rot: i64) -> BoxRect {
    let p = [inv(b[0], b[1], w, h, rot), inv(b[2], b[1], w, h, rot), inv(b[0], b[3], w, h, rot), inv(b[2], b[3], w, h, rot)];
    let minx = p.iter().map(|q| q.0).fold(f64::MAX, f64::min);
    let maxx = p.iter().map(|q| q.0).fold(f64::MIN, f64::max);
    let miny = p.iter().map(|q| q.1).fold(f64::MAX, f64::min);
    let maxy = p.iter().map(|q| q.1).fold(f64::MIN, f64::max);
    [minx, miny, maxx, maxy]
}

/// How a missing/ambiguous expected box was decided; reported with evidence.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedPage {
    pub boxes: Option<VisualBoxes>,
    pub notes: Vec<String>,
}

/// Expected output boxes for each source page. Never fabricates geometry:
/// a missing TrimBox is only reconstructed from the owner-configured bleed
/// offset (`reconstruct_missing_trim`), otherwise left absent (and the
/// standard check will then fail for X formats).
pub fn expected_for(src: &PageInfo, o: &ConversionOptions) -> ExpectedPage {
    let mut v = visual(src);
    let mut notes = vec![];
    if src.user_unit != 1.0 {
        notes.push(format!("UserUnit {} is not 1; geometry compared in default user units", src.user_unit));
    }
    // CropBox equal to MediaBox is equivalent to absent.
    if let Some(c) = v.crop {
        if close_box(c, [0.0, 0.0, v.width, v.height]) {
            v.crop = None;
        }
    }
    if v.trim.is_none() && o.preserve_trim_bleed && o.reconstruct_missing_trim {
        let b = f64::from(o.bleed_inches) * 72.0;
        let t = [r3(b), r3(b), r3(v.width - b), r3(v.height - b)];
        if t[2] > t[0] && t[3] > t[1] {
            v.trim = Some(t);
            if v.bleed.is_none() {
                v.bleed = Some([0.0, 0.0, v.width, v.height]);
            }
            notes.push(format!(
                "TrimBox absent in source; reconstructed from owner-configured bleed {} in (MediaBox inset)",
                o.bleed_inches
            ));
        }
    }
    apply_edit(&mut v, src.index, o, &mut notes);
    if matches!(o.standard, OutputStandard::PdfX1a | OutputStandard::PdfX3 | OutputStandard::PdfX4) && v.trim.is_some() && v.art.is_some() {
        v.art = None;
        notes.push("ArtBox removed: PDF/X permits TrimBox or ArtBox, not both (TrimBox kept)".into());
    }
    ExpectedPage { boxes: Some(v), notes }
}

/// Parse "1-3,5,8-" into a per-page mask (index 0 = page 1). Empty = every page.
pub fn parse_pages(spec: &str, count: usize) -> Result<Vec<bool>, String> {
    let t = spec.trim();
    if t.is_empty() {
        return Ok(vec![true; count]);
    }
    let mut m = vec![false; count];
    for part in t.split(',') {
        let part = part.trim();
        let (a, b) = match part.split_once('-') {
            Some((a, b)) => (a.trim(), Some(b.trim())),
            None => (part, None),
        };
        let lo: usize = if a.is_empty() { 1 } else { a.parse().map_err(|_| format!("'{part}' is not a page or range"))? };
        let hi: usize = match b {
            None => lo,
            Some("") => count,
            Some(b) => b.parse().map_err(|_| format!("'{part}' is not a page or range"))?,
        };
        if lo == 0 || hi < lo {
            return Err(format!("'{part}' is not a valid page range"));
        }
        if lo > count {
            return Err(format!("page {lo} is outside the document ({count} pages)"));
        }
        for p in lo..=hi.min(count) {
            m[p - 1] = true;
        }
    }
    Ok(m)
}

pub fn selected(o: &ConversionOptions, index: u32) -> bool {
    if !o.geometry.enabled {
        return false;
    }
    // the page count is unknown here; parse against a generous bound and test membership
    parse_pages(&o.geometry.pages, 100_000).map(|m| m.get(index as usize - 1).copied().unwrap_or(false)).unwrap_or(false)
}

/// Options-only validation of the geometry edit.
pub fn validate_edit(o: &ConversionOptions) -> Vec<crate::options::Conflict> {
    let g = &o.geometry;
    let mut v = vec![];
    if !g.enabled {
        return v;
    }
    let c = |f: &str, m: String| crate::options::Conflict { field: f.into(), message: m };
    if !o.preserve_trim_bleed {
        v.push(c("geometry", "Page geometry editing writes boxes after conversion, which needs 'Preserve trim & bleed boxes'.".into()));
    }
    if let Err(e) = parse_pages(&g.pages, 100_000) {
        v.push(c("geometry.pages", format!("Geometry page selection: {e}.")));
    }
    if let Some([w, h]) = g.trim_size {
        if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
            v.push(c("geometry.trimSize", "Trim width and height must be greater than zero.".into()));
        }
    }
    if let Some(b) = g.bleed {
        if b.iter().any(|x| !x.is_finite() || *x < 0.0) {
            v.push(c("geometry.bleed", "Bleed values must be zero or more.".into()));
        }
    }
    if g.crop != CropTarget::Keep && !g.authorize_visible_change {
        v.push(c("geometry.crop", "Setting the CropBox changes what viewers display. Tick the authorisation to change visible content, or keep the source CropBox.".into()));
    }
    if g.trim_size.is_none() && g.bleed.is_none() && g.crop == CropTarget::Keep && !g.remove_art {
        v.push(c("geometry", "Page geometry editing is on but nothing is set. Set a trim size, bleed, crop or art-box action, or turn it off.".into()));
    }
    v
}

/// Per-page problems with the requested geometry against the real source pages (reported before conversion).
pub fn plan_problems(src: &[PageInfo], o: &ConversionOptions) -> Vec<String> {
    let g = &o.geometry;
    let mut out = vec![];
    if !g.enabled {
        return out;
    }
    let mask = parse_pages(&g.pages, src.len()).unwrap_or_default();
    for p in src {
        if !mask.get(p.index as usize - 1).copied().unwrap_or(false) {
            continue;
        }
        let mut v = visual(p);
        let mut n = vec![];
        apply_edit(&mut v, p.index, o, &mut n);
        if let Some(t) = v.trim {
            if t[0] < -TOLERANCE_PT || t[1] < -TOLERANCE_PT || t[2] > v.width + TOLERANCE_PT || t[3] > v.height + TOLERANCE_PT {
                out.push(format!("Page {}: the requested trim ({:.2} × {:.2} pt) does not fit inside the {:.2} × {:.2} pt page.", p.index, t[2] - t[0], t[3] - t[1], v.width, v.height));
            }
        }
        if g.bleed.is_some() && v.trim.is_none() {
            out.push(format!("Page {}: bleed requested but the page has no trim box and no trim size is set.", p.index));
        }
        if g.crop != CropTarget::Keep && (if g.crop == CropTarget::Trim { v.trim.is_none() } else { v.bleed.is_none() }) {
            out.push(format!("Page {}: the CropBox target does not exist on this page.", p.index));
        }
    }
    out
}

fn apply_edit(v: &mut VisualBoxes, index: u32, o: &ConversionOptions, notes: &mut Vec<String>) {
    let g = &o.geometry;
    if !selected(o, index) {
        return;
    }
    let u = |x: f64| g.units.to_pt(x);
    if let Some([w, h]) = g.trim_size {
        let (tw, th) = (u(w), u(h));
        let x0 = (v.width - tw) / 2.0 + u(g.trim_offset[0]);
        let y0 = (v.height - th) / 2.0 + u(g.trim_offset[1]);
        v.trim = Some([r3(x0), r3(y0), r3(x0 + tw), r3(y0 + th)]);
    }
    if let (Some(b), Some(t)) = (g.bleed, v.trim) {
        let raw = [t[0] - u(b[0]), t[1] - u(b[1]), t[2] + u(b[2]), t[3] + u(b[3])];
        let clamped = [raw[0].max(0.0), raw[1].max(0.0), raw[2].min(v.width), raw[3].min(v.height)];
        v.bleed = Some([r3(clamped[0]), r3(clamped[1]), r3(clamped[2]), r3(clamped[3])]);
        if !close_box(raw, clamped) {
            notes.push(format!(
                "Page {index}: the page has less artwork area beyond trim than the requested bleed; BleedBox limited to the MediaBox (real bleed available: left {:.3}, bottom {:.3}, right {:.3}, top {:.3} pt)",
                t[0], t[1], v.width - t[2], v.height - t[3]
            ));
        }
    }
    match g.crop {
        CropTarget::Trim => v.crop = v.trim,
        CropTarget::Bleed => v.crop = v.bleed,
        CropTarget::Keep => {}
    }
    if g.remove_art {
        v.art = None;
    }
    if index == 1 || !notes.iter().any(|n| n.starts_with("Boxes set")) {
        notes.push("Boxes set from the owner-specified geometry are boundary metadata: no artwork was scaled, cropped, moved or created, and a BleedBox does not create bleed.".into());
    }
}

pub fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= TOLERANCE_PT
}

pub fn close_box(a: BoxRect, b: BoxRect) -> bool {
    (0..4).all(|i| close(a[i], b[i]))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BoxDiff {
    pub page: u32,
    pub name: String,
    pub expected: Option<BoxRect>,
    pub actual: Option<BoxRect>,
}

impl BoxDiff {
    pub fn describe(&self) -> String {
        format!("p{}: {} authorised target {} but actual output {}", self.page, self.name, fmt_opt(self.expected), fmt_opt(self.actual))
    }
}

pub fn fmt_box(b: BoxRect) -> String {
    format!("[{} {} {} {}]", b[0], b[1], b[2], b[3])
}
fn fmt_opt(b: Option<BoxRect>) -> String {
    b.map(fmt_box).unwrap_or_else(|| "absent".into())
}

/// Compare a page's actual visual boxes with the expectation.
pub fn diff_page(page: u32, expected: &VisualBoxes, actual: &VisualBoxes) -> Vec<BoxDiff> {
    let mut out = vec![];
    if !close(expected.width, actual.width) || !close(expected.height, actual.height) {
        out.push(BoxDiff {
            page,
            name: "Page size".into(),
            expected: Some([0.0, 0.0, expected.width, expected.height]),
            actual: Some([0.0, 0.0, actual.width, actual.height]),
        });
    }
    let mut chk = |name: &str, e: Option<BoxRect>, a: Option<BoxRect>| {
        let same = match (e, a) {
            (None, None) => true,
            (Some(x), Some(y)) => close_box(x, y),
            // absent crop == media box
            (None, Some(y)) if name == "CropBox" => close_box(y, [0.0, 0.0, actual.width, actual.height]),
            _ => false,
        };
        if !same {
            out.push(BoxDiff { page, name: name.into(), expected: e, actual: a });
        }
    };
    chk("CropBox", expected.crop, actual.crop);
    chk("TrimBox", expected.trim, actual.trim);
    chk("BleedBox", expected.bleed, actual.bleed);
    chk("ArtBox", expected.art, actual.art);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(media: BoxRect, rot: i64, trim: Option<BoxRect>) -> PageInfo {
        PageInfo { media, rotate: rot, trim, user_unit: 1.0, ..Default::default() }
    }

    #[test]
    fn origin_is_normalised() {
        let p = page([100.0, 200.0, 550.0, 850.0], 0, Some([109.0, 209.0, 541.0, 841.0]));
        let v = visual(&p);
        assert_eq!(v.trim, Some([9.0, 9.0, 441.0, 641.0]));
        assert_eq!((v.width, v.height), (450.0, 650.0));
    }

    #[test]
    fn rotation_maps_boxes() {
        // 432x648 page rotated 90 shows as 648x432; trim inset 9 stays inset 9
        let p = page([0.0, 0.0, 432.0, 648.0], 90, Some([9.0, 9.0, 423.0, 639.0]));
        let v = visual(&p);
        assert_eq!((v.width, v.height), (648.0, 432.0));
        assert_eq!(v.trim, Some([9.0, 9.0, 639.0, 423.0]));
        // asymmetric: left margin 9 (x0=9) -> after 90deg cw, becomes bottom (y)
        let q = page([0.0, 0.0, 100.0, 200.0], 90, Some([10.0, 0.0, 100.0, 200.0]));
        assert_eq!(visual(&q).trim, Some([0.0, 0.0, 200.0, 90.0]));
    }

    #[test]
    fn inverse_round_trip() {
        for rot in [0, 90, 180, 270] {
            let p = page([5.0, 7.0, 105.0, 207.0], rot, Some([15.0, 20.0, 90.0, 180.0]));
            let v = visual(&p);
            let e = to_user_space(&v, &p);
            assert!(close_box(e.trim.unwrap(), [15.0, 20.0, 90.0, 180.0]), "rot {rot}: {:?}", e.trim);
        }
    }

    #[test]
    fn diff_detects_trim_overwrite() {
        let src = page([0.0, 0.0, 450.0, 650.0], 0, Some([9.0, 9.0, 450.0, 641.0]));
        let out = page([0.0, 0.0, 450.0, 650.0], 0, Some([0.0, 0.0, 450.0, 650.0]));
        let d = diff_page(1, &visual(&src), &visual(&out));
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].name, "TrimBox");
    }

    #[test]
    fn missing_trim_not_fabricated_unless_configured() {
        let src = page([0.0, 0.0, 300.0, 400.0], 0, None);
        let mut o = ConversionOptions::default();
        assert!(expected_for(&src, &o).boxes.unwrap().trim.is_none());
        o.reconstruct_missing_trim = true;
        let e = expected_for(&src, &o);
        assert_eq!(e.boxes.unwrap().trim, Some([9.0, 9.0, 291.0, 391.0]));
        assert!(!e.notes.is_empty());
    }
}
