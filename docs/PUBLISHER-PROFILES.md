# Publisher profile audit record (Remediation 02, CV-AT-028)

Profile values live in `crates/cindrix-core/src/presets.rs`; every profile carries its sources (title, URL, date, coverage).
Rules: no shared requirements are assumed between publishers, no value is invented, an unstated limit stays unset (application
default, advisory), the catalogue is not expanded. "Required" below means the publisher's page states it as a requirement.

| Publisher / product | Standards | Colour | Effective resolution | Ink | Bleed | Source and check date |
|---|---|---|---|---|---|---|
| DriveThruRPG / Lightning Source, interior and cover | PDF/X-1a:2001 or PDF/X-3:2002 (required) | CMYK colour, grayscale B&W (required); ICC CGATS21_CRPC1 recommended | 300 colour/gray; 600 line art; no maximum | TAC "should not exceed 240%" | 0.125 in on the three outside edges, none at the binding | help.drivethrupartners.com "Quick Specifications for Print Books"; re-read 2026-12-31 (page copy dated 2026-12-30): matches the profile |
| Amazon KDP interior | PDF; no PDF/X requirement | not constrained here | minimum 300 (specification wording, "should"; advisory); 600 maximum is a recommendation | none stated | 0.125 in past trim | kdp.amazon.com G201857950; re-read 2026-12-31 (page copy dated 2026-10-27, older than the 2026-12-29 audit): matches the profile |
| IngramSpark, Lulu, Mixam | as in the profiles | as in the profiles | as in the profiles (Lulu max 600 required; Mixam 400 guidance) | as in the profiles | as in the profiles | audited 2026-12-29 (Package 01); NOT re-read in Remediation 02, so unchanged and not re-verified |

Resolution semantics (owner decision 3, 2026-12-31): a minimum is **required** only where the official page explicitly establishes it.
Lulu (interior and cover): "300 PPI resolution minimum, not exceeding 600 PPI" in the file specifications: required, as is its maximum.
KDP: "should be at least 300 DPI" / "Minimum resolution of 300 DPI" but never "must": advisory. DriveThruRPG, Mixam, IngramSpark:
advisory (no explicit mandatory wording read). A required minimum fails every output containing a lower-resolution image because the
converter never upsamples. The owner can change any profile's setting per job.
Items that cannot be automated stay in the profile's manual list and are never reported as met.

## Reconciliation of IngramSpark and Mixam (owner follow-up directive 2026-12-31)

Method: official pages fetched 2026-12-31 (the fetch tool returns stored copies; the Ingram copy was retrieved 2026-12-31 06:16 UTC).
Classification rule: "required" only where the text says must / required / will be rejected; "should", "recommend", "ideally" and bare
specification lists without such wording are advisory. Previously approved classifications for Lulu, KDP and DriveThruRPG were kept.

**IngramSpark File Creation Guide, revision stamp "8.24.26"** (https://www.ingramspark.com/hubfs/downloads/file-creation-guide.pdf)

| Property | Official wording (page) | Class | Profile |
|---|---|---|---|
| PDF standard | "Files must be PDF/X-1a:2001 or PDF/X-3:2002 compliant." (p. 11, 19) | required | allowed X-1a, X-3: matches; PDF/X-4 not mentioned by the guide |
| Colour (text) | "All images in a text file must be CMYK." (p. 11); cover: "All images in a cover file must be CMYK." (p. 19) | required | colour profiles CMYK only: matches |
| Colour (B&W) | "all images should be converted to grayscale before submitting." (p. 12) | recommendation | **discrepancy found and fixed**: the B&W profile forbade CMYK; it now defaults to grayscale and still allows CMYK |
| Resolution | 600 ppi 1-bit, 300 ppi grayscale, 300 ppi colour (p. 9, 11, 18) as specifications; "Images that are less than 72 ppi will be rejected" (p. 11); "less than 200 ppi may be rejected" (p. 19) | 300/600 listed without must (advisory); 72 ppi floor is a rejection rule | min 300/300/600 advisory: matches. **Missing requirement, not implemented:** the 72 ppi rejection floor has no separate required field (the profile note states it). Making the 300 minimum required would over-state the source |
| Total ink | "CMYK total value should not exceed 240%"; "densities higher than 240% may be rejected" (p. 11, 19) | should / may | 240 % check, advisory classification: matches |
| Fonts | "ALL FONTS must be embedded"; "unembedded fonts will be rejected" (p. 4) | required | embed fonts on: matches |
| Bleed | 0.125 in all four sides (cover), 0.125 in where bleed is used, none on the gutter (p. 9, 19) | required | 0.125 in, binding 0: matches |
| Spot colours / ICC | "convert all spot colors to CMYK"; "do not include Spot colors or ICC profiles in your file" (p. 9, 11) | directive | spot colours forbidden: matches; the ICC remark is not enforced (an X-1a output intent is needed by the standard) |
| Crop marks | "do not include crop / printer / registration marks" (p. 9, 11) | directive | interior only: unchanged (cover wording is ambiguous: "artwork should not extend past the crop marks") |
| Trim | 1/16 in variance tolerated (p. 4) | stated tolerance | not modelled |
| Transparency, encryption | no rule / not addressed | n/a | none enforced |

**Mixam** (https://www.mixam.com/support/filesetup; no date appears on the page)

| Property | Official wording | Class | Profile |
|---|---|---|---|
| PDF version | not specified; "we recommend exporting your files as PDFs" | recommendation | no standard required: matches |
| Colour | "Export files as print-ready PDFs in CMYK"; GRACoL2006_Coated1v2 "preferred" | directive without must; preferred | CMYK-only colour mode and ICC hint kept (previously approved; the wording is imperative but not a "must", flagged) |
| Resolution | not on this page; 300 dpi / 400 ppi guidance came from the checklist page read 2026-12-27 | unverified today | 300 min and 400 max advisory kept; checklist page could not be fetched on 2026-12-31 (site error) |
| Bleed | "For most products, add 0.125" bleed"; artwork "must extend across the full bleed area" | directive / must | 0.125 in: matches; product-specific bleed stays manual |
| Trim | "Your trim box must match your intended page dimensions"; "Do not include bleed inside the trim box" | must | covered by the geometry checks |
| Fonts | "it's best to convert text to outlines" | recommendation | embedding not required: matches |
| Transparency, spot colours, ink | not specified | n/a | none enforced |

Publication dates: Ingram revision stamp 8.24.26; no date on the fetched Mixam page. No contradiction was found for Mixam beyond the unverified checklist figures.
