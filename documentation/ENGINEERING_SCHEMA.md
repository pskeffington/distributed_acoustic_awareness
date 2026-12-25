# Engineering schema, contract version 1.0.0

## Conventions

- Every top-level record carries `schema_version`, which must equal `"1.0.0"`.
- Identifiers match `^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$`.
- Text is non-blank after trimming. Length limits count Unicode scalar values.
- Timestamps are RFC 3339 with `Z` or a numeric offset. They serialize in UTC with `Z`.
- Units are encoded in field names: `_deg` (WGS-84 degrees), `_m` (metres), `_m2` (square metres), `_ns` (integer nanoseconds), `_ppb` (parts per billion), `_ms` (milliseconds), `_dbfs` and `_db` (decibels), `_c` (degrees Celsius), `_hpa` (hectopascal), `_pct` (percent).
- Optional fields may be absent or `null`. `null` means unknown; no default is substituted.
- Unknown JSON fields are rejected.
- Enforcement is labelled per rule. "Schema" rules are enforced by the JSON Schema and by Rust. "Semantic" rules are enforced by Rust only and are exercised by `semantic` cases in `tests/synthetic/cases.json`.

## SiteDefinition (`site.v1.schema.json`)

| Field | Type | Unit | Required | Constraint |
|---|---|---|---|---|
| schema_version | string | none | yes | constant `1.0.0` |
| site_id | string | none | yes | identifier |
| name | string | none | yes | text, at most 128 characters |
| origin_lat_deg | number | degrees | yes | within [-90, 90] |
| origin_lon_deg | number | degrees | yes | within [-180, 180] |
| origin_alt_m | number | metres, ellipsoidal height | yes | finite |
| site_plan_ref | string or null | none | no | text, at most 256 characters |

## SensorDefinition (`sensor.v1.schema.json`)

| Field | Type | Unit | Required | Constraint |
|---|---|---|---|---|
| schema_version | string | none | yes | constant `1.0.0` |
| sensor_id | string | none | yes | identifier |
| site_id | string | none | yes | identifier |
| sensor_type | string | none | yes | identifier |
| vendor | string | none | yes | identifier |
| position | object or null | ENU metres | no | `reference_frame` = `ENU`; each of `x_m`, `y_m`, `z_m` within [-100000, 100000] |
| audio.sample_rate_hz | integer | hertz | yes | within [8000, 192000] |
| audio.channels | integer | count | yes | within [1, 8] |
| audio.bit_depth | integer | bits | yes | one of 16, 24, 32 |
| timing.reference | string | none | yes | one of `gnss`, `ptp`, `ntp`, `local_oscillator` |
| timing.offset_ns | integer or null | nanoseconds | no | none |
| timing.uncertainty_ns | integer or null | nanoseconds | no | at least 1 when present |
| timing.calibrated | boolean | none | yes | semantic: `true` requires both offset_ns and uncertainty_ns |
| stream_reference | string | none | yes | `secret://<identifier>`; raw URLs and credentials are rejected |
| status | string | none | yes | one of `unverified`, `calibrating`, `active`, `degraded`, `retired` |

## AudioFrame (`audio-frame.v1.schema.json`)

| Field | Type | Unit | Required | Constraint |
|---|---|---|---|---|
| schema_version | string | none | yes | constant `1.0.0` |
| sensor_id | string | none | yes | identifier |
| sequence_number | integer | count | yes | at least 0; monotonic ordering is verified in M02 |
| capture_timestamp_utc | string | UTC instant | yes | timestamp |
| sample_rate_hz | integer | hertz | yes | within [8000, 192000] |
| sample_count | integer | samples | yes | at least 1; semantic: at most `sample_rate_hz` (one-second frames) |
| channels | integer | count | yes | within [1, 8] |
| encoding | string | none | yes | one of `pcm_s16le`, `pcm_s24le`, `pcm_s32le` |
| payload_ref | string | none | yes | `buffer://<identifier>`; persistent references are rejected |

## ClockState (`clock-state.v1.schema.json`)

| Field | Type | Unit | Required | Constraint |
|---|---|---|---|---|
| schema_version | string | none | yes | constant `1.0.0` |
| sensor_id | string | none | yes | identifier |
| measured_at_utc | string | UTC instant | yes | timestamp |
| source | string | none | yes | one of `gnss`, `ptp`, `ntp`, `local_oscillator` |
| offset_ns | integer | nanoseconds | yes | sensor clock minus reference clock |
| drift_ppb | number | parts per billion | yes | absolute value at most 1000000 |
| uncertainty_ns | integer | nanoseconds, one sigma | yes | at least 1 |
| locked | boolean | none | yes | none |

## CalibrationRecord (`calibration.v1.schema.json`)

| Field | Type | Unit | Required | Constraint |
|---|---|---|---|---|
| schema_version | string | none | yes | constant `1.0.0` |
| calibration_id | string | none | yes | identifier |
| site_id | string | none | yes | identifier |
| sensor_id | string | none | yes | identifier |
| performed_at_utc | string | UTC instant | yes | timestamp |
| method | string | none | yes | identifier |
| residual_timing_ns | integer | nanoseconds | yes | none |
| residual_position_m | number | metres | yes | within [0, 100000] |
| verified | boolean | none | yes | none |

## SensorObservation (`observation.v1.schema.json`)

| Field | Type | Unit | Required | Constraint |
|---|---|---|---|---|
| schema_version | string | none | yes | constant `1.0.0` |
| observation_id | string | none | yes | identifier |
| sensor_id | string | none | yes | identifier |
| site_id | string | none | yes | identifier |
| onset_utc | string | UTC instant | yes | timestamp |
| duration_ms | number | milliseconds | yes | greater than 0 and at most 60000 |
| snr_db | number | decibels | yes | finite |
| peak_dbfs | number | dBFS | yes | within [-200, 0] |

## ClassificationResult (`classification.v1.schema.json`)

| Field | Type | Unit | Required | Constraint |
|---|---|---|---|---|
| schema_version | string | none | yes | constant `1.0.0` |
| label | string | none | yes | identifier; semantic: `speech`, `speaker`, `voice`, `conversation` and `transcript` are prohibited (case-insensitive) |
| confidence | number or null | probability | no | within [0, 1] |
| model_version | string or null | none | no | text, at most 64 characters |

## LocalizationResult (`localization.v1.schema.json`)

| Field | Type | Unit | Required | Constraint |
|---|---|---|---|---|
| schema_version | string | none | yes | constant `1.0.0` |
| status | string | none | yes | `estimated` or `unresolved` |
| position | object or null | ENU metres | estimated: yes | must be null when unresolved |
| covariance_m2 | array of 6 numbers or null | square metres | estimated: yes | upper triangle `[xx, xy, xz, yy, yz, zz]`; semantic: diagonal strictly positive and positive semidefinite |
| residual_m | number or null | metres | estimated: yes | within [0, 10000]; must be null when unresolved |
| unresolved_reason | string or null | none | unresolved: yes | text, at most 200 characters; must be null when estimated |

## AcousticEvent (`acoustic-event.v1.schema.json`)

| Field | Type | Unit | Required | Constraint |
|---|---|---|---|---|
| schema_version | string | none | yes | constant `1.0.0` |
| event_id | string | none | yes | identifier |
| site_id | string | none | yes | identifier |
| timestamp_utc | string or null | UTC instant | no | null means unknown |
| sensor_ids | array of strings | none | yes | 1 to 64 unique identifiers; semantic: an estimated location requires at least 4 sensors |
| classification | object or null | none | no | null means unclassified; nested ClassificationResult is validated |
| location | object | none | yes | nested LocalizationResult is validated |
| quality.signal_to_noise_db | number or null | decibels | no | finite when present |
| quality.timing_uncertainty_ns | integer or null | nanoseconds | no | at least 1 when present |
| verification_status | string | none | yes | one of `unverified`, `verified`, `rejected` |

## EnvironmentalMeasurement (`environment.v1.schema.json`)

| Field | Type | Unit | Required | Constraint |
|---|---|---|---|---|
| schema_version | string | none | yes | constant `1.0.0` |
| site_id | string | none | yes | identifier |
| measured_at_utc | string | UTC instant | yes | timestamp |
| temperature_c | number | degrees Celsius | yes | within [-60, 60] |
| relative_humidity_pct | number or null | percent | no | within [0, 100] |
| pressure_hpa | number or null | hectopascal | no | within [300, 1100] |

## AlertRecord (`alert.v1.schema.json`)

| Field | Type | Unit | Required | Constraint |
|---|---|---|---|---|
| schema_version | string | none | yes | constant `1.0.0` |
| alert_id | string | none | yes | identifier |
| site_id | string | none | yes | identifier |
| event_id | string | none | yes | identifier |
| created_at_utc | string | UTC instant | yes | timestamp |
| severity | string | none | yes | one of `info`, `advisory`, `warning`, `critical` |
| summary | string | none | yes | text, at most 280 characters |
| acknowledged | boolean | none | yes | none |

## VerificationRecord (`verification.v1.schema.json`)

| Field | Type | Unit | Required | Constraint |
|---|---|---|---|---|
| schema_version | string | none | yes | constant `1.0.0` |
| verification_id | string | none | yes | identifier |
| milestone | string | none | yes | identifier, for example `M01` |
| executed_at_utc | string | UTC instant | yes | timestamp |
| passed | boolean | none | yes | none |
| artifact_sha256 | string | none | yes | 64 lowercase hexadecimal characters |
| notes | string | none | yes | at most 4000 characters; may be empty |

## Provenance

| Contract | Producing component (milestone) | Inputs | Retention |
|---|---|---|---|
| SiteDefinition | Operator configuration (M04) | Surveyed site plan | Persistent, versioned |
| SensorDefinition | Sensor registry (M01, populated by adapters in M02) | Site definition, adapter discovery | Persistent; no credentials |
| AudioFrame | audio_ingest (M02) | Adapter stream, buffer reference | Ephemeral; raw audio not persisted |
| ClockState | time_sync (M03) | GNSS, PTP or NTP source | Persistent telemetry |
| CalibrationRecord | calibration (M03, M07) | Survey, fit residuals | Persistent, versioned |
| SensorObservation | event_detector (M05) | DSP features from AudioFrame | Persistent derived feature |
| ClassificationResult | classifier (M06) | Observation features, model version | Persistent with model version |
| LocalizationResult | localization (M07) | Observations, ClockState, EnvironmentalMeasurement, SensorDefinition | Persistent with covariance |
| AcousticEvent | event_fusion (M08) | Observations, classification, localization | Persistent |
| EnvironmentalMeasurement | environment adapter (M02, M03) | Sensor or weather source | Persistent |
| AlertRecord | event_fusion and api_gateway (M08, M09) | AcousticEvent | Persistent until acknowledged |
| VerificationRecord | verification harness (M12 to M14) | Executed evidence and artifact digest | Persistent, digest-linked |
