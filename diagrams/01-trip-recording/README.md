# 1. Trip recording (automatic)

**Goal:** a trip starts when the phone sees you're in a car, stops when you park, and records motion
and GPS in the background with the phone locked. Success: 9 out of 10 trips start and stop on their
own.

**Already built (not covered here):** `SensorRecorder`, `LiveSensorSource` with background location
sessions, `TripStateMachine` (tested, not wired in), crash-safe trip logs, recovery, upload queue.

## What's needed

1. **Low-power watcher** (SensorDevice): while idle, listen only to `CMMotionActivityManager`
   (automotive) and coarse location. No 50 Hz motion until a trip starts. Relaunch the app after
   it's terminated (significant location change or `CLMonitor`).
2. **"Always" location permission** flow: auto trips can't start from the background with
   "While Using". Explain why, then ask. Fall back to manual trips if it's refused.
3. **`AutoTripUseCase`** (Application): feeds activity and location into `TripStateMachine`. On
   `start` it opens a `TripLog` and starts the recorder. On `stop` it finishes the log, saves the
   `Trip`, and runs `UploadPendingEventsUseCase`.
4. **Route-less trips:** `DriveTripUseCase` needs a `TripPlan` today. Add a passive mode (or a
   small sibling use case) that logs events without a route or warnings.
5. **Settings toggle:** "Detect drives automatically" (off until permission is granted).
6. **Upload after stop** while still in the background: a short background task, or
   `BGProcessingTask` if it doesn't finish.
7. **Tests:** feed `TripStateMachine` replayed real logs (walk to car, drive, red lights, park).
   Device test: 10 locked-phone trips, count clean starts and stops.
8. **Battery:** measure drain per driving hour and per idle hour. Compare to a navigation app.

## Files to touch

- `SensorDevice/Sensors/`: new activity watcher behind a `SensorRecording` port
- `Application/UseCases/AutoTripUseCase.swift`
- `RoadSense/App/AppContainer.swift`: wire it, start it on launch if enabled
- `Presentation/Features/Settings/`: toggle and permission prompt
