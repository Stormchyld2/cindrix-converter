//! Cindrix Converter core: Ghostscript orchestration, independent PDF
//! inspection, preflight checks, JSON storage. No UI, no network.

pub mod analysis;
pub mod checks;
pub mod convert;
pub mod fixtures;
pub mod geometry;
pub mod gs;
pub mod icc;
pub mod iccbundle;
pub mod maintenance;
pub mod naming;
pub mod remedies;
pub mod inspect;
pub mod options;
pub mod presets;
pub mod quality;
pub mod raster;
pub mod recipes;
pub mod report;
pub mod reportdoc;
pub mod storage;
pub mod types;
pub mod validator;
