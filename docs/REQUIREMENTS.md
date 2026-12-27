# Functional requirements

Status: initial agreed product direction, with implementation decisions and actual compliance still to be verified. IDs are acceptance traceability anchors, not assertions that features exist.

## R01 — Files and queue

- Select or drag/drop one or multiple existing PDF files from Windows Explorer. Reject non-PDF, unreadable, corrupt and unsupported protected inputs gracefully.
- List filename, source size, page count where readable, status, selected profile and destination; permit remove/reorder, per-file overrides, start, cancel, retry and clear completed entries.
- Batch conversion uses separate output per source, not implicit merge. Choose an output directory or destination per job; meaningful default filename suffix; prevent collisions with source and other jobs. Never overwrite without explicit approval.
- Report real phase/page progress where the engine exposes it; use indeterminate progress when it does not. Record stdout/stderr, exit code, user-readable error, success/failure per file, elapsed time. Cancellation terminates only the relevant child process and removes temporary outputs.
- Maintain local, clearable JSON history and allow opening output folder/file. No accounts, online history or SQL.

## R02 — Output formats

- Standard PDF: RGB, CMYK, grayscale and preserve-color mode when applicable.
- PDF/X-1a:2001, PDF/X-3:2002 and PDF/X-4 (exact supported variant/version confirmed with pinned Ghostscript and independent validation). PDF/X-1a and PDF/X-3 are priority print targets; preserve transparency where applicable to X-4. Do not conflate PDF/X version labels.
- PDF/A-1b, 2b and 3b as additional supported archival choices; only expose variants confirmed against the pinned engine. Do not claim A-level or universal PDF/A support.
- Format compatibility rules must disable conflicting color/transparency/encryption/settings rather than produce misleading results. No fabricated conformance metadata.
- Allow safe user-defined presets, not arbitrary command execution. Strict mode rejects prohibited or unverified required properties; optionally allow explicitly acknowledged diagnostic output marked unverified.

## R03 — Color and ICC

- CMYK, RGB, grayscale and unchanged color controls, profile import/browse and local library, display profile description/color space and reject incompatible or invalid profiles. Use printer-specified or user-provided ICCs; no arbitrary default branded printing condition.
- Configure input/default profiles for untagged content (implemented: ICC & Color screen, `source*Icc` options) and destination profile for actual conversion; attach matching output intent for relevant formats, verify bytes/identity and color component count afterward. Output intent alone is not conversion.
- Rendering intent selection where supported; configurable process versus spot-color behavior as appropriate. Do not silently discard spot colors; warn or fail where policy requires. Black-preservation options and K-only small text verification must be distinguished; never promise K-only from an untested engine option.
- Per-page average CMYK ink coverage, plus maximum localized total area coverage analysis with clearly documented render resolution, sampling limitations and threshold. Printer TAC check is not equivalent to average ink usage.
- Report unsupported/unknown color spaces, transparency and profile conditions explicitly; no guarantee printed colors match a display or proof.

## R04 — Print destinations and geometry

- Editable cover/interior presets for DriveThruRPG / Lightning Source, IngramSpark, Amazon KDP, Lulu, Mixam and Generic/Custom; distinguish color and grayscale as relevant. Templates store source URL, verification date, exact supported standard, conditional dimensions/bleed, required profile/ink/font/graphics requirements. Printer requirements must be refreshed against official guides before implementation; no claim of approval by printer.
- Inspect and preserve page count, order, rotation, MediaBox, CropBox, TrimBox, BleedBox and ArtBox when present/appropriate. Compare source and output per page, including alternating odd/even inner/outer bleed, mixed sizes and nonzero origins. Respect standard restrictions on ArtBox/TrimBox combinations. Reconstruct required boxes only from explicit source geometry or owner-configured offsets; do not fabricate bleed artwork or resize layout without explicit direction.
- Geometry mismatches are hard failures in strict conversion. Report actual dimensions and differences. Confirm visible content still aligns with preserved boxes and avoid unintended clipping. Printer templates do not replace source layout design, safety margins or cover spine calculations.
- Warn about crop/registration marks, annotations, encryption, invalid/missing required boxes and other printer-specific conditions. If automatic detection/removal is not reliable, mark unverifiable rather than guess. No layout editor.

## R05 — Images, fonts and transparency

- Preserve original quality by default except where an output standard/process demands changes. User-selectable lossless/lossy compression and image downsampling for color, grayscale and monochrome separately; effective PPI checks, no artificial claim that upsampling creates detail. No rasterization of entire document by default; note where transparency flattening may rasterize whole pages.
- Font embedding checks before and after, including missing/non-embeddable fonts, substitutions and subset vs full embedding as required. Never silently treat a substituted font as equivalent; font licensing restrictions remain applicable.
- Flatten transparency only when required/selected, and preserve it where supported and intended. Identify affected pages and report changes to searchable text, vector content, image quality and file size. Do not claim lossless conversion universally.

## R06 — Preflight, reporting and previews

- Source preflight, actual conversion, output preflight, optional independent standards validator and final report are distinct steps. Check PDF parsing, structure, format metadata, effective boxes/dimensions, page count, image PPI, fonts, colors, profile/output intent, ink usage and transparency wherever technically reliable.
- Status per check: Pass (measured and meets requirement), Fail, Warning, Not applicable, Cannot verify. Document evidence and tool/version; no guessed pass. Conversion result and validated print readiness are separate states; make failed and unverified required checks visually prominent.
- Before/after page previews with trim/bleed guide overlays if useful, page navigation, and side-by-side inspection of affected pages. Preview RGB display is not color proof. Export local human-readable and machine-readable diagnostic reports with paths and sensitive data handled locally.
- Independent PDF/X and PDF/A validation selected or invoked only after validator capabilities and licensing are verified. If no independent validator is configured, display unverified status prominently. No reliance on metadata or the same converter's self-report for independent standards proof.
- Test output through independently capable PDF parser/inspection tools; validate actual standards and, separately, target printer requirements. Printer proof/upload acceptance remains separate.

## R07 — UI and storage

- Compact Windows desktop interface, drag/drop workspace, queue, print profile, color management, optimization, preflight report, output and history. Cindrix visual style; no decorative dashboard filler, no editor, project database or account.
- JSON settings, presets and history on the local filesystem; versioned schema, atomic saves, recoverable invalid settings, no SQL/SQLite. Manage ICCs by local file selection; no network requests.
- Show the bundled Ghostscript version, executable path, origin (bundled/custom/dev environment), required device availability and validation tool status; actionable errors if the bundled engine is missing or damaged. All tools invoked locally with safe arguments. The app is a self-contained portable folder: engine in `ghostscript/` next to the exe, data in `CindrixData/` next to the exe.
- Support long book-size documents and a batch of cover/interior files without blocking UI; avoid unbounded memory or excessive parallelism; originals remain untouched.

## R08 — Owner acceptance remediation (Phase 3)

Implemented from the owner's directive; the directive text is `OWNER-DIRECTIVE-3-ACCEPTANCE-REMEDIATION.md`.

- Workflow: maximised start; History Show selects the file in Explorer; `_converted` suffix normalised with sequential ` (N)` numbering; separate source/planned/applied/output/validation findings with stale marking; direct navigation into standalone preflight; whole-configuration validation before any engine start.
- Convert workspace: three panels, full-height preview, full-screen synchronised comparison. RGB previews are not described as certified CMYK proofs.
- Colour: bundled, hash-verified ICC library (what is and is not redistributable is in `ICC-PROFILES.md`); compatibility filtering; separate output-intent profile for grayscale content.
- Corrections: classified Automatic / Owner setting / Source fix / Cannot verify; no upsampling claims, no claim that a BleedBox creates bleed, no encryption bypass.
- Geometry: owner-specified Trim/Bleed/Crop/Art boxes, metadata only, per-page verified; CropBox changes need explicit authorisation.
- Quality: Maximum Quality, Print Quality, Balanced, Digital Publication, Screen/Proof, Custom, each showing its real settings and the engine's documented limits.
- Ink: configured vs measured vs average, worst pages, navigation, heatmap from the same measurement; a check, never a reduction.
- Fonts: per-font outcome (retained, embedded by engine, substituted, could not embed, prohibited), embedding permissions where the format has them, acknowledgement before substitution.
- Batch: per-file settings, duplicates, frozen per-job options.
- Printer profiles: requirements classified Enforced / Advisory / Manual with source and verification date; built-ins are copied, not edited.
- Recipes: six starters plus owner recipes in JSON, apply/default/import/export/validate.
- Reports: ten fixed sections, five-way verdict, Markdown/JSON/PDF.
- Settings: engine and validator status, inventory, build commit, diagnostics, backup/restore/reset, portable check.

## Non-goals

PDF authoring, layout editing, book assembly, cover/spine design, cloud conversion, PDF OCR, digital signatures, general-purpose Acrobat replacement, Imprint plugin/integration, commercial release, automatic printer submissions, online accounts, database, or custom color conversion engine. Scope expansion needs owner approval.

## Open implementation decisions

Resolved in Packages 1–3 (see GHOSTSCRIPT-RESEARCH.md and ARCHITECTURE.md): Ghostscript pinned to 10.08.1; lopdf-based inspection; ink via rendering. Originally open: Pin supported Ghostscript Windows version; select lightweight PDF inspection and optional independent validation approach; choose precise ICC/TAC and black-preservation strategy; define screen visual details and packaging after owner review. These must be resolved with evidence, not silently assumed. No dependency adopted by this document.
