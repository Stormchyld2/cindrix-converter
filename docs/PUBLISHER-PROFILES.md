# Publisher profile audit record (Remediation 02, CV-AT-028)

Profile values live in `crates/cindrix-core/src/presets.rs`; every profile carries its sources (title, URL, date, coverage).
Rules: no shared requirements are assumed between publishers, no value is invented, an unstated limit stays unset (application
default, advisory), the catalogue is not expanded. "Required" below means the publisher's page states it as a requirement.

| Publisher / product | Standards | Colour | Effective resolution | Ink | Bleed | Source and check date |
|---|---|---|---|---|---|---|
| DriveThruRPG / Lightning Source, interior and cover | PDF/X-1a:2001 or PDF/X-3:2002 (required) | CMYK colour, grayscale B&W (required); ICC CGATS21_CRPC1 recommended | 300 colour/gray; 600 line art; no maximum | TAC "should not exceed 240%" | 0.125 in on the three outside edges, none at the binding | help.drivethrupartners.com "Quick Specifications for Print Books"; re-read 2026-12-31 (page copy dated 2026-12-30): matches the profile |
| Amazon KDP interior | PDF; no PDF/X requirement | not constrained here | minimum 300 (page states it as a requirement); 600 maximum is a recommendation | none stated | 0.125 in past trim | kdp.amazon.com G201857950; re-read 2026-12-31 (page copy dated 2026-10-27, older than the 2026-12-29 audit): matches the profile |
| IngramSpark, Lulu, Mixam | as in the profiles | as in the profiles | as in the profiles (Lulu max 600 required; Mixam 400 guidance) | as in the profiles | as in the profiles | audited 2026-12-29 (Package 01); NOT re-read in Remediation 02, so unchanged and not re-verified |

Resolution semantics: all profile minimums are currently **advisory** (`min_ppi_enforced = false`). KDP states 300 as a requirement
and would be the first candidate for "required"; making a minimum required fails every output containing a low-resolution
image (the converter never upsamples), so this is an owner decision (see REMEDIATION-02.md, decisions).
Items that cannot be automated stay in the profile's manual list and are never reported as met.
