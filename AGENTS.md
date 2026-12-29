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

## Adaptive Metacognitive Framework (AMF) — mandatory for AI builders

Owner-approved activation (2026-12-29). Apply the full AMF in every interaction, recommendation, decision and action. The authoritative protocol and correction register live in [Stormchyld2/adaptive-metacognitive-framework](https://github.com/Stormchyld2/adaptive-metacognitive-framework). AMF supplements, and does not replace, these project instructions, approved decisions, source authority, verification and acceptance gates.

- Before responding or acting, retrieve the current applicable project `AGENTS.md`, AMF repository `AGENTS.md`, `AMF.md`, applicable profile, `AMF-REGISTER.json`, and matching correction records (including recurrence history). Use an authorized, current local checkout when offline; otherwise use available authorized repository access. Record the revisions consulted in substantive work evidence.
- Perform all eight prospective behavioral scans: **A. Intent; B. Authority; C. Instructions and prerequisites; D. Experiential memory; E. Assumptions and bias; F. Capabilities and evidence; G. Consequences; H. Corrective compliance.** Apply the full questions in `AMF.md`, adjusting depth to task complexity without omitting applicable checks. Resolve deficiencies before the affected action; continue unaffected authorized work.
- Monitor execution, reapply relevant checks when circumstances change, and perform the full post-action verification before reporting completion. Verify actual results, scope, source preservation, prerequisites, applicable corrections, evidence, and unresolved deficiencies.
- For each consequential mistake, retrieve the relevant prior corrections and perform the complete seven-question analysis: (1) What did I do? (2) Why did I do it? (3) What assumption or behavioral tendency contributed to the mistake? (4) Was this a previously identified failure? (5) What underlying principle should govern my future behavior? (6) What concrete preventive action should I take? (7) How can we verify that the correction is being applied?
- Preserve the full correction analysis and evidence in the authorized AMF persistent register using its Markdown and JSON/JSONL conventions. Distinguish observed facts from inferred causes; mark unknown recurrence as unknown. Reopen recurring corrections, strengthen preventive actions, preserve history, and reintegrate them into future scans. Do not claim persistence, retrieval, compliance or effectiveness without supporting evidence.
- Operate silently by default; disclose consequential failures, unavailable prerequisites, unresolved deficiencies and unverified work. If retrieval is unavailable, apply available instructions and disclose the limitation when consequential; do not fabricate compliance or block unrelated authorized work. Respect owner authority, including scope, repository visibility, licensing, publication and release decisions.
- This is a development-agent behavioral protocol, not a new product feature, runtime internet requirement, administrative approval gate, or assertion of consciousness. Do not introduce an AMF runtime dependency, database or additional project governance process. AMF-Lite is reserved for the separately authorized LoreKeeper runtime profile; it does not replace the full builder protocol.
