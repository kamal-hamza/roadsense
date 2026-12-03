# 7. Heads-up alerts (stretch)

**Goal:** a short spoken warning as you approach a hotspot, with nothing on screen.

**Already built (not covered here):** on a planned route, `WarningEngine` + `WarningPolicy` (warn
at `max(150 m, speed × 7 s)`, heading within ±45°) and `SystemDriveAlerter` (speech, ducking,
vibration on calls, background notification).

## What's needed

The gap is drives with **no planned route**, which is every auto-recorded trip (feature 1).

1. **Nearby hotspots without a route:** fetch active hotspots around the car with the bbox endpoint
   (feature 6). Refetch when the car nears the edge of the cached area. Keep them in
   `HotspotCache` for dead zones.
2. **Heading-based lookahead** (Domain, pure): instead of projecting onto a route, pick hotspots
   ahead within a cone (±30° of the GPS course), within the warning distance, and facing the same
   way (±45° bearing). Reuse `WarningPolicy` for distance.
3. **`AmbientAlertController`** (Application, pure like `DriveController`): takes fixes, returns
   `.announce` effects. One warning per hotspot per pass, with a cooldown so a loop doesn't repeat.
4. **Hook into auto trips:** `AutoTripUseCase` feeds snapshots to the controller and performs
   effects through the existing `DriveAlerting` port. No UI is shown.
5. **Background speech:** confirm `AVSpeechSynthesizer` speaks with the phone locked during a
   location-background session. If not, add the `audio` background mode.
6. **Setting:** reuse the existing warnings toggle. Log `warningShown` / `hotspotPassed` so the
   warned-vs-unwarned metric covers ambient drives too.
7. **Tests:** cone selection table tests; controller tests for cooldown and GPS loss; a simulated
   drive past a demo hotspot.
