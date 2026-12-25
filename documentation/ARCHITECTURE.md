# Architecture (M00/M01)

## Scope

M00 reconciles requirements and the prototype. M01 implements the canonical contracts and the deterministic sensor registry. Live camera integration, DSP, classification, localization, persistence, API and dashboard are out of scope and belong to later milestones.

## Crate layering

- `core_contracts` is pure data and validation. It depends on serde, serde_json, chrono and thiserror, performs no I/O, and has no knowledge of vendors, hardware or storage.
- `sensor_registry` depends only on `core_contracts`. It validates, binds sensors to one site, and returns deterministic ordering.
- Planned crates (`protect_adapter`, `generic_adapter`, `audio_ingest`, `time_sync`, `calibration`, `dsp_engine`, `event_detector`, `classifier`, `localization`, `event_fusion`, `spatial_engine`, `event_store`, `api_gateway`) are not created in this checkpoint.

Dependency rule: adapters and processing crates depend on contracts. Contracts never depend on adapters, so the vendor-independent core stays testable without hardware.

## Decisions

- D-001 Contracts are data plus validation. Validation runs on every construction path via `parse_validated` and `Validate`.
- D-002 JSON Schemas are hand-authored and committed. Rust structs and schemas are kept consistent through one shared case matrix (`tests/synthetic/cases.json`) executed by both the Rust integration test and the Python checker. Schema-level and semantic-only rules are labelled per case.
- D-003 Unknown values remain unknown. Optional fields are `Option` and serialize as `null`; no default is fabricated.
- D-004 Closed vocabularies are enums with explicit serde names.
- D-005 Deterministic iteration uses `BTreeMap` keyed by identifier.
- D-006 Localization is reported only with a positive-semidefinite covariance; otherwise the result is `unresolved` with a reason.
- D-007 An estimated three-dimensional position requires at least four distinct sensors (n-1 independent TDOAs for three unknown coordinates).
- D-008 Raw audio is referenced, never persisted: `buffer://` references only, frames at most one second.
- D-009 Speech, speaker and transcript labels are prohibited at the contract level.
- D-010 Workspace dependencies are semantic-version requirements; exact versions are fixed only by `Cargo.lock` generated on a host with registry access.
