# Independent validators (Package L investigation)

Status 2026-12-27. This is the record of what was investigated, what was verified and what was decided. It does not
claim that any conversion is standards-compliant.

## What exists

| Standard | Independent validator in this application | Evidence |
|---|---|---|
| Standard PDF | none needed (no standard is claimed) | the converter's own checks (`lopdf` inspector, Ghostscript renders) |
| PDF/X-1a, X-3, X-4 | **none**. veraPDF does not validate PDF/X. | Output is always reported *Unverified*; the report says why |
| PDF/A-1b, 2b, 3b | veraPDF 1.30.4 (command line, needs Java) when it is configured or found beside the application | Windows CI run: 9 of 9 conversions (3 fixtures x 3 flavours) were judged PASS by veraPDF, and 3 deliberately wrong files (a plain PDF, and a PDF/A-1b file with its identification damaged) were judged FAIL; the adapter verdict equals a direct veraPDF run on the same bytes |

A Ghostscript exit code, an XMP identifier or a PDF/X `GTS_PDFXVersion` entry is **not** evidence of compliance, and the
report keeps these five statements apart: conversion completed, measured checks passed, compliance unverified,
independently verified, required checks failed.

## Owner decision 2026-12-28: bundle veraPDF (conditional) — checks and result

The owner approved bundling conditional on the redistribution checks passing. The earlier "not bundled" decision of
2026-12-27 is kept below for the record; it was made because the licence and runtime had not been checked.

### Checks performed (diagnostic CI runs on 2026-12-28; output in the run logs)
* **Licence chosen.** veraPDF 1.30.4 states "Released under the GNU General Public License v3 and the Mozilla Public
  License v2 or later" (its own `--version` output and the licence header of `verapdf.bat`); the project documentation
  describes them as alternatives ("either"). This build uses the **MPL 2.0** option, unmodified. The MPL text is shipped
  as `licenses/validators/veraPDF-LICENSE-MPL-2.0.txt` (copied from the veraPDF-library repository, `LICENSE.MPL`).
* **Components shipped.** Only the command line: `cli-1.30.4.jar`, `config/`, `plugins/` (empty README) and `verapdf.bat`. The GUI jar,
  the uninstaller and the documentation pack are not shipped.
* **Third-party code inside the CLI jar** (it is a shaded jar). Inspected: Jackson (Apache-2.0), Rhino (MPL-2.0 with
  BSD-style notices for V8 float conversion and a number-to-string routine, MIT-style), Eclipse JAXB implementation (EDL, BSD-3-Clause; its notice lists Apache-2.0, MIT, BSD,
  EPL components that are build or test tooling), jcommander, XML resolver, StAX utilities, javax.activation, FastDoubleParser (MIT) and Schubfach.
  Every notice file contained in the jar is copied into `licenses/validators/veraPDF-jar-*`. No component licensed
  GPL-only was found. Where this inspection relied on notice text and not on a legal review, that is stated here.
* **Source availability (MPL 2.0 section 3.2).** The jar is unmodified. Source: https://github.com/veraPDF (repositories
  veraPDF-apps and veraPDF-library, release 1.30.4). That statement is repeated in `PROVENANCE.json` and
  `THIRD-PARTY-NOTICES.md`.
* **Java runtime.** Eclipse Temurin 21 JRE (OpenJDK, GPL-2.0 with the Classpath Exception), taken unmodified from the
  Adoptium release, checksum taken from the Adoptium API and verified after download. The release name, file, SHA-256 and
  download URL are recorded in `PROVENANCE.json`; the JRE's own `legal/` folder and `NOTICE` ship inside `validators/jre`. Source for the exact build: the
  `SOURCE_REPO`/`SOURCE` values in the JRE's `release` file (https://github.com/adoptium/jdk21u) and the Temurin build
  repository. Running a Java program through a separate JRE does not impose the GPL on the converter: veraPDF runs as a
  separate process and the converter only reads its text output.
* **Isolation.** The converter does not link veraPDF. It starts `verapdf.bat` as a child process only for PDF/A jobs and
  works without the `validators` folder (PDF/A is then reported Unverified).
* **Defect found.** `verapdf.bat` calls plain `java` and ignores `JAVA_HOME`; the adapter therefore puts
  `validators\jre\bin` first on the child's PATH (this fixes "bundled Java ignored").
* **Fail closed.** If the validator is missing, cannot start, prints no version or prints something other than PASS/FAIL,
  `out.independent` is *Cannot verify*, readiness is never Verified and the report says so (`validator_fails_closed_*`
  test; `version()` no longer invents a version when execution fails).

### Result
Bundled in the private portable build under `validators/` (see the final report for the commit, ZIP SHA-256 and native
evidence). Only the unverified claim "licences checked from notice files in the distribution and the project's statements"
applies: **the owner should treat the third-party notice review as a good-faith engineering review, not a legal opinion.**

### Layout and how it is built
`scripts/fetch-validator.ps1` (CI and developer machines) installs veraPDF with the unattended installer into a scratch
folder, copies the CLI files above, downloads the Temurin JRE, verifies its checksum, extracts the licence notices and writes
`validators/licenses/PROVENANCE.json`. `package-portable.ps1` places `validators/` and the notices in the ZIP and adds the
provenance to `BUILD-INFO.json`. `verify-package.ps1` fails the build if any of it is missing and runs `verapdf.bat --version` with no
system Java visible.

## Earlier decision (2026-12-27, superseded): not bundled
Reason at the time: unverified licence, unknown runtime obligations and no tested portable layout. All three have now been
checked as above. The text of the earlier analysis is retained in the git history.

## Using another veraPDF
The owner can still set a path to a different `verapdf.bat` in Settings; it then uses whichever Java is found. Settings
shows availability, version, origin (bundled / settings) and the Java in use. Nothing is downloaded or updated by the
application.

## Fixtures and tests

* `a05_verapdf_positive_and_negative` (needs `CINDRIX_VERAPDF`; in the Windows job it is run against the validator inside the EXTRACTED portable ZIP with no system Java on PATH): PDF/A-1b, 2b and 3b on three fixtures each,
  the plain-PDF negative and the damaged-identification negative.
* `validator::tests` (everywhere): discovery order (configured path, then bundled folder), bundled Java preference, and
  an unusable configured path being reported as unavailable with the reason.
