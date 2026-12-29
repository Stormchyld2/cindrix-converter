# Cindrix Converter — Owner Acceptance Remediation Package 01

Relayed by the coordinator from the owner (Jason) on 2026-12-29T18:33Z. Repository `Stormchyld2/cindrix-converter`, branch `feature/converter-packages-1-3`, owner-tested build `a4bc97271c792ff5ae41740bbd723fd907db7928`. Reproduced here in full (formatting condensed to Markdown).

## 1. Development authority and restrictions
Retrieve and apply the repository's authoritative AGENTS.md, development requirements, AMF protocol, correction register and applicable behavioral correction records before implementation. The owner's primary operational requirements are commercial book publishing using PDF/X-1a and PDF/X-4.

- Preserve all existing working functionality.
- Retain bundled veraPDF and Java. Do not remove them or expand archival functionality.
- Preserve Ghostscript as the conversion engine.
- Preserve offline operation and portable Windows deployment.
- No SQL or SQLite.
- Do not introduce unnecessary dependencies.
- Inspect existing implementations before creating replacement functionality.
- Do not weaken validation checks to manufacture passing results.
- Do not merge, publish a release or change repository visibility.
- Document complete findings, implementation decisions and verification evidence in the repository.

## 2. Critical conversion failures
**CV-AT-020 — PDF/X-1a content alignment rejection.** Owner testing of Fantasy-Chapter-01.pdf produced: 21 source pages and 21 output pages; Ghostscript exit code 0; PDF 1.3 output; correct embedded ICC profile; CMYK and grayscale content; successful transparency removal; page boundary checks passed; worst unmatched-edge fraction 32.153%; maximum permitted 5%; strict mode rejected the output. Investigate the actual cause. Determine whether the failure represents genuine content displacement, rendering-frame differences, transparency flattening artifacts, color conversion effects or a defect in the comparison algorithm. Page 17 contains source transparency and was subject to flattening at 600 DPI. This is a diagnostic lead, not an established root cause. Do not simply increase the comparison tolerance. Verify that genuine content movement remains detectable while legitimate conversion operations do not produce false failures.

**CV-AT-021 — Image upsampling rejection.** The same conversion reported 11 source images, 11 output images, one image classified as upsampled, required image resolution check failed. Investigate whether intentional transparency flattening is being incorrectly classified as source image upsampling. Distinguish original image resampling from newly generated raster content required by transparency flattening. Preserve detection of genuine unintended image upsampling. Do not exempt all images on flattened pages without establishing a defensible validation method.

**CV-AT-022 — Insufficient failure diagnostics.** Provide actionable evidence for content alignment and image resolution failures: affected page numbers, image identifiers where applicable, source and output measurements, expected values, measured differences and the reason for failure, so the owner can identify the actual problem without inspecting raw engine logs.

## 3. Preview rendering fidelity
**CV-AT-011.** The converted PDF displayed correctly in an external browser PDF viewer but showed degraded typography, irregular apparent character spacing and less-defined artwork in Converter at fit-page zoom; at 200% zoom the internal preview appeared substantially better. Investigate the existing rendering pipeline (rasterization resolution, device pixel ratio, scaling, interpolation, antialiasing, fractional zoom). Required: browser-comparable PDF viewing quality. Evaluate the existing implementation before selecting a replacement renderer. PDF.js, already used in Cindrix Imprint, may be evaluated if justified, but its adoption is not mandated. Preserve normal preview and expanded comparison; synchronized zoom, pan and page navigation; accurate trim, bleed and safe-area overlays; responsive interaction; offline functionality; existing conversion performance. The preview remains an RGB screen representation, not a certified print color proof.

## 4. Publisher-specific image resolution
**CV-AT-012.** The source inspector measures effective image resolution but uses a 150 PPI threshold. Owner testing identified ten placements at 327.68 PPI and one at 288 PPI on page 17; all passed. Audit the existing publisher profiles against authoritative, current documentation (Amazon KDP, DriveThruRPG / Lightning Source, IngramSpark, Lulu, Mixam, Generic). Distinguish print from digital requirements, and mandatory requirements from recommendations. Profiles must automatically populate resolution defaults where authoritative requirements exist. Retain generic Print Quality defaults: color 300 PPI target, grayscale 300 PPI target, monochrome line art 1200 PPI target, color/grayscale downsampling threshold 450 PPI. Allow manual configuration of color, grayscale and monochrome target resolution, applicable downsampling thresholds, minimum effective resolution and maximum resolution where applicable. Support restoring profile defaults, saving custom profiles and identifying modified settings; reuse existing profile management. Measure effective resolution at actual placed size, not merely embedded metadata. Check source and converted output. Identify individual affected pages and images. Never artificially upscale to manufacture a passing preflight. Manual overrides must not be represented as compliance with unchanged publisher requirements. Do not invent publisher thresholds when authoritative documentation is unavailable.

## 5. Configuration and validation state handling
- **CV-AT-013.** The Generic Standard PDF profile permitted selecting PDF/A-2b in the interface but the engine rejected it. Identify incompatible profile/standard combinations before conversion. Preserve legitimate custom configuration.
- **CV-AT-014.** Source preflight reported the printer profile as passing despite the incompatible output standard. Validate the actual configuration.
- **CV-AT-015.** A configuration-rejected report told the owner to configure veraPDF although the bundled validator is available. Report the actual reason validation did not run.
- **CV-AT-016.** Audit whether an existing configuration supports PDF/A. Document the supported path or limitation. Do not expand archival functionality or add archival profiles without owner approval. Retain veraPDF and Java.
- **CV-AT-017.** The interface reported required checks failed when the configuration-rejected report recorded zero failed required checks. Correct the state mapping.
- **CV-AT-018.** The interface displayed zero failures and warnings for original source findings when no checks had been performed. Distinguish no findings from checks not performed.

Across the interface and reports distinguish: configuration rejected; source preflight failed; conversion failed; output preflight failed; independent validation failed; validation unavailable; validation not performed; measured checks passed; independently verified compliance. PDF/X must remain independently unverified unless a suitable independent validator establishes compliance.

## 6. Interface and report corrections
- CV-AT-001 Correct obsolete Settings help text stating veraPDF is not bundled.
- CV-AT-002 Correct overlapping status labels and planned correction headings.
- CV-AT-003 Remove excessive vertical space from oversized correction status containers; compact, readable status.
- CV-AT-004 Investigate partially clipped bottom conversion-status banner; correct if reproduced.
- CV-AT-005 Do not describe planned corrections as already completed; use prospective wording ("Will be corrected automatically") before conversion.
- CV-AT-006 Correct page-boundary report wording that claims all output boxes match the original despite authorised reconstruction; distinguish original, authorised target and actual output boundaries.
- CV-AT-007 Investigate K-only small-text checks reporting Pass with zero text runs detected; distinguish compliance, not applicable and inability to inspect.
- CV-AT-008 Distinguish original source findings from findings evaluated against the selected correction configuration; do not imply the source was modified.
- CV-AT-009 Investigate discrepancies between engine warning/error counts and displayed entries.
- CV-AT-010 Correct clipping of the expanded comparison explanatory footer if reproduced.
- **CV-AT-019 Source preflight report formats.** Approved: human-readable in-app reporting as primary interface, PDF export, Markdown export, JSON export. Audit existing standalone source preflight reporting; reuse the reporting engine and implement only what is missing. Reports must distinguish source ink measurements from output ink measurements and not imply output TAC compliance when only source ink was measured.

## 7. Regression protection
Preserve Clear All behaviour (clearing the queue does not reset settings). Preserve source-file integrity; page geometry and metadata-only boundary reconstruction; no unauthorised scaling, cropping or movement; font substitution acknowledgment; exact ICC embedding; batch conversion; cancellation and temp cleanup; output filename collision handling; persistent history and settings; existing printer and custom profiles; portable runtime discovery; strict-mode rejection of genuinely defective outputs.

## 8. Verification requirements
Before producing another owner acceptance build:
1. Reproduce the reported PDF/X-1a failures using the owner's exact fixture where available.
2. If unavailable, disclose that and construct a representative regression fixture: mixed colour spaces, unembedded Helvetica, missing TrimBox, ~300 PPI images and soft-mask transparency.
3. Establish and document the actual root causes before implementing fixes.
4. Verify PDF/X-1a conversion with transparency flattening.
5. Verify PDF/X-4 conversion with transparency preservation.
6. Verify genuine content displacement and unintended image upsampling still trigger rejection.
7. Verify publisher resolution defaults, manual overrides and reporting distinctions.
8. Verify incompatible configurations are detected before conversion.
9. Verify source preflight report exports.
10. Verify preview quality at fit-page, fractional and enlarged zoom.
11. Verify normal and expanded comparison interaction.
12. Run the existing complete regression suite.
13. Run native Windows validation against the packaged application, not only mocked browser tests.
14. Confirm archival components remain intact without expanding their scope.
15. Verify the final packaged build corresponds to the tested commit.
Do not claim exact owner-fixture reproduction if unavailable. Do not substitute green CI for substantive verification.

## 9. Delivery
One consolidated portable Windows build after remediation and verification, with: exact commit SHA; artifact download link; SHA-256; artifact size; complete CV-AT-001 to CV-AT-022 disposition matrix; root-cause evidence for both PDF/X-1a failures; implementation and regression evidence; remaining limitations and unresolved findings; decisions made without explicit owner guidance. Keep the branch unmerged. Do not delete the previous portable artifact. Stop after delivering the verified remediation build for owner acceptance.
