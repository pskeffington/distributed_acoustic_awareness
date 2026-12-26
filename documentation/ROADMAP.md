# DASAS roadmap and milestone status

## Objective and architecture decision — 2026-12-25

Deliver a portable, hardware-adaptive Rust environmental acoustic processing runtime. Sensor count, vendor, site, CPU architecture and optional GPU/GNSS hardware are configuration or capability inputs, not fixed requirements. CPU-only operation is the baseline. GNSS and surveyed geometry gate qualified localization, not acquisition, DSP, health telemetry or non-spatial environmental event detection. Preserve the existing contracts and registry; extend them only through versioned, tested changes.

## Evidence baseline

- Repository workspace currently contains core_contracts and sensor_registry; Cargo.lock is present on main.
- Maintainer-reported native macOS ARM64 checkpoint: contract checker, fmt, check, strict Clippy, tests and release build exited zero. Exact revision and archived logs must be reconciled before formal M01 acceptance.
- Maintainer-reported local four-camera bench: all four Opus streams advertised 48 kHz stereo; concurrent 60-second mono Float32 decoding produced 11,520,000 bytes per stream, exit zero, total 46,080,000 bytes. Separate signal tests reported nonzero levels and zero NaN/Inf. These qualify the external relay/decoder path, not the Rust runtime, microphone calibration, packet continuity or capture synchronization.
- No private site coordinates, credentials, stream tokens or raw audio belong in this public repository.

## Milestone register

| ID | Outcome | Status | Dependencies / acceptance |
|---|---|---|---|
| M00 | Architecture and dependency reconciliation | REVIEW | Lockfile present; reconcile documentation and dependencies |
| M01 | Workspace and canonical contracts | PASS | Clean revision-bound native gates archived |
| M02 | Portable live acquisition and resource control | P01 corrected candidate under review | Synthetic and live adapters, bounded queues, hardware profiling, four-stream runtime test |
| M03 | Clock abstraction and optional GNSS | READY for design | Host monotonic clock and uncertainty first; GNSS qualification separately deferred until hardware available |
| M04 | Geospatial transforms | NOT STARTED | M01; surveyed geometry required for field spatial claims |
| M05 | DSP engine | NOT STARTED | M02 frames; STFT/features and GCC-PHAT sign regression; cross-sensor timing claims gated by M03 |
| M06 | Environmental event classification | NOT STARTED | M05; closed non-speech taxonomy and independent evaluation |
| M07 | Spatial estimation and uncertainty | DEFERRED | M03 capture synchronization, M04 geometry, M05; resolve solver sensor-count/convergence defects |
| M08 | Multi-sensor event fusion | NOT STARTED | M06 for non-spatial fusion; M07 for spatial fusion |
| M09 | Authenticated API and metadata persistence | NOT STARTED | M02 health API first; M06/M08 event metadata; resolve authentication/persistence defects |
| M10 | Local dashboard | NOT STARTED | M09; spatial display gated by M07 |
| M11 | Optional accelerated/local AI and distributed execution | DEFERRED | CPU baseline benchmark and demonstrated need |
| M12 | Security and privacy qualification | NOT STARTED | Continuous controls from M02; independent release audit |
| M13 | Laboratory and field validation | NOT STARTED | Applicable functional gates; separate non-spatial and spatial qualification |
| M14 | Reproducible reference release | NOT STARTED | M12/M13, locked builds and independent approval |

## Active pass queue

Each pass is owned by the implementation engineer; maintainer accepts evidence after independent review. Preserve prior passing state on failure, record the failing case and do not advance dependent gates. Paths below are proposed, not existing implementations.

| Pass | Preconditions | Work and deliverable | Acceptance evidence |
|---|---|---|---|
| M01-P01 | Current main | Reconcile STATUS, lockfile, contract risks and native logs | Exact revision, toolchain, G0–G5 exits; contract regression tests |
| M02-P01 | M01 accepted | Add audio_ingest adapter and synthetic fixtures; external FFmpeg/go2rtc baseline | Frame boundary, partial read, EOF, invalid sample, timeout and reconnect tests |
| M02-P02 | P01 | Add hardware_profiler and resource_controller; detect effective CPU quota/affinity and memory limits where supported; explicit unknown capabilities and overrides | Synthetic constrained profiles, checked arithmetic, admission rejection, bounded allocation |
| M02-P03 | P02 | Add dasas_runtime with dynamic registry, per-sensor acquisition, shared bounded DSP pool and cancellation | Sensor isolation, reconnect, shutdown, queue saturation, explicit discontinuity counters |
| M03-P01 | M01 contracts; M02 adapter interface | Add clock_provider with monotonic host time, separate wall/source time and explicit uncertainty | Clock jumps, missing source timestamps, GNSS absent startup, no false synchronization |
| M02-P04 | P03 and M03-P01 | Run live four-stream 60-second and 30-minute qualification; retain metrics only | Per-stream frames, bytes, exits, gaps, queue high-water, RSS, CPU, latency and reconnect evidence |
| M02-P05 | P04 | Benchmark synthetic 1/2/4/8/16/32 sensors and increase until resource admission limit | Report sustainable capacity per hardware profile, p50/p95/p99 latency, CPU/RSS, drops, queue occupancy; no silent degradation |
| M05-P01 | M02-P03 | CPU DSP: RMS, peak, spectral features and numerical validation | Analytic fixtures, finite outputs, deterministic tolerances, bounded scratch memory |
| M09-P01 | M02-P03 | Local authenticated health/metrics API, no raw audio endpoint | Loopback default, authorization and redaction tests |
| M10-P01 | M09-P01 | Non-spatial dashboard | Sensor status, resource budgets, timing quality and degradation indicators |

## Resource contract

For N sensors, sample rate f, channels C, bytes/sample B and buffer duration T, PCM memory is N*f*C*B*T bytes and decoded throughput is 8*N*f*C*B bits/s. Include decoder, queues, DSP scratch, model memory and process overhead separately. Use checked arithmetic and configurable hard limits. Initial 48 kHz mono Float32, 20 ms frames: 960 samples / 3840 bytes per frame. Four streams require 6.144 Mbps decoded PCM; upstream encoded/video bandwidth is separate and must be measured.

Discover effective resources, reserve configurable headroom, admit only sustainable workloads and prioritize acquisition/health over optional inference. Bound every queue and buffer; report drops, gaps and degraded state explicitly. Do not silently resample, alter timing or spill raw audio to disk. GPU and distributed backends require measured benefit and separate qualification. Target macOS/Linux ARM64/x86-64; embedded capacity is measured, not assumed.

## Release and risk gates

- GNSS absence is not a startup failure; host receipt timestamps are not synchronized capture timestamps. Localization remains disabled until timing and geometry qualify.
- Identical stereo summary statistics do not prove channel identity; qualify sample-level residuals before declaring duplicated mono.
- Preserve privacy by default: volatile bounded audio, no speech transcription or speaker identification, external credentials, authenticated metadata access and redacted logs.
- External relay TLS trust, upstream video overhead, clock continuity, gain calibration and long-duration reliability remain open.
- Require locked fmt/check/Clippy/test/release gates, resource saturation and failure injection, and independent security/acceptance review. Record hardware, OS, toolchain, revision, commands, exit codes and benchmark parameters.
- Keep the existing historical checkpoint status as provenance; reconcile current evidence in M01-P01 rather than retroactively claiming execution.

## M01-P01 reconciliation — 2026-12-25

Archived native evidence in source/verification/evidence records G0–G5 exit zero, 15 Rust tests passed, and 79 contract cases matched expectations. Toolchain: cargo/rustc 1.100.1. Evidence and lockfile are associated with commit d27abed4de4f55bd13fcf78a8311fd69fb5f182b; comparison to 74e8dd0d0930ac3ed7c9949c38832560bd254e9d shows only ROADMAP.md changed. The logs do not embed a tested revision or source digest, so formal acceptance remains REVIEW pending maintainer confirmation or a fresh revision-bound run. Historical STATUS and CHECKPOINT_REPORT are retained as provenance.

### Gemini implementation handoff

Supply actual files from main, not an inventory: ROADMAP.md, STATUS.md, CHECKPOINT_REPORT.md, source/Cargo.toml, source/Cargo.lock, core_contracts validation and case matrix, and verification evidence. Gemini is responsible for complete Rust source patches, deterministic fixtures and static review. Native execution and independent acceptance remain separate. Preserve existing interfaces; do not claim executed tests without logs.

### Historical next-pass plan

Retain the canonical sequence: M02-P01 audio_ingest, then M02-P02 hardware_profiler and resource_controller. Do not introduce duplicate crates under alternative names. Define CPU-only operation, optional GNSS, bounded volatile PCM, explicit discontinuities, checked resource arithmetic, unknown capability states and CPU fallback. Hardware probes must account for process affinity, cgroup hierarchy and memory ceilings where supported. No localization claims from host receipt timestamps. No raw audio persistence or speech identification.

M02-P01 acceptance: synthetic frame assembly, partial reads, EOF, nonfinite sample rejection, timeout, reconnect and bounded queue tests; locked workspace gates. M02-P02 acceptance: constrained synthetic hardware profiles, admission rejection, checked allocation and graceful overload. Return complete files and exact commands. Thank you for preserving reproducibility.

## Historical checkpoint roadmap

| Milestone | Assignment | Status at this checkpoint | Prerequisite |
|---|---|---|---|
| M00 | Architecture, requirements, dependency reconciliation | Documents drafted; dependency pins not yet locked | Rust host with registry access |
| M01 | Workspace and canonical contracts | PENDING_LOCAL_VERIFICATION | Gates G1 to G5 pass; `Cargo.lock` committed |
| M02 | Synthetic audio and acquisition interfaces | HELD | M01 accepted |
| M03 | GNSS timing and clock quality | HELD | M02 accepted |
| M04 | Geospatial transforms | HELD | M03 accepted |
| M05 | DSP engine (GCC-PHAT, STFT, features) | HELD | M04 accepted; prototype GCC-PHAT sign defect resolved |
| M06 | Acoustic event classification | HELD | M05 accepted |
| M07 | Spatial estimation and uncertainty | HELD | M06 accepted; solver sensor-count and convergence defects resolved |
| M08 | Multi-sensor fusion | HELD | M07 accepted |
| M09 | PostgreSQL persistence and authenticated API | HELD | M08 accepted; authentication and persistence defects resolved |
| M10 | Spatial dashboard | HELD | M09 accepted |
| M11 | Optional local AI integration | HELD | M10 accepted |
| M12 | Security and privacy qualification | HELD | M11 accepted |
| M13 | Laboratory and field validation | HELD | M12 accepted |
| M14 | Reproducible reference release | HELD | M13 accepted |


## M01-P01 hardening update

- 907414bb2855d4f4a4da4c5bb349b18f410374da: covariance validation uses pairwise standard-deviation normalization and bounded correlations; compound prohibited labels rejected; extreme-scale regression cases added. This modifies the submitted global normalization to avoid reciprocal overflow and masking small variances.
- 8bb80ce04fad8b1eadf54edc35b1b5cbc20deff8: GNSS-absent unsurveyed sensor registration regression.
- State: IMPLEMENTED, native gates passed in an unbound run; see latest verification update. Prior G0–G5 evidence predates these changes. No dependency or schema changes. Run all locked gates on the new revision before acceptance.
- M02-P01 must coordinate Float32 PCM representation with audio-frame schema/version compatibility and distinguish host receipt time from capture time. M02-P02 remains queued; require atomic reservations, explicit unknown capability states, checked arithmetic, measured CPU costs and bounded volatile memory.

## Native verification update — 2026-12-25

Evidence archive commit: 3a057c6613728d71b367908b60e40e1c0e462821. Reported execution revision: 618b88a8e489238b7516c1c01a412ab5731fe2fe. Git comparison confirms only evidence files changed between these commits.

Darwin arm64, Rust/Cargo 1.100.1: G0–G5 all exit zero, 17 Rust tests passed (7 core, 3 matrix, 7 registry), 79 contract cases across 12 contracts passed. Cargo.lock present. See source/verification/evidence/.

Acceptance: REVIEW — provenance explicitly reports source_state=unbound. The cause of the dirty source state is not established. Do not promote to revision-bound PASS. Run the gates in a fresh detached worktree and archive the resulting evidence. M02 implementation remains gated; design may proceed. Historical checkpoint findings remain preserved.

## M02-P01 corrected candidate

The original rejection below applies to the submitted draft. The corrected adapter is under review. M02-P02 remains held.

- Linux x86_64, Rust 1.90.0, source archive with local corrections. All six checkpoint gates passed, including 79 contract cases and 34 Rust tests. The optional FFmpeg lavfi test passed separately. No live RTSP or Darwin run was performed.
- The session creates its own queue. PCM storage is limited to the configured byte budget and at most 64 MiB per session. The calculation includes four frame equivalents outside the queue. Each independent ring has a separate 64 MiB cap. These limits exclude process overhead, FFmpeg and frames retained by consumers.
- Unix socket read deadlines and a 250 ms foreground cleanup budget cover FFmpeg stdout stalls. Process creation and reconnect backoff are separate. Use credential-free relay aliases. Only finite complete frames reset retry accounting.
- Float32 samples remain volatile. Host receipt never supplies capture time. The v1 wire contract remains unchanged. GNSS is optional.

## M01 acceptance and original M02-P01 review

M01 PASS: archived provenance identifies revision 112eb9875487142bdac188a06efc36d911c73c67, Darwin arm64, clean_tracked. All six gates exited zero; failed=0 blocked=0. M02 development authorized.

M02-P01 candidate REJECT (static review; not integrated). Preserve v1 schema and separate volatile Float32 PCM from capture timestamps. Required corrections:
- FFmpeg read_chunk ignores timeout; implement actual bounded read deadline and child cleanup, with stalled subprocess regression.
- FrameAssembler push_bytes accepts unbounded chunks; enforce explicit byte ceiling before allocation.
- IngestSession accepts external SyncSender without enforcing configured capacity; construct bounded channel internally.
- Reconnect success on spawn alone resets budget; require valid frame progress before reset and test repeated immediate EOF.
- Eight submitted tests, not nine. Add regressions for these defects and malformed source read lengths.
- Update local workspace lock entry without unrelated dependency upgrades; run all locked gates. No schema changes.
- Keep M02-P02 held until P01 passes. Gemini handoffs use plain-text source bundles, not ZIP.
