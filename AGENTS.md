# Cindrix Converter development instructions

## Authority and scope

This is a standalone, personal-use Windows utility, not a commercial product or a component of Cindrix Imprint. Follow README.md and docs/REQUIREMENTS.md, ARCHITECTURE.md, GHOSTSCRIPT-RESEARCH.md, ACCEPTANCE.md and DEVELOPMENT-PLAN.md. The owner approves substantive scope, dependency and licensing changes. Do not invent a publishing engine, editor, network service, or shared Imprint integration.

- Approved stack: Svelte 5, Tauri 2, TypeScript, Rust, CSS, local JSON settings and Markdown documentation. No SQL or SQLite, even for history.
- Ghostscript is an external, separately installed executable. Do not bundle its code, DLLs, installers, fonts or printer ICC profiles without explicit review. Do not publicly publish binary releases; repository visibility is owner-controlled.
- Operate offline; no telemetry, accounts, cloud services or automatic downloads. Never put real manuscripts, credentials or private paths in public commits or test artifacts.
- Use a visually distinct Cindrix-style interface; dark theme is the proposed default, subject to owner review. Keep the workflow compact and actionable.
- Do not treat successful process exit, a PDF/X label, an ICC tag, or passing unit tests as standards certification. Never silently approve unverified requirements.
- Preserve source files. Never silently overwrite outputs or change content/geometry. Fail closed on incompatible options, missing profiles, unsupported versions and unmet strict requirements.
- Keep scope disciplined: note worthwhile deferrals in the development plan, don't implement unrelated tools.
- Prefer consolidated implementation and verification packages, not redundant status documents. Maintain traceable commits and record actual evidence, known failures and remaining checks. Use synthetic test documents and a real Windows/WebView2 run before claiming Windows readiness.
- No software implementation was completed in the documentation baseline. Do not merge/release a production build on the basis of that baseline.
