# Third-party notices

Cindrix Converter is for the owner's personal use. Public binary releases are not made.

## Ghostscript (bundled in private portable builds, not in this repository)

- Ghostscript 10.08.1, © Artifex Software, Inc., licensed under the **GNU Affero General Public License v3**.
- Official source and binaries: <https://github.com/ArtifexSoftware/ghostpdl-downloads/releases/tag/gs10081>.
- The Windows binaries are taken unmodified from the official `gs10081w64.exe` installer (SHA-256 recorded in
  `scripts/fetch-ghostscript.ps1`) by extracting it, never by compiling a modified copy.
- The licence text ships next to the binaries (`ghostscript/doc/COPYING`, copied to `licenses/`).
- Ghostscript is started only as a separate command-line process; Cindrix Converter does not link it.
  Corresponding source for the bundled version is available at the URL above (`ghostpdl-10.08.1.tar.gz`).

## Rust crates and npm packages

Tauri 2 (MIT/Apache-2.0), lopdf (MIT), sha2 and flate2 (MIT/Apache-2.0), serde, Svelte 5 (MIT) and Vite (MIT).
Run `cargo license` / `npm ls` for the full tree.

## Test-only tools (never bundled)

veraPDF (open source; exact licence not re-verified, see docs/VALIDATORS.md) is downloaded by the CI workflow only to validate PDF/A test outputs. It is not part of the application or the portable ZIP. pypdf (BSD-3-Clause) is used by CI only for an independent page-box comparison.

## Microsoft components

The Microsoft Edge WebView2 Evergreen runtime is required (preinstalled on current Windows 10/11) and is not bundled.
The application executable links the C runtime statically. The Microsoft Visual C++ runtime DLLs needed by Ghostscript (`vcruntime140.dll`, `vcruntime140_1.dll`, `msvcp140.dll`) are Microsoft redistributable files copied app-locally from the build machine into `ghostscript\\bin`; they remain Microsoft's property under the Visual C++ redistribution terms.

## Bundled ICC profiles (Phase 3)
The portable build contains the redistributable ICC profiles listed in `docs/ICC-PROFILES.md` and `resources/icc/MANIFEST.json` (name, SHA-256, source and licence per profile), with the licence texts in `licenses/`. They are copied unmodified. They are not printer approvals. FOGRA51 and FOGRA52 are not included because their redistribution terms were not established.
