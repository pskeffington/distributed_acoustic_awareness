use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::error::ContractError;
use crate::site::PositionEnu;
use crate::validation::{
    require_finite, require_identifier, require_in_range, require_reference,
    require_schema_version, require_text, require_that, Validate,
};

const BUFFER_REFERENCE_PREFIX: &str = "buffer://";
const MAX_EVENT_DURATION_MS: f64 = 60_000.0;
const PEAK_FLOOR_DBFS: f64 = -200.0;
const MAX_LOCALIZATION_RESIDUAL_M: f64 = 10_000.0;
const COVARIANCE_RELATIVE_TOLERANCE: f64 = 1e-9;
const MIN_SENSORS_FOR_UNCONSTRAINED_3D_TDOA: usize = 4;
const MAX_SENSORS_PER_EVENT: usize = 64;
const PROHIBITED_CLASSIFICATION_LABELS: [&str; 5] =
    ["speech", "speaker", "voice", "conversation", "transcript"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioEncoding {
    #[serde(rename = "pcm_s16le")]
    Sixteen,
    #[serde(rename = "pcm_s24le")]
    TwentyFour,
    #[serde(rename = "pcm_s32le")]
    ThirtyTwo,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioFrame {
    pub schema_version: String,
    pub sensor_id: String,
    pub sequence_number: u64,
    pub capture_timestamp_utc: DateTime<Utc>,
    pub sample_rate_hz: u32,
    pub sample_count: u32,
    pub channels: u8,
    pub encoding: AudioEncoding,
    pub payload_ref: String,
}

impl Validate for AudioFrame {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(&self.schema_version)?;
        require_identifier("sensor_id", &self.sensor_id)?;
        require_that(
            (8_000..=192_000).contains(&self.sample_rate_hz),
            "sample_rate_hz",
            "must lie within [8000, 192000] Hz",
        )?;
        require_that(
            (1..=self.sample_rate_hz).contains(&self.sample_count),
            "sample_count",
            "must lie within [1, sample_rate_hz]; frames are limited to one second",
        )?;
        require_that(
            (1..=8).contains(&self.channels),
            "channels",
            "must lie within [1, 8]",
        )?;
        require_reference(
            "payload_ref",
            &self.payload_ref,
            BUFFER_REFERENCE_PREFIX,
            "must be buffer://<identifier>; persistent raw-audio references are not permitted",
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SensorObservation {
    pub schema_version: String,
    pub observation_id: String,
    pub sensor_id: String,
    pub site_id: String,
    pub onset_utc: DateTime<Utc>,
    pub duration_ms: f64,
    pub snr_db: f64,
    pub peak_dbfs: f64,
}

impl Validate for SensorObservation {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(&self.schema_version)?;
        require_identifier("observation_id", &self.observation_id)?;
        require_identifier("sensor_id", &self.sensor_id)?;
        require_identifier("site_id", &self.site_id)?;
        require_finite("duration_ms", self.duration_ms)?;
        require_that(
            self.duration_ms > 0.0 && self.duration_ms <= MAX_EVENT_DURATION_MS,
            "duration_ms",
            "must lie within (0, 60000] ms",
        )?;
        require_finite("snr_db", self.snr_db)?;
        require_in_range("peak_dbfs", self.peak_dbfs, PEAK_FLOOR_DBFS, 0.0)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassificationResult {
    pub schema_version: String,
    pub label: String,
    pub confidence: Option<f64>,
    pub model_version: Option<String>,
}

impl Validate for ClassificationResult {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(&self.schema_version)?;
        require_identifier("label", &self.label)?;
        let lowered = self.label.to_ascii_lowercase();
        require_that(
            !PROHIBITED_CLASSIFICATION_LABELS.contains(&lowered.as_str()),
            "label",
            "speech, speaker and transcript labels are prohibited",
        )?;
        if let Some(confidence) = self.confidence {
            require_in_range("confidence", confidence, 0.0, 1.0)?;
        }
        if let Some(version) = &self.model_version {
            require_text("model_version", version, 64)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LocalizationStatus {
    Estimated,
    Unresolved,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalizationResult {
    pub schema_version: String,
    pub status: LocalizationStatus,
    pub position: Option<PositionEnu>,
    pub covariance_m2: Option<[f64; 6]>,
    pub residual_m: Option<f64>,
    pub unresolved_reason: Option<String>,
}

impl Validate for LocalizationResult {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(&self.schema_version)?;
        match self.status {
            LocalizationStatus::Estimated => {
                let position = self.position.as_ref().ok_or(ContractError::InvalidValue {
                    field: "position",
                    reason: "required when status is estimated",
                })?;
                position.validate()?;
                let covariance = self.covariance_m2.ok_or(ContractError::InvalidValue {
                    field: "covariance_m2",
                    reason: "required when status is estimated",
                })?;
                validate_covariance(covariance)?;
                let residual = self.residual_m.ok_or(ContractError::InvalidValue {
                    field: "residual_m",
                    reason: "required when status is estimated",
                })?;
                require_in_range("residual_m", residual, 0.0, MAX_LOCALIZATION_RESIDUAL_M)?;
                require_that(
                    self.unresolved_reason.is_none(),
                    "unresolved_reason",
                    "must be absent when status is estimated",
                )
            }
            LocalizationStatus::Unresolved => {
                require_that(
                    self.position.is_none()
                        && self.covariance_m2.is_none()
                        && self.residual_m.is_none(),
                    "status",
                    "unresolved results must not carry position, covariance or residual",
                )?;
                let reason =
                    self.unresolved_reason
                        .as_deref()
                        .ok_or(ContractError::InvalidValue {
                            field: "unresolved_reason",
                            reason: "required when status is unresolved",
                        })?;
                require_text("unresolved_reason", reason, 200)
            }
        }
    }
}

fn validate_covariance(covariance: [f64; 6]) -> Result<(), ContractError> {
    for value in covariance {
        require_finite("covariance_m2", value)?;
    }
    let [xx, xy, xz, yy, yz, zz] = covariance;
    require_that(
        xx > 0.0 && yy > 0.0 && zz > 0.0,
        "covariance_m2",
        "diagonal variances must be strictly positive",
    )?;
    let scale = xx.max(yy).max(zz);
    let minor_tolerance = COVARIANCE_RELATIVE_TOLERANCE * scale * scale;
    let determinant_tolerance = minor_tolerance * scale;
    let minor_xy = xx * yy - xy * xy;
    let minor_xz = xx * zz - xz * xz;
    let minor_yz = yy * zz - yz * yz;
    let determinant = xx * minor_yz - xy * (xy * zz - yz * xz) + xz * (xy * yz - yy * xz);
    require_that(
        minor_xy >= -minor_tolerance
            && minor_xz >= -minor_tolerance
            && minor_yz >= -minor_tolerance,
        "covariance_m2",
        "two-by-two principal minors must be non-negative",
    )?;
    require_that(
        determinant >= -determinant_tolerance,
        "covariance_m2",
        "covariance must be positive semidefinite",
    )
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventQuality {
    pub signal_to_noise_db: Option<f64>,
    pub timing_uncertainty_ns: Option<u64>,
}

impl Validate for EventQuality {
    fn validate(&self) -> Result<(), ContractError> {
        if let Some(snr) = self.signal_to_noise_db {
            require_finite("signal_to_noise_db", snr)?;
        }
        if let Some(uncertainty) = self.timing_uncertainty_ns {
            require_that(
                uncertainty > 0,
                "timing_uncertainty_ns",
                "must be positive when present",
            )?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Unverified,
    Verified,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcousticEvent {
    pub schema_version: String,
    pub event_id: String,
    pub site_id: String,
    pub timestamp_utc: Option<DateTime<Utc>>,
    pub sensor_ids: Vec<String>,
    pub classification: Option<ClassificationResult>,
    pub location: LocalizationResult,
    pub quality: EventQuality,
    pub verification_status: VerificationStatus,
}

impl Validate for AcousticEvent {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(&self.schema_version)?;
        require_identifier("event_id", &self.event_id)?;
        require_identifier("site_id", &self.site_id)?;
        require_that(
            (1..=MAX_SENSORS_PER_EVENT).contains(&self.sensor_ids.len()),
            "sensor_ids",
            "must contain between 1 and 64 sensors",
        )?;
        for sensor_id in &self.sensor_ids {
            require_identifier("sensor_ids", sensor_id)?;
        }
        let distinct_sensors = self.sensor_ids.iter().collect::<BTreeSet<_>>().len();
        require_that(
            distinct_sensors == self.sensor_ids.len(),
            "sensor_ids",
            "sensor identifiers must be unique",
        )?;
        if self.location.status == LocalizationStatus::Estimated {
            require_that(
                self.sensor_ids.len() >= MIN_SENSORS_FOR_UNCONSTRAINED_3D_TDOA,
                "sensor_ids",
                "an estimated three-dimensional position requires at least four sensors",
            )?;
        }
        if let Some(classification) = &self.classification {
            classification.validate()?;
        }
        self.location.validate()?;
        self.quality.validate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validation::SCHEMA_VERSION_V1;

    #[test]
    fn covariance_accepts_positive_semidefinite_matrices() {
        assert!(validate_covariance([4.0, 0.5, 0.0, 9.0, 0.0, 1.0]).is_ok());
    }

    #[test]
    fn covariance_rejects_indefinite_degenerate_and_nonfinite_matrices() {
        assert!(validate_covariance([1.0, 2.0, 0.0, 1.0, 0.0, 1.0]).is_err());
        assert!(validate_covariance([0.09, 0.0, 0.0, 0.04, 0.0, 0.0]).is_err());
        assert!(validate_covariance([f64::NAN, 0.0, 0.0, 1.0, 0.0, 1.0]).is_err());
    }

    #[test]
    fn prohibited_labels_are_rejected_case_insensitively() {
        let mut result = ClassificationResult {
            schema_version: SCHEMA_VERSION_V1.to_string(),
            label: "Speech".to_string(),
            confidence: None,
            model_version: None,
        };
        assert!(result.validate().is_err());
        result.label = "glass_break".to_string();
        assert!(result.validate().is_ok());
    }
}
