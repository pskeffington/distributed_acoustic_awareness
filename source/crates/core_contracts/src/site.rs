use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::ContractError;
use crate::timing::ClockSource;
use crate::validation::{
    require_finite, require_identifier, require_in_range, require_reference,
    require_schema_version, require_text, require_that, Validate,
};

const MAX_SITE_LOCAL_OFFSET_M: f64 = 100_000.0;
const SECRET_REFERENCE_PREFIX: &str = "secret://";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ReferenceFrame {
    Enu,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PositionEnu {
    pub reference_frame: ReferenceFrame,
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl Validate for PositionEnu {
    fn validate(&self) -> Result<(), ContractError> {
        for (field, value) in [
            ("position.x_m", self.x_m),
            ("position.y_m", self.y_m),
            ("position.z_m", self.z_m),
        ] {
            require_in_range(
                field,
                value,
                -MAX_SITE_LOCAL_OFFSET_M,
                MAX_SITE_LOCAL_OFFSET_M,
            )?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioConfig {
    pub sample_rate_hz: u32,
    pub channels: u8,
    pub bit_depth: u8,
}

impl Validate for AudioConfig {
    fn validate(&self) -> Result<(), ContractError> {
        require_that(
            (8_000..=192_000).contains(&self.sample_rate_hz),
            "audio.sample_rate_hz",
            "must lie within [8000, 192000] Hz",
        )?;
        require_that(
            (1..=8).contains(&self.channels),
            "audio.channels",
            "must lie within [1, 8]",
        )?;
        require_that(
            matches!(self.bit_depth, 16 | 24 | 32),
            "audio.bit_depth",
            "must be 16, 24 or 32 bits",
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimingMetadata {
    pub reference: ClockSource,
    pub offset_ns: Option<i64>,
    pub uncertainty_ns: Option<u64>,
    pub calibrated: bool,
}

impl Validate for TimingMetadata {
    fn validate(&self) -> Result<(), ContractError> {
        require_that(
            self.uncertainty_ns != Some(0),
            "timing.uncertainty_ns",
            "must be positive when present",
        )?;
        require_that(
            !self.calibrated || (self.offset_ns.is_some() && self.uncertainty_ns.is_some()),
            "timing",
            "calibrated timing requires offset_ns and uncertainty_ns",
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SensorStatus {
    Unverified,
    Calibrating,
    Active,
    Degraded,
    Retired,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SensorDefinition {
    pub schema_version: String,
    pub sensor_id: String,
    pub site_id: String,
    pub sensor_type: String,
    pub vendor: String,
    pub position: Option<PositionEnu>,
    pub audio: AudioConfig,
    pub timing: TimingMetadata,
    pub stream_reference: String,
    pub status: SensorStatus,
}

impl Validate for SensorDefinition {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(&self.schema_version)?;
        require_identifier("sensor_id", &self.sensor_id)?;
        require_identifier("site_id", &self.site_id)?;
        require_identifier("sensor_type", &self.sensor_type)?;
        require_identifier("vendor", &self.vendor)?;
        if let Some(position) = &self.position {
            position.validate()?;
        }
        self.audio.validate()?;
        self.timing.validate()?;
        require_reference(
            "stream_reference",
            &self.stream_reference,
            SECRET_REFERENCE_PREFIX,
            "must be secret://<identifier>; raw URLs and inline credentials are not permitted",
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteDefinition {
    pub schema_version: String,
    pub site_id: String,
    pub name: String,
    pub origin_lat_deg: f64,
    pub origin_lon_deg: f64,
    pub origin_alt_m: f64,
    pub site_plan_ref: Option<String>,
}

impl Validate for SiteDefinition {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(&self.schema_version)?;
        require_identifier("site_id", &self.site_id)?;
        require_text("name", &self.name, 128)?;
        require_in_range("origin_lat_deg", self.origin_lat_deg, -90.0, 90.0)?;
        require_in_range("origin_lon_deg", self.origin_lon_deg, -180.0, 180.0)?;
        require_finite("origin_alt_m", self.origin_alt_m)?;
        if let Some(reference) = &self.site_plan_ref {
            require_text("site_plan_ref", reference, 256)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CalibrationRecord {
    pub schema_version: String,
    pub calibration_id: String,
    pub site_id: String,
    pub sensor_id: String,
    pub performed_at_utc: DateTime<Utc>,
    pub method: String,
    pub residual_timing_ns: i64,
    pub residual_position_m: f64,
    pub verified: bool,
}

impl Validate for CalibrationRecord {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(&self.schema_version)?;
        require_identifier("calibration_id", &self.calibration_id)?;
        require_identifier("site_id", &self.site_id)?;
        require_identifier("sensor_id", &self.sensor_id)?;
        require_identifier("method", &self.method)?;
        require_in_range(
            "residual_position_m",
            self.residual_position_m,
            0.0,
            MAX_SITE_LOCAL_OFFSET_M,
        )
    }
}
