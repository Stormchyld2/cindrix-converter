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

## Is veraPDF bundled in the portable build? No, by decision.

Investigated: licence, runtime, portability, size and testability.

* **Runtime.** veraPDF's command line is a Java program (the project's published documentation describes a Java-based
  installer and command-line distribution). A portable package would have to carry its own Java runtime (a trimmed
  OpenJDK build would add tens of megabytes) because the application must not depend on what is installed on the
  owner's machine.
* **Licence.** veraPDF is published as open source, but the exact licence terms were NOT verified in this phase: an
  earlier note recorded Apache-2.0 / MPL-2.0 and the project's public description is a GPLv3+ / MPLv2+ dual licence.
  The licence text inside the exact installer must be read before any redistribution. An OpenJDK
  runtime brings its own licence conditions (GPL-2.0 with the Classpath Exception). Shipping both would need a reviewed
  third-party notice and source-availability statement. That review has not been done, and it is the owner's decision
  because it adds obligations to every build.
* **Portability.** The documented distribution is an installer (an izpack jar). The documentation read does not
  describe a supported "copy the folder and run" layout, so the portable layout would be this project's own assembly of
  an unsupported configuration.
* **Testability.** The Windows CI job installs veraPDF into a throw-away folder using the unattended installer and
  runs the adapter against real verdicts. A bundled layout could be tested there too, but only after the two points
  above are decided.

Result: veraPDF stays out of the portable ZIP. Nothing is downloaded at run time.

## How the owner can add it (supported by the application today)

1. Install veraPDF yourself, or copy an installed veraPDF folder to `validators/verapdf/` beside
   `CindrixConverter.exe` (the file `verapdf.bat` must be directly inside it). A Java runtime placed in
   `validators/jre/` (with `bin/java.exe`) is used in preference to any system Java.
2. Or enter the path to `verapdf.bat` in Settings → Processing and validation.
3. Settings shows whether the validator is available, its version, where it was found and which Java it uses. The
   application never installs, downloads or updates it.

When it is available, PDF/A conversions are validated automatically and the report's section 8 shows the verdict.

## Fixtures and tests

* `a05_verapdf_positive_and_negative` (CI only, needs `CINDRIX_VERAPDF`): PDF/A-1b, 2b and 3b on three fixtures each,
  the plain-PDF negative and the damaged-identification negative.
* `validator::tests` (everywhere): discovery order (configured path, then bundled folder), bundled Java preference, and
  an unusable configured path being reported as unavailable with the reason.
