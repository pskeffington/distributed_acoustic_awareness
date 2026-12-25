# Changelog

## 0.1.0-m01 (candidate; pending local verification)

Added
- `core_contracts`: typed v1 contracts for SiteDefinition, SensorDefinition, AudioFrame, ClockState, CalibrationRecord, SensorObservation, ClassificationResult, LocalizationResult, AcousticEvent, EnvironmentalMeasurement, AlertRecord and VerificationRecord, with validation and typed errors.
- `sensor_registry`: deterministic, site-bound in-memory registry with duplicate, site-mismatch and raw-reference rejection.
- Hand-authored JSON Schema 2020-12 documents for all 12 contracts.
- Synthetic base documents and a shared case matrix (79 cases) consumed by the Rust integration test and by `verification/contract_checker.py`.
- `verification/run_checkpoint_checks.sh`, which records `NOT_EXECUTED` for unavailable tools.
- Documentation: README, SECURITY, ARCHITECTURE, ENGINEERING_SCHEMA, ROADMAP, STATUS and CHECKPOINT_REPORT.

Changed relative to the supplied starting draft
- Contract type names now follow the specification (for example `SiteDefinition`, `SensorObservation`, `LocalizationResult`) instead of the draft names.
- Schemas are hand-authored and committed; the draft's runtime generation via `schemars` is removed.
- Optional fields follow the unknown-stays-unknown rule; closed vocabularies are enums.
- Localization requires a positive-semidefinite covariance or an explicit unresolved status.
- Stream references must be `secret://` identifiers; audio payloads must be `buffer://` references.
- Inline and doc comments removed from source per the programming standard; documentation moved to Markdown.

Removed
- Workspace members `dsp_engine`, `localization` and `api_gateway` (sources not present).
- Unused and unverified workspace dependency pins.
- Unverified license assertion.
- Draft `DeterministicRegistry`, replaced by `SensorRegistry`.
