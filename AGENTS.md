# Cindrix Converter development instructions

## Authority and scope

This is a standalone, personal-use Windows utility, not a commercial product or a component of Cindrix Imprint. Follow README.md and docs/REQUIREMENTS.md, ARCHITECTURE.md, GHOSTSCRIPT-RESEARCH.md, ACCEPTANCE.md and DEVELOPMENT-PLAN.md. The owner approves substantive scope, dependency and licensing changes. Do not invent a publishing engine, editor, network service, or shared Imprint integration.

- Approved stack: Svelte 5, Tauri 2, TypeScript, Rust, CSS, local JSON settings and Markdown documentation. No SQL or SQLite, even for history.
- Ghostscript (official Artifex 64-bit binaries, pinned version in `scripts/fetch-ghostscript.ps1`) is bundled inside the private portable app folder and located by application-relative paths; no separate install, registry or PATH use (owner-approved change). Keep Ghostscript binaries, DLLs, portable builds and zips out of the repository (git-ignored) and preserve license notices. Do not bundle fonts. Legally redistributable ICC profiles may be bundled only with recorded provenance and licence (owner directive 2026-12-27, docs/OWNER-DIRECTIVE-3-ACCEPTANCE-REMEDIATION.md). Do not publicly publish binary releases; the single consolidated portable ZIP may be uploaded only as a workflow artifact (never a release). The owner released the private-repository guard on 2026-12-29: the repository is public and the workflow no longer checks for privacy; do not create releases or other public distribution.
- Operate offline; no telemetry, accounts, cloud services or automatic downloads. Never put real manuscripts, credentials or private paths in public commits or test artifacts.
- Use a visually distinct Cindrix-style interface; dark theme is the proposed default, subject to owner review. Keep the workflow compact and actionable.
- Do not treat successful process exit, a PDF/X label, an ICC tag, or passing unit tests as standards certification. Never silently approve unverified requirements.
- Preserve source files. Never silently overwrite outputs or change content/geometry. Fail closed on incompatible options, missing profiles, unsupported versions and unmet strict requirements.
- Keep scope disciplined: note worthwhile deferrals in the development plan, don't implement unrelated tools.
- Prefer consolidated implementation and verification packages, not redundant status documents. Maintain traceable commits and record actual evidence, known failures and remaining checks. Use synthetic test documents and a real Windows/WebView2 run before claiming Windows readiness.
- Do not merge to main or publish a release without owner approval. Keep docs/ACCEPTANCE.md honest: a status is Passed only with recorded evidence.
