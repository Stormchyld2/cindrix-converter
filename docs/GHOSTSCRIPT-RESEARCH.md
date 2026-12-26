# Ghostscript feasibility and print research

Date: 2026-12-26. Status: preliminary official documentation review plus synthetic Linux smoke tests; not certification or Windows validation.

## Official Ghostscript references

- Releases: https://ghostscript.com/releases/gsdnld.html
- 10.06.0 release notes (explicit PDF/X-1a and PDF/X-4a production support added alongside PDF/X-3): https://ghostscript.readthedocs.io/en/gs10.06.0/News.html
- High-level devices, 10.08.1: https://ghostscript.readthedocs.io/en/gs10.08.1/VectorDevices.html
- Devices and ink coverage: https://ghostscript.readthedocs.io/en/latest/Devices.html
- Vendor licensing FAQ: https://ghostscript.com/faq/
- Licensing: https://ghostscript.com/licensing/
- AGPL text: https://www.gnu.org/licenses/agpl-3.0.html

Official docs describe pdfwrite PDF/X versions 1, 3, 4 and PDF/A 1–3 at conformance b. The PDF/X how-to section still states only X-1 and X-3; this conflicts with the option reference and release notes. Treat X-4 as documented but require version-specific output/validator testing. Exact X-1a:2001, X-3:2002 and X-4 revision compliance must be independently checked; a label is not conformance. Check current patched Windows release and actual CLI options before pinning. Do not target obsolete 10.05.1 merely because available in the test environment.

Color conversion supports Gray, RGB, CMYK, unchanged and device-independent strategies subject to format limitations. PDF/X requires correctly chosen output condition/ICC and real conversion, not merely a metadata tag. pdfwrite supports compression, downsampling, embedding, and transparency flattening; flattening can rasterize pages. Ghostscript supports generating and adjusting geometry boxes but default behavior can override source trim. inkcov measures marked-pixel coverage; ink_cov measures average amount of colorant per page. Neither alone measures maximum localized TAC or guarantees small text is K-only. Additional independent inspection required.

## Actual synthetic smoke tests

Environment: Linux, Ghostscript 10.05.1, ReportLab-generated two-page PDF, pypdf for PDF structure and geometry inspection, pdffonts for fonts, Ghostscript ink_cov for page-average ink coverage. This was an exploratory scratch test; no durable fixtures or logs were retained. Results below are observed outcomes, not acceptance of production requirements.

Test 1: two pages with RGB vector rectangles, black text, transparency on second page, explicit trim and bleed. Used sample PDFX_def.ps with local default CMYK ICC (synthetic test only; not a printer approved profile), replaced its example output condition identifier with a synthetic one, SAFER with explicit profile read permission, pdfwrite, CMYK ColorConversionStrategy, matching OutputICCProfile, strict PDFACompatibilityPolicy=2, BATCH/NOPAUSE and PDFX=1/3/4. Also ordinary conversion runs with Gray, RGB and CMYK.

- PDFX=1: exit 0, two pages, PDF 1.3, Info tag PDF/X-1a:2001; output intent and 187484-byte 4-component ICC present; pdffonts reported embedded subset.
- PDFX=3: exit 0, two pages, PDF 1.3, Info tag PDF/X-3:2002; same ICC presence and embedded subset.
- PDFX=4: exit 0, two pages, PDF 1.6, Info tag PDF/X-4; same ICC presence and embedded subset. Explicit support in newer releases is still the production baseline; this test does not independently verify conformance.
- Gray/RGB/CMYK ordinary conversions: all exit 0 and generated two-page PDFs. Complete object-level color-space verification not performed on these outputs.
- Logs exposed font loading/substitution message for Helvetica/NimbusSans-Regular; pdffonts verified a subset was embedded, not that original font identity was preserved.
- ink_cov produced two CMYK page-average result rows. No maximum localized TAC test.
- Initial page resource inspection was incomplete due to an indirect-object handling error. Follow-up geometry/flattening test corrected the inspection and tested PDF/X-1 mode specifically.

Test 2: PDF 1.4 with MediaBox/BleedBox [0,0,450,650] pt both pages, alternating TrimBox [9,9,450,641] and [0,9,441,641]. Same CMYK PDF/X-1 strategy, 144 dpi solely for the synthetic flattening check.

- Output PDF 1.3, two pages, both TrimBoxes became [0,0,450,650]. **Original trim preservation FAILED.** BleedBoxes remained [0,0,450,650]. A one-size global trim setting is not sufficient for alternating geometry.
- Page 1 retained vector draw operations using CMYK color operators; no image or ExtGState. Page 2, which contained transparency, became a rendered image with no ExtGState. This confirms flattening behavior for this sample, not general layout fidelity. Production flattening resolution and output visual/text comparison remain required.

No independent PDF/X validator was run. All standards, full color verification, image compression/PPI, maximum TAC, text black preservation, geometry repair, batch workflow, Windows and actual printer acceptance remain unverified. Do not treat success above as verified standards compliance.

## Printer sources and implications

- DriveThru Partners quick specifications: https://help.drivethrupartners.com/hc/en-us/articles/12780800178583-Quick-Specifications-for-Print-Books — X-1a:2001 or X-3:2002, print-specific geometry, black text and crop-mark requirements.
- IngramSpark file creation guide: https://www.ingramspark.com/hubfs/downloads/file-creation-guide.pdf — X-1a:2001 or X-3:2002, CMYK color requirements, 240% ink density guidance for relevant products, small text K-only, cover/interior separately. Confirm threshold and stock/product applicability before encoding.
- KDP manuscript guide: https://kdp.amazon.com/en_US/help/topic/G202145060 and https://kdp.amazon.com/en_US/help/topic/G201857950 — PDF for bleed manuscripts, font embedding, security/marks requirements, dimensions and bleed. Do not automatically impose PDF/X or a universal CMYK conversion.
- Lulu creation guide: https://assets.lulu.com/media/guides/en/lulu-book-creation-guide.pdf — separate cover/interior job settings, embedded fonts, flattened transparency, 300–600 PPI guidance and geometry.
- Mixam file-upload and setup guides: https://mixam.com/support/file-upload-guide and https://mixam.com/support/filesetup — PDF/X-4 recommended, CMYK, bleed, fonts and no crop marks; preserve image quality. Confirm product-specific hardcover/interior geometry.

Refresh official sources at implementation time and record date, product, color/stock and precise condition per preset. Printer approval is distinct from technical PDF/X validation.

## Licensing and validation risk

Owner intends personal use only; no distribution of the application. Artifex FAQ explicitly permits private use of unchanged Ghostscript without distribution under its AGPL release. Separate installation is the agreed architecture, not a blanket exemption if the application is later shared. Public repository is temporarily for development; public release of integrated software or bundled components is not approved. Review AGPL obligations if scope changes. No claim that the generated books are licensed under AGPL solely by conversion. Verify ICC/font rights separately.

veraPDF is known as a PDF/A/UA validator; do not assume PDF/X support. Independent PDF/X validator availability and licensing remain open. If no appropriate validator can be configured, label compliance unverified and require external proof. Generic PDF parsing, metadata checks, Ghostscript self-report and raster preview are not full standards validators.
