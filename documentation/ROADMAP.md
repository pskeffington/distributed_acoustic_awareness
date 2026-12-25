# Roadmap and milestone status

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
