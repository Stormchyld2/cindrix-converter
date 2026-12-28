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

veraPDF 1.30.4 is the independent PDF/A validator shipped in `validators/verapdf` of the private portable build (PDF/A only, never PDF/X); see the bundled-validator section below. The CI also installs it separately for tests. pypdf (BSD-3-Clause) is used by CI only for an independent page-box comparison.

## Microsoft components

The Microsoft Edge WebView2 Evergreen runtime is required (preinstalled on current Windows 10/11) and is not bundled.
The application executable links the C runtime statically. The Microsoft Visual C++ runtime DLLs needed by Ghostscript (`vcruntime140.dll`, `vcruntime140_1.dll`, `msvcp140.dll`) are Microsoft redistributable files copied app-locally from the build machine into `ghostscript\\bin`; they remain Microsoft's property under the Visual C++ redistribution terms.

## Bundled ICC profiles (Phase 3)
The portable build contains the redistributable ICC profiles listed in `docs/ICC-PROFILES.md` and `resources/icc/MANIFEST.json` (name, SHA-256, source and licence per profile), with the licence texts in `licenses/`. They are copied unmodified. They are not printer approvals. FOGRA51 and FOGRA52 are not included because their redistribution terms were not established.

## Bundled PDF/A validator (owner-approved 2026-12-28)
- **veraPDF 1.30.4** (veraPDF Consortium), command line only, unmodified, used under the **Mozilla Public License 2.0** (veraPDF is offered under GPLv3+ or MPLv2+; the MPL option is used). Licence text: `licenses/validators/veraPDF-LICENSE-MPL-2.0.txt`. Source code: https://github.com/veraPDF (veraPDF-apps and veraPDF-library, release 1.30.4). The shaded jar contains third-party components (Jackson, Rhino, Eclipse JAXB, jcommander, XML resolver, StAX utilities, javax.activation and others); their notices are in `licenses/validators/veraPDF-jar-*`.
- **Eclipse Temurin 21 JRE** (Eclipse Adoptium), unmodified, GPL-2.0 with the Classpath Exception; licence and notices inside `validators/jre/legal` and `validators/jre/NOTICE`. Source for the exact build: the repositories named in `validators/jre/release` (https://github.com/adoptium/jdk21u and https://github.com/adoptium/temurin-build); on request the owner can obtain a copy of the corresponding source from those repositories. Exact release, file and SHA-256: `licenses/validators/PROVENANCE.json`.
- Cindrix Converter runs these only as a separate child process and does not link them.
