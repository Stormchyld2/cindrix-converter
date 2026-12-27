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

## Packaging and runtime prerequisites (final verification)

- Release layout: `CindrixConverter.exe`, `ghostscript/{bin,lib,Resource,iccprofiles,doc}`, `licenses/`, `CindrixData/` (portable settings, history, reports and ICC library), `README-START-HERE.txt`, `BUILD-INFO.json` (source commit, workflow run, Ghostscript installer SHA-256). If the folder is not writable (for example under Program Files) the app falls back to `%APPDATA%\CindrixConverter`.
- The application executable links the C runtime statically (`.cargo/config.toml`, `+crt-static`); `dumpbin /dependents` in the verified run shows it imports only Windows system DLLs. Ghostscript's `gswin64c.exe`/`gsdll64.dll` import `VCRUNTIME140.dll`, `VCRUNTIME140_1.dll` and `MSVCP140.dll`; the fetch script copies these three app-local redistributable DLLs next to them from the build machine, and `scripts/verify-package.ps1` fails if they are missing. The Universal CRT (`api-ms-win-crt-*`) is part of Windows 10/11.
- WebView2 (Evergreen runtime) is the one external prerequisite and is not bundled.
- The engine is also accepted from a user-chosen folder or executable (Settings), and the backend refuses to start a batch without a usable engine, independent of the disabled button.
- Output integrity: the SHA-256 of the candidate that was inspected and validated (after page-box restoration) is recorded as `validatedSha256` and must equal the SHA-256 of the published file, otherwise the job fails.
- Untagged-content colour: optional default RGB/Gray/CMYK source profiles are staged by SHA-256 identity and passed as `-sDefaultRGBProfile` / `-sDefaultGrayProfile` / `-sDefaultCMYKProfile` (with `--permit-file-read`).

## Phase 3 additions (owner acceptance remediation)

- `naming` (suffix normalisation, sequential numbering base, Explorer select argument), `iccbundle` (hash-verified, idempotent registration of the profiles in `resources/icc`, compatibility filter), `remedies` (classified corrections), `quality` (six inspectable presets and their documented limits), `geometry` (owner-specified boxes: metadata only, verified per page against the intended values), `analysis::ink_heatmap` plus `raster::encode_rgba_png` (heatmap from the same raster as the TAC numbers), `checks::font_outcomes` (per-font account incl. OS/2 embedding flags), `recipes` (JSON recipes), `reportdoc` (ten-section report, five-way verdict, Markdown and PDF), `maintenance` (backup, restore, reset with SHA-256 manifest), `validator` discovery.
- Per-job immutability: every queued file sends its own frozen copy of the options with the batch request; edits made after the click never reach a job that has started. A file may carry its own settings or a recipe's copy; duplicates are separate queue entries with separate outputs.
- Output allocation: configured suffix and ` (N)` numbering are normalised on the input stem, the number is allocated against the output folder under the same no-clobber publish step used for concurrent jobs.
- Configuration is validated before Ghostscript is started (UI disables Convert with a route to the fix; the backend refuses independently). Fonts that are not embedded and have no known equivalent stop the job before the engine runs unless the owner acknowledged the substitution.
- Data folder additions: `recipes.json`, `backups/` (copies kept before a restore, reset or portable fix). Everything remains plain JSON/files; no SQL.
- Windows-only behaviour verified by the packaged-app scenarios in `scripts/ci-selftest.ps1`: maximised start, History Show selecting the file in a real Explorer window, drag-and-drop (owner test only: the OS drag cannot be driven from CI).
