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
