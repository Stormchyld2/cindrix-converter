# Cindrix Converter

An offline Windows desktop utility for converting existing PDF documents for print production. It wraps an independently installed Ghostscript executable rather than developing its own PDF conversion engine.

**Status:** Requirements and feasibility documentation only. No application implementation, production release, or certification exists yet.

## Purpose

- Convert individual PDFs and batches to standard PDF, PDF/X and supported PDF/A variants.
- Manage color conversion, ICC output profiles, compression and print settings.
- Preserve document geometry and content where possible; report unavoidable changes.
- Inspect source and output files, report conversion and preflight findings, and distinguish conversion success from independently verified standards compliance.
- Support publishing workflows for covers and interiors, including DriveThruRPG / Lightning Source, IngramSpark, KDP, Lulu, Mixam and custom profiles.

## Boundaries

Standalone personal-use application. Windows desktop, local filesystem, no network services, accounts, SQL or SQLite. No connection to Cindrix Imprint, no manuscript editor, no layout or cover generation. The repository is initially public for project planning; owner will change its visibility when ready. No software distribution is planned. No Ghostscript binaries, third-party fonts or ICC profiles are included in this documentation baseline.

## Technology

Svelte 5, Tauri 2, TypeScript, Rust, CSS, Markdown documentation, JSON settings and a separately installed Ghostscript CLI. Additional inspection dependencies must be justified and approved before adoption.

## Project documents

- [Development instructions](AGENTS.md)
- [Functional requirements](docs/REQUIREMENTS.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Ghostscript feasibility and print research](docs/GHOSTSCRIPT-RESEARCH.md)
- [Acceptance and validation matrix](docs/ACCEPTANCE.md)
- [Development plan](docs/DEVELOPMENT-PLAN.md)

**Important:** A successful Ghostscript exit code or a PDF/X metadata tag is not proof of compliance. Initial feasibility testing found that PDF/X conversion can replace original trim boundaries. Geometry preservation and independently verifiable results are explicit acceptance gates.
