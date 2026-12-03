# 2. Phone position fix

**Goal:** work out the car's forward, sideways, and up axes from gravity and GPS, so events are
found with the phone in a mount, a cupholder, or a pocket.

**Already built (not covered here):** `VehicleFrameEstimator` (gravity → up, yaw around gravity,
forward axis learned from GPS speed changes, reset when the phone moves) and synthetic tests for 4
placements.

## What's needed

1. **Real-drive fixtures:** record the same route with the phone in a mount, cupholder, pocket,
   and loose on the seat. Commit short trimmed logs as test resources (no home or work ends).
2. **Replay tests:** run each fixture through `ReplaySensorSource` → `DetectionPipeline` and assert
   the learned forward axis matches the car's (within ~15°) and the time to settle.
3. **Settle-time budget:** measure how long after the trip starts (or after a reset) the frame is
   usable. Events before that are dropped today. Decide if that's acceptable or if a faster first
   guess is needed (for example, assume forward from the first GPS speed-up).
4. **Low-confidence events:** pass `VehicleMotion.confidence` through to the event and drop or
   down-weight low-confidence events before upload.
5. **Debug view:** show frame state (settling, settled, reset) on the Sensor Recording screen so
   placement tests can be checked on the spot.
6. **Results write-up:** a per-placement table of events caught vs. hand-logged events.

## Files to touch

- `Packages/RoadSenseSensors/Tests/SensorCoreTests/`: fixture-based tests
- `SensorCore/Detection/VehicleFrameEstimator.swift`: tuning only
- `SensorCore/Detection/DrivingEvent.swift`: carry confidence
- `Presentation/Features/Recording/`: frame state indicator
