# 0. Architecture overview

The whole project on one page: the iOS app's two Swift packages and its composition root, the Rust server's
crates, the database, and the outside data and services.

- **Solid arrows** are "depends on" (module imports). They always point inward: Presentation and
  Infrastructure depend on Application, which depends on Domain. The same holds in the server's crates.
- **Dashed arrows** are data at runtime: sensor reads, MapKit calls, speech, local storage, the HTTPS API
  between the app and the server, SQL, and the OpenStreetMap and crash-record imports.
- The yellow box is the app's composition root (`RoadSense/App/AppContainer.swift`), the only place that
  builds concrete types. The server's composition root is in the `api` crate.
- `RoadSenseSensors` knows nothing about trips, storage, or UI. `RoadSenseKit` uses its pure modules
  (`SensorCore`, `SensorRecording`); only the composition root touches `SensorDevice`.

The full rules are in [`CODING_GUIDELINES.md` §1](../../CODING_GUIDELINES.md#1-architecture-layers).
