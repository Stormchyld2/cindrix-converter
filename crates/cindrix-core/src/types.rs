use serde::{Deserialize, Serialize};

pub type BoxRect = [f64; 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckStatus {
    Pass,
    Fail,
    Warning,
    NotApplicable,
    CannotVerify,
}

/// One preflight/validation result. Statuses follow requirements R06:
/// no guessed passes; unverifiable conditions are `CannotVerify`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    pub id: String,
    pub title: String,
    pub status: CheckStatus,
    pub reason: String,
    pub measured: Option<String>,
    pub expected: Option<String>,
    pub tool: String,
    /// Page/object evidence, e.g. "p3: TrimBox [..] != [..]".
    pub evidence: Vec<String>,
    /// Whether the active requirements make this check mandatory.
    pub required: bool,
    /// True when the verdict depends on the selected configuration (standard, colour mode, correction settings) rather than
    /// being a property of the source file alone: such a finding describes the file measured against those settings.
    #[serde(default)]
    pub against_config: bool,
}

impl CheckResult {
    pub fn new(id: &str, title: &str, status: CheckStatus, reason: impl Into<String>) -> Self {
        CheckResult {
            id: id.into(),
            title: title.into(),
            status,
            reason: reason.into(),
            measured: None,
            expected: None,
            tool: format!("cindrix-core {}", env!("CARGO_PKG_VERSION")),
            evidence: vec![],
            required: true,
            against_config: false,
        }
    }
    pub fn measured(mut self, m: impl Into<String>) -> Self {
        self.measured = Some(m.into());
        self
    }
    pub fn expected(mut self, m: impl Into<String>) -> Self {
        self.expected = Some(m.into());
        self
    }
    pub fn evidence(mut self, e: Vec<String>) -> Self {
        self.evidence = e;
        self
    }
    pub fn optional(mut self) -> Self {
        self.required = false;
        self
    }
    pub fn tool(mut self, t: impl Into<String>) -> Self {
        self.tool = t.into();
        self
    }
}

/// Errors are user-readable strings; structured detail lives in reports.
pub type Result<T> = std::result::Result<T, String>;
