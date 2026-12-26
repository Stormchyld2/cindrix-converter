//! Page geometry model, source→output comparison and box restoration planning.
//!
//! Boxes are compared in the *visual frame*: translated so the MediaBox
//! origin is (0,0) and rotated by /Rotate. Ghostscript normalises non-zero
//! origins and bakes rotation into the page (with `-dAutoRotatePages=/None`),
//! so raw coordinates differ even when the printed geometry is identical.

use crate::inspect::{BoxEdit, PageInfo};
use crate::options::{ConversionOptions, OutputStandard};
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
    if matches!(o.standard, OutputStandard::PdfX1a | OutputStandard::PdfX3 | OutputStandard::PdfX4) && v.trim.is_some() && v.art.is_some() {
        v.art = None;
        notes.push("ArtBox removed: PDF/X permits TrimBox or ArtBox, not both (TrimBox kept)".into());
    }
    ExpectedPage { boxes: Some(v), notes }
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
        format!("p{}: {} expected {} actual {}", self.page, self.name, fmt_opt(self.expected), fmt_opt(self.actual))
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
