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
