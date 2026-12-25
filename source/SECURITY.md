# Security and privacy controls (M01 scope)

M01 contains data contracts and an in-memory registry only. It performs no network I/O, stores no audio, and holds no credentials.

Controls implemented in code:

- `#![forbid(unsafe_code)]` in every crate.
- Stream and payload references are opaque: only `secret://<identifier>` (sensor stream) and `buffer://<identifier>` (audio payload). Raw URLs, `rtsp://` addresses, `file://` paths and inline credentials are rejected.
- Identifiers are restricted to `[A-Za-z0-9][A-Za-z0-9_-]{0,63}` so they are safe for paths, URLs and future SQL parameters.
- Unknown JSON fields are rejected (`deny_unknown_fields` and `additionalProperties: false`).
- Non-finite numbers are rejected before any range check.
- Audio frames are limited to one second and carry references, never samples.
- Classification labels that imply speech, speaker identity or transcription are rejected by contract.

Not addressed in M01: authentication, authorization, transport security, persistence encryption, retention enforcement, and dependency vulnerability review. These belong to M09 and M12.

Vulnerability reports go to the project owner. No public contact channel is defined in this checkpoint.
