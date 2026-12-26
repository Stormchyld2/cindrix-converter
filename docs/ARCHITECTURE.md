# Architecture

Proposed implementation architecture within the approved stack; not a claim of built software.

## Layers

1. Svelte 5 / TypeScript / CSS — queue, editable settings, accessible controls, preflight, preview and status. Frontend holds no raw shell execution authority.
2. Tauri 2 command boundary — narrow typed IPC for selecting inputs, reading inspection results, managing jobs, presets, ICCs, output and history. Restrict filesystem permissions and commands to necessary local actions. No remote web content, network services or unrestricted shell plugin.
3. Rust job coordinator — validates input/profile, locates and probes installed Ghostscript, builds deterministic argument arrays, spawns external CLI without shell expansion, captures logs and progress, manages cancellation, bounded concurrency, per-job temporary directories and output validation. Strict checks are enforced in backend, not just disabled UI controls.
4. Ghostscript CLI — use separately installed Windows console executable (typically gswin64c.exe), probe version/capabilities; choose a supported, maintained release and document tested flags. pdfwrite generates output; rendering/ink devices can provide inspection artifacts when appropriate.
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

Windows native Tauri app; portable or installer packaging decision after prototype validation. External Ghostscript detection with manual location, no automatic downloading, no bundled Ghostscript or third-party assets. Use current supported dependency versions after verification. Windows WebView2 native test required; Linux development or browser mocks are not equivalent to Windows validation. No public binaries or release publication.
