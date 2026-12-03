# 5. Hazard labels

**Goal:** name each hotspot from its mix of events and the road shape (mostly hard turns on a bend
= tight curve, mostly bumps = bad road), adjust for how busy the road is, and record why.

**Already built (not covered here):** `Classifier` in `classify.rs` picks `sharpCurve`,
`shortMerge`, or `suddenStop` from OSM road shape. Curve votes can relabel a sudden stop as a curve.

## What's needed

1. **Event mix input:** use the per-kind counts from the hotspot finder (feature 4) as shares
   (brake %, turn %, swerve %, bump %).
2. **Label rules** (pure, domain crate). Starting table, to tune with data:

   | Mix | Road shape | Label |
   |---|---|---|
   | mostly turns | bend (small radius) | Tight curve |
   | mostly brakes | ramp or lane drop nearby | Short merge |
   | mostly brakes | straight / signal | Sudden stops |
   | mostly swerves | any | Obstacle / swerving |
   | mostly bumps | any | Bad road surface |
   | no clear majority | any | Mixed hazard |

3. **Busy-road adjustment:** a busy road gets more events just from traffic. Score each hotspot
   as events per estimated passes. Use Seattle's published traffic counts where available, and an
   OSM road-class estimate otherwise. Only hotspots above a rate threshold get a label shown.
4. **Reason record:** store the deciding facts with the label (for example, "72% sharp turns, 40 m
   radius bend, 9 drivers"). The hazard map shows this as "why it was flagged".
5. **Relabel** when counts change (on vote) and in the nightly job.
6. **New kinds end to end:** server `HotspotKind`, `dto.rs`, app `RouteHotspotsDTO`, `Hotspot.Kind`,
   `HotspotKind+Display` (names, icons, spoken phrases).
7. **Tests:** table-driven domain tests per row; one integration test that a bend with turn votes
   ends up "Tight curve".

## Files to touch

- `server/crates/domain/src/classify.rs`, `hotspot.rs`, new `exposure.rs`
- `server/crates/application/src/use_cases/process_events.rs`, `demote_stale_hotspots.rs`
- `server/crates/infrastructure/src/` (traffic counts importer)
- App: `Domain/Entities/Hotspot.swift`, `Infrastructure/Networking/RouteHotspotsDTO.swift`, `Presentation/Shared/HotspotKind+Display.swift`
