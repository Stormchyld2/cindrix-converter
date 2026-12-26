# Architecture

Proposed implementation architecture within the approved stack; not a claim of built software.

## Layers

1. Svelte 5 / TypeScript / CSS — queue, editable settings, accessible controls, preflight, preview and status. Frontend holds no raw shell execution authority.
2. Tauri 2 command boundary — narrow typed IPC for selecting inputs, reading inspection results, managing jobs, presets, ICCs, output and history. Restrict filesystem permissions and commands to necessary local actions. No remote web content, network services or unrestricted shell plugin.
3. Rust job coordinator — validates input/profile, locates and probes installed Ghostscript, builds deterministic argument arrays, spawns external CLI without shell expansion, captures logs and progress, manages cancellation, bounded concurrency, per-job temporary directories and output validation. Strict checks are enforced in backend, not just disabled UI controls.
4. Ghostscript CLI — use the official Artifex 64-bit Windows console executable (`gswin64c.exe`) bundled in `<app>/ghostscript/{bin,lib,Resource,iccprofiles,doc}` and located by application-relative paths (lookup order: owner-set custom folder, `CINDRIX_GS_ROOT` for development/CI, bundled folder); the app sets `GS_LIB` itself and clears `GS_OPTIONS/GS_DEVICE/GS_FONTPATH/GS_DLL`; no registry or PATH. Probe version and required devices (pdfwrite, png16m, pamcmyk32, pgmraw, ink_cov) at start; choose a supported, maintained release and document tested flags. pdfwrite generates output; rendering/ink devices can provide inspection artifacts when appropriate.
5. Local inspection adapter — independently parse PDF boxes, fonts, color spaces, image PPI and output intents; optional standards validator invoked separately when verified, installed and approved. Select dependencies during capability spike; do not confuse generic PDF parsing or PDF/A validation with full PDF/X validation.
6. Local JSON storage — settings, profile definitions and local history; schema version, atomic replacement, backup/recovery, validation and clear/reset path; no SQL. Store local ICC references and provenance, not unlicensed bundled files.

## Pipeline

Input -> inventory and source preflight -> profile resolution and conflict checks -> safe Ghostscript job -> candidate output -> independent structural inspection and comparison -> optional independent standards validation -> strict policy decision -> atomic publish to chosen output -> local report/history.

Original is read-only. Use a unique temporary output on the destination filesystem; validate before renaming. Check destination collisions and same-file paths (including normalized Windows path aliases); no silent overwrite. On cancellation/error clean candidate artifacts unless explicitly retained as diagnostics; diagnostic files must be clearly not print-ready. Preserve output if successful; no destructive source writes.

## Conversion details

- Build PDF/X definition file with verified ICC/output condition, correct requested variant and restricted file permissions; do not claim different registered profiles by name. Apply matching actual color conversion settings. Use safe path handling (including Unicode, spaces, parentheses and Windows paths). Never bypass sandboxing with -dNOSAFER.
- Use strict failure/error controls supported by pinned version; capture stderr and validate the result even after zero exit code. A warning, unsupported command, substitution or required unknown property must not silently pass.
- Inventory original page geometry before conversion. Determine appropriate per-page box preservation/repair strategy only after proof on mixed geometry/odd-even fixture documents. Adding a metadata box alone cannot establish actual artwork bleed or preserved alignment. If repair is needed, revalidate standard and contents after it.
- Render at documented resolution and profile for pixel-based TAC estimates. Report sampled maximum/sampling limitations, not page-average values as local maximum; distinguish K-only text analysis from numeric image ink coverage.
- Track loss of vector/text fidelity from flattening; compare pages with a documented visual tolerance rather than promise pixel equality across color conversions. No hidden rasterization option.
- Do not trust PDF data, profile metadata or filenames as instructions, executable arguments or raw markup. No shell interpolation; limit resource consumption and handle malicious/corrupt input safely. Run maintained Ghostscript release with SAFER enabled.
- Provide truthful phase state: queued, inspecting, converting, validating, succeeded, warning/unverified, failed, canceled. A job may produce a candidate PDF yet fail readiness.

## Data boundaries

Proposed JSON entities: AppSettings, PrinterProfile, ConversionOptions, Job, SourceInspection, OutputInspection, CheckResult, ConversionReport, HistoryEntry, ICCProfileReference. Each check includes id, status, reason, measured value, expected value, tool/version and page/object evidence where possible. Persist effective options and profile version per job. Keep documents outside app data; avoid copying sources into history.

## Packaging

Windows native Tauri app; portable or installer packaging decision after prototype validation. Portable self-contained folder with bundled official Ghostscript 10.08.1 (AGPL; notices in `licenses/`), optional manual engine folder, no automatic downloading at run time (the developer script `scripts/fetch-ghostscript.ps1` downloads and SHA-256-verifies the pinned installer at build time), no bundled fonts or ICC profiles (Ghostscript's own default profiles are used only as synthetic test inputs). WebView2 Evergreen runtime is required and not bundled; the VC++ x64 runtime DLLs are copied app-locally on a best-effort basis. Use current supported dependency versions after verification. Windows WebView2 native test required; Linux development or browser mocks are not equivalent to Windows validation. No public binaries or release publication.

## Implemented structure (Packages 1–3)

- `crates/cindrix-core`: pure Rust library, independent of Tauri: Ghostscript runner (`gs`), plan builder (`options`), independent inspector (`inspect`, lopdf), geometry model and restoration (`geometry`), render-based analysis (`analysis`, `raster`), check engine (`checks`), pipeline (`convert`), printer profiles (`presets`), reports, storage and optional veraPDF adapter (`validator`).
- `crates/cindrix-core/src/bin/cindrix-cli.rs`: command line over the same pipeline (fixtures, inspect, convert).
- `src-tauri`: Tauri 2 shell with commands only (no shell/fs/network plugins; strict CSP; frameless window).
- `src`: Svelte 5 (runes) UI: Convert, Preflight, Profiles, ICC & Color, Settings, History.
- Status model: `JobStatus` (succeeded / succeeded-with-warnings / failed / canceled) is separate from `Readiness` (not-ready / unverified / verified). A conversion can never be *Verified* for PDF/X without an independent validator, so PDF/X results are *Unverified*.
- Trim/bleed: Ghostscript output is re-opened with lopdf, expected boxes are computed in the visual frame (rotation and non-zero origins handled), missing/changed boxes are rewritten, and the file is re-inspected; the result is never trusted without that re-inspection. TrimBox is never fabricated unless the owner enables reconstruction.
- Publishing is atomic and no-clobber; overwrite requires explicit approval; the output can never be the source file.
