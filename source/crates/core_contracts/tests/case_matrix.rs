use core_contracts::{
    parse_validated, AcousticEvent, AlertRecord, AudioFrame, CalibrationRecord,
    ClassificationResult, ClockState, ContractError, EnvironmentalMeasurement, LocalizationResult,
    SensorDefinition, SensorObservation, SiteDefinition, Validate, VerificationRecord,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;

const CASE_MATRIX: &str = include_str!("../../../tests/synthetic/cases.json");

const CONTRACTS: [&str; 12] = [
    "site.v1",
    "sensor.v1",
    "audio-frame.v1",
    "clock-state.v1",
    "calibration.v1",
    "observation.v1",
    "classification.v1",
    "localization.v1",
    "acoustic-event.v1",
    "environment.v1",
    "alert.v1",
    "verification.v1",
];

#[derive(Deserialize)]
struct Case {
    contract: String,
    name: String,
    expect: String,
    ops: Vec<Operation>,
}

#[derive(Deserialize)]
struct Operation {
    op: String,
    path: String,
    #[serde(default)]
    value: Value,
}

fn base_document(contract: &str) -> &'static str {
    match contract {
        "site.v1" => include_str!("../../../tests/synthetic/base/site.v1.json"),
        "sensor.v1" => include_str!("../../../tests/synthetic/base/sensor.v1.json"),
        "audio-frame.v1" => include_str!("../../../tests/synthetic/base/audio-frame.v1.json"),
        "clock-state.v1" => include_str!("../../../tests/synthetic/base/clock-state.v1.json"),
        "calibration.v1" => include_str!("../../../tests/synthetic/base/calibration.v1.json"),
        "observation.v1" => include_str!("../../../tests/synthetic/base/observation.v1.json"),
        "classification.v1" => include_str!("../../../tests/synthetic/base/classification.v1.json"),
        "localization.v1" => include_str!("../../../tests/synthetic/base/localization.v1.json"),
        "acoustic-event.v1" => include_str!("../../../tests/synthetic/base/acoustic-event.v1.json"),
        "environment.v1" => include_str!("../../../tests/synthetic/base/environment.v1.json"),
        "alert.v1" => include_str!("../../../tests/synthetic/base/alert.v1.json"),
        "verification.v1" => include_str!("../../../tests/synthetic/base/verification.v1.json"),
        other => panic!("unknown contract '{other}'"),
    }
}

fn normalize<T>(document: &str) -> Result<String, ContractError>
where
    T: DeserializeOwned + Serialize + Validate,
{
    let value: T = parse_validated(document)?;
    serde_json::to_string(&value).map_err(|error| ContractError::Malformed(error.to_string()))
}

fn normalize_for(contract: &str, document: &str) -> Result<String, ContractError> {
    match contract {
        "site.v1" => normalize::<SiteDefinition>(document),
        "sensor.v1" => normalize::<SensorDefinition>(document),
        "audio-frame.v1" => normalize::<AudioFrame>(document),
        "clock-state.v1" => normalize::<ClockState>(document),
        "calibration.v1" => normalize::<CalibrationRecord>(document),
        "observation.v1" => normalize::<SensorObservation>(document),
        "classification.v1" => normalize::<ClassificationResult>(document),
        "localization.v1" => normalize::<LocalizationResult>(document),
        "acoustic-event.v1" => normalize::<AcousticEvent>(document),
        "environment.v1" => normalize::<EnvironmentalMeasurement>(document),
        "alert.v1" => normalize::<AlertRecord>(document),
        "verification.v1" => normalize::<VerificationRecord>(document),
        other => panic!("unknown contract '{other}'"),
    }
}

fn apply(document: &mut Value, operation: &Operation) {
    let (parent_path, key) = operation
        .path
        .rsplit_once('/')
        .expect("operation path must contain a key");
    let parent = document
        .pointer_mut(parent_path)
        .and_then(Value::as_object_mut)
        .expect("operation parent must be a JSON object");
    match operation.op.as_str() {
        "set" => {
            parent.insert(key.to_string(), operation.value.clone());
        }
        "remove" => {
            parent.remove(key);
        }
        other => panic!("unknown operation '{other}'"),
    }
}

#[test]
fn every_contract_has_a_base_document_that_validates() {
    for contract in CONTRACTS {
        assert!(!base_document(contract).is_empty());
        assert!(
            normalize_for(contract, base_document(contract)).is_ok(),
            "{contract} base document is rejected"
        );
    }
}

#[test]
fn every_case_matches_its_declared_expectation() {
    let cases: Vec<Case> = serde_json::from_str(CASE_MATRIX).unwrap();
    assert!(!cases.is_empty());
    for case in &cases {
        let mut document: Value = serde_json::from_str(base_document(&case.contract)).unwrap();
        for operation in &case.ops {
            apply(&mut document, operation);
        }
        let outcome = normalize_for(&case.contract, &document.to_string());
        match case.expect.as_str() {
            "valid" => {
                let normalized = outcome.unwrap_or_else(|error| {
                    panic!(
                        "{} / {} should be valid: {}",
                        case.contract, case.name, error
                    )
                });
                let again = normalize_for(&case.contract, &normalized).unwrap();
                assert_eq!(
                    normalized, again,
                    "{} / {} is not stable",
                    case.contract, case.name
                );
            }
            "schema" | "semantic" => assert!(
                outcome.is_err(),
                "{} / {} should be rejected",
                case.contract,
                case.name
            ),
            other => panic!("unknown expectation '{other}'"),
        }
    }
}

#[test]
fn every_contract_has_valid_and_rejected_coverage() {
    let cases: Vec<Case> = serde_json::from_str(CASE_MATRIX).unwrap();
    for contract in CONTRACTS {
        assert!(
            cases
                .iter()
                .any(|case| case.contract == contract && case.expect == "valid"),
            "{contract} has no valid case"
        );
        assert!(
            cases
                .iter()
                .any(|case| case.contract == contract && case.expect == "schema"),
            "{contract} has no schema rejection case"
        );
    }
}
