# 3. Event detection

**Goal:** flag hard braking (confirmed by a GPS speed drop), hard acceleration, sharp turns,
swerves, and bumps. Success: the app catches most of the brakes and turns logged by hand, and
nothing counts when the phone is shaken or dropped while parked.

**Already built (not covered here):** all five detectors, GPS confirmation in `DetectionPipeline`,
logging and upload of hard brakes and sharp turns.

## What's needed

1. **Keep the other three kinds:** `DriveController` drops hard acceleration, swerve, and bump
   (`case .hardAcceleration, .swerve, .bump: break`). Add `TripLogEvent` cases and records for them.
2. **Privacy rules for the new kinds** in `PrivacyTrimmer` (same 200 m start/end trim, hour
   rounding, random ids).
3. **Wire format:** add the kinds to `UploadDTO.swift` and the server's `dto.rs` / `events.rs`,
   plus plausibility limits for each.
4. **Sample motion trace:** attach a short car-frame g-force series (about 3 s around the peak, no
   location) to each event, so the hazard map can graph a sample event.
5. **Ground truth:** a labels file per real drive (time + kind, written by a passenger or right
   after the drive). A scoring test replays the log and reports hits, misses, and false alarms per
   kind.
6. **Parked abuse test:** shake, drop, and pick up the phone while parked, record it, and assert
   zero events in a replay test.
7. **Threshold tuning** from the scoring results. Write down the final numbers in
   `docs/SENSORS.md`.

## Files to touch

- `Domain/ValueObjects/TripLogEvent.swift` (+ new record types), `Domain/Services/PrivacyTrimmer.swift`
- `Application/UseCases/DriveController.swift`
- `Infrastructure/Networking/UploadDTO.swift`, `server/crates/api/src/dto.rs`, `server/crates/domain/src/events.rs`
- `Packages/RoadSenseSensors/Tests/`: labeled replay scoring
