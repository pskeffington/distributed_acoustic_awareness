use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::ContractError;
use crate::validation::{require_identifier, require_in_range, require_schema_version, Validate};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvironmentalMeasurement {
    pub schema_version: String,
    pub site_id: String,
    pub measured_at_utc: DateTime<Utc>,
    pub temperature_c: f64,
    pub relative_humidity_pct: Option<f64>,
    pub pressure_hpa: Option<f64>,
}

impl Validate for EnvironmentalMeasurement {
    fn validate(&self) -> Result<(), ContractError> {
        require_schema_version(&self.schema_version)?;
        require_identifier("site_id", &self.site_id)?;
        require_in_range("temperature_c", self.temperature_c, -60.0, 60.0)?;
        if let Some(humidity) = self.relative_humidity_pct {
            require_in_range("relative_humidity_pct", humidity, 0.0, 100.0)?;
        }
        if let Some(pressure) = self.pressure_hpa {
            require_in_range("pressure_hpa", pressure, 300.0, 1_100.0)?;
        }
        Ok(())
    }
}
