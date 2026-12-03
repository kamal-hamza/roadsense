# 6. Hazard map

**Goal:** a map of hotspot pins. Tapping one shows its label, how many events happened there, why
it was flagged, and a graph of a sample event. Never shown while driving.

**Already built (not covered here):** route hotspot lookup (`POST /v1/routes/hotspots`), the
hazard list on the planning flow, MapKit route map, Swift Charts in `SignalChart`.

## What's needed

### Server
1. **`GET /v1/hotspots?bbox=minLon,minLat,maxLon,maxLat`**: active hotspots in view (id, kind,
   coordinate, bearing, driver count, event count). Cap the result size; PostGIS `&&` on the GiST
   index.
2. **`GET /v1/hotspots/{id}`**: label, reason (feature 5), per-kind counts, first and last seen
   (month only), and one sample event's g-trace (feature 3). No device ids or exact times.
3. Use cases `BrowseHotspots` and `GetHotspotDetail`, DTOs in `dto.rs`, API tests.

### App
4. **Port** `HotspotMapService` (Application) with `hotspots(in: Region)` and `detail(id:)`.
5. **Use cases** `BrowseHotspotsUseCase` (debounced, caches the last region) and
   `GetHotspotDetailUseCase`.
6. **Adapter** `HTTPHotspotMapService` + DTOs in `Infrastructure/Networking/`.
7. **Screen** `Features/Map/`: a new Map tab. MapKit `Map` with `Annotation` pins colored by kind,
   clustered when zoomed out. Reload on `onMapCameraChange(frequency: .onEnd)`.
8. **Detail sheet:** label, reason, counts by kind, and a Swift Charts line of the sample event
   (forward / sideways / vertical g).
9. **States:** loading, empty area, offline (show cached pins with a note).
10. Wire in `AppContainer` and `AppDependencies`; demo service for `-demoBackend`.
11. **Tests:** view model tests with a fake port; screenshot check with `just run`.
