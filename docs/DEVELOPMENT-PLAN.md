# Development plan

Status: Packages 1–3 implemented 2026-12-26 on `feature/converter-packages-1-3`; remaining work is owner acceptance, Windows evidence review, PDF/A/PDF/X independent validation if the owner supplies a validator, and printer proofs. (Original baseline text follows.) Target is a comprehensive but focused local converter, not a publishing suite. Preliminary estimate from planning: 3–5 development days for utility, potentially more for independent validation and Windows/print proof; not a commitment.

## Package 1 — Capability and preservation spike

- Pin a maintained Ghostscript Windows version; confirm exact formats and CLI behavior, ICC handling, policy and SAFER.
- Choose minimal local PDF inspection and optional independent validator; document licensing, Windows compatibility and coverage gaps before adopting. No guess that PDF/A validators support PDF/X. Owner approval for new material dependencies.
- Build reproducible synthetic fixtures from the recorded smoke tests. Resolve trim/bleed overwrite, including alternating odd/even and mixed size, with independent measured geometry and rendering checks. Test transparency and font substitution/quality effects.
- Record verified command configurations, capability matrix, source citations and negative cases. Do not proceed with claims of standards compliance from tags alone.

## Package 2 — Working core and interface

- Scaffold approved Tauri/Svelte/TypeScript/Rust stack and local JSON settings. Implement engine detection, safe invocation, file queue/drag/drop, destinations, job lifecycle, progress, cancellation, logs and error handling.
- Implement actual conversion formats, profile/ICC management, color and image controls, geometry-aware preflight and candidate validation, truthful results. Add source-backed printer profiles and source/output reporting. Base on proven Package 1 choices, do not expand product scope.
- Build one compact Cindrix-style interface; no unnecessary dashboard or editor. Save local history. No fake UI actions or placeholder success.
- Unit and real CLI integration tests as implementation proceeds.

## Package 3 — Thorough inspection and native validation

- Complete font, transparency, effective PPI, local TAC, black text, preview and independent validation integration where tools support it; cannot-verify status otherwise. Complete acceptance matrix A01–A20 with real evidence.
- Native Windows build/launch/WebView2 interaction, 350-page synthetic workload, error/cancellation tests and readback. Use a single portable owner-test build if packaging approved; no public binary release.
- Provide final commit, test evidence and unresolved limitations for owner acceptance. Printer proof is a separate owner activity. Do not freeze prematurely.

## Deferred / not planned

Remote conversion, OCR, merge/split suite, editor, digital signing, plugin marketplace, cloud, public distribution and Imprint integration are out of scope. Future ideas require owner approval rather than silently entering this plan.

## Phase 3 — owner acceptance remediation (2026-12-27)

Executed from `OWNER-DIRECTIVE-3-ACCEPTANCE-REMEDIATION.md` in the order A, B, D, C, F, E, G, H, I, J, K, L, M with one verified commit per package on `feature/converter-packages-1-3` (see the commit list in the final delivery report). Status per requirement is in `ACCEPTANCE.md` (Phase 3 matrix). Not merged to `main`, no release, repository private.

## Remediation Package 02 (2026-12-31)

Register: X-1a alignment on the owner fixture (CV-AT-020/022) root-caused and fixed without changing tolerances; displacement estimate
repaired (2 pt on 21/21 pages); preview feedback loop (CV-AT-024); numeric input and section state (CV-AT-026); profile limit restore,
required minimum, labels (CV-AT-012/025/028); report scopes, names, presentation (CV-AT-019/027); validator checking state (CV-AT-023).
Log: details, evidence and open decisions in `docs/REMEDIATION-02.md`; dispositions in `docs/ACCEPTANCE.md`.

Owner approvals 2026-12-31T17:12Z (register and log): (1) keep the 2 pt uniform-displacement threshold provisionally, document rationale and
limits; (2) Generic Standard PDF permits all supported standards without bypassing validation; (3) minimum resolution is mandatory only where
publisher documentation explicitly says so (conformity fix: Lulu minimum required, KDP/DriveThruRPG/Mixam/IngramSpark advisory);
(4) unstated profile limits restore to application defaults, shown as such. Conformity of 001d0eff was checked: 1, 2 and 4 conformed;
3 needed the Lulu change, so a new build was produced.

Follow-up 2026-12-31 (register and log): IngramSpark and Mixam re-read; Ingram B&W colour mode relaxed to a recommendation (code);
drag-and-drop failures classified as automation limitation, handler-wiring selftest added; PDF/X remains Unverified (no independent
validator); CV-AT-012/025/028 reconciled, owner acceptance pending.
