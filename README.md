# Cindrix Converter

An offline Windows desktop utility for converting existing PDF documents for print production. It wraps the official Ghostscript command-line engine, bundled inside a self-contained portable app folder, rather than developing its own PDF conversion engine.

**Status:** Packages 1–3 implemented on branch `feature/converter-packages-1-3` (not merged). The conversion pipeline, trim/bleed preservation, preflight checks, printer profiles and the Tauri/Svelte interface exist and are tested; see [docs/ACCEPTANCE.md](docs/ACCEPTANCE.md) for the honest pass / unverified / open status of every acceptance item. No production release, public binary or certification exists, and none is planned.

## Using the private portable build (owner)

The portable build is a **private** artifact of the GitHub Actions workflow `windows-validation` (repository is private; never a public release). Download `CindrixConverter-portable-win-x64` from the workflow run, check the SHA-256 in `CindrixConverter-portable-win-x64.zip.sha256`, and extract the whole ZIP to a writable folder (for example `C:\Tools\CindrixConverter`). Run `CindrixConverter.exe`; nothing is installed and Ghostscript is bundled. `README-START-HERE.txt` inside the ZIP repeats these steps. Prerequisites: Windows 10/11 x64 and the Microsoft Edge WebView2 Runtime (preinstalled on current systems). The practical owner test list is in [docs/ACCEPTANCE.md](docs/ACCEPTANCE.md).

## Build and run (developers)

- Frontend: `npm ci && npm run build` (checks: `npx svelte-check`, `npx vitest run`).
- Core tests need a Ghostscript layout: on Windows run `scripts/fetch-ghostscript.ps1` (downloads the pinned official installer, verifies its SHA-256, extracts it into git-ignored `ghostscript/` without installing it), then `set CINDRIX_GS_ROOT=%CD%\ghostscript` and `cargo test -p cindrix-core`. Optional: `CINDRIX_VERAPDF` pointing at a veraPDF CLI enables the PDF/A validator test.
- App: `cargo build --release -p cindrix-converter`, then `scripts/package-portable.ps1` assembles a **private** portable folder and ZIP in git-ignored `portable/`; `scripts/verify-package.ps1` checks the ZIP. Do not publish them.
- `scripts/ci-selftest.ps1` is the native Windows scenario driver used by the workflow (it drives the real UI inside WebView2 through the `CINDRIX_SELFTEST` hook).

## Purpose

- Convert individual PDFs and batches to standard PDF, PDF/X and supported PDF/A variants.
- Manage color conversion, ICC output profiles, compression and print settings.
- Preserve document geometry and content where possible; report unavoidable changes.
- Inspect source and output files, report conversion and preflight findings, and distinguish conversion success from independently verified standards compliance.
- Support publishing workflows for covers and interiors, including DriveThruRPG / Lightning Source, IngramSpark, KDP, Lulu, Mixam and custom profiles.

## Boundaries

Standalone personal-use application. Windows desktop, local filesystem, no network services, accounts, SQL or SQLite. No connection to Cindrix Imprint, no manuscript editor, no layout or cover generation. The repository is initially public for project planning; owner will change its visibility when ready. No software distribution is planned. The repository contains no Ghostscript binaries, fonts or ICC profiles; the private portable build bundles official Artifex Ghostscript binaries (see [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)).

## Technology

Svelte 5, Tauri 2, TypeScript, Rust, CSS, Markdown documentation, JSON settings and the Ghostscript 10.08.1 CLI bundled app-relative in the portable app (no installer, registry or PATH). Rust inspection dependencies approved by the owner: lopdf, sha2, flate2. Requires the Microsoft Edge WebView2 Evergreen runtime (preinstalled on current Windows 10/11) and the VC++ x64 runtime (copied app-locally when available).

## Project documents

- [Development instructions](AGENTS.md)
- [Functional requirements](docs/REQUIREMENTS.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Ghostscript feasibility and print research](docs/GHOSTSCRIPT-RESEARCH.md)
- [Acceptance and validation matrix](docs/ACCEPTANCE.md)
- [Development plan](docs/DEVELOPMENT-PLAN.md)

**Important:** A successful Ghostscript exit code or a PDF/X metadata tag is not proof of compliance. Feasibility testing found that Ghostscript PDF/X conversion discards original trim boundaries; the app restores them after conversion and re-inspects the result before publishing. Geometry preservation and independently verifiable results remain explicit acceptance gates, and PDF/X output is reported *Unverified* because no free independent PDF/X validator is available.
