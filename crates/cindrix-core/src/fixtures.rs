//! Deterministic synthetic PDF fixtures.
//!
//! The documents are written byte-by-byte (no PDF library) so that fixture
//! generation is independent of both Ghostscript and the inspection adapter.
//! Nothing here contains real manuscripts, fonts or ICC profiles.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub struct PdfBuilder {
    objs: Vec<Vec<u8>>,
}

impl Default for PdfBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl PdfBuilder {
    pub fn new() -> Self {
        PdfBuilder { objs: Vec::new() }
    }
    /// Reserve an object number (filled in later with `set`).
    pub fn reserve(&mut self) -> usize {
        self.objs.push(Vec::new());
        self.objs.len()
    }
    pub fn set(&mut self, id: usize, body: Vec<u8>) {
        self.objs[id - 1] = body;
    }
    pub fn add(&mut self, body: impl Into<Vec<u8>>) -> usize {
        let id = self.reserve();
        self.set(id, body.into());
        id
    }
    pub fn add_stream(&mut self, dict_extra: &str, data: &[u8]) -> usize {
        let mut b = format!("<< {} /Length {} >>\nstream\n", dict_extra, data.len()).into_bytes();
        b.extend_from_slice(data);
        b.extend_from_slice(b"\nendstream");
        self.add(b)
    }
    pub fn finish(&self, root: usize, info: Option<usize>) -> Vec<u8> {
        let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::new();
        for (i, o) in self.objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(o);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref = out.len();
        let mut x = format!("xref\n0 {}\n0000000000 65535 f \n", self.objs.len() + 1);
        for off in offsets {
            let _ = writeln!(x, "{:010} 00000 n ", off);
        }
        out.extend_from_slice(x.as_bytes());
        let info_s = info.map(|i| format!(" /Info {} 0 R", i)).unwrap_or_default();
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root {} 0 R{} >>\nstartxref\n{}\n%%EOF\n",
                self.objs.len() + 1,
                root,
                info_s,
                xref
            )
            .as_bytes(),
        );
        out
    }
}

/// One page of a synthetic document.
#[derive(Clone)]
pub struct PageSpec {
    pub media: [f64; 4],
    /// Raw extra page-dictionary entries, e.g. `/TrimBox [..] /Rotate 90`.
    pub extra: String,
    pub content: String,
    /// Raw resource dictionary body (without the outer `<< >>`).
    pub resources: String,
}

impl PageSpec {
    pub fn new(media: [f64; 4], content: impl Into<String>) -> Self {
        PageSpec {
            media,
            extra: String::new(),
            content: content.into(),
            resources: "/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >>".into(),
        }
    }
    pub fn extra(mut self, e: impl Into<String>) -> Self {
        self.extra = e.into();
        self
    }
    pub fn resources(mut self, r: impl Into<String>) -> Self {
        self.resources = r.into();
        self
    }
}

fn arr(b: [f64; 4]) -> String {
    format!("[{} {} {} {}]", b[0], b[1], b[2], b[3])
}

/// Build a document. `prelude` objects (images, fonts, extgstates) may be
/// added by the caller via the closure, which returns extra resource text per page index.
pub fn build_document(pages: &[PageSpec], setup: impl FnOnce(&mut PdfBuilder)) -> Vec<u8> {
    let mut b = PdfBuilder::new();
    let catalog = b.reserve();
    let pages_id = b.reserve();
    setup(&mut b);
    let mut kids = Vec::new();
    for p in pages {
        let cid = b.add_stream("", p.content.as_bytes());
        let pid = b.add(
            format!(
                "<< /Type /Page /Parent {} 0 R /MediaBox {} /Contents {} 0 R /Resources << {} >> {} >>",
                pages_id,
                arr(p.media),
                cid,
                p.resources,
                p.extra
            )
            .into_bytes(),
        );
        kids.push(format!("{} 0 R", pid));
    }
    b.set(
        pages_id,
        format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()).into_bytes(),
    );
    b.set(catalog, format!("<< /Type /Catalog /Pages {} 0 R >>", pages_id).into_bytes());
    let info = b.add("<< /Title (Cindrix synthetic fixture) /Producer (cindrix-core fixtures) >>");
    b.finish(catalog, Some(info))
}

fn bleed_page(
    w: f64,
    h: f64,
    trim: [f64; 4],
    label: &str,
    extra: &str,
) -> PageSpec {
    // Red everywhere (bleed area), blue inside trim, black label, white marker
    // squares just inside every trim corner so alignment can be measured.
    let mut c = String::new();
    let _ = write!(c, "1 0 0 rg 0 0 {} {} re f\n", w, h);
    let _ = write!(
        c,
        "0 0 1 rg {} {} {} {} re f\n",
        trim[0],
        trim[1],
        trim[2] - trim[0],
        trim[3] - trim[1]
    );
    c.push_str("1 1 1 rg\n");
    for (x, y) in [
        (trim[0] + 4.0, trim[1] + 4.0),
        (trim[2] - 24.0, trim[1] + 4.0),
        (trim[0] + 4.0, trim[3] - 24.0),
        (trim[2] - 24.0, trim[3] - 24.0),
    ] {
        let _ = write!(c, "{} {} 20 20 re f\n", x, y);
    }
    let _ = write!(
        c,
        "0 0 0 rg BT /F1 24 Tf {} {} Td ({}) Tj ET\n",
        trim[0] + 60.0,
        (trim[1] + trim[3]) / 2.0,
        label
    );
    PageSpec::new([0.0, 0.0, w, h], c).extra(format!(
        "/TrimBox {} /BleedBox {} {}",
        arr(trim),
        arr([0.0, 0.0, w, h]),
        extra
    ))
}

/// Alternating odd/even asymmetric trim: odd pages have the binding margin on
/// the left, even pages on the right (the documented failing case).
/// Four pages with pure RGB, pure CMYK, pure gray and all three on one page (colour-space handling, Package C06).
pub fn mixed_color() -> Vec<u8> {
    let page = |c: &str| PageSpec::new([0.0, 0.0, 612.0, 792.0], c.to_string()).resources("").extra("/TrimBox [9 9 603 783] /BleedBox [0 0 612 792]");
    let rgb = "0.9 0.2 0.1 rg 60 400 200 200 re f 0.1 0.4 0.9 rg 300 400 200 200 re f\n";
    let cmyk = "0.8 0.1 0.0 0.1 k 60 100 200 200 re f 0.0 0.9 0.9 0.0 k 300 100 200 200 re f\n";
    let gray = "0.35 g 60 100 200 200 re f 0.7 g 300 100 200 200 re f 0 G 4 w 60 650 400 0 re S\n";
    build_document(&[page(rgb), page(cmyk), page(gray), page(&format!("{rgb}{cmyk}{gray}"))], |_| {})
}

pub fn geometry_alternating() -> Vec<u8> {
    let (w, h) = (450.0, 650.0);
    let pages: Vec<PageSpec> = (0..4)
        .map(|i| {
            let trim = if i % 2 == 0 { [9.0, 9.0, 450.0, 641.0] } else { [0.0, 9.0, 441.0, 641.0] };
            bleed_page(w, h, trim, &format!("Page {}", i + 1), "")
        })
        .collect();
    build_document(&pages, |_| {})
}

/// Mixed sizes, non-zero origin, rotation, missing boxes, CropBox and ArtBox.
pub fn geometry_mixed() -> Vec<u8> {
    let mut pages = Vec::new();
    // 1: A5-ish with symmetric 9pt bleed
    pages.push(bleed_page(432.0, 648.0, [9.0, 9.0, 423.0, 639.0], "Mixed 1 symmetric", ""));
    // 2: non-zero MediaBox origin
    {
        let m = [100.0, 200.0, 550.0, 850.0];
        let trim = [109.0, 209.0, 541.0, 841.0];
        let mut c = String::new();
        let _ = write!(c, "1 0 0 rg 100 200 450 650 re f 0 0 1 rg 109 209 432 632 re f\n");
        let _ = write!(c, "1 1 1 rg 113 213 20 20 re f 517 817 20 20 re f\n");
        let _ = write!(c, "0 0 0 rg BT /F1 24 Tf 160 500 Td (Mixed 2 origin) Tj ET\n");
        pages.push(PageSpec::new(m, c).extra(format!("/TrimBox {} /BleedBox {}", arr(trim), arr(m))));
    }
    // 3: landscape cover spread
    pages.push(bleed_page(1300.0, 650.0, [9.0, 9.0, 1291.0, 641.0], "Mixed 3 spread", ""));
    // 4: rotated page
    pages.push(bleed_page(432.0, 648.0, [9.0, 9.0, 423.0, 639.0], "Mixed 4 rotated", "/Rotate 90"));
    // 5: no boxes at all
    pages.push(PageSpec::new(
        [0.0, 0.0, 300.0, 400.0],
        "0.8 0.8 0.8 rg 0 0 300 400 re f 0 0 0 rg BT /F1 18 Tf 40 200 Td (Mixed 5 no boxes) Tj ET\n",
    ));
    // 6: CropBox smaller than MediaBox + ArtBox
    pages.push(bleed_page(
        432.0,
        648.0,
        [9.0, 9.0, 423.0, 639.0],
        "Mixed 6 crop art",
        "/CropBox [0 0 432 648] /ArtBox [30 30 400 620]",
    ));
    build_document(&pages, |_| {})
}

pub fn cover_spread() -> Vec<u8> {
    build_document(&[bleed_page(1300.0, 650.0, [9.0, 9.0, 1291.0, 641.0], "Cover spread", "")], |_| {})
}

/// Fonts: standard-14 non-embedded, an unknown non-embedded face and text.
pub fn fonts() -> Vec<u8> {
    let c = "BT /F1 18 Tf 50 700 Td (Helvetica not embedded) Tj ET\n\
             BT /F2 18 Tf 50 650 Td (Times not embedded) Tj ET\n\
             BT /F3 18 Tf 50 600 Td (Unknown face FooBarSans) Tj ET\n";
    let res = "/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> \
               /F2 << /Type /Font /Subtype /Type1 /BaseFont /Times-Roman >> \
               /F3 << /Type /Font /Subtype /TrueType /BaseFont /FooBarSans /FirstChar 32 /LastChar 32 /Widths [500] \
               /FontDescriptor << /Type /FontDescriptor /FontName /FooBarSans /Flags 32 /FontBBox [0 -200 1000 900] /ItalicAngle 0 /Ascent 900 /Descent -200 /CapHeight 700 /StemV 80 >> >> >>";
    build_document(&[PageSpec::new([0.0, 0.0, 612.0, 792.0], c).resources(res)], |_| {})
}

fn raw_image(w: usize, h: usize, cs: &str, bpc: u8, comps: usize, seed: u8) -> Vec<u8> {
    let row_bytes = (w * comps * bpc as usize).div_ceil(8);
    let mut data = Vec::with_capacity(row_bytes * h);
    for y in 0..h {
        for x in 0..row_bytes {
            let v = ((x * 7 + y * 13) as u8).wrapping_add(seed);
            data.push(v);
        }
    }
    let mut out = format!(
        "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace {} /BitsPerComponent {} /Length {} >>\nstream\n",
        w, h, cs, bpc, data.len()
    )
    .into_bytes();
    out.extend_from_slice(&data);
    out.extend_from_slice(b"\nendstream");
    out
}

/// Images with exactly known effective resolution, each placed 1 inch wide.
/// Returns also the expectations as (name, ppi) in the file's documentation.
pub fn images() -> Vec<u8> {
    let mut imgs = Vec::new();
    let mut b = PdfBuilder::new();
    let catalog = b.reserve();
    let pages_id = b.reserve();
    for (cs, w, h, bpc, comps, seed) in [
        ("/DeviceRGB", 600usize, 600usize, 8u8, 3usize, 1u8), // 600 ppi
        ("/DeviceRGB", 72, 72, 8, 3, 2),                       // 72 ppi
        ("/DeviceGray", 300, 300, 8, 1, 3),                    // 300 ppi
        ("/DeviceGray", 1200, 1200, 1, 1, 4),                  // 1200 ppi mono
        ("/DeviceRGB", 144, 72, 8, 3, 5),                      // 72 ppi (non-square placement)
    ] {
        imgs.push(b.add(raw_image(w, h, cs, bpc, comps, seed)));
    }
    let content = format!(
        "q 72 0 0 72 50 650 cm /I0 Do Q q 72 0 0 72 150 650 cm /I1 Do Q q 72 0 0 72 250 650 cm /I2 Do Q \
         q 72 0 0 72 350 650 cm /I3 Do Q q 144 0 0 72 50 500 cm /I4 Do Q\n"
    );
    let cid = b.add_stream("", content.as_bytes());
    let xo: String = imgs.iter().enumerate().map(|(i, id)| format!("/I{} {} 0 R ", i, id)).collect();
    let pid = b.add(
        format!(
            "<< /Type /Page /Parent {} 0 R /MediaBox [0 0 612 792] /Contents {} 0 R /Resources << /XObject << {} >> >> >>",
            pages_id, cid, xo
        )
        .into_bytes(),
    );
    b.set(pages_id, format!("<< /Type /Pages /Kids [{} 0 R] /Count 1 >>", pid).into_bytes());
    b.set(catalog, format!("<< /Type /Catalog /Pages {} 0 R >>", pages_id).into_bytes());
    b.finish(catalog, None)
}

/// Transparency: constant alpha, blend mode and a soft-masked image on page 2;
/// page 1 and 3 are fully opaque.
pub fn transparency() -> Vec<u8> {
    let mut b = PdfBuilder::new();
    let catalog = b.reserve();
    let pages_id = b.reserve();
    let img = b.add(raw_image(40, 40, "/DeviceRGB", 8, 3, 9));
    let mask = b.add(raw_image(40, 40, "/DeviceGray", 8, 1, 3));
    // image with SMask
    let mut body = raw_image(40, 40, "/DeviceRGB", 8, 3, 7);
    let hdr_end = body.windows(2).position(|w| w == b">>").unwrap();
    let ins = format!(" /SMask {} 0 R", mask);
    body.splice(hdr_end..hdr_end, ins.bytes());
    let smasked = b.add(body);
    let _ = img;
    let opaque = "0 0.6 1 rg 50 500 200 100 re f BT /F1 24 Tf 60 700 Td (Opaque page) Tj ET\n";
    let trans = "/GS1 gs 1 0 0 rg 50 500 200 100 re f 0 0 1 rg 150 450 200 100 re f \
                 /GS0 gs q 100 0 0 100 300 600 cm /IM Do Q BT /F1 24 Tf 60 700 Td (Transparent page) Tj ET\n";
    let font = "/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >>";
    let gs = "/ExtGState << /GS1 << /ca 0.5 /CA 0.5 >> /GS0 << /ca 1 /CA 1 >> >>";
    let mut kids = Vec::new();
    for (i, c) in [opaque, trans, opaque].iter().enumerate() {
        let cid = b.add_stream("", c.as_bytes());
        let res = format!("{} {} /XObject << /IM {} 0 R >>", font, gs, smasked);
        let pid = b.add(
            format!(
                "<< /Type /Page /Parent {} 0 R /MediaBox [0 0 612 792] /Contents {} 0 R /Resources << {} >> >>",
                pages_id, cid, if i == 1 { res } else { font.to_string() }
            )
            .into_bytes(),
        );
        kids.push(format!("{} 0 R", pid));
    }
    b.set(pages_id, format!("<< /Type /Pages /Kids [{}] /Count 3 >>", kids.join(" ")).into_bytes());
    b.set(catalog, format!("<< /Type /Catalog /Pages {} 0 R >>", pages_id).into_bytes());
    b.finish(catalog, None)
}

/// Ink fixture. Page 1: white page, one 20x20 pt patch at 100/100/100/100
/// (400 %) and a 100x100 patch at 80/70/60/90 (300 %). Page 2: whole page
/// 25/20/20/15 (80 %, below any limit). Known areas allow exact page averages:
/// page 1 average C = (400*1.0 + 10000*0.8) / (612*792) etc.
pub fn ink_patches() -> Vec<u8> {
    let p1 = "1 1 1 1 k 100 100 20 20 re f 0.8 0.7 0.6 0.9 k 300 300 100 100 re f\n";
    let p2 = "0.25 0.2 0.2 0.15 k 0 0 612 792 re f\n";
    build_document(
        &[
            PageSpec::new([0.0, 0.0, 612.0, 792.0], p1),
            PageSpec::new([0.0, 0.0, 612.0, 792.0], p2),
        ],
        |_| {},
    )
}

/// Black text variants at 8 pt and 24 pt.
pub fn black_text() -> Vec<u8> {
    let mut c = String::new();
    let rows: [(&str, &str); 5] = [
        ("0 0 0 1 k", "K-only black"),
        ("0.6 0.4 0.4 1 k", "Rich black CMYK"),
        ("0 0 0 rg", "RGB black"),
        ("0 g", "DeviceGray black"),
        ("0.2 0.8 0.1 0 k", "Colored text"),
    ];
    for (i, (op, label)) in rows.iter().enumerate() {
        let y1 = 740 - i as i32 * 40;
        let _ = write!(c, "{} BT /F1 8 Tf 50 {} Td ({} 8pt) Tj ET\n", op, y1, label);
        let _ = write!(c, "{} BT /F1 24 Tf 300 {} Td ({} 24pt) Tj ET\n", op, y1, label);
    }
    build_document(&[PageSpec::new([0.0, 0.0, 612.0, 792.0], c)], |_| {})
}

/// A long synthetic book: text pages with vector art, 6x9 trim with 0.125in bleed,
/// asymmetric (odd/even) inner/outer bleed boxes.
pub fn book(pages: usize) -> Vec<u8> {
    let (w, h) = (432.0 + 9.0, 648.0 + 18.0); // 6x9in trim + 9pt outer bleed, 0 inner
    let specs: Vec<PageSpec> = (0..pages)
        .map(|i| {
            let odd = i % 2 == 0;
            let trim = if odd { [0.0, 9.0, 432.0, 657.0] } else { [9.0, 9.0, 441.0, 657.0] };
            let mut c = String::new();
            let _ = write!(c, "0.95 0.95 0.9 rg 0 0 {} {} re f\n", w, h);
            for k in 0..30 {
                let y = 620.0 - k as f64 * 18.0;
                let _ = write!(
                    c,
                    "0 0 0 1 k BT /F1 10 Tf {} {} Td (Synthetic page {} line {} lorem ipsum dolor sit amet consectetur) Tj ET\n",
                    trim[0] + 40.0,
                    y,
                    i + 1,
                    k + 1
                );
            }
            let _ = write!(c, "{} {} {} rg {} 40 120 60 re f\n", (i % 10) as f64 / 10.0, 0.3, 0.6, trim[0] + 40.0);
            // art pages: many small coloured rectangles (vector "illustration")
            if i % 5 == 4 {
                for k in 0..400 {
                    let (gx, gy) = ((k % 20) as f64, (k / 20) as f64);
                    let _ = write!(c, "{:.2} {:.2} {:.2} {:.2} k {} {} 12 12 re f\n", (gx / 20.0), (gy / 20.0), 0.2, 0.1, trim[0] + 60.0 + gx * 14.0, 330.0 + gy * 14.0);
                }
            }
            let mut extra = format!("/TrimBox {} /BleedBox {}", arr(trim), arr([0.0, 0.0, w, h]));
            if i % 50 == 49 {
                extra.push_str(" /Rotate 90"); // a rotated page every 50 pages
            }
            if i % 25 == 12 {
                extra.push_str(&format!(" /CropBox {} /ArtBox {}", arr([0.0, 0.0, w, h]), arr([trim[0] + 20.0, 30.0, trim[2] - 20.0, 640.0])));
            }
            PageSpec::new([0.0, 0.0, w, h], c).extra(extra)
        })
        .collect();
    build_document(&specs, |_| {})
}


/// A smooth RGB image (diagonal gradient plus a disc) so that edges are real artwork edges, not noise.
fn artwork_image(w: usize, h: usize, extra: &str) -> Vec<u8> {
    let mut data = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f64 / w as f64, y as f64 / h as f64);
            let (dx, dy) = (fx - 0.5, fy - 0.5);
            let disc = dx * dx + dy * dy < 0.09;
            let (r, g, b) = if disc { (200.0, 40.0 + 120.0 * fy, 60.0) } else { (40.0 + 150.0 * fx, 90.0 + 100.0 * fy, 160.0 - 80.0 * fx) };
            data.extend_from_slice(&[r as u8, g as u8, b as u8]);
        }
    }
    let mut out = format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 {} /Length {} >>\nstream\n", w, h, extra, data.len()).into_bytes();
    out.extend_from_slice(&data);
    out.extend_from_slice(b"\nendstream");
    out
}

/// A soft mask: radial alpha falloff.
fn soft_mask(w: usize, h: usize) -> Vec<u8> {
    let mut data = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = (x as f64 / w as f64 - 0.5, y as f64 / h as f64 - 0.5);
            let d = (dx * dx + dy * dy).sqrt() * 2.0;
            data.push((255.0 * (1.0 - d).clamp(0.0, 1.0)) as u8);
        }
    }
    let mut out = format!("<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceGray /BitsPerComponent 8 /Length {} >>\nstream\n", w, h, data.len()).into_bytes();
    out.extend_from_slice(&data);
    out.extend_from_slice(b"\nendstream");
    out
}

/// Representative stand-in for the owner's "Fantasy-Chapter-01.pdf" (the owner's file is not available): 21 pages of
/// 6 x 9 in with NO TrimBox, unembedded Helvetica text in DeviceGray and CMYK black, RGB/CMYK/gray artwork, one ~300 PPI
/// RGB picture on pages 5 and 11, and page 17 with soft-mask transparency: ten placements at 327.68 PPI and one at 288 PPI
/// (the values the owner measured), plus a half-transparent panel.
pub fn fantasy_chapter() -> Vec<u8> {
    fantasy_chapter_shifted(0.0, 0.0)
}

/// The same document with every page's content moved by (dx, dy) points (used to prove that real displacement is caught).
pub fn fantasy_chapter_shifted(dx: f64, dy: f64) -> Vec<u8> {
    let mut b = PdfBuilder::new();
    let catalog = b.reserve();
    let pages_id = b.reserve();
    let photo = b.add(artwork_image(450, 300, ""));
    let mask = b.add(soft_mask(160, 160));
    let img327 = b.add(artwork_image(160, 160, &format!("/SMask {} 0 R", mask)));
    let mask288 = b.add(soft_mask(144, 144));
    let img288 = b.add(artwork_image(144, 144, &format!("/SMask {} 0 R", mask288)));
    let font = "/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> /F2 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >> >>";
    let mut kids = Vec::new();
    for n in 1..=21usize {
        let mut c = String::new();
        if dx != 0.0 || dy != 0.0 {
            c.push_str(&format!("1 0 0 1 {} {} cm\n", dx, dy));
        }
        // running head in DeviceGray, body text in CMYK black
        c.push_str(&format!("BT /F2 11 Tf 0.2 g 50 610 Td (Chapter One - The Ashen Road) Tj ET\n0.6 g 50 600 m 382 600 l S\n"));
        c.push_str("BT /F1 10 Tf 0 0 0 1 k 50 570 Td 13 TL\n");
        for l in 0..30 {
            c.push_str(&format!("(Line {} of page {}: the quick brown fox jumps over the lazy dog and walks the ashen road.) Tj T*\n", l + 1, n));
        }
        c.push_str("ET\n");
        let mut xo = String::new();
        if n == 3 || n == 9 {
            c.push_str("0.9 0.2 0 0.1 k 50 80 332 60 re f 0 0.8 0.9 0 k 50 150 150 30 re f\n");
        }
        if n == 5 || n == 11 {
            // ~300 PPI: 450 px over 108 pt = 450 ppi... use 432 px wide placement = 1.5 in -> 300 ppi
            c.push_str("q 108 0 0 72 50 400 cm /P0 Do Q\n");
            xo.push_str(&format!("/P0 {} 0 R ", photo));
        }
        let mut gs = String::new();
        if n == 17 {
            gs = "/ExtGState << /GS1 << /ca 0.5 /CA 0.5 >> >>".to_string();
            
            for i in 0..10usize {
                let (x, y) = (50.0 + (i % 5) as f64 * 62.0, 70.0 + (i / 5) as f64 * 70.0);
                c.push_str(&format!("q 35.15625 0 0 35.15625 {} {} cm /S{} Do Q\n", x, y, i));
                xo.push_str(&format!("/S{} {} 0 R ", i, img327));
            }
            c.push_str("q 36 0 0 36 50 210 cm /S10 Do Q\n");
            xo.push_str(&format!("/S10 {} 0 R ", img288));
            gs = format!("{} /Dummy 0", gs);
            gs = gs.replace(" /Dummy 0", "");
        }
        let res = format!("{} {} /XObject << {} >>", font, gs, xo);
        let cid = b.add_stream("", c.as_bytes());
        let pid = b.add(format!("<< /Type /Page /Parent {} 0 R /MediaBox [0 0 432 648] /Contents {} 0 R /Resources << {} >> >>", pages_id, cid, res).into_bytes());
        kids.push(format!("{} 0 R", pid));
    }
    b.set(pages_id, format!("<< /Type /Pages /Kids [{}] /Count 21 >>", kids.join(" ")).into_bytes());
    b.set(catalog, format!("<< /Type /Catalog /Pages {} 0 R >>", pages_id).into_bytes());
    b.finish(catalog, None)
}

/// One page whose only picture is an RGB image with a stepped soft mask (alpha 0 / 100 / 200 / 255: a faint disc, a ring and
/// an arrow), the construction that exposed CV-AT-020 on the owner's page 17. Ghostscript's PDF/X-1a flattening composites such an
/// image in CMYK and changes its tone, while every edge stays where it was. SYNTHETIC: the owner's file is not in the repository.
pub fn softmask_tone_page() -> Vec<u8> {
    let (n, mut rgb, mut alpha) = (300usize, Vec::new(), Vec::new());
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f64 - 150.0, y as f64 - 150.0);
            let r = (dx * dx + dy * dy).sqrt();
            let (c, a) = if r < 118.0 {
                if r > 108.0 { ([150u8, 60, 50], 255u8) } else if dx.abs() < 14.0 && dy > -70.0 && dy < 70.0 { ([210, 40, 40], 200) } else { ([214, 90, 70], 100) }
            } else {
                ([255, 255, 255], 0)
            };
            rgb.extend_from_slice(&c);
            alpha.push(a);
        }
    }
    let mut b = PdfBuilder::new();
    let catalog = b.reserve();
    let pages_id = b.reserve();
    let mut mask = format!("<< /Type /XObject /Subtype /Image /Width {n} /Height {n} /ColorSpace /DeviceGray /BitsPerComponent 8 /Length {} >>\nstream\n", alpha.len()).into_bytes();
    mask.extend_from_slice(&alpha);
    mask.extend_from_slice(b"\nendstream");
    let mask = b.add(mask);
    let mut img = format!("<< /Type /XObject /Subtype /Image /Width {n} /Height {n} /ColorSpace /DeviceRGB /BitsPerComponent 8 /SMask {mask} 0 R /Length {} >>\nstream\n", rgb.len()).into_bytes();
    img.extend_from_slice(&rgb);
    img.extend_from_slice(b"\nendstream");
    let img = b.add(img);
    let font = "/Font << /F1 << /Type /Font /Subtype /Type1 /BaseFont /Helvetica >> >>";
    let c = "BT /F1 10 Tf 0 0 0 1 k 50 600 Td (Figure 1: a soft-masked picture) Tj ET\nq 225 0 0 225 100 300 cm /Im0 Do Q\n";
    let cid = b.add_stream("", c.as_bytes());
    let pid = b.add(format!("<< /Type /Page /Parent {pages_id} 0 R /MediaBox [0 0 432 648] /Contents {cid} 0 R /Resources << {font} /XObject << /Im0 {img} 0 R >> >> >>").into_bytes());
    b.set(pages_id, format!("<< /Type /Pages /Kids [{pid} 0 R] /Count 1 >>").into_bytes());
    b.set(catalog, format!("<< /Type /Catalog /Pages {pages_id} 0 R >>").into_bytes());
    b.finish(catalog, None)
}

pub fn write(dir: &Path, name: &str, data: &[u8]) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, data).expect("write fixture");
    p
}

/// Write the standard fixture set (excluding the 350 page book) into `dir`.
pub fn write_all(dir: &Path) -> Vec<PathBuf> {
    std::fs::create_dir_all(dir).ok();
    vec![
        write(dir, "geometry_alternating.pdf", &geometry_alternating()),
        write(dir, "geometry_mixed.pdf", &geometry_mixed()),
        write(dir, "cover_spread.pdf", &cover_spread()),
        write(dir, "fonts.pdf", &fonts()),
        write(dir, "images.pdf", &images()),
        write(dir, "transparency.pdf", &transparency()),
        write(dir, "ink_patches.pdf", &ink_patches()),
        write(dir, "black_text.pdf", &black_text()),
        write(dir, "mixed_color.pdf", &mixed_color()),
        write(dir, "fantasy_chapter.pdf", &fantasy_chapter()),
    ]
}
