use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::ContractError;
use crate::validation::{
    require_identifier, require_in_range, require_schema_version, require_that, Validate,
};

const MAX_ABSOLUTE_DRIFT_PPB: f64 = 1_000_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockSource {
    Gnss,
    Ptp,
    Ntp,
    LocalOscillator,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClockState {
    pub schema_version: String,
    pub sensor_id: String,
    pub measured_at_utc: DateTime<Utc>,
    pub source: ClockSource,
    pub offset_ns: i64,
    pub drift_ppb: f64,
    pub uncertainty_ns: u64,
    pub locked: bool,
}

impl Validate for ClockState {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(&self.schema_version)?;
        require_identifier("sensor_id", &self.sensor_id)?;
        require_in_range(
            "drift_ppb",
            self.drift_ppb,
            -MAX_ABSOLUTE_DRIFT_PPB,
            MAX_ABSOLUTE_DRIFT_PPB,
        )?;
        require_that(
            self.uncertainty_ns > 0,
            "uncertainty_ns",
            "must be positive",
        )
    }
}
