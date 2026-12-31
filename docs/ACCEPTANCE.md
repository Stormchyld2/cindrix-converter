# Acceptance and validation matrix

Status as of 2026-12-26 on branch `feature/converter-packages-1-3` (verified commit noted per row group below). Exploratory feasibility results are documented separately. A status may become Passed only with recorded version, environment, input, expected outcome, actual outcome and reproducible evidence. Failures are remediated or disclosed; no false green status. Record the exact commit verified.

| ID | Area | Status | Evidence and honest limits |
|---|---|---|---|
| A01 | Native app startup | **Partly verified** | Windows run `windows-validation` (GitHub Actions, Windows Server 2025 build 10.0.26100, WebView2 158.0.4370.61, no system Ghostscript on PATH/registry/Program Files, proven in-run): the release exe copied to `C:\Temp\Cindrix Übung (test)` launches, loads the embedded UI, finds the bundled `ghostscript\bin\gswin64c.exe`, and Settings shows version 10.08.1 / origin bundled / required devices (`docs/evidence/windows11-webview2-convert-screen.jpg`). **Open:** the missing-engine banner and the browse-to-folder path were implemented but not exercised in the Windows UI run; no human launch on a pristine Windows 10/11 machine yet. |
| A02 | Queue & output | **Partly verified** | Scripted run through the real UI (Windows and Linux): files added, per-file progress, individual outputs in an output folder with a non-ASCII name, source SHA-256 unchanged (reported per job), no merge. Reorder/remove/retry/per-item profile/collision modes exist and the core collision logic is tested. **Open:** native drag-and-drop and the file chooser dialog cannot be scripted and were not exercised on Windows; opening output via Explorer not exercised. |
| A03 | Errors and cancellation | **Passed (core), UI partly** | `a03_*` pass on Linux and Windows: corrupt/encrypted/non-PDF inputs, missing/mismatched ICC, collisions (number/fail/overwrite-needs-approval), same-file refusal, Unicode and spaced paths, engine failure, cancellation kills Ghostscript and removes temp files, retry. Batch partial failure shown in the Windows UI run (one file converted, two rejected by strict mode). **Open:** denied output folder and UI cancel button not exercised on Windows. |
| A04 | PDF/X profiles | **Unverified (by design)** | Real X-1a:2001, X-3:2002 and X-4 outputs from Ghostscript 10.08.1; labels, versions, output-intent byte identity, TrimBox/ArtBox rules and strict rejections (RGB or transparency in X-1a, missing/mismatched/tampered ICC) pass in `a04_*`. **No free independent PDF/X validator is available, so exact conformance is NOT confirmed and the app reports PDF/X as Unverified, never Verified.** Needs Acrobat Preflight or a printer check by the owner. |
| A05 | Standard/archival PDF | **Partly verified / PDF/A unverified** | RGB/CMYK/Gray/Preserve outputs inspected independently (colour spaces, output intents). PDF/A-1b/2b/3b outputs carry the right XMP labels but are Unverified because veraPDF could not be obtained in the build environment (host blocked); the veraPDF adapter is written and untested against a real veraPDF. |
| A06 | ICC | **Passed for covered cases** | Import, description, components, header parsing, library copy by SHA-256, conversion through the profile, output intent identical to the imported bytes, rejection of invalid/mismatched/missing/tampered profiles, no invented printing condition. Intents and BPC are passed to Ghostscript; a visual difference between intents was not measured. Only Ghostscript's own default profiles were available as synthetic test profiles. |
| A07 | Geometry (critical gate) | **Passed** | Raw `-dPDFX` output loses every TrimBox (fails before the fix); after restoration X-1a/X-3/X-4 match source boxes on alternating odd/even trim and bleed, mixed sizes, non-zero origin, 90° rotation, absent boxes (not fabricated; strict rejects, owner-enabled reconstruction works), cover spread, with visual alignment checked by rendering. Passes on Linux and on Windows. 350-page output independently confirmed with qpdf, poppler `pdfinfo -box` and pypdf (0 mismatches). The Windows UI run shows page 1 TrimBox `[9 9 450 641]` retained with the overlay visible. |
| A08 | Fonts | **Passed** | Embedded/unembedded/standard-14, substituted font detection from the Ghostscript log, AlwaysEmbed, strict failure on substitution (`a08_*`, both OSes). Restricted-embedding (fsType) fonts were not tested. |
| A09 | Images | **Passed** | Fixture with 600/72/300 ppi colour/gray and 1200 ppi mono: downsampled to target, never upsampled, effective ppi measured from output (`a09_*`). |
| A10 | Transparency | **Passed** | X-1a flattens only affected pages (unaffected pages stay vector), X-4 preserves (`a10_*`). Search-ability loss on flattened pages is reported, not hidden; manual visual review of flattened pages by the owner is still advised. |
| A11 | Ink coverage | **Passed** | 400 % patch on a white page: local maximum 400 % at the patch, page average ≈6.6 %, cross-checked against Ghostscript `ink_cov`; threshold decisions at 300 % and 400 % (`a11_*`, both OSes). Resolution limit 100 dpi is recorded in the report. |
| A12 | Black text | **Passed for covered cases** | K-only, rich, RGB black, DeviceGray and coloured text at 8 and 24 pt classified on the output; unknown content marked Cannot verify. Text in patterns, Type 3 fonts and complex form chains is not classified. |
| A13 | Printer presets | **Passed for covered rules** | Six printers, interior/cover/colour/B&W variants, each with sources and verification date (2026-12-26). No false passes for dimensions, bleed, ICC hint, fonts, ink, marks; manual items reported Cannot verify. Mixam coverage is partial (upload guide could not be read). Requirements may have changed since. |
| A14 | Preflight/report | **Passed** | Positive and negative fixtures; five-state check results; a conversion with failed/unknown required checks is never reported ready; JSON and Markdown export; tool versions recorded (`a14_*`). |
| A15 | Preview/layout | **Passed (scripted), owner visual check open** | Real render preview with Original/Converted, zoom, page navigation, trim/bleed overlay and the RGB-not-a-proof notice; Windows screenshot captured. Overlay accuracy on rotated pages is implemented but only unit-reasoned, not visually verified. |
| A16 | JSON persistence | **Passed** | Atomic write, backup, corruption quarantine, schema validation and newer-schema rejection (unit tests); no SQL/SQLite crates, no network plugins, strict CSP, no accounts. |
| A17 | Safety | **Passed for covered cases** | No shell; argument arrays; `-dSAFER` always; hostile file names and ICC metadata do not inject arguments (`a17_*`); no clobber; temp cleanup. Fuzzing of malicious PDFs was not performed beyond lopdf's own error handling. |
| A18 | Book workload | **Linux measured; Windows open** | Synthetic 350-page X-4 CMYK book with 300 % TAC check: 20.3 s total (convert 10 s), peak ≈76 MB RSS for the process, page count/order/geometry unchanged. Not measured on Windows; UI responsiveness during the run not measured. No throughput promise. |
| A19 | Standalone licensing and packaging | **Partly verified** | Scripts fetch/verify/extract official Ghostscript 10.08.1 (SHA-256 pinned, verified in the Windows run) into a git-ignored folder, and assemble a private portable folder with licence notices (`THIRD-PARTY-NOTICES.md`); no binaries are committed or uploaded; no Imprint dependency. The portable run was proven to work without any system Ghostscript. **Open:** a truly clean machine without the VC++ x64 runtime was not available (the runner has it; the build copies vcruntime DLLs app-locally when present), and no installer/zip was hand-checked by the owner. |
| A20 | Final readiness | **Open (owner)** | Nothing here is printer-approved or standards-certified. PDF/X and PDF/A results are Unverified; the owner should run an independent validator and a printer proof/upload review before production. |

Windows rows were verified by workflow run 51993069612 on commit `47acfe5`; Linux evidence by `cargo test` on the same tree. Counts: 19 unit + 17 integration tests pass on both Linux and Windows against real Ghostscript 10.08.1; 3 Vitest tests; svelte-check 0 errors. The scripted UI self-test (`CINDRIX_SELFTEST`) drives the real DOM; it is not a substitute for a human trying the app. The CI runner is a Windows Server VM, not a pristine Windows 10/11 client.

## Verification sequence

1. Unit tests for configuration validation, command building, profile/version rules, queue states, report states and JSON persistence.
2. Integration tests with real pinned Ghostscript and separately capable PDF inspection on reproducible synthetic fixtures; record commands/tool versions, original and candidate hashes, relevant actual values, and output/error logs.
3. Independent PDF standards validation on exact final files with suitable tools, including negative fixtures. Validate any post-conversion modifications again. Evidence must not rely on the same producer's exit status or metadata alone.
4. Native Windows WebView2 interaction and long-document run, then owner visual check. A Windows build passing CI without native interaction is insufficient.
5. Record final commit, supported modes, unresolved limitations, actual pass/fail matrix and any portable build location privately. No public distribution.

Missing independent verifier is a real limitation, not a failed development activity or reason to fake results. Keep supported conversion modes available with explicit unverified status only where owner-approved and non-strict; strict required verification fails closed.

---

# Phase 2: final verification, remediation and private portable build (2026-12-27)

The phase-1 matrix above is kept unchanged as the historical record. This section adds the phase-2 evidence. Status remains **provisional**; final acceptance and any merge belong to the owner. The branch is unmerged, no pull request and no release exist, and the repository is private (the workflow's first step fails the build if `gh api repos/... .private` is not true).

## Environments and tools
- Windows: GitHub-hosted runner, Windows Server 2025 build 10.0.26100, WebView2 158.0.4370.61, screen about 1024x768, PowerShell 7. Not a pristine client machine and not a human session.
- Linux: Ubuntu container, WebKitGTK, Ghostscript 10.08.1 at `/opt/gsroot`.
- Ghostscript 10.08.1 (official Artifex installer, SHA-256 `e661bfbb...adb8`), veraPDF 1.30.4 (CI only), pypdf (CI only, independent geometry comparison), Rust stable, Tauri 2, Svelte 5.
- Evidence runs: `52040041142` (commit `c8b8ad1`, all green apart from drag-and-drop) and `52046085363` (commit `e405819`, all green; drag-and-drop still not automatable). The final packaging run is on the final docs-only commit and its ZIP SHA-256 and artifact link are given in the final report and the run's step summary (a document cannot contain its own commit's hash).

## Remediated findings
1. "Custom engine folder" setting rejected a folder (control ineffective): `gs::locate` now accepts an engine root or an executable; tests added.
2. No way to give default ICC profiles for untagged RGB/Gray/CMYK content (R03): implemented end to end (UI, options validation, staged by SHA-256, `-sDefault*Profile`), with a test showing the profile takes effect.
3. Preview lacked a side-by-side view (R06): added.
4. No font-subset control in the UI: added.
5. Mixam profile incomplete and partly invented (PDF/X-4 recommendation, grayscale allowance): rebuilt from the authoritative Mixam pages; unstated rules (PDF/X version, ink limit, font embedding) are no longer enforced; hardcover geometry and page-count rules are manual items.
6. veraPDF failures were swallowed: the error is now captured and reported ("configured but failed to run").
7. No proof that the published file is the validated file after page-box restoration: `validatedSha256` is recorded and the job fails if it differs from the published SHA-256 (test added).
8. Release executable loaded the dev URL: `custom-protocol` made a default feature.
9. Debounced validation could race the batch start: validation is re-run synchronously before start.
10. Small-screen layout: window 1180x740, minimum 900x600.
11. Runtime dependencies: the executable now uses a static CRT; Ghostscript's three VC++ runtime DLLs ship app-locally; the verifier fails if absent.
12. Synthetic book fixture now contains vector art, `/Rotate 90` pages and CropBox/ArtBox pages so the 350-page test exercises geometry.

## Native Windows verification (packaged app extracted from the ZIP, paths with spaces and non-ASCII characters)
| Item | Result | Evidence |
|---|---|---|
| Startup/shutdown, bundled engine detection | Pass | `main`, `missing-engine` scenarios; engine found under `<app>\ghostscript`; clean exit |
| Missing-engine handling | Pass | Banner, Convert disabled, backend refuses to start a batch, preflight still works, custom engine folder recovers |
| File selection | Partly | Files added through the app's add-by-path pipeline; the OS file dialog is an owner test |
| Drag and drop | **Not verified by automation** | Two scripted attempts at a real OLE drag (WinForms drag source over the app window) did not complete on the runner (first: handler scope bug, fixed; second: the modal drag loop was killed by its 40 s guard). The same drop handler path is exercised by the other scenarios, but real drag-and-drop is an **owner test** |
| Queue, batch conversion, collision rules | Pass | number/fail/overwrite (with confirmation, cancel and approve) in `behaviors` |
| Cancellation and temp cleanup | Pass | per-file cancel in 158 ms, no output; cancel-all; no `cindrix-*` left in `%TEMP%` |
| Output directory errors | Pass | output path is a file; unwritable folder; both reported without touching sources |
| Settings persistence | Pass | `persist-write` then `persist-check` in a second launch |
| Preview rendering/navigation, rotated-page trim overlay | Pass | trim overlay matches rendered content within 1.2 % on pages 1, 2, 3, 4 (rotated 90) and 6 |
| Open output folder | Pass | Explorer window observed |
| Source preservation | Pass | 9 fixtures SHA-256 identical after all scenarios |
| Human-visible rendering on a client desktop | Owner test | screenshots (JPEG, committed under `docs/evidence`) look correct, but a person has not looked at a real display |

## 350-page workload (Windows, real engine, run 52046085363)
Conversion with warnings in about 15 s (preflight inspect 0.15 s, Ghostscript 8.1 s, geometry restoration 0.1 s, render comparison 6.6 s). Source 2.4 MB, output 0.51 MB. Peak combined memory about 437 MB (app 65 MB, Ghostscript 74 MB, WebView2 334 MB). UI event-loop lag peaked at 16 ms and screen switches during conversion took 50-64 ms. Independent pypdf comparison: 350 of 350 pages in order, 0 mismatches over 714 boxes, 7 rotated pages preserved, 14 ArtBoxes dropped by design (PDF/X restoration keeps Media/Crop/Trim/Bleed). Source hash unchanged. The output is Unverified for PDF/X by design.

## PDF/A and PDF/X
- veraPDF 1.30.4 (Windows CI): the adapter returned real PASS verdicts for Ghostscript PDF/A-1b, 2b and 3b outputs, matching direct veraPDF runs on the same bytes; negatives (plain PDF, deliberately damaged PDF/A XMP) were rejected. PDF/A outputs that pass reach Readiness Verified. Status of A05 PDF/A: **verified in CI against veraPDF only**; veraPDF is not bundled and the app still reports PDF/A Unverified when no validator is configured.
- PDF/X: all approved modes remain available; results stay **Unverified**. No PDF/X validator was written. Metadata, a Ghostscript exit code or structural inspection are never treated as compliance; strict mode still fails closed. Outputs are re-inspected after page-box restoration and the published bytes must equal the validated candidate.

## Printer profiles
Re-checked against authoritative pages: DriveThruRPG/Lightning Source (re-read 2026-12-27, unchanged). Mixam completed on 2026-12-27 (see GHOSTSCRIPT-RESEARCH.md). Other profiles retain their 2026-12-26 verification dates. Verified rules vs manual items are listed per profile in the app; none is a printer certification.

## Portable package
ZIP contains the production exe (unsigned), `ghostscript/` (official engine, resources, ICC profiles, app-local VC++ DLLs), `licenses/`, `README-START-HERE.txt`, `BUILD-INFO.json` (source commit, run URL), `CindrixData/`. Verification script result: integrity OK, 631 entries, required entries present, no source or dev files, BUILD-INFO commit matches, bundled Ghostscript 10.08.1 runs from the extracted folder, exe imports only Windows system DLLs. No binary is committed. Delivered only as a private workflow artifact (30-day retention).

## Remaining limitations and owner tests
1. Real drag-and-drop of files from Explorer onto the window.
2. The native Open/Save file dialogs and folder chooser.
3. First launch on a clean Windows 10 and Windows 11 machine with no developer tools: confirm WebView2 present (installer from Microsoft if not), SmartScreen warning (the exe is unsigned: More info, Run anyway), and whether antivirus blocks it. A machine without the VC++ redistributable was not tested, although the needed DLLs ship app-locally.
4. A person looking at the interface at 100 %, 125 % and 150 % display scaling, and the preview overlays on real artwork.
5. A real printer proof or upload review with your own files (DriveThruRPG and Mixam in particular); Mixam hardcover geometry and page-count rules are manual.
6. Independent PDF/X validation of outputs in Acrobat Preflight or the printer's checker.
7. Real-world large files (hundreds of MB, scanned pages) were not measured; only the synthetic 350-page book was.

---

# Phase 3 — owner acceptance remediation matrix (2026-12-27)

Authority: `OWNER-DIRECTIVE-3-ACCEPTANCE-REMEDIATION.md`. Branch `feature/converter-packages-1-3`; the exact commit that was verified is stated in the final delivery report, because this file is part of that commit. Nothing is merged, released or public.

Classes: **V** = implemented and verified (evidence named); **O** = implemented, awaiting owner verification; **B** = blocked by a documented technical or licensing limitation; **N** = not implemented. A row is **V** only when the evidence named was actually obtained. "Native" means the packaged Windows application on the GitHub Actions Windows Server 2025 runner (WebView2 158, 1024x768 monitor, a VM, not a pristine client PC), read from the run log. "Core" means `cargo test` against the real bundled Ghostscript 10.08.1 on Linux and Windows (41 unit + 34 integration tests; the Windows count is in the run log). "Linux UI" means the same scripted DOM self-test as the native one, on Linux. The scripted self-test is not a person looking at the screen.

| ID | Requirement | Class | Evidence and honest limits |
|---|---|---|---|
| A01 | Start maximised on a normal desktop | **V** | Native: `window-maximized-visible` PASS (maximised true, visible, 1040x736 incl. frame on the 1024x768 monitor). Owner may still look at a real 1920x1080 display. |
| A02 | History Show selects the exact file in Explorer (spaces, Unicode, long, missing, nested, normalised paths) | **V** | Cause found with a probe run: `explorer.exe /select,"…"` opened the right folder with nothing selected on the runner; Show now uses `SHOpenFolderAndSelectItems`. Native, packaged app, run 52167024301: Explorer window of `C:\Temp\st\behaviors\out ü` with exactly `geometry_alternating_converted.pdf` selected (selection count 1) = `history-show: PASS`. (An earlier run selected nothing because later folder activity and a short-lived caller thread disturbed it; both addressed.) Missing/moved file falls back to the nearest existing folder with a message (code path, not natively exercised). Long (>260) paths not tested. |
| A03 | Suffix normalised, numbering ` (2)`, ` (3)`, ` (4)` | **V** | Core unit tests for the three directive examples and the four-file sequence; native `collision-first-output`, `collision-number`, `outputs-distinct`, `overwrite-approved` PASS; concurrent jobs allocate under the same no-clobber publish. |
| A04 | Source versus output preflight state (six separate states, stale marking) | **V (logic) / O (look)** | Separate sections in the Preflight panels (original, current against settings, planned corrections, applied corrections, output findings, validation status); native `preflight-ui` PASS. Whether the wording is clear is the owner's call. |
| A05 | Standalone preflight: source or converted file, jump from Convert/History | **V** | Native `screen:preflight` PASS; `preflight-without-engine` PASS (14 checks without an engine). |
| A06 | Invalid configurations explained, Convert disabled, backend refuses independently | **V** | Native: `convert-disabled` with message, `backend-refuses-start` PASS (missing engine); configuration validator unit tests; recipe, TAC, font and geometry gates are core-tested. |
| B01 | Left panel queue (status, sizes, per-file settings chip, actions) | **V (scripted) / O (look)** | Native `queue`, `own-settings-chip`, `duplicate-queued`, `chips-rendered` PASS. |
| B02 | Centre settings and preflight panel | **V (scripted) / O (look)** | Layout checks per screen at 1024x720 and at an emulated 900 px width: no horizontal overflow, no cut-off controls (native `layout:*`, `layout-900px:*` PASS). No test at 125 % or 150 % display scaling (owner test). |
| B03 | Full-height preview, page navigation, trim/bleed/safe overlay, finished size in human units with raw box | **V (overlay) / O (rest)** | Native `overlay-page-1…6` PASS: overlay rectangle equals the independently detected artwork rectangle within the measurement on rotated and mixed pages. The finished-size line (inches, mm, raw points) was added last; core-tested arithmetic is in the UI helper, visually unverified. Preview is an RGB rendering, never described as a proof. |
| B04 | Full-screen synchronised comparison (lightbox) | **O** | Implemented (`Comparison.svelte`), compiled and type-checked, side-by-side preview scripted (`side-by-side` PASS); the full-screen zoom/pan synchronisation was not driven by a scripted test. Owner test. |
| C01 | ICC inventory and licensing | **V** | `docs/ICC-PROFILES.md`, `resources/icc/MANIFEST.json` (SHA-256, source, licence per profile), 11 redistributable profiles bundled. FOGRA51/FOGRA52 (ECI) are **not bundled** because redistribution terms were not established: **B** for those two. |
| C02 | Required profile coverage | **V for bundled / B for FOGRA** | Bundled (11): sRGB2014, eciRGB v2, Gray Gamma 2.2 (generated, no third-party data), SWOP 2006 Coated #3, GRACoL 2006 Coated #1, ISO Coated v2 (FOGRA39), PSO Uncoated (FOGRA29), plus the four Artifex defaults (sRGB, sGray, generic CMYK, A98). Not bundled: FOGRA51, FOGRA52, and any profile whose redistribution terms were not established; see ICC-PROFILES.md. |
| C03 | Automatic, idempotent registration | **V** | Core tests; native `icc-bundled-registered`: 11 registered, 0 rejected, 0 unavailable on the packaged app (the bare-exe scenarios have no resources folder and are reported as such). |
| C04 | Library management (add, inspect, remove, protect bundled) | **V (core) / O (look)** | `icc-import` PASS natively; removal of bundled profiles is refused by the backend (core tested). |
| C05 | Compatibility filtering and configuration | **V** | Filter by component count and class; separate output-intent profile for grayscale content; core tests. |
| C06 | Functional ICC acceptance (conversion through the profile, output intent identical to the profile bytes) | **V** | `a04_*`/`a06_*` core tests; unchanged. Rendering-intent visual difference not measured. |
| D | Preflight correction workflow (Automatic / Owner setting / Source fix / Cannot verify; no upsampling, no bleed claim, no encryption bypass) | **V (classification, core) / O (wording)** | `remedies` unit and integration tests; every failed or warned check carries a class and text. |
| E | Geometry: MediaBox/CropBox/TrimBox/BleedBox/ArtBox, standard and custom sizes, inches/mm, per-edge bleed, page ranges, rotation, safe area, verified against the INTENDED geometry | **V (core) / O (UI)** | Core test `e_geometry_edit_sets_verified_boxes_on_mixed_rotated_origin_and_boxless_pages`; metadata only, MediaBox never changed, no scaling or content cropping; CropBox change needs authorisation. Not implemented: page scaling/resizing and content cropping (the directive asks that such operations need authorisation; none exists, so none is offered): **N** by decision. The UI form was type-checked and unit-tested (`geometry.ts`), not scripted natively. |
| F | Six inspectable quality presets | **V (core) / O (UI)** | `f_every_quality_preset_produces_the_resolutions_it_states`; each preset's table shows the real values and the documented Ghostscript limits (`quality::LIMITATIONS`). Existing compression controls retained. |
| G | Ink: configured vs measured vs average, worst pages, navigation, method, heatmap | **V (core) / O (UI)** | `g_heatmap_agrees_with_the_measured_tac_and_is_a_valid_png`, 400 % patch fixture and within-limit fixtures. **Ink-limiting correction is N/B**: no ICC/device-link correction was implemented because Ghostscript's pdfwrite does not offer a validated total-ink limiter; detection and the required source fix are reported, and the UI says the check does not reduce ink. |
| H | Fonts: per-font account, embedding flags, acknowledgment before substitution, five outcomes in the report | **V (core) / O (UI)** | `a08_*`, `fs_type` unit tests; early gate "Not started: these fonts are not embedded…"; outcome table. A workflow to locate an authorised original font is the report text plus the source-fix instruction (**no font search or install is built; fonts are never bundled**). Restricted-embedding fonts are detected from fsType only when the font file is embedded and readable; otherwise "cannot verify". |
| I | Batch: per-file settings, recipe per file, retry, duplicate, open/show output, report, sizes, cancel states, immutable snapshots | **V** | Native `batch` scenario PASS (own settings, duplicate, snapshots `job1-own-snapshot`, `job2-global-snapshot`, `later-edit-not-applied`, `global-untouched-by-own-edit`); cancellation `cancel-effective`, `cancel-no-output`, `cancel-all` PASS; no `cindrix-*` temp left behind. Queue persistence across restarts is not required and not provided. |
| J | Printer profile completeness (requirements classified Enforced / Advisory / Manual, source URL, verification date, duplicate-to-edit) | **V (logic) / O (printer accuracy)** | `presets` unit test; 15 profiles listed natively. Dated 2026-12-26/27; printers change requirements, and **no profile is a printer certification**. |
| K | Recipes: six starters, own recipes, apply, default, import/export, validation | **V** | Native `recipes` scenario PASS (starters, save, persistence after reload, starter read-only, name clash, import, applied, default on new file, job snapshot); core test converts all six starters with the real engine. Standard Print on the ink-heavy fixture is rejected by its own 300 % ink check, which is the designed behaviour. |
| L | Reports: ten sections, five-way verdict, Markdown/JSON/PDF, independent validation status | **V** | Core `l_*` tests; native `report-modal` and `book-report`; veraPDF (CI) gave real PASS verdicts for PDF/A-1b/2b/3b on three fixtures (9/9) and FAIL for two negatives. PDF/X: **no independent validator exists**; reported Unverified (**B**, see `VALIDATORS.md`). veraPDF is not bundled (**B**: JRE and licence review pending the owner). |
| M | Settings, diagnostics, backup/restore/reset, portable check, build commit | **V** | Native `maintenance` scenario: diagnostics (no document names), backup with manifest, restore refused without confirmation, previous data kept, reset keeps a copy, portable check, build commit shown. |
| 17 | Fixtures and standards matrix | **V (core) / partial** | 36-combination matrix (Generic, X-1a, X-3, X-4, A-1b, A-2b, A-3b on RGB, CMYK, grayscale/mixed fixtures): every combination produced a decision by real checks, X and A outputs never Verified without a validator, no debris. Fixtures present: RGB, CMYK, gray, mixed, fonts (embedded, unembedded, standard-14), transparency, existing/missing Trim and Bleed, rotated, mixed sizes, non-zero origins, low/high resolution, over-limit ink, encrypted, corrupt, collisions, Unicode/spaced paths, concurrency, cancellation, 350-page book, 220-page publication. **Not covered:** spot-colour artwork beyond what the colour-space inspection reports (no dedicated spot-colour conversion fixture), password-protected PDFs that are opened with a password (the app rejects encrypted input by design), and large real-world scanned books. |
| 17 | Hashes, pages, geometry, intent, fonts, colour, transparency, resolution, clipping, no incomplete outputs, no unsafe overwrite, cancellation, persistence | **V** | Native `source-unchanged`, 10 fixture SHA-256 unchanged, temp-folder check, `persist-*`, `recipe-persisted`, `restore-keeps-previous`. |
| 17 | Explorer navigation, maximised start | **V (open folder, maximised) / see A02** | Native `open-output-folder` PASS (Explorer window for the output folder). |
| 17 | Display scaling 100 %, 125 %, 150 % | **100 %: V (scripted) / 125 %, 150 %: O** | Only 100 % exists on the runner; layout code uses fluid sizes but was not run at the other scalings. |
| 17 | Drag and drop from Explorer | **O** | Cannot be driven on the runner (native `drop-wait` and `dragdrop-queued` time out by design, see the old A02 row). |
| 17 | Performance and memory against the previous build | **V (measured) with an unexplained delta** | Windows 350-page book, previous build (Phase 2): about 15 s total, 437 MB peak. Final build (run 52167024301): 18.2 s total (Ghostscript 9.7 s, render comparison 8.3 s), 455 MB peak (app 65, Ghostscript 66, WebView2 370); the pypdf comparison again found 350/350 pages, 0 mismatches over 714 boxes. Different runner VM instances; the conversion path did not change. Not attributed to code; treat as +/- runner variance until the owner measures on their own PC. Linux 220-page publication converted in 9.2 s. |
| 18 | Documentation | **V** | REQUIREMENTS (R08), ARCHITECTURE (Phase 3), DEVELOPMENT-PLAN, ICC-PROFILES, VALIDATORS, this matrix, THIRD-PARTY-NOTICES. Earlier Phase 1/2 rows above are preserved. |
| 19 | Process | **V** | One verified commit per package on the branch; superseded CI runs cancelled; no merge, release or publication. |
| 20 | One consolidated private portable Windows build, exact packaged exe tested, one downloadable artifact | **V** | Run 52167024301, implementation commit `0882cd5971349007161638173e92b8bc0d89ddbc`: ZIP SHA-256 `2137229be4a412174e05e899a646cf370b6eff9b1fd95b00ab9274b347facdd1` (57,389,366 bytes), private artifact `CindrixConverter-portable-win-x64`; package verification passed (contents, ICC folder and licences, no source/dev files, BUILD-INFO commit, bundled Ghostscript 10.08.1 runs, app-local VC++ DLLs); every native scenario was run against the EXTRACTED packaged exe. Only documentation commits follow it (marked to skip CI). The drag-and-drop probe failed as expected and is an owner test; the exe is unsigned. |
| 21 | Final delivery report | **see final report** | Posted in the project thread. |

## Defects found in this phase and their resolution
- Windows run 52144626125: overlay page 6 read a stale image (test race) – fixed by waiting for the new image source; History Show check mis-decoded a Latin-1 URL – fixed by reading the folder path from the shell object.
- Windows run 52149465062: one core test still asserted the old report wording (fixed, test updated); recipe export failed when the target folder did not exist (backend now creates it); report check picked a failed job (now picks the job's own row); ICC check wrongly demanded resources in bare-exe scenarios (now says so); restore check expected seven bundled profiles in a bare-exe copy (now checks only the imported profile).
- Windows run 52153875157/52157115785: History Show opened the folder without selecting the file (see A02); fixed with the shell API.

## Owner acceptance tests still open
1. Drag files from Explorer onto the window and use the native file/folder dialogs.
2. View at 100 %, 125 % and 150 % scaling on your own monitor; confirm the maximised start on your desktop.
3. Full-screen comparison (zoom and pan synchronisation).
4. Convert your real files; check the preflight wording, the font account and the quality/geometry panels with real artwork.
5. Independent PDF/X validation (Acrobat Preflight or the printer's checker); decide whether veraPDF with its Java runtime may be bundled.
6. Printer proof or upload review (DriveThruRPG, Mixam) and the licence decision on FOGRA51/52.
7. First launch on a clean Windows 10/11 machine (WebView2, SmartScreen, antivirus).

---

# Final licensing decisions (owner, 2026-12-28 and 2026-12-29)

| Item | Class | Evidence and honest limits |
|---|---|---|
| veraPDF bundled for PDF/A validation | **V** | veraPDF 1.30.4 (MPL-2.0 option, unmodified, CLI only) plus an unmodified Temurin 21 JRE in `validators/`; licence texts, jar notices, source locations and download SHA-256s ship in `licenses/validators/` and `BUILD-INFO.json`. Details and the dependency review (a good-faith engineering review of notice files, **not a legal opinion**): `VALIDATORS.md`. |
| Runs from the extracted package without system Java | **V** | Run 52554978047: `verify-package` ran `verapdf.bat --version` with no Java on PATH; the core test `a05_verapdf_positive_and_negative` ran with `CINDRIX_VERAPDF` pointing into the extracted ZIP and no system Java visible: PDF/A-1b, 2b, 3b each PASS on three fixtures (9/9), cross-checked against direct veraPDF runs, plus the negatives (plain PDF, damaged identification). Native app `validator-bundled-available` PASS (origin bundled, Java bundled). |
| Fail closed | **V** | `validator_fails_closed_when_it_cannot_execute` (an unstartable validator gives Cannot verify, never Verified); `version()` no longer invents a version when execution fails. Defect fixed on the way: `verapdf.bat` ignores `JAVA_HOME`, so the adapter now puts the bundled JRE first on the child's PATH. |
| veraPDF is not a PDF/X validator | **V** | Flavours are PDF/A only; PDF/X stays **Unverified** and no wording claims otherwise. |
| FOGRA51/FOGRA52 not bundled; manual import and system scan | **B (accepted licensing limitation, not an engine defect)** | `ICC-PROFILES.md` has import instructions. Matching is exact: a printer naming FOGRA51 or FOGRA52 warns for FOGRA39, FOGRA29 or any unidentified profile (`printcondition.ts`, unit tests). Real FOGRA51/52 files were not available here, so import of those two files was not exercised. |
| Private-repository guard | Released by the owner 2026-12-29 | Removed from the workflow. The repository is public, so artifacts are downloadable by signed-in GitHub users. No release was created. |

## Owner Acceptance Remediation Package 01 (CV-AT-001 to CV-AT-022)

Implementation commit `6842cbb0221315b9fc3039499c6cec7a3af8f817` (workflow run 52599995993). Root causes, decisions and
disclosures: `docs/REMEDIATION-01.md`. The owner's `Fantasy-Chapter-01.pdf` was not available; the representative fixture
reproduces the mechanism, not the owner's numbers. "Verified" below means Rust tests plus Linux UI scenarios plus the
native Windows run of the packaged app (core tests 39 + 50, the packaged-app scenarios, the listed UI steps). Items that
need a human looking at a real display stay owner checks. Nothing here is a publisher-acceptance or PDF/X compliance claim.

| ID | Disposition | Evidence |
|---|---|---|
| 001 | Fixed | selftest `settings-validator-text-current` (Windows PASS) |
| 002, 003 | Fixed (layout rules); visual confirmation is an owner check | CSS grid/wrapping; Windows `layout:*` and `layout-900px:*` steps |
| 004 | Fixed; owner check on the real window | `.issues`/`.banner` bounded and scrollable |
| 005 | Fixed | planned categories read "Will be corrected automatically" |
| 006 | Fixed | box findings use authorised target / actual output; repairs list original, target and raw output |
| 007 | Fixed | unit test `black_text_distinguishes_...` |
| 008 | Fixed | `againstConfig` marking, section note, report note |
| 009 | Fixed | one classifier for the check and the listed messages |
| 010 | Fixed; owner check on the real window | comparison footer layout |
| 011 | Fixed; owner visual confirmation pending | `previewscale.test.ts`, `cv_at_011_...`, Windows `preview-fit-1to1` (bitmap = device pixels) |
| 012 | Fixed | profile audit table in REMEDIATION-01, `presets` tests, `effective_ppi_check` tests, Windows `profile-*` steps |
| 013 | Fixed | `cv_at_013_to_018_...`, Windows `incompatible-profile-detected-before-convert`, `generic-pdf-accepts-pdfa` |
| 014 | Fixed | `src.config` check in source preflight (same test) |
| 015 | Fixed | validation reason text (same test) |
| 016 | Audited, documented, not expanded | REMEDIATION-01 |
| 017 | Fixed | `configRejected` and state `configurationRejected` (same test) |
| 018 | Fixed | validation outcomes and states (same test) |
| 019 | Fixed | in-app report, Markdown/PDF/JSON export, `cv_at_019_...` (export dialogs are an owner check) |
| 020 | Fixed | `cv_at_020_...`; 220-page comparison phase 4.0 s vs 3.7 s baseline |
| 021 | Fixed | four unit tests in `image_check_tests`; the owner's 11 to 11 pairing was not reproduced exactly |
| 022 | Fixed | evidence strings name page, image, sizes, ppi, expected and reason |

Known limitations: drag and drop from Explorer remains an owner check (the runner cannot perform it); uniform shifts below
2 pt are not flagged and shifts between 2 and about 3.6 pt are caught only where the second look is triggered; PDF/X stays
Unverified; FOGRA51/52 are not bundled.

## Owner Acceptance Remediation Package 02 (CV-AT-001 to CV-AT-028)

Root causes, evidence per environment, decisions and limitations: `docs/REMEDIATION-02.md`. Dispositions: **Verified resolved** (evidence
in the stated environment, no open owner observation), **Partially verified**, **Confirmed open**, **Requires owner acceptance**,
**Blocked**, **Not applicable**. Passing tests alone never yields "Verified resolved" for an owner-observed defect. CV-AT-023..028 are
the identifiers used for the Package 02 sections; the mapping of 025 (profile restore and override tracking, required minimum) and 028
(labels, threshold display, profile audit) to the directive's section 4 is my reading of it.

| ID | Disposition | Evidence / what is missing |
|---|---|---|
| 001 | Verified resolved | Windows selftest `settings-validator-text-current` (Package 01 run); unchanged |
| 002, 003 | Partially verified | layout selftests pass (Linux, Windows); owner display check outstanding |
| 004 | Confirmed open | owner still saw clipping; not reproduced here; hardened and `footer-visible-*` selftests added; needs owner retest at real scaling |
| 005 | Verified resolved | prospective wording; Windows steps (Package 01) |
| 006 to 009 | Verified resolved | unit/integration tests, Windows run (Package 01); no new owner finding |
| 010 | Partially verified | footer status moved out of flow; owner retest at supported sizes outstanding |
| 011 | Partially verified | device-pixel render verified (`preview-fit-1to1`); owner visual confirmation outstanding |
| 012 | Partially verified (owner acceptance pending) | preserved behaviours verified; advisory/required semantics approved by the owner 2026-12-31 (Lulu minimum required, others advisory); owner retest outstanding |
| 013 to 018 | Verified resolved | `cv_at_013_to_018_...`, Windows steps; Generic permitting all standards is decision 2 |
| 019 | Partially verified | new PDF layout checked on rendered pages (Linux); in-app and Windows viewing outstanding |
| 020 | Partially verified | owner fixture X-1a: page 17 27.3 % -> 0.65 %, all pages pass, X-4 0.48 % (Linux, exact fixture); shifts of 2 pt+ caught 21/21; Windows uses synthetic fixtures only; owner must re-run the exact file; 2 pt threshold is decision 1 |
| 021 | Verified resolved | `image_check_tests`; owner's file shows 11 images, no upsampling flagged |
| 022 | Partially verified | page, value, threshold and reason in diagnostics; tone-change note added; owner reading of the exported text outstanding |
| 023 | Partially verified | "checking..." state implemented; Windows startup timing not observed |
| 024 | Partially verified | cause analysed (layout feedback), not reproduced on Linux, idle selftests pass on Linux; Windows WebView2 and owner confirmation outstanding |
| 025 | Verified in tests and Windows selftest; owner acceptance pending | restore/tracking verified in tests and Windows selftest; unstated-limit reset and required-minimum semantics approved 2026-12-31; owner retest outstanding |
| 026 | Partially verified | both owner sequences pass with real input events on Linux; not reproduced before the fix; Windows and owner outstanding |
| 027 | Partially verified | three explicit actions, scope-named files, numbered collisions tested; native save dialogs are an owner check |
| 028 | Partially verified (owner acceptance pending) | labels and threshold display done; all five publishers re-read 2026-12-31 except Mixam's checklist page (site error); Ingram B&W colour-mode discrepancy fixed; Ingram 72 ppi rejection floor not modelled (`docs/PUBLISHER-PROFILES.md`, REMEDIATION-02 reconciliation) |

Owner decisions 2026-12-31 (all four approved: 2 pt threshold provisional; Generic Standard PDF permits all supported standards;
required minimums only where documentation explicitly says so; unstated limits reset to application defaults) are recorded in
`docs/REMEDIATION-02.md`. Package 02 is pending owner acceptance; PDF/X compliance stays independently unverified.

Follow-up reconciliation 2026-12-31 (details in REMEDIATION-02.md): the two failing drag-and-drop steps are an automation/environment
limitation (the scripted OLE drag never completes on the runner), not a confirmed application defect; real Explorer drag-and-drop stays an
owner check with a written procedure; the handler wiring is exercised by selftest `dragdrop-handler-event`. PDF/X stays Unverified:
no independent PDF/X validator exists in the repository or environment. Package 02 remains pending owner acceptance.
