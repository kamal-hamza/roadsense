# 4. Hotspot finder

**Goal:** move each uploaded event onto the right road, then group events from many drivers at the
same spot into a hotspot. Success: known tricky spots on the test routes show up as hotspots.

**Already built (not covered here):** upload API, de-duplication, rate limit, plausibility checks,
hard-brake voting (30 m radius, ±45° bearing, 5 drivers in 12 months → active), nightly demotion,
OSM road import, city crash import.

## What's needed

1. **Road snapping (map matching):** today the vote uses the raw middle of the trace. Add a
   `RoadMatcher` port (application crate) and a Valhalla adapter (infrastructure crate) that calls
   `trace_attributes` with the event's short trace. Output: OSM way id, direction of travel, and
   the snapped point. Run Valhalla in `server/compose.yaml` with the Seattle extract.
2. **Fallback** when Valhalla is down or the match is poor: nearest drivable way from the imported
   OSM table with a heading check (PostGIS), or keep the event as unmatched.
3. **Group by road, not radius:** key clusters on (way id, direction, distance along the way in
   ~30 m buckets) so events on a parallel street or the other side of a divided road don't merge.
4. **All event kinds vote:** brakes, swerves, bumps, accelerations, and turns all add to the
   hotspot's per-kind counts (one vote per device per hotspot per kind). Activation stays on
   distinct drivers.
5. **Store less:** keep only the snapped point and kind per event. Drop the trace after matching
   (privacy goal: no trip can be rebuilt).
6. **Migration** for `way_id`, `direction`, `offset_m`, and per-kind counts on hotspots.
7. **Tests:** matcher fake in use-case tests; PostGIS integration test with two parallel roads;
   one Valhalla contract test behind a flag.

## Files to touch

- `server/crates/application/src/ports.rs`, `use_cases/process_events.rs`
- `server/crates/infrastructure/src/valhalla.rs` (new), `postgres.rs`, `server/migrations/0004_*.sql`
- `server/crates/domain/src/hotspot.rs`, `rules.rs`
- `server/compose.yaml`, `justfile` (Valhalla tiles recipe)
