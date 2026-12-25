use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ContractError {
    #[error("malformed contract document: {0}")]
    Malformed(String),
    #[error("unsupported schema_version '{found}', expected '{expected}'")]
    UnsupportedSchemaVersion {
        found: String,
        expected: &'static str,
    },
    #[error("field '{field}' must not be empty")]
    EmptyField { field: &'static str },
    #[error("field '{field}' exceeds {max_chars} characters")]
    TextTooLong {
        field: &'static str,
        max_chars: usize,
    },
    #[error("field '{field}' value {value} is outside [{min}, {max}]")]
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("field '{field}' must be finite")]
    NonFinite { field: &'static str },
    #[error("field '{field}' is invalid: {reason}")]
    InvalidValue {
        field: &'static str,
        reason: &'static str,
    },
}
