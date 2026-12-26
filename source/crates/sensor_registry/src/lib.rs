#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use core_contracts::{ContractError, SensorDefinition, SiteDefinition, Validate};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum RegistryError {
    #[error("contract validation failed: {0}")]
    Contract(#[from] ContractError),
    #[error("sensor '{sensor_id}' is already registered")]
    DuplicateSensor { sensor_id: String },
    #[error("sensor '{sensor_id}' is not registered")]
    UnknownSensor { sensor_id: String },
    #[error("sensor site '{found}' does not match registry site '{expected}'")]
    SiteMismatch { expected: String, found: String },
}

#[derive(Debug)]
pub struct SensorRegistry {
    site: SiteDefinition,
    sensors: BTreeMap<String, SensorDefinition>,
}

impl SensorRegistry {
    pub fn new(site: SiteDefinition) -> Result<Self, RegistryError> {
        site.validate()?;
        Ok(Self {
            site,
            sensors: BTreeMap::new(),
        })
    }

    pub fn site(&self) -> &SiteDefinition {
        &self.site
    }

    pub fn register(&mut self, sensor: SensorDefinition) -> Result<(), RegistryError> {
        sensor.validate()?;
        if sensor.site_id != self.site.site_id {
            return Err(RegistryError::SiteMismatch {
                expected: self.site.site_id.clone(),
                found: sensor.site_id,
            });
        }
        if self.sensors.contains_key(&sensor.sensor_id) {
            return Err(RegistryError::DuplicateSensor {
                sensor_id: sensor.sensor_id,
            });
        }
        self.sensors.insert(sensor.sensor_id.clone(), sensor);
        Ok(())
    }

    pub fn get(&self, sensor_id: &str) -> Result<&SensorDefinition, RegistryError> {
        self.sensors
            .get(sensor_id)
            .ok_or_else(|| RegistryError::UnknownSensor {
                sensor_id: sensor_id.to_string(),
            })
    }

    pub fn sensors(&self) -> impl Iterator<Item = &SensorDefinition> {
        self.sensors.values()
    }

    pub fn len(&self) -> usize {
        self.sensors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sensors.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_contracts::ClockSource;

    const SITE_DOCUMENT: &str = include_str!("../../../tests/synthetic/base/site.v1.json");
    const SENSOR_DOCUMENT: &str = include_str!("../../../tests/synthetic/base/sensor.v1.json");

    fn site() -> SiteDefinition {
        serde_json::from_str(SITE_DOCUMENT).unwrap()
    }

    fn sensor(sensor_id: &str) -> SensorDefinition {
        let mut definition: SensorDefinition = serde_json::from_str(SENSOR_DOCUMENT).unwrap();
        definition.sensor_id = sensor_id.to_string();
        definition
    }

    fn empty_registry() -> SensorRegistry {
        SensorRegistry::new(site()).unwrap()
    }

    #[test]
    fn enumerates_sensors_in_identifier_order() {
        let mut registry = empty_registry();
        registry.register(sensor("MIC-003")).unwrap();
        registry.register(sensor("MIC-001")).unwrap();
        registry.register(sensor("MIC-002")).unwrap();
        let identifiers: Vec<&str> = registry
            .sensors()
            .map(|item| item.sensor_id.as_str())
            .collect();
        assert_eq!(identifiers, ["MIC-001", "MIC-002", "MIC-003"]);
    }

    #[test]
    fn rejects_duplicate_sensor_identifiers() {
        let mut registry = empty_registry();
        registry.register(sensor("MIC-001")).unwrap();
        assert_eq!(
            registry.register(sensor("MIC-001")),
            Err(RegistryError::DuplicateSensor {
                sensor_id: "MIC-001".to_string()
            })
        );
        assert_eq!(registry.len(), 1);
    }

    #[test]
    fn rejects_sensor_from_another_site() {
        let mut registry = empty_registry();
        let mut foreign = sensor("MIC-009");
        foreign.site_id = "SITE-999".to_string();
        assert_eq!(
            registry.register(foreign),
            Err(RegistryError::SiteMismatch {
                expected: "SITE-001".to_string(),
                found: "SITE-999".to_string(),
            })
        );
        assert!(registry.is_empty());
    }

    #[test]
    fn rejects_raw_stream_references() {
        let mut registry = empty_registry();
        let mut exposed = sensor("MIC-010");
        exposed.stream_reference = "rtsp://192.0.2.10/stream".to_string();
        assert!(matches!(
            registry.register(exposed),
            Err(RegistryError::Contract(ContractError::InvalidValue { .. }))
        ));
        assert!(registry.is_empty());
    }

    #[test]
    fn accepts_gnss_absent_unsurveyed_sensor() {
        let mut registry = empty_registry();
        let mut local_only = sensor("MIC-LOCAL-01");
        local_only.position = None;
        local_only.timing.reference = ClockSource::LocalOscillator;
        local_only.timing.offset_ns = None;
        local_only.timing.uncertainty_ns = None;
        local_only.timing.calibrated = false;
        registry.register(local_only).unwrap();
        assert_eq!(registry.len(), 1);
        assert!(registry.get("MIC-LOCAL-01").unwrap().position.is_none());
    }

    #[test]
    fn unknown_lookup_is_reported() {
        let registry = empty_registry();
        assert_eq!(
            registry.get("MIC-404").map(|_| ()),
            Err(RegistryError::UnknownSensor {
                sensor_id: "MIC-404".to_string()
            })
        );
    }

    #[test]
    fn invalid_site_is_refused_at_construction() {
        let mut invalid = site();
        invalid.origin_lat_deg = 90.5;
        assert!(SensorRegistry::new(invalid).is_err());
    }
}
