# Cindrix Converter — Owner Acceptance Remediation and Production Completion Directive

Received 2026-12-27 from the owner (Jason) after the first practical Windows acceptance session. Recorded verbatim; it is authoritative alongside REQUIREMENTS.md. Implementation status is tracked in ACCEPTANCE.md (Phase 3 section) and DEVELOPMENT-PLAN.md.

## 1. Authorization and objective

The owner has completed an initial practical Windows acceptance session and approved the requirements in this directive for implementation.

The objective is to complete Cindrix Converter as a dependable, self-contained, professional-grade PDF conversion, correction, preflight and print-production utility for long-term internal use by Cindrix Games.

This is not a prototype, demonstration application or temporary conversion utility.

Implement the requirements substantively. Do not substitute placeholder interfaces, mocked functionality, documentation-only implementations or superficial test coverage for working features.

Repository: `Stormchyld2/cindrix-converter`

Continue the existing `feature/converter-packages-1-3` development branch after verifying its current state. Preserve existing working functionality and development history.

Do not merge into main, publish a release or make the repository public without explicit owner authorization.

## 2. Mandatory architecture and development constraints

Preserve the established Cindrix technology stack:

* Svelte 5.
* TypeScript.
* Tauri 2.
* Rust.
* CSS.
* JSON and local filesystem storage.
* Bundled Ghostscript conversion engine.
* Portable Windows desktop application.

Absolute restrictions:

* No SQL or SQLite.
* No mandatory cloud services.
* No accounts, telemetry or automatic network activity.
* No embedded AI dependency.
* No mandatory integration with another Cindrix application.
* No modification of original source PDFs.
* No silent destructive operations.
* No invented printer specifications.
* No false claims of PDF standards compliance.
* No unnecessary architectural rewrites.
* No public distribution.

Maintain the existing portable `CindrixData` architecture.

Use the current working application as the foundation. Do not rebuild functionality that already works unless necessary to resolve a demonstrated defect.

## 3. Owner acceptance evidence

The following behavior was observed during practical testing on the owner's Windows machine.

Preserve these capabilities and add regression coverage where appropriate:

* Portable application launches successfully.
* Bundled Ghostscript 10.08.1 operates successfully.
* PDF preview renders correctly.
* Original, converted and side-by-side preview modes operate.
* Trim and bleed overlays appear on converted output.
* Source preflight detects missing TrimBox information.
* Strict mode rejects an output with failed required checks.
* Explicitly enabling TrimBox reconstruction permits successful conversion of the test document.
* Detailed conversion reports open successfully.
* Markdown and JSON report exports work.
* Standalone preflight opens and analyzes converted PDFs.
* Page, font, image, color and ink inspection tabs display results.
* History persists across application restarts.
* History report and Open actions work.
* `CindrixData` is created beside the portable application.
* Settings, history, ICC metadata and backup files are present.
* Open data folder works.
* Ghostscript license viewer works.
* Parallel processing settings persist.
* Two simultaneous conversions operate correctly.
* A third queued conversion starts when a processing slot becomes available.
* Individual cancellation works.
* Cancel All works.
* Canceling one conversion allows the next queued conversion to begin.
* Multiple PDF files, including a 210-page publication, were processed in less than four minutes during the initial batch test.
* Previously converted documents can be processed again.
* Direct filename collision numbering works in at least one tested case.
* Queue persistence is not required by the owner.

The initial 21-page artwork-heavy test produced the following reported results:

* Source size approximately 24.2 MB.
* Converted size approximately 5.2 MB.
* Conversion time approximately 10.5 seconds.
* All 21 pages retained.
* TrimBox reconstructed on all 21 pages using the explicitly configured 0.125-inch offset.
* Source file reported unchanged.
* Output contained three embedded, subset fonts.
* Source font substitution was reported.
* Output color spaces reported as DeviceCMYK and DeviceGray.
* Selected ICC output intent was embedded.
* Transparency was retained on page 17.
* Eleven image occurrences were reported.
* Effective image resolutions reported as 288–328 PPI.
* No image upsampling reported.
* Worst sampled content-alignment mismatch reported as 1.495%, below the configured 5% threshold.
* Maximum sampled total ink coverage reported as 314% on page 13.
* Independent PDF/X validation remained unavailable.

These are owner-observed application results, not independent certification of PDF/X compliance or proof that every internal measurement is correct.
Do not misrepresent them as such.

## 4. Package A — Confirmed defects and workflow corrections

### A01. Application startup

The application does not open maximized.

Correct startup behavior so that the application opens maximized and visible on Windows.

It must not launch minimized, hidden or outside the usable desktop area.

Test the actual packaged Windows executable.

### A02. History Show action

The History Show action opens Windows Explorer approximately two directory levels above the actual converted file.

Correct the action to open the exact containing directory and select the actual output file where Windows supports this operation.

Handle:

* Paths containing spaces.
* Unicode paths.
* Long paths.
* Missing or moved files.
* Nested directories.
* Windows path normalization.

Preserve the existing working Open and Report actions.

Test against real Windows Explorer, not only mocked command invocation.

### A03. Filename suffix normalization and collision handling

Current behavior can repeatedly append `_converted` when previously converted PDFs are processed again.

Observed examples include:

* `Fantasy-Chapter-01_converted.pdf`
* `Fantasy-Chapter-01_converted_converted.pdf`
* `Fantasy-Artwork-Sample_converted (2).pdf`

The owner requires consistent sequential numbering instead of repeated suffix accumulation.

Required behavior when the configured suffix is `_converted` and collision handling is set to Number It:

* First output: `Fantasy-Chapter-01_converted.pdf`
* Second output: `Fantasy-Chapter-01_converted (2).pdf`
* Third output: `Fantasy-Chapter-01_converted (3).pdf`
* Fourth output: `Fantasy-Chapter-01_converted (4).pdf`

Recognize existing configured conversion suffixes and numbered conversion suffixes.

Apply normalization whether the input is the original source or a previously converted output.

Support custom suffixes.

Do not indiscriminately strip legitimate numbers or text from unrelated source filenames.

Make output filename allocation safe during concurrent processing.

Never overwrite an existing file when Number It is selected.

Test repeated conversions, numbered inputs, custom suffixes, simultaneous filename collisions and cancellation during output allocation.

### A04. Source versus output preflight state

The Convert screen continued displaying source TrimBox failures after successful conversion and reconstruction.

The detailed report correctly distinguished source findings from output findings, but the compact preflight display did not communicate this clearly.

Correct the state model and presentation.

Clearly distinguish:

* Original source findings.
* Current source findings against selected settings.
* Planned corrections.
* Applied corrections.
* Converted output findings.
* Independent validation status.

Do not erase legitimate historical source warnings.

Do not display an obsolete source failure as though it were a current output failure.

Changing conversion settings must invalidate affected preflight results or clearly mark them stale.

A successful conversion must expose the actual output checks.

### A05. Standalone preflight integration

The owner should not need to manually locate a PDF that the application already knows about.

Provide direct navigation from the conversion queue, conversion report and history into standalone preflight.

Support opening:

* Selected source PDF.
* Selected converted PDF.

Automatically populate the correct file path, inspection mode and relevant target settings.

Provide drag-and-drop and Browse support for unrelated PDFs.

Standalone preflight must remain non-destructive.

### A06. Invalid conversion configurations

The application displayed a missing required ICC profile warning while leaving Convert enabled.

Validate the complete conversion configuration before starting a job.

Disable conversion when required configuration is missing or invalid.

Provide a clear explanation and direct route to resolving the problem.

Do not launch Ghostscript merely to discover a configuration error that can be detected beforehand.

Preserve strict-mode behavior and distinguish invalid configuration from an unverified but otherwise permissible output.

## 5. Package B — Convert workspace redesign

The owner approved a revised three-panel layout.

### B01. Left panel — Conversion queue

Retain the conversion queue in the left panel.

Make individual queue cards taller and more informative.

Avoid excessive horizontal truncation and inefficient use of space.

Display relevant information including:

* Filename.
* Source size.
* Page count.
* Selected printer profile or production recipe.
* Job state.
* Progress.
* Converted output size when available.
* Concise failure or warning summary.
* Individual job actions.

Provide access to complete messages without requiring the user to decipher truncated text.

Retain working queue ordering, selection, removal and cancellation controls.

### B02. Center panel — Conversion settings and preflight

Place Conversion Settings in the upper center panel.

Move Preflight Checks beneath Conversion Settings in the same center panel.

Use the previously wasted vertical space effectively.

Allow the settings and preflight areas to scroll independently where necessary.

Make the preflight area capable of displaying source findings, corrections and output findings clearly.

Provide direct access to detailed reports and correction controls.

### B03. Right panel — Full-height preview

Dedicate the entire right panel to Preview / Comparison.

Remove the preflight results panel from beneath the preview.

Retain:

* Original preview.
* Converted preview.
* Side-by-side preview.
* Page navigation.
* Zoom controls.
* Fit controls.
* Trim and bleed overlays.

Provide responsive panel sizing and sensible minimum widths.

Support Windows display scaling and smaller displays without clipped controls or horizontal application overflow.

### B04. Full-screen comparison lightbox

The current side-by-side preview is too small for meaningful comparison.

Provide an expanded comparison lightbox using the available application workspace.

Include:

* Original and converted labels.
* Side-by-side comparison.
* Individual original and converted views.
* Synchronized page navigation.
* Synchronized zoom and pan.
* Fit page.
* Fit width.
* Actual-size or 100% zoom.
* Trim and bleed overlay controls.
* Keyboard navigation.
* Escape to close.
* Return to the previous workspace state.

Provide a convenient comparison mode for inspecting the same region of both documents.

Do not describe RGB-rendered previews as certified CMYK soft proofs.

## 6. Package C — Complete ICC profile coverage

The owner discovered that grayscale conversion was available as a setting but no compatible grayscale ICC profile was available in the application.

This is a functional completeness defect.

A clean portable installation must support generic RGB, CMYK and grayscale conversion without requiring the owner to locate and download essential ICC profiles.

### C01. ICC inventory and licensing

Inventory every ICC profile supplied with the existing bundled Ghostscript distribution.

Determine:

* Profile name.
* Profile class.
* Color space.
* Intended use.
* Source.
* Version.
* Redistribution rights.
* Compatibility with supported conversion modes and output standards.

Research authoritative ICC profile sources where additional profiles are required.

Do not assume that an ICC profile is freely redistributable merely because it is publicly downloadable.

Record provenance and licensing.

### C02. Required profile coverage

Provide legally redistributable, appropriate coverage for:

* Standard sRGB.
* Wide-gamut RGB.
* Generic grayscale.
* Gamma-based grayscale, including Gray Gamma 2.2 where an appropriate profile is available.
* North American SWOP printing conditions.
* North American GRACoL printing conditions.
* FOGRA39 coated printing conditions.
* FOGRA51 coated printing conditions.
* FOGRA52 uncoated printing conditions.
* Printer-specific profiles where officially specified and legally redistributable.

These are coverage targets, not authorization to distribute proprietary profiles.

Where a particular named profile cannot legally be bundled, document the restriction and provide an appropriate supported alternative where one exists.

Never mislabel an alternative profile as an exact equivalent.

### C03. Automatic profile registration

Automatically register bundled profiles on first launch.

Do not require manual imports for standard conversion workflows.

Avoid duplicate registration on subsequent launches.

Preserve imported profiles and user selections across upgrades.

Identify profiles by verified content hashes.

### C04. ICC library management

Improve the profile library to include:

* Human-readable profile names.
* Color space.
* Profile class.
* Intended printing condition or usage.
* Bundled, imported or system origin.
* Version and provenance.
* Profile details.
* Import.
* System scanning.
* Compatible profile selection.

Prevent accidental removal of essential bundled profiles.

Validate imported profiles before registration.

### C05. Compatibility and configuration

Filter ICC choices according to:

* Selected color mode.
* Selected output standard.
* Profile class.
* Applicable printer requirements.

Prevent incompatible combinations.

Warn when manual settings conflict with the selected printer preset.

Do not silently substitute a generic profile for a printer-mandated printing condition.

Where the applicable PDF standard requires an output intent different from the content color space, handle that distinction correctly rather than applying simplistic component-count assumptions.

### C06. Functional ICC acceptance

Test actual conversion using the bundled profiles.

At minimum, demonstrate:

* Generic RGB conversion.
* Generic CMYK conversion.
* Generic grayscale conversion.
* Mixed RGB, CMYK and grayscale source content.
* Embedded output intents where required.
* Correct profile bytes in the generated output.
* Rejection of incompatible profile configurations.

Dropdown visibility alone is not acceptance evidence.

## 7. Package D — Preflight correction workflow

Develop a practical, non-destructive correction workflow.

Preflight should identify a problem, explain its significance and provide a direct route to correction where reliable correction is possible.

Provide correction categories for:

* Missing TrimBox.
* Incorrect or missing bleed geometry.
* Incorrect page dimensions.
* Incompatible color spaces.
* Missing or incompatible output intents.
* Excessive ink coverage.
* Missing or unembedded fonts.
* Unsupported transparency.
* Spot colors.
* Low-resolution images.
* Encryption or access restrictions.

Classify findings as:

* Automatically correctable.
* Correctable with explicit owner settings.
* Requires source-document correction.
* Cannot reliably verify or correct.

Provide appropriate actions rather than generic warning messages.

Corrections must be previewable where applicable and recorded in the report.

Do not automatically alter original PDFs.

Do not claim to repair artwork resolution by upsampling.

Do not claim that setting a BleedBox creates actual bleed artwork.

Do not bypass document encryption or access restrictions.

Do not implement speculative PDF content modifications that cannot be reliably validated.

## 8. Package E — Page geometry controls

Provide practical controls for inspecting and correcting PDF page geometry.

Support:

* MediaBox.
* CropBox.
* TrimBox.
* BleedBox.
* ArtBox where applicable.
* Standard page sizes.
* Custom page sizes.
* Inches and millimeters.
* Individual bleed edges.
* Page ranges.
* Mixed page dimensions.
* Page rotation.
* Safe-area visualization as a production guide.

Provide clear distinction between:

* Changing page boundary metadata.
* Cropping visible content.
* Resizing or scaling page content.
* Adding actual artwork bleed.

Do not silently scale, crop or reposition content.

Require explicit authorization for operations that change visible content.

Show the expected finished trim dimensions in human-readable units.

Retain raw PDF coordinates in technical inspection details.

Verify reconstructed and preserved geometry against the intended final geometry, not merely the original source coordinates.

Report intentional changes accurately.

Test rotated pages, non-zero origins, mixed dimensions and missing page boxes.

## 9. Package F — Conversion quality presets

Provide meaningful, inspectable quality presets:

1. Maximum Quality.
2. Print Quality.
3. Balanced.
4. Digital Publication.
5. Screen / Proof.
6. Custom.

Each preset must expose its actual configuration, including applicable:

* Color image resolution.
* Grayscale image resolution.
* Monochrome image resolution.
* Downsampling method.
* Downsampling thresholds.
* Compression method.
* JPEG quality.
* Font embedding.
* Font subsetting.
* Transparency handling.

Preserve existing working compression controls.

Do not upsample source images to claim improved quality.

Avoid unnecessary recompression where technically possible.

Document the actual behavior and limitations of the Ghostscript settings used.

## 10. Package G — Ink coverage and color inspection

Improve the existing ink inspection functionality.

Provide:

* Configured maximum TAC.
* Measured maximum TAC.
* Average page ink coverage.
* Worst affected pages.
* Pages exceeding the configured limit.
* Measurement method and sampling resolution.
* Clear indication when no limit is configured.
* Direct navigation to affected pages.

Investigate and implement a useful ink coverage visualization or heatmap where technically reliable.

Clearly distinguish sampled rendered ink coverage from exhaustive inspection of PDF objects and actual press behavior.

Investigate appropriate ICC-based or device-link-based ink-limiting correction.

Only expose an ink correction operation when it can be implemented and validated reliably.

Do not present the existing TAC checking option as an ink reduction operation.

If reliable ink-limiting correction cannot be supported by the current engine and available profiles, retain accurate detection and explain the required external or source-document correction.

Test known over-limit and within-limit fixtures.

## 11. Package H — Font management and typography protection

The initial test identified an unembedded source font and reported substitution.

Improve font inspection and substitution reporting.

Display:

* Original font name.
* Font type.
* Embedded status.
* Subset status.
* Affected pages.
* Substituted font name where substitution occurred.
* Embedding restrictions where reliably detectable.

Provide a workflow to locate an authorized original font when available.

Do not redistribute proprietary fonts without authorization.

Do not silently substitute fonts.

Require explicit acknowledgment or authorization when a conversion will substitute a missing font.

Ensure that the final report distinguishes:

* Original font embedded successfully.
* Existing embedded font retained.
* Font substituted.
* Font could not be embedded.
* Font embedding prohibited or restricted.

Where reliable font substitution or replacement cannot preserve layout, require source-document correction.

Test typography preservation using fixtures containing embedded, missing, subset and substitution-prone fonts.

## 12. Package I — Batch workflow improvements

Preserve the working parallel scheduler.

Add or complete:

* Per-file settings overrides.
* Per-file production recipe selection.
* Retry failed jobs.
* Duplicate a job with different settings.
* Open converted output.
* Show converted output in Explorer.
* Open source or output in standalone preflight.
* Access individual reports.
* Original and converted file sizes.
* Clear cancellation status.

Retain individual cancellation and Cancel All.

Ensure cancellation cleans up temporary files and never publishes incomplete outputs.

Completed outputs must remain intact when other jobs are canceled.

Changing global settings must not silently alter the configuration of an already running job.

Capture an immutable settings snapshot for each running conversion.

Queue persistence across application restarts is not required.

## 13. Package J — Printer profile completeness

Review and improve existing printer profiles.

Cover existing supported targets, including:

* DriveThruRPG / Lightning Source.
* IngramSpark.
* Amazon KDP.
* Lulu.
* Mixam.
* Generic / Custom.

Separate cover and interior requirements where applicable.

Capture documented requirements for:

* Accepted PDF standards.
* Color modes.
* Required ICC printing conditions.
* Trim dimensions.
* Bleed.
* Page geometry.
* Image resolution.
* Font embedding.
* Transparency.
* Spot colors.
* Maximum ink coverage.
* Encryption.
* Relevant page-count restrictions.

Distinguish mandatory requirements, recommendations and manual checks.

Retain authoritative source URLs and last verification dates.

Do not invent requirements when official specifications are unavailable or ambiguous.

Allow built-in profiles to be duplicated into editable custom profiles.

Do not allow user customization to silently overwrite the authoritative built-in preset.

## 14. Package K — Saved production recipes

The owner approved saved production recipes as a permanent workflow feature.

Printer profiles and production recipes are separate concepts.

A printer profile defines documented production requirements.

A production recipe defines the owner's preferred conversion configuration for a recurring publishing workflow.

Provide the ability to:

* Create a recipe.
* Save the current conversion settings as a recipe.
* Rename a recipe.
* Duplicate a recipe.
* Edit a recipe.
* Delete a user-created recipe.
* Apply a recipe to one or multiple queued files.
* Set a default recipe.
* Export and import recipes.
* Validate recipes against the current profile library and engine capabilities.

Recipes must retain applicable settings for:

* Printer profile.
* Output standard.
* Color mode.
* ICC profile.
* Rendering intent.
* Black preservation.
* Quality and compression.
* Font handling.
* Trim and bleed.
* Transparency.
* Spot colors.
* Ink coverage checks.
* Strict mode.
* Output naming and collision handling.
* Relevant validation preferences.

Provide starter recipes for:

* Cindrix Premium Print.
* Cindrix Standard Print.
* Cindrix Digital Edition.
* Cindrix Grayscale Edition.
* Cindrix Proof Copy.
* Cindrix Archival Master.

Starter recipes must use valid, tested configurations.

Where a recipe requires a printer or printing condition that cannot reasonably be predetermined, require explicit selection rather than inventing one.

Recipes must be stored in the existing local JSON architecture.

## 15. Package L — Reporting and independent validation

Improve the conversion report without removing its existing technical detail.

Organize reports into:

1. Overall result.
2. Source document information.
3. Target configuration.
4. Source findings.
5. Planned corrections.
6. Applied corrections.
7. Output findings.
8. Independent validation.
9. Manual verification requirements.
10. Engine diagnostics.

Provide concise summaries with expandable technical details.

For repeated geometry corrections, group identical operations and identify affected page ranges while retaining complete per-page detail.

Clearly distinguish geometry reconstruction from restoration of an existing source box.

Expose meaningful engine warnings without requiring the user to inspect raw command arguments.

Retain complete technical command arguments and diagnostics in an expandable section.

Preserve Markdown and JSON exports.

Add a printable human-readable report with print styling or PDF report export.

Investigate bundling veraPDF for offline PDF/A validation.

Verify its licensing, runtime dependencies, portable execution and compatibility before bundling.

If bundling is not practical or legally permitted, preserve the existing optional validator configuration and clearly document the limitation.

Test PDF/A-1b, PDF/A-2b and PDF/A-3b against positive and negative fixtures using an actual independent validator.

Do not use veraPDF as a PDF/X validator.

Do not claim independent PDF/X compliance without a suitable independent validator.

Preserve the distinction between:

* Conversion completed.
* Measured checks passed.
* Unverified standards compliance.
* Independently verified compliance.
* Required checks failed.

An output identifier or successful Ghostscript exit code is not certification.

## 16. Package M — Settings, diagnostics and portable maintenance

Preserve the existing portable data architecture.

Improve Settings to provide:

* Clear engine availability and version information.
* Bundled versus custom engine identification.
* Expandable technical engine capabilities.
* Profile inventory.
* Validator availability.
* Parallel processing configuration.
* Application version.
* Build commit identification.
* WebView version.
* Application and data directory information.
* Open data folder.
* Export diagnostic report.
* Backup settings and profiles.
* Restore settings and profiles.
* Reset selected settings to defaults.
* Portable data migration between application builds.

Keep lengthy engine device lists and license text available without overwhelming the normal Settings screen.

Backup and restore must not overwrite existing user data without explicit authorization.

Preserve history, recipes, imported ICC profiles and user settings during supported upgrades.

Use safe local writes and retain appropriate recovery backups.

Do not introduce SQL or external services.

## 17. Regression and acceptance testing

Create a comprehensive acceptance matrix covering every requirement in this directive.

Each requirement must be classified as:

* Implemented and verified.
* Implemented but awaiting owner verification.
* Blocked by a documented technical or licensing limitation.
* Not implemented.

Do not mark incomplete requirements as passed.

Test the real Rust backend, actual bundled Ghostscript engine and packaged Windows application.

Mocked browser tests may supplement but must not replace native acceptance evidence.

Use representative fixtures covering:

* RGB artwork.
* CMYK artwork.
* Grayscale artwork.
* Mixed color spaces.
* Embedded and unembedded fonts.
* Transparent artwork.
* Spot colors.
* Missing TrimBox.
* Existing TrimBox.
* Missing and existing BleedBox.
* Rotated pages.
* Mixed page dimensions.
* Non-zero page origins.
* Low-resolution artwork.
* High-resolution artwork.
* Over-limit ink coverage.
* Password-protected PDFs.
* Malformed PDFs.
* Filename collisions.
* Long and Unicode paths.
* Concurrent processing.
* Cancellation and cleanup.
* Large artwork-heavy publications.

Run actual conversions for every supported output standard:

* Generic PDF.
* PDF/X-1a:2001.
* PDF/X-3:2002.
* PDF/X-4.
* PDF/A-1b.
* PDF/A-2b.
* PDF/A-3b.

Test compatible RGB, CMYK and grayscale configurations as applicable.

Do not require every color mode to be supported by every standard where the standard or engine does not permit it.

Include a representative 200-plus-page artwork-heavy publication and a 350-page stress fixture.

Verify:

* Source file hashes remain unchanged.
* Expected page counts.
* Intended page geometry.
* Embedded output intents.
* Font handling.
* Color space handling.
* Transparency behavior.
* Image resolution.
* No unintended content clipping.
* No incomplete published outputs.
* No unsafe overwrites.
* Correct cancellation behavior.
* Persistent settings and history.
* Recipe persistence.
* ICC profile persistence.
* Backup and restore.
* Actual Windows Explorer navigation.
* Maximized startup.
* Display scaling at 100%, 125% and 150% where the environment permits.

Measure conversion duration and memory consumption.

Compare against the previous working build and investigate significant regressions.

Do not claim that render similarity or stable file size proves lossless conversion.

## 18. Documentation and development records

Document this directive in full in the repository before implementation.

Do not replace it with a summary.

Update the existing requirements, architecture, development plan, acceptance documentation and applicable development records.

Record:

* Implementation decisions.
* Defect resolutions.
* Source references.
* ICC licensing and provenance.
* Validator licensing and provenance.
* Technical limitations.
* Regression tests.
* Native Windows test evidence.
* Remaining owner acceptance requirements.

Preserve prior documentation and development history.

Avoid creating unnecessary parallel governance systems.

## 19. Execution instructions

Proceed continuously through the approved packages.

Do not stop after completing documentation or producing another implementation plan.

Commit completed, verified packages incrementally.

Do not ask the owner to repeat decisions already approved in this directive.

Where a requirement encounters a genuine technical, legal or architectural blocker:

1. Document the exact blocker.
2. Preserve the existing working functionality.
3. Continue with independent authorized work.
4. Report the blocked requirement accurately.

Do not silently reduce scope.

Do not introduce unrelated features or redesign other Cindrix applications.

Do not merge into main.

## 20. Final portable Windows build

After implementation and regression testing, produce one consolidated portable Windows build from the final implementation commit.

The portable package must include:

* Application executable.
* Bundled Ghostscript engine.
* Required app-local runtime dependencies.
* Legally redistributable ICC profiles.
* Required licensing documentation.
* Any approved bundled validation components.
* Build provenance.
* SHA-256 checksum.
* Clear extraction and startup instructions.

Do not include owner data, temporary conversion files, development fixtures or unnecessary build artifacts.

Test the exact final packaged executable.

Provide one final downloadable GitHub Actions artifact.

## 21. Final delivery report

Provide the owner with:

* Final branch and commit SHA.
* Commit history for the remediation packages.
* Portable Windows artifact link.
* SHA-256 checksum.
* Complete acceptance matrix.
* Native Windows verification evidence.
* Conversion and performance results.
* ICC profile inventory and licensing findings.
* Independent validation results.
* Confirmed defect resolutions.
* Remaining limitations.
* Outstanding owner acceptance tests.

Explicitly distinguish verified functionality from assumptions and unresolved requirements.
Green CI alone does not constitute substantive completion.
The owner will perform final practical acceptance before authorizing a merge.
Build it right. Build it to last.
