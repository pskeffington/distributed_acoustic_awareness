# DASAS source tree (v0.1.0, M00/M01 candidate)

Distributed Acoustic Situational Awareness System. This tree contains the M01 canonical data contracts and the deterministic sensor registry. It contains no hardware adapters, no DSP, no network services, and no persistence.

Status: PENDING_LOCAL_VERIFICATION. See `../STATUS.md` and `../CHECKPOINT_REPORT.md`.

## Layout

- `Cargo.toml`: workspace (members: `crates/core_contracts`, `crates/sensor_registry`).
- `crates/core_contracts`: strongly typed v1 contracts, validation, and typed errors.
- `crates/sensor_registry`: deterministic in-memory registry bound to one site.
- `schemas/`: hand-authored JSON Schema 2020-12 documents for the 12 v1 contracts.
- `tests/synthetic/`: synthetic base documents (`base/`) and the shared case matrix (`cases.json`).
- `verification/contract_checker.py`: independent Python checker (JSON Schema subset validator, self-tests, case matrix execution).
- `verification/run_checkpoint_checks.sh`: runs the checker and each Cargo gate that is available, recording `NOT_EXECUTED` for missing tools.

## Verify on a Rust host

```bash
bash verification/run_checkpoint_checks.sh
cargo fmt --all
cargo generate-lockfile
bash verification/run_checkpoint_checks.sh
```

Commit the generated `Cargo.lock`. The gate runner exits 0 only when every gate executes and passes.

## Documentation

- `../documentation/ARCHITECTURE.md`: layering and decisions.
- `../documentation/ENGINEERING_SCHEMA.md`: field-level contract specification with units, requirements and provenance.
- `../documentation/ROADMAP.md`: milestone plan and prerequisites.
