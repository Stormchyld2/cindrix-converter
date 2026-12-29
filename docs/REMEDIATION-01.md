# Owner Acceptance Remediation Package 01

Authority: `docs/OWNER-DIRECTIVE-4-ACCEPTANCE-REMEDIATION-01.md` (verbatim). Owner-tested build: `a4bc972`.
This document records root causes, decisions, evidence and limitations. It does not replace `docs/ACCEPTANCE.md`,
which only marks an item Passed with evidence.

## Disclosures

* **Owner fixture.** `Fantasy-Chapter-01.pdf` was not available to this work. The fixture `fantasy_chapter.pdf` in
  `crates/cindrix-core/src/fixtures.rs` is a *representative* construction (21 pages 432x648 pt, no TrimBox, unembedded
  Helvetica in DeviceGray and CMYK black, CMYK/gray fills, ~300 PPI RGB photos, and page 17 with ten soft-masked images
  placed at 327.68 PPI plus one at 288 PPI). It reproduces the *mechanism* of CV-AT-020 (X-1a flatten of a transparency
  page rejected by the alignment check while X-4 passes) but **not the owner's 32.153 % figure** (representative: 4.4-4.8 %
  with the old metric). In the representative file the flattener merges page 17 into one raster (11 -> 1 image); the owner's
  11 -> 11 pairing was therefore not reproduced exactly. The fix is built from the mechanism and tested with synthetic
  inspections for the 11 -> 11 case.
* **AMF.** The project instructions name the AMF repository (`Stormchyld2/adaptive-metacognitive-framework`). Earlier
  phases of this work looked for the AMF protocol and correction register inside the converter repository and did not
  find them. During this package the AMF repository was retrieved (read-only, commit `efc82b5`; `AGENTS.md`, `AMF.md`,
  `AMF-REGISTER.json`, `BCR-0001..0004`). Retrieval is not proof of comprehension. The earlier report that AMF material
  did not exist was a retrieval gap on my side and is corrected here.
* **Publisher documents.** The publisher pages were read on 2026-12-29 through the fetch tool, which returned stored
  copies (retrieval times 2026-10-27 to 2026-12-29). The Mixam checklist page failed to load on 2026-12-29; its entry keeps
  the 2026-12-27 reading.
* **Nothing here is a print-readiness or publisher-acceptance claim.** PDF/X stays *Unverified*; no PDF/X validator exists.

## CV-AT-020 root cause (X-1a, worst unmatched edge 32.153 % vs 5 %)

The alignment check compared source and output renders at 40 dpi with `-dTextAlphaBits=1 -dGraphicsAlphaBits=1`
(aliased). Vector text in the source renders as binary pixels; the same text after transparency flattening is a 600 dpi
raster that Ghostscript downsamples smoothly. The two edge maps differ completely although the content is in the same
place: the metric measured *render style*, not position. The same weakness made it insensitive to real movement
(a 3.6 pt shift of a text page measured only 2.1 %). Evidence (`/tmp` experiments, reproduced by the tests below):
page 17 flattened identically placed: 4.4-4.8 % old metric; 0.39 % with 72 dpi anti-aliasing (X-1a), 0.026 % (X-4).

Fix (`analysis.rs`, `checks.rs`): a cheap first look (40 dpi) plus an anti-aliased second look (72 dpi, 4x4) for suspicious
pages only (edge mismatch above 0.5 % or a coarse displacement hint). A page is judged on the lower of the two metrics
(flatten differs in the first, recompressed/resampled image detail in the second; real movement or clipping shows in
both). A normalised-correlation displacement estimate (blurred darkness maps) catches uniform shifts that dense text hides
from the edge metric. A page fails when the edge mismatch exceeds 5 % **or** a trustworthy uniform displacement of 2 pt or
more is found. Evidence lists page, unmatched percentage, unmatched region in points and, when applicable, the displacement
("displaced by +3.0 pt horizontally ... correlation ..."), plus a note when the page's transparency was flattened.
The tolerance was not raised. Sensitivity limits: a 2-3.6 pt uniform shift is only caught where the coarse hint or the
mismatch triggers the second look; shifts below 2 pt are not flagged (documented, unchanged intent).

A regression I introduced and fixed: judging on the 72 dpi metric alone rejected the Screen/Proof preset (100 ppi JPEG
recompression, 17.2 %); the lower-of-two rule fixes it (test `f_every_quality_preset_produces_the_resolutions_it_states`).

Performance (220-page release test, render-compare phase): baseline 3.7 s; an all-pages anti-aliased design measured
16 s and was rejected; final 4.0 s.

Tests: `cv_at_020_flattened_pages_are_not_false_alignment_failures_but_real_displacement_still_fails` (X-1a flatten
passes, X-4 passes, 2 pt and 3 pt displacement fail with the right estimate, 0.5 and 1 pt not flagged).

## CV-AT-021 / 022 (upsampling and diagnostics)

Cause: images were paired by order when the per-page counts matched. After flattening, output images are rasters generated
at the flatten resolution (600 ppi), so a pairing reported a generated raster as "upsampled" from 288/328 ppi.
Fix (`inspect.rs`, `checks.rs`): the placed rectangle of every image is recorded; images are paired by placed-rectangle
overlap (>= 0.8), not order. A paired output above source x 1.02 + 1 ppi is classified *flatten-generated* only when the page
had transparency in the source and none in the output **and** the output resolution equals the configured flatten
resolution (+-2 %); it is reported as such with evidence and is not counted as upsampling. Any other increase fails as
upsampling, including on flattened pages (450 ppi) and at 600 ppi on pages without transparency. The above-target
downsampling limit exempts only such generated rasters, never other images. Evidence names page, source/output image,
placed size, pixel size, source/output ppi, expected maximum and reason. Unit tests: flatten pass, genuine upsampling
fail, no-transparency fail, order-independent pairing.

## CV-AT-011 preview fidelity

Cause: "Fit" rendered at 72 dpi and the browser stretched or shrank the bitmap to the pane (blur); 200 % rendered at 144 dpi
and was displayed natively (fine). The comparison view rounded the render resolution so the bitmap was off by a pixel or
two. Ghostscript's direct 4x4 anti-aliasing is also softer than supersampling.
Fix: the page is rendered at exactly the size it occupies in device pixels (`src/lib/previewscale.ts`, fractional
resolution, bitmap shown 1:1; recomputed on resize and display-scaling change) and supersampled with
`-dDownScaleFactor` (4x up to 100 dpi, 3x to 150, 2x to 250). Measured against a 4x-supersampled reference at fit
resolution the RMS error fell from about 23 to about 10 grey levels (3x) and 16 (2x). PDF.js was not needed. Overlays
are percentages of the page and are unchanged; sync, zoom, page navigation, offline use and RGB-not-a-proof wording are
unchanged. Render time per page at fit: about 0.2 s. Tests: `previewscale.test.ts`, `cv_at_011_...`.
Human viewing on a real display (browser-comparable look) is an owner check.

## CV-AT-012 publisher profiles and effective resolution

Audit (2026-12-29 readings; `presets.rs` notes carry the details):

| Profile | Colour/gray min | Mono min | Maximum | Level of the maximum |
|---|---|---|---|---|
| DriveThruRPG / Lightning Source | 300 | 600 (1-bit line art) | none stated | n/a |
| IngramSpark | 300 (images under 72 ppi are rejected; covers under 200 may be) | 600 | none stated | n/a |
| Amazon KDP | 300 (required) | 300 | 600 recommended, no set maximum | advisory |
| Lulu | 300 | none stated for line art | 600 "not to exceed" | required |
| Mixam | 300 | none stated | 400 ("nothing above improves") | advisory |
| Generic | Print Quality defaults 300 / 300 / 1200 (unchanged); no minimum or maximum | | | |

Changes: the profile now populates per-class minimum effective ppi (colour, gray, mono), the maximum and whether it is
required, and the downsampling targets; Lulu and Mixam no longer carry an invented 300 ppi mono minimum. Generic keeps the
Print Quality targets and the 450 ppi downsample threshold (1.5 x). All built-in profiles are print profiles; there is no
digital-distribution profile (the Digital quality preset remains a separate setting). Owners can edit minimums, maximum and
"required" in the settings, save custom profiles (existing profile screens), see which settings differ from the profile
("Modified from ...", from `PrinterProfile::deviations`) and restore profile defaults. Effective PPI is measured at the
placed size from the content-stream matrix on the source (check `src.ppi`) and on the output (`out.ppi_range`), listing
page, image, pixel size, placed size, ppi, class and the limit; conversion never upsamples; an exceeded maximum fails the
output only when the profile marks it required. Wording states that the numbers are a measurement against the configured
limits, never publisher acceptance. Representative check: the 288 ppi placement on page 17 is listed below a 300 ppi
minimum and the 327.68 ppi placements are not.

## CV-AT-013..018 configuration and states

* 013: the Generic Standard PDF profile accepted PDF/A-2b in the UI while the engine rejected it (the profile listed only
  PDF). Generic Standard PDF now accepts every standard the application can produce; other profiles that cannot accept a
  selected standard are reported **before** conversion (`PrinterProfile::incompatibilities`, shown with the other setting
  conflicts, and enforced by the engine). Legitimate custom configuration is not blocked.
* 014: source preflight contains `src.config`, the same validation the engine applies, against the selected configuration.
* 015: the report no longer says to configure veraPDF when it is bundled; `ValidationNote` states the real reason (not
  found in the validators folder / found but could not run / no validator exists for PDF/X / plain PDF).
* 016: PDF/A path audited, not expanded: veraPDF 1.30.4 and the Temurin runtime are bundled, PDF/A flavours 1b/2b/3b are
  validated through the adapter in `validator.rs`; PDF/X has no validator.
* 017: a configuration-rejected job is no longer shown as "required checks failed": the report carries `configRejected`,
  states "no checks were run" and the state `configurationRejected`.
* 018: "not performed" (`notPerformed`) is distinct from "no findings"; validation outcomes `passed | failed | unavailable
  | notPerformed`; report states `configurationRejected, sourcePreflightFailed, conversionFailed, outputPreflightFailed,
  independentValidationFailed, measuredChecksPassed, independentlyVerified` (plus `canceled`). PDF/X stays unverified.

## CV-AT-001..010 and 019

| ID | Disposition |
|---|---|
| 001 | Settings text updated: veraPDF and Java are bundled; the field is an override |
| 002 | Planned-correction rows and check rows: flexible grid, wrapping chips, no fixed-width overlap |
| 003 | Same rows are compact; long labels wrap inside their own column |
| 004 | Issue list and banners no longer overflow below the window (`flex: none`, bounded height, scroll) |
| 005 | Planned categories read "Will be corrected automatically", "Can be corrected with your explicit setting" |
| 006 | Box findings say "authorised target" / "actual output"; repairs list original source, authorised target and raw engine output |
| 007 | Small-text check: Pass (runs found, all K-only), Not applicable (no small text), Cannot verify (unscanned/unclassified) |
| 008 | Source findings that depend on the selected settings are marked "measured against your selected settings"; section note added |
| 009 | Engine-message counts and listed entries come from one classifier; lines and distinct messages both shown |
| 010 | Comparison footer: fixed layout rows, bounded height, scroll |
| 019 | Source preflight report: in-app view, Markdown, PDF and JSON export through the same renderer; ink is labelled as a source measurement and says nothing about output |

## Decisions made without explicit owner guidance

* Generic Standard PDF accepts all standards (alternative: block PDF/A on it; chosen because it is the neutral profile).
* The coarse-and-fine "lower of two metrics" comparison and the 2 pt displacement limit.
* Flatten-generated rasters are classified by flatten resolution +-2 % rather than exempting flattened pages.
* KDP and Mixam maximums advisory; Lulu's required; no mono minimum for Lulu/Mixam.
* The 0.5 % second-look trigger.
