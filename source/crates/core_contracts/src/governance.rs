use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::ContractError;
use crate::validation::{
    require_identifier, require_schema_version, require_text, require_that, Validate,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlertSeverity {
    Info,
    Advisory,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlertRecord {
    pub schema_version: String,
    pub alert_id: String,
    pub site_id: String,
    pub event_id: String,
    pub created_at_utc: DateTime<Utc>,
    pub severity: AlertSeverity,
    pub summary: String,
    pub acknowledged: bool,
}

impl Validate for AlertRecord {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(&self.schema_version)?;
        require_identifier("alert_id", &self.alert_id)?;
        require_identifier("site_id", &self.site_id)?;
        require_identifier("event_id", &self.event_id)?;
        require_text("summary", &self.summary, 280)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerificationRecord {
    pub schema_version: String,
    pub verification_id: String,
    pub milestone: String,
    pub executed_at_utc: DateTime<Utc>,
    pub passed: bool,
    pub artifact_sha256: String,
    pub notes: String,
}

impl Validate for VerificationRecord {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(&self.schema_version)?;
        require_identifier("verification_id", &self.verification_id)?;
        require_identifier("milestone", &self.milestone)?;
        require_that(
            is_lowercase_sha256(&self.artifact_sha256),
            "artifact_sha256",
            "must be 64 lowercase hexadecimal characters",
        )?;
        require_that(
            self.notes.chars().count() <= 4_000,
            "notes",
            "must not exceed 4000 characters",
        )
    }
}

fn is_lowercase_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
