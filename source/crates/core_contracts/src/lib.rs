#![forbid(unsafe_code)]

mod acoustic;
mod environment;
mod error;
mod governance;
mod site;
mod timing;
mod validation;

pub use acoustic::{
    AcousticEvent, AudioEncoding, AudioFrame, ClassificationResult, EventQuality,
    LocalizationResult, LocalizationStatus, SensorObservation, VerificationStatus,
};
pub use environment::EnvironmentalMeasurement;
pub use error::ContractError;
pub use governance::{AlertRecord, AlertSeverity, VerificationRecord};
pub use site::{
    AudioConfig, CalibrationRecord, PositionEnu, ReferenceFrame, SensorDefinition, SensorStatus,
    SiteDefinition, TimingMetadata,
};
pub use timing::{ClockSource, ClockState};
pub use validation::{parse_validated, Validate, SCHEMA_VERSION_V1};
