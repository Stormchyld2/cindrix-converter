# Acceptance and validation matrix

Every item below is OPEN for application acceptance. Exploratory feasibility results are documented separately. A status may become Passed only with recorded version, environment, input, expected outcome, actual outcome and reproducible evidence. Failures are remediated or disclosed; no false green status. Record the exact commit verified.

| ID | Area | Required evidence |
|---|---|---|
| A01 | Native app startup | Real Windows build launches in WebView2; no browser mock counted as native. Missing Ghostscript detected, browse to executable, correct version displayed. |
| A02 | Queue & output | Single and multi-file drag/drop plus chooser, reorder/remove, per-item profile, successful individual outputs, output folder and opening file. Source hashes unchanged; no implicit overwrite or merge. |
| A03 | Errors and cancellation | Invalid/corrupt/protected inputs, no executable, missing ICC, denied output, collisions, Unicode and spaced paths, engine errors/warnings, cancellation/retry and batch partial failure. Temp cleanup; UI remains responsive. |
| A04 | PDF/X profiles | Actual X-1a:2001, X-3:2002 and X-4 outputs on pinned current Ghostscript. Independently confirm exact variant using suitable external validator; if unavailable, state unverified and do not mark certified. Strict options must not accept incompatible colors/features. |
| A05 | Standard/archival PDF | RGB/CMYK/Gray/preserve modes independently inspect color spaces; PDF/A-1b/2b/3b outputs verified with appropriate validator, including invalid cases. |
| A06 | ICC | Valid profile import, description/components, actual profile conversion, matching output intent bytes, invalid/mismatched profile rejected, no fabricated printing condition. Test tagged and untagged input and selectable intents, spot color policy. |
| A07 | Geometry — critical gate | Source/output per-page box values and actual visual positioning on odd/even asymmetric trim and bleed, mixed sizes, nonzero origins, rotation, absent boxes, cover spread. Compare Media/Crop/Trim/Bleed/Art as allowed by target standard; explicit controlled reconstruction only. No crop/resize or lost bleed artwork. The known default trim overwrite regression must fail before fix and pass after. |
| A08 | Fonts | Embedded, unembedded, restricted, missing/ substituted and subset/full font inputs; inspect output independently, detect substitutions, fail strict policy when requirement unmet. |
| A09 | Images | Fixture with measured high/low PPI color, gray and mono images; show original vs output effective resolution, verify downsampling/compression and no false improved quality from upsampling. No needless image quality loss. |
| A10 | Transparency | X-1a flattening on actual alpha/soft masks, X-4 preservation where allowed, appropriate rendering resolution; identify affected pages, text/vector rasterization or lost searchability and render comparison. No unexpected rasterization of unaffected pages. |
| A11 | Ink coverage | Known CMYK patch fixture (including small high-TAC patch within predominantly white page); verify page-average vs localized estimated maximum, resolution/sampling limitations and correct threshold decisions. Never use average as maximum. |
| A12 | Black text | K-only and rich/RGB-black small text, vector/text/object transformations; detect K-only vs mixed ink, respect threshold and fail/mark unknown for uninspectable content. Verify preserve/convert behavior on actual output, not just flags. |
| A13 | Printer presets | Cover/interior variations for all six printer categories; documented sourced versioned requirements, correct choices, no false pass for incompatible dimensions, marks, ICC, fonts, ink or other required checks. Unautomatable requirements explicitly unknown. |
| A14 | Preflight/report | Positive and negative fixtures for each implemented check; distinguish pass/fail/warning/NA/cannot verify; successful conversion with failed/unknown required check must not be reported print-ready. Export readable and JSON reports with evidence and tool versions; no fake certification. |
| A15 | Preview/layout | Real before/after preview with guide overlay, accurate navigation, correct source/output geometry and visible warning of RGB preview not a press proof. Inspect pages affected by flattening manually. |
| A16 | JSON persistence | Preferences, profiles, history, clear history, corruption/recovery, schema validation, atomic writes; verify no SQL/SQLite, no accounts, no networking and no source document duplication. |
| A17 | Safety | No arbitrary shell commands or injection through paths or ICC metadata; SAFER on, no path collision overwrite, no public logs with manuscripts/secrets, verify process cleanup and safe failure on malicious inputs. |
| A18 | Book workload | Synthetic 350-page mixed text/art book and cover/interior batch; page count/order/geometry unchanged, UI stays responsive, observed time/memory and cancellation recorded. No unsupported throughput promise. |
| A19 | Standalone licensing and packaging | Native Windows portable/installer as approved, separately installed executable, no Ghostscript or unlicensed ICC/font bundles, no Imprint dependency, no public binary release. Dependency/notice inventory. |
| A20 | Final readiness | All required checks for selected output pass; independently validate relevant standards or explicitly leave certification open. Owner runs real printer proof or upload review separately before production; no claim of printer approval without evidence. |

## Verification sequence

1. Unit tests for configuration validation, command building, profile/version rules, queue states, report states and JSON persistence.
2. Integration tests with real pinned Ghostscript and separately capable PDF inspection on reproducible synthetic fixtures; record commands/tool versions, original and candidate hashes, relevant actual values, and output/error logs.
3. Independent PDF standards validation on exact final files with suitable tools, including negative fixtures. Validate any post-conversion modifications again. Evidence must not rely on the same producer's exit status or metadata alone.
4. Native Windows WebView2 interaction and long-document run, then owner visual check. A Windows build passing CI without native interaction is insufficient.
5. Record final commit, supported modes, unresolved limitations, actual pass/fail matrix and any portable build location privately. No public distribution.

Missing independent verifier is a real limitation, not a failed development activity or reason to fake results. Keep supported conversion modes available with explicit unverified status only where owner-approved and non-strict; strict required verification fails closed.
