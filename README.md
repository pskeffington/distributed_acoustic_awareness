# Distributed Acoustic Situational Awareness System (DASAS)

Privacy-focused, vendor-independent acoustic situational awareness for networked camera microphones. UniFi Protect is the initial vendor integration. The system is being developed in Rust with versioned contracts and staged verification.

## Current development status

**M02-P01 audio acquisition is under review.** A recent concurrent live acquisition run against all four configured RTSP streams exited successfully. Each stream produced valid mono 48 kHz PCM; first frames arrived in approximately 1.25 seconds. The run recorded no timeouts, invalid frames, drops, or reconnects.

Because the run had no natural reconnect, it does **not** validate reconnect recovery. The reported `live.log` is not currently present in this branch, so this result is recorded here as a run report and is not yet revision-bound archived evidence.

See [STATUS.md](STATUS.md) for gate state, evidence requirements, known limitations, and the next engineering steps.

## Next gates

1. Archive the live acquisition log under `source/verification/evidence/` with the tested revision, environment, command, and exit status.
2. Run a controlled interruption/recovery test against the relay and verify that valid frame progress resumes within the configured retry policy.
3. Complete M02-P01 review and acceptance against its existing contracts and locked gates.
4. Keep M02-P02 held until M02-P01 is accepted.

Do not infer capture timestamps from host receipt time. Float32 PCM remains volatile, GNSS remains optional, and the v1 wire contract is unchanged.
