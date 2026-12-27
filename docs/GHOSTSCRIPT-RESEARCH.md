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

## Package 1 verified findings (Ghostscript 10.08.1, 2026-12-26)

Pinned release: Ghostscript **10.08.1**, the newest tag found on `ArtifexSoftware/ghostpdl-downloads` on this date. Windows installer `gs10081w64.exe`, SHA-256 `e661bfbbbbbd3935a5b6f26dd5e5856e3b1434288178a1132be1cdd5fc28adb8`. The installer is unpacked (7-Zip) rather than installed. The Linux development engine is the same version built from the official source tarball (SHA-256 `a5e504299d3a605b86d7306d73f8be37a4531a492de2bccc22f4c3ff3b1c6594`) with the Windows installer's `lib/Resource/iccprofiles` data. All behaviour below was measured by `cargo test -p cindrix-core` (integration tests) against real Ghostscript and an independent lopdf/qpdf/poppler/pypdf read-back; Windows results are in ACCEPTANCE.md.

| Finding | Evidence / consequence |
|---|---|
| `-dPDFX=1` drops every source TrimBox/BleedBox and writes ArtBox = MediaBox (the documented trim-box failure, reproduced). | Test `a07_*` fails on raw output and passes after restoration. |
| PDF/X-3 and X-4 keep existing boxes but fabricate TrimBox = MediaBox / BleedBox when absent and drop ArtBox when a TrimBox exists. | Fabricated boxes are treated as errors; the app restores the *source* boxes or, if the source had none, removes them. TrimBox is only reconstructed from bleed when the owner enables it. |
| Default `AutoRotatePages` changes orientation; `-dAutoRotatePages=/None` keeps the visual orientation (rotation is baked into content, boxes rotated, `/Rotate` removed). | Geometry is compared in the visual frame, so rotated pages compare correctly. |
| `-dUseCropBox/-dUseTrimBox` clip pages and drop boxes; `-dPDFFitPage` (even `=false`) forces Letter fit. | Never used. `-dUseMediaBox` only. |
| Standard-14 fonts are not embedded even with `EmbedAllFonts=true` unless `AlwaysEmbed` lists them and `NeverEmbed` is emptied through `setdistillerparams`. | Plan builder emits the distiller dictionary. |
| Unknown non-embedded fonts are silently substituted under the original name. | Detected from the log line `Loading font X (or substitute) from PATH`; strict mode fails substitutions. |
| PDF/X-1a requires transparency flattening; `-r<dpi>` rasterizes only affected pages. | Default 600 dpi, owner-adjustable; unaffected pages stay vector (A10). |
| PDF/A XMP uses single-quoted attributes. | Inspector parses both quote styles. |
| Relative paths in definition files fail under SAFER. | ICC is staged to an ASCII temp path with `--permit-file-read`; SHA-256 identity guard against tampering. |
| Verified flags: `-dKPreserve`, `-dRenderIntent`, `-dBlackPtComp`, `-dPreserveSeparation/-dPreserveDeviceN=false`, `-dPDFACompatibilityPolicy`, per-class image parameters, JPEG `QFactor`, `ink_cov`, `pamcmyk32`, `pgmraw`. | Used by the pipeline; required devices are probed at start. |

**Independent validation.** No free PDF/X validator exists. The converter therefore reports PDF/X as *Unverified* (never *Verified*) and a `out.independent` check stays *Cannot verify*. PDF/A validation is wired to veraPDF when the owner points the app at an executable; it was not obtainable in the build environment, so PDF/A is also *Unverified* here.

**Printer profiles** were taken from the printers' public documentation on 2026-12-26 (URLs and per-profile coverage are stored in each profile and shown in the Profiles screen). Items that cannot be machine-checked (for example crop marks, cover spine geometry, printer-specific colour proofs) are reported *Cannot verify* rather than passed. Mixam's file-upload guide could not be fetched; its profile is marked partial.

## Final verification findings (2026-12-27)

**Printer profile review.** Each profile's sources were re-read or re-validated against the profile values. DriveThruRPG / Lightning Source (re-fetched 2026-12-27): PDF/X-1a:2001 or X-3:2002, CMYK (grayscale for B&W interiors), no RGB/Lab/spot colours, 0.125 in bleed on the three outer edges and none on the binding edge, 300 dpi (600 for line art), total ink 240 %, text at 24 pt or below 100 % K only, all fonts embedded, no printer marks. This matched the existing profile. **Mixam** was rebuilt from the two pages that could be read (`mixam.com/support/filesetup`, `mixam.com/support/checklist`, 2026-12-27): export as print-ready CMYK PDF using GRACoL2006_Coated1v2; bleed 0.125 in (0.8 in for hardcover/layflat); TrimBox matches the final page size without bleed; 300 dpi, nothing above 400 dpi helps; keep content 0.25 in from trim; page count a multiple of 4 and matching the quote. **Mixam does not state a PDF/X version, an ink limit or font embedding (it recommends outlining text)**, so none of those is enforced any more (the earlier profile wrongly recommended PDF/X-4 and allowed grayscale from a research baseline). Hardcover/layflat geometry, page-count rule and finishing layers stay manual items.

**veraPDF.** Obtained in CI on a Windows runner: veraPDF 1.30.4 (installer from software.verapdf.org; not bundled, CI-only). The existing adapter was exercised against real verdicts: Ghostscript PDF/A-1b, 2b and 3b conversions of three synthetic fixtures were all validated PASS, each verdict cross-checked against a direct veraPDF run on the published bytes, while a plain PDF and a deliberately damaged PDF/A-1b were both reported non-compliant. veraPDF validates PDF/A only; there is still no PDF/X validator, so PDF/X stays Unverified.
