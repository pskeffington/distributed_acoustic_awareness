# DASAS v0.1.0 checkpoint status

## Latest live acquisition run — 2026-12-25

A concurrent live acquisition harness ran against all four configured RTSP streams and exited 0. All four streams decoded valid mono 48 kHz PCM. First frames arrived in approximately 1.25 seconds. The run reported no timeouts, invalid frames, drops, or reconnects.

**Scope:** this demonstrates concurrent acquisition and valid PCM output for this run. No reconnect occurred naturally, so reconnect recovery remains untested. The reported `live.log` was not found in the repository branch when this status was updated; archive it with revision and environment metadata before treating this run as revision-bound evidence.

## Current gate and next actions

M02-P01 corrected candidate remains under review. M02-P02 remains held.

1. Add the live run log to `source/verification/evidence/live.log` (or the established evidence path) and record the tested commit, working-tree state, host/OS/toolchain, exact command, and exit status.
2. Run a controlled RTSP interruption/recovery test. Verify that the process resumes valid frame progress, respects retry/backoff limits, and does not leak child processes or accumulate stale frames. Record this separately; the no-reconnect run above is not evidence for recovery.
3. Re-run the locked M02-P01 gates on the exact revision being accepted and archive the results.
4. Accept M02-P01 only after evidence and review agree; then release the M02-P02 hold.

## M02-P01 corrected candidate

The original rejection below applies to the submitted draft. The corrected adapter is under review. M02-P02 remains held.

- Linux x86_64, Rust 1.90.0, source archive with local corrections. All six checkpoint gates passed, including 79 contract cases and 34 Rust tests. The optional FFmpeg lavfi test passed separately. At the time of that verification, no live RTSP or Darwin run had been performed; the later live run is recorded above.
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

## Native verification update — 2026-12-25

Evidence archive commit: 3a057c6613728d71b367908b60e40e1c0e462821. Reported execution revision: 618b88a8e489238b7516c1c01a412ab5731fe2fe. Git comparison confirms only evidence files changed between these commits.

Darwin arm64, Rust/Cargo 1.100.1: G0–G5 all exit zero, 17 Rust tests passed (7 core, 3 matrix, 7 registry), 79 contract cases across 12 contracts passed. Cargo.lock present. See source/verification/evidence/.

Acceptance: REVIEW — provenance explicitly reports source_state=unbound. The cause of the dirty source state is not established. Do not promote to revision-bound PASS. Run the gates in a fresh detached worktree and archive the resulting evidence. M02 implementation remains gated; design may proceed. Historical checkpoint findings remain preserved.

## Historical checkpoint record

Historical state at this checkpoint: M00 documents drafted; dependency lock pending. M01 PENDING_LOCAL_VERIFICATION (not passed). M02 to M14 HELD.

## Acceptance evidence obtained in this environment

| Gate | Command | Result | Evidence |
|---|---|---|---|
| G0 | `python3 verification/contract_checker.py` | exit 0; 79 of 79 cases, 12 of 12 base documents, 11 of 11 self-tests, 12 of 12 coverage checks, subset enforced, digest fixture verified | test-results/10_contract_checker.log |
| Lexical | delimiter balance over 10 Rust files | pass; lexical only, not a compile | test-results/20_rust_delimiter_balance.log |
| G1 | `cargo fmt --all -- --check` | NOT_EXECUTED (cargo absent) | test-results/gate_summary.txt |
| G2 | `cargo check --workspace --locked` | NOT_EXECUTED (cargo absent) | test-results/gate_summary.txt |
| G3 | `cargo clippy --workspace --all-targets --locked -- -D warnings` | NOT_EXECUTED (cargo absent) | test-results/gate_summary.txt |
| G4 | `cargo test --workspace --locked` | NOT_EXECUTED (cargo absent) | test-results/gate_summary.txt |
| G5 | `cargo build --workspace --release --locked` | NOT_EXECUTED (cargo absent) | test-results/gate_summary.txt |
| L | `Cargo.lock` generation | NOT_EXECUTED; lockfile absent; crates index unresolvable from this host | test-results/00_toolchain.log |

Environment: Linux with Python 3.12.3, zip, unzip and sha256sum. No Rust toolchain. No DNS resolution for the crates index.

## Historical defect and risk register

The statuses below are preserved from the earlier checkpoint and are not a current summary of the later M02-P01 verification above.

| ID | Severity | Item | Status |
|---|---|---|---|
| R-01 | High | Rust sources have never been compiled, linted or tested | Open; execute `verification/run_checkpoint_checks.sh` on a Rust host |
| R-02 | Medium | rustfmt conformance not verified; formatting diffs are expected | Open; run `cargo fmt --all` before G1 |
| R-03 | High | `Cargo.lock` absent; `--locked` gates cannot run | Open; generate and commit on a registry-enabled host |
| R-04 | High | Prototype sources (`dsp_engine`, `localization`, `api_gateway`, `sql/migrations`, `deployment`) were not present in uploads at this checkpoint | Open; prior register items DEF-005 to DEF-008 describe those files and are unverified here |
| R-05 | Medium | Prior draft listed `dsp_engine`, `localization` and `api_gateway` as workspace members without sources | Resolved by removal from workspace; restore when sources are supplied |
| R-06 | Medium | Prior draft pinned unused dependencies (`sqlx`, `axum`, `rustfft`, `nalgebra`, `schemars`, `uuid`, `tracing`) with unverified versions | Resolved by removal; reintroduce per milestone with verified versions |
| R-07 | Low | Prior draft asserted a license in workspace metadata | Resolved by removal; license selection is an owner decision |
| R-08 | Medium | Schema and Rust parity depends on the shared case matrix, which has not yet run in Rust | Open until G4 passes |
| S-01 | High | Spec defect 1: GCC-PHAT delay sign contradiction | Open; M05 |
| S-02 | High | Spec defect 2: 3D solver accepts too few sensors | Partially addressed: contract requires at least 4 sensors for an estimated position; solver open until M07 |
| S-03 | High | Spec defect 3: convergence treated as correctness | Open; M07 |
| S-04 | Medium | Spec defect 4: dependency versions unverified | Open until lock generated |
| S-05 | High | Spec defect 5: API lacks authentication and persistence | Open; M09 |
| S-06 | Medium | Spec defect 6: numerical input validation | Partially addressed in contracts (non-finite and range checks); processing inputs open |
| S-07 | Medium | Spec defect 7: Rust structures versus database contracts | Partially addressed; no database schema exists yet |

## Scope of this checkpoint

Included: contracts (12), registry (deterministic, site-bound), schemas (12), synthetic fixtures, checker, gate runner, documentation.

Excluded from that checkpoint: integrated hardware adapters, DSP, classifier, localization solver, persistence, API, dashboard, and production live camera integration. The later four-stream acquisition run is a separate harness result, not an accepted integrated feature.
