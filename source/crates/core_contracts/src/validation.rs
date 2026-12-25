use serde::de::DeserializeOwned;

use crate::error::ContractError;

pub const SCHEMA_VERSION_V1: &str = "1.0.0";

pub trait Validate {
    fn validate(&self) -> Result<(), ContractError>;
}

pub fn parse_validated<T>(document: &str) -> Result<T, ContractError>
where
    T: DeserializeOwned + Validate,
{
    let value: T = serde_json::from_str(document)
        .map_err(|error| ContractError::Malformed(error.to_string()))?;
    value.validate()?;
    Ok(value)
}

pub(crate) fn require_that(
    condition: bool,
    field: &'static str,
    reason: &'static str,
) -> Result<(), ContractError> {
    if condition {
        Ok(())
    } else {
        Err(ContractError::InvalidValue { field, reason })
    }
}

pub(crate) fn require_schema_version(found: &str) -> Result<(), ContractError> {
    if found == SCHEMA_VERSION_V1 {
        Ok(())
    } else {
        Err(ContractError::UnsupportedSchemaVersion {
            found: found.to_string(),
            expected: SCHEMA_VERSION_V1,
        })
    }
}

pub(crate) fn require_text(
    field: &'static str,
    value: &str,
    max_chars: usize,
) -> Result<(), ContractError> {
    if value.trim().is_empty() {
        return Err(ContractError::EmptyField { field });
    }
    if value.chars().count() > max_chars {
        return Err(ContractError::TextTooLong { field, max_chars });
    }
    Ok(())
}

pub(crate) fn require_identifier(field: &'static str, value: &str) -> Result<(), ContractError> {
    require_that(
        is_identifier(value),
        field,
        "must match ^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$",
    )
}

pub(crate) fn require_finite(field: &'static str, value: f64) -> Result<(), ContractError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(ContractError::NonFinite { field })
    }
}

pub(crate) fn require_in_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), ContractError> {
    require_finite(field, value)?;
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(ContractError::OutOfRange {
            field,
            value,
            min,
            max,
        })
    }
}

pub(crate) fn require_reference(
    field: &'static str,
    value: &str,
    prefix: &str,
    reason: &'static str,
) -> Result<(), ContractError> {
    let is_valid = value.strip_prefix(prefix).is_some_and(is_identifier);
    require_that(is_valid, field, reason)
}

fn is_identifier(value: &str) -> bool {
    let mut characters = value.chars();
    let starts_alphanumeric = characters
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric());
    starts_alphanumeric
        && value.len() <= 64
        && characters.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_rule_matches_schema_pattern() {
        assert!(is_identifier("A"));
        assert!(is_identifier("MIC-001_b"));
        assert!(is_identifier(&"a".repeat(64)));
        assert!(!is_identifier(&"a".repeat(65)));
        assert!(!is_identifier(""));
        assert!(!is_identifier("-leading"));
        assert!(!is_identifier("has space"));
        assert!(!is_identifier("dot.separated"));
    }

    #[test]
    fn non_finite_values_are_reported_before_range_violations() {
        assert_eq!(
            require_in_range("value", f64::NAN, 0.0, 1.0),
            Err(ContractError::NonFinite { field: "value" })
        );
        assert!(matches!(
            require_in_range("value", 2.0, 0.0, 1.0),
            Err(ContractError::OutOfRange { .. })
        ));
        assert!(require_in_range("value", 1.0, 0.0, 1.0).is_ok());
    }

    #[test]
    fn schema_version_must_match_exactly() {
        assert!(require_schema_version("1.0.0").is_ok());
        assert!(require_schema_version("1.0").is_err());
    }
}
