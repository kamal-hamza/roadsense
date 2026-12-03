# AGENTS.md

Guidance for AI coding agents working in this repository.

> **Read [`CODING_GUIDELINES.md`](CODING_GUIDELINES.md) before writing code.** It
> holds the full rules, drawn from Apple's and Swift.org's guidance, plus this
> project's layered architecture. This file covers orientation and workflow. The
> guidelines win if the two disagree.
>
> **Working on sensors, trip recording, background location, event detection, or
> spoken alerts?** Read [`docs/SENSORS.md`](docs/SENSORS.md) first. It covers the
> chosen Apple APIs, the background and permission constraints, the algorithms,
> and the test strategy.

## Project

RoadSense is a native iOS app written in Swift with SwiftUI.

- **Bundle ID:** `com.hkamal.RoadSense` (tests: `com.hkamal.RoadSenseTests`)
- **Deployment target:** iOS 26.0, iPhone + iPad
- **Toolchain:** Xcode 27, Swift 6 language mode, strict concurrency
- **Architecture:** layered / Clean Architecture, one Swift module per layer, plus a
  self-contained sensor package (below)
- **Dependencies:** third-party packages are allowed. Prefer an Apple framework
  when it does the job. Add a package only to the layer (module) that needs it, in
  that package's `Package.swift`, never to the app target directly, and never to
  work around a layering error. No CocoaPods or Carthage. The Rust server adds
  crates to the one crate (layer) that needs them.

## Architecture (summary)

The full rules are in [`CODING_GUIDELINES.md` §1](CODING_GUIDELINES.md#1-architecture-layers).
Two local packages. Each module is a separate Swift target, so illegal references
fail to compile (like separate `.csproj` projects in .NET).

```
Packages/RoadSenseKit (the app's layers)
  Presentation ──► Application ──► Domain ◄── Application ◄── Infrastructure
   (frontend)       (use cases,    (Trip,                      (backend: trip
    SwiftUI, VMs     ports)         rules)                      storage, later network)

Packages/RoadSenseSensors (self-contained; knows nothing about trips or UI)
  SensorDevice ──► SensorRecording ──► SensorCore ◄── DriveSimulation
  (Core Motion/     (recorder +        (pure algorithms)  (synthetic drives)
   Location, logs)   ports)

RoadSense app target = composition root (like Program.cs): wires both together.

server/ (Rust): its own Cargo workspace, one crate per layer (domain, application, infrastructure, api).
  Shares no code with the app; the HTTP API is the only contract.
```

| Module | Path | Holds | May import |
|---|---|---|---|
| Domain | `Packages/RoadSenseKit/Sources/Domain` | `Trip`, domain errors | `Foundation`, `SensorCore` |
| Application | `.../RoadSenseKit/Sources/Application` | Use cases (`RecordTripUseCase`, ...), ports | `Domain`, `SensorCore`, `SensorRecording` |
| Infrastructure | `.../RoadSenseKit/Sources/Infrastructure` | Port implementations (trip storage) | `Application`, `Domain`, Apple frameworks except sensors |
| Presentation | `.../RoadSenseKit/Sources/Presentation` | SwiftUI views, `@Observable` view models | `Application`, `Domain`, `SensorCore`, `SensorRecording`, SwiftUI |
| SensorCore | `Packages/RoadSenseSensors/Sources/SensorCore` | Readings, vehicle frame estimator, event detectors, trip state machine | `Foundation` only |
| SensorRecording | `.../RoadSenseSensors/Sources/SensorRecording` | `SensorRecorder`, ports `SensorSource` / `SensorLogStore` / `LocationServices` | `SensorCore`, `Foundation` |
| SensorDevice | `.../RoadSenseSensors/Sources/SensorDevice` | Live/replay/simulated sensor sources, file sensor logs | Core Motion, Core Location, anything above |
| DriveSimulation | `.../RoadSenseSensors/Sources/DriveSimulation` | Synthetic drives for tests and the simulator | `SensorCore` |
| Composition root | `RoadSense/App` | `@main`, `AppContainer` | everything |

Non-negotiables:

- Dependencies point inward. **Presentation never imports Infrastructure.**
- Concrete Infrastructure and `SensorDevice` types are constructed **only** in
  `RoadSense/App/AppContainer.swift`. Nothing in RoadSenseKit imports `SensorDevice`,
  Core Motion, or Core Location.
- **RoadSenseSensors stays self-contained.** It never imports RoadSenseKit and has
  no notion of trips, storage, or UI. `RecordTripUseCase` turns its
  `RecordingSummary` into a `Trip`.
- SensorCore, SensorRecording, and DriveSimulation stay pure (Foundation only), so
  `just test-sensors` runs on the Mac in under a second. Apple sensor code goes in
  SensorDevice, wrapped in `#if os(iOS)`.
- Never add a `Package.swift` dependency to get around a layering error. Move the
  code, or add a port.
- Build features inside-out: Domain → Application (port + use case) →
  Infrastructure → Presentation → wire in `AppContainer` → tests per layer.
  The **Plan** feature (location access → destination search → route choice) shows
  every step: `LocationServices` port, `SearchPlacesUseCase` / `PlanRouteUseCase`,
  MapKit adapters in `Infrastructure/Services/`, `Features/Plan/`, `AppContainer`.
- **Frontend and backend stay separate.** The app's Domain models only what the app
  does. Server rules (votes, consensus, hotspot activation and classification) live
  only in `server/`. Wire-format DTOs live only in `Infrastructure/Networking/`
  (app) and the server's API crate, never in Domain. See
  [`CODING_GUIDELINES.md` §1.8](CODING_GUIDELINES.md#18-the-backend-server-server).

## Tooling

- **mise installs tools, and only tools.** `mise.toml` pins `just`, `swiftformat`,
  `swiftlint`, `xcbeautify`, `rust`, and `d2` (diagrams). Run `mise install` once. Add new CLI tools there,
  not through Homebrew. Don't define mise tasks.
- **just runs commands.** Every project command is a recipe in `justfile`. Use the
  recipes rather than calling `xcodebuild` by hand. CI runs the same recipes.
- Xcode is not managed by mise.

If a tool shows "command not found", the shell doesn't have mise activated. Run
recipes as `mise exec -- just <recipe>`.

| Command           | What it does                                            |
| ----------------- | ------------------------------------------------------- |
| `just`            | List recipes                                            |
| `just build`      | Render the diagrams, then build for the iOS Simulator   |
| `just test`       | Run all tests (both packages + app) on the Simulator    |
| `just test-sensors` | Run the sensor package's tests on the Mac with `swift test` (fast) |
| `just run`        | Build, install, and launch the app in the Simulator     |
| `just screenshot` | Screenshot the booted simulator to `/tmp/roadsense.png` |
| `just lint`       | `swiftformat --lint` + `swiftlint --strict` (incl. layer guards) |
| `just format`     | Auto-format and apply SwiftLint autocorrections         |
| `just check`      | format + lint + test-sensors + test                     |
| `just clean`      | Delete `build/`                                         |
| `just server-db`  | Start local PostGIS in Docker (`server/compose.yaml`)   |
| `just server-run` | Run the Rust API server against PostGIS on :8080        |
| `just server-test` | Server unit + API tests (no database)                  |
| `just server-test-db` | Server PostGIS integration tests (starts the database) |
| `just server-lint` | `cargo fmt --check` + `clippy -D warnings`             |
| `just server-share` | Share the running server over Tailscale; prints its HTTPS address |
| `just server-unshare` | Stop sharing over Tailscale                          |
| `just server-import-osm` | Import Seattle's OpenStreetMap roads (hotspot types, crash directions) |
| `just server-import-collisions` | Import Seattle's rear-end crash records as hotspots (needs the roads) |
| `just diagrams`   | Render the D2 diagrams in `diagrams/` to SVG (also run by `build` and `check`) |
| `just open`       | Open the project in Xcode                               |

Environment overrides:

- `SIMULATOR="iPhone 17"`: simulator name (default `iPhone 18 Pro`)
- `DESTINATION="id=<udid>"`: full xcodebuild destination; takes precedence over `SIMULATOR`
- `CONFIGURATION=Release`: build configuration (default `Debug`)

Build output goes to `build/DerivedData` (gitignored).

### Verifying changes

Before you call a change done:

1. `just check` passes: format, lint (including architecture guards), and all tests.
2. The build has zero compiler warnings.
3. For UI changes, run `just run`, then `just screenshot`, and look at the image.
   This machine may not have Simulator.app, so the simulator can run headless.
   Screenshots still work.
   - Debug-only launch hooks let you reach screens without tapping:
     - `xcrun simctl launch booted com.hkamal.RoadSense -autoStartRecording` opens
       Settings → Sensor Recording and starts recording. In the simulator, sensors
       come from a simulated drive (`SimulatedSensorSource`).
     - `... -searchDestination "Space Needle"` runs a destination search on launch.
       One match goes straight to the route choice screen. Add `-autoCheckHazards`
       to continue to the hazards list with the best route, and `-autoStartDrive
       -skipNotificationPrompt` to start driving it. In the simulator the
       simulated car drives the planned route (about 30 mph) and stops at the end.
     - `-backendOffline` makes the demo backend (hotspots and uploads) act
       unreachable, to see the saved-hotspots and "no hazard data" screens and
       the upload retry queue.
   - In the simulator, location comes from `SimulatedLocationServices` (always
     allowed, downtown Seattle). Place search and directions use real MapKit.
     Debug builds talk to the Rust server at `http://localhost:8080`
     (`ROADSENSE_API_BASE_URL`); start it with `just server-run`. Without it,
     lookups fall back to saved hotspots. `-demoBackend` uses the demo services
     instead (no server needed). Release builds use the hosted server on Render
     (`https://roadsense-3dfs.onrender.com`, Supabase database); `.github/workflows/keep-alive.yml`
     pings its `/health` every 10 minutes so it doesn't sleep.
4. To test on a real iPhone against the local server, use Tailscale (works on Wi-Fi and cellular):
   install the Tailscale app on the Mac and the iPhone, sign both in to the same account, and enable
   MagicDNS and HTTPS certificates in the Tailscale admin console (DNS page). Then `just server-run`,
   `just server-share` in another terminal, and on the phone paste the printed address into
   Settings > Debug > Server, tap Save, and reopen the app. Keep the Mac awake while driving.
5. When working on sensor algorithms, iterate with `just test-sensors`. Add test
   cases using `SyntheticDrive` (known physics) or replayed real logs (`ReplaySensorSource`).
6. Go through the checklist in [`CODING_GUIDELINES.md` §10](CODING_GUIDELINES.md#10-checklist-before-finishing).

## Layout

```
RoadSense.xcodeproj/             Xcode project + shared `RoadSense` scheme (runs all test targets)
RoadSense/                       App target = composition root
  App/RoadSenseApp.swift         @main entry point
  App/AppContainer.swift         Wires everything (only place that creates concrete types)
  Info.plist                     Only keys with no build setting (UIBackgroundModes, file sharing)
  Resources/Assets.xcassets      App icon, accent color
RoadSenseTests/                  Composition-root smoke tests
Packages/RoadSenseKit/           The app's layers, one module each
  Sources/Domain/                Entities/, ValueObjects/, Services/ (route, hotspot, warning logic), Errors/
  Sources/Application/           Ports/, UseCases/ (route planning, trip recording, trip list)
  Sources/Infrastructure/        Persistence/ (FileTripRepository), Repositories/, Services/ (MapKit)
  Sources/Presentation/          Features/{Plan,Trips,Settings,Recording}/, Shared/, Composition/
  Tests/<Layer>Tests/            One Swift Testing target per layer
Packages/RoadSenseSensors/       Self-contained sensor package
  Sources/SensorCore/            Readings/, Detection/ (frame estimator, detectors, pipeline), Trips/
  Sources/SensorRecording/       SensorRecorder, Ports/
  Sources/SensorDevice/          Sensors/ (live, replay, simulated sources; location services), Logging/ (JSONL sensor logs)
  Sources/DriveSimulation/       SyntheticDrive, DriveSegment, PhoneOrientation
  Tests/Sensor*Tests/            Run on the Mac (`just test-sensors`) and in the simulator
.github/workflows/ci.yml         CI: lint, release build, tests
.github/workflows/keep-alive.yml Pings the hosted server every 10 minutes
mise.toml                        Tool versions (only)
justfile                         Project commands
.swiftformat, .swiftlint.yml     Formatter/linter config (+ architecture guard rules)
CODING_GUIDELINES.md             Coding rules: read before writing code
docs/SENSORS.md                  Sensor/background/event-detection design (Apple-docs based)
diagrams/                        One folder per capstone feature: README (remaining work), D2 sources, SVGs
```

## Rules and gotchas

- **Don't edit `project.pbxproj` to add files.** `RoadSense/` and `RoadSenseTests/`
  are file-system synchronized groups, and SwiftPM picks up any file under
  `Packages/*/Sources/<Module>/` automatically. Only touch the project
  file for build settings, new targets, or linking package products, and keep
  edits minimal.
- **New package test targets** must also be added to the `RoadSense` scheme's
  `<Testables>` (`RoadSense.xcodeproj/xcshareddata/xcschemes/RoadSense.xcscheme`),
  or `just test` won't run them.
- **Concurrency defaults differ by layer.** The app target and Presentation are
  `MainActor` by default. Everything else (including the whole sensor package) is
  nonisolated and must be `Sendable`. Callbacks handed to Core Motion must be
  built outside actors and marked `@Sendable` (see `LiveSensorSource`), or they
  trap at runtime. See [`CODING_GUIDELINES.md` §4](CODING_GUIDELINES.md#4-concurrency).
- **Info.plist is mostly generated** (`GENERATE_INFOPLIST_FILE = YES`). Add keys as
  `INFOPLIST_KEY_*` build settings on the app target (both Debug and Release), e.g.
  the existing `INFOPLIST_KEY_NSMotionUsageDescription`. Only keys that have no
  build setting go in `RoadSense/Info.plist` (currently `UIBackgroundModes` and
  `UIFileSharingEnabled`). That file is excluded from resource copying in the
  project; keep it that way.
- **Both packages must also build for macOS.** Editors like Zed use sourcekit-lsp,
  which builds packages for the Mac. If a package stops building there, every file
  shows "No such module" and completions stop working. Keep `.macOS(.v26)` in both
  `Package.swift` files, wrap iOS-only APIs in `#if os(iOS)`, and check with
  `swift build` inside the package. Files in the app target (`RoadSense/`,
  `RoadSenseTests/`) aren't in a package, so the editor can't resolve their imports.
  Xcode is the source of truth for those.
- **Sensors need a real iPhone.** The simulator has no motion sensors, so it runs a
  simulated drive. Background recording behavior can only be checked on a device.
- **Entitlements and capabilities** (background location, push, etc.) need a
  `.entitlements` file plus `CODE_SIGN_ENTITLEMENTS`. Tell the user when a change
  needs Apple Developer portal setup.
- **Code signing:** automatic, no `DEVELOPMENT_TEAM` committed. Simulator builds
  don't need a team. Don't hardcode a team ID.
- **Comment like a human.** Put a short one-line `//` comment above non-obvious
  code (math, thresholds, workarounds, concurrency rules) and above groups of lines
  that do one step together. Don't narrate the obvious. No paragraph comments,
  banner blocks, or ASCII diagrams in code; put long explanations in `docs/`. Keep comments accurate when
  you change code. See [`CODING_GUIDELINES.md` §9.1](CODING_GUIDELINES.md#91-inline-comments).
- **Formatting** is owned by SwiftFormat. It also rewrites test names into raw
  identifiers (`` `does the thing` ``). Run `just format` rather than fighting it.
- **CI** runs on the `xcode-27` GitHub runner and picks the first available iPhone
  simulator, so don't depend on a specific device name in tests.
