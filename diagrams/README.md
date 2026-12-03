# Feature diagrams

One folder per feature from the capstone design doc (version 2). Each folder has:

- `README.md`: what's still needed to finish the feature (work that's already built is left out)
- `sequence.d2`: the core flow, as a sequence diagram
- `architecture.d2`: where the pieces live, or the data pipeline

| # | Feature | Status in short |
|---|---|---|
| 0 | [Architecture overview](00-architecture/) | The whole project: app modules, server crates, database, outside services |
| 1 | [Trip recording](01-trip-recording/) | Recording works from the Drive flow; automatic start/stop isn't wired in |
| 2 | [Phone position fix](02-phone-position-fix/) | Algorithm built; needs real-drive validation |
| 3 | [Event detection](03-event-detection/) | All 5 detectors built; only brakes and turns are logged and uploaded |
| 4 | [Hotspot finder](04-hotspot-finder/) | Brake voting works; no road snapping, other event kinds ignored |
| 5 | [Hazard labels](05-hazard-labels/) | 3 labels from road shape; event mix, traffic, and reasons missing |
| 6 | [Hazard map](06-hazard-map/) | Not started |
| 7 | [Heads-up alerts](07-heads-up-alerts/) (stretch) | Works on planned routes; not on auto-recorded drives |

## Diagram key

Green boxes are new work. Grey boxes already exist. Blue dashed boxes are outside systems.

## Rendering

Diagrams use [D2](https://d2lang.com). It's pinned in `mise.toml`.

```sh
just diagrams          # renders every .d2 file to an .svg next to it (`just build` and `just check` run it too)
d2 --watch diagrams/06-hazard-map/sequence.d2   # live preview in the browser
```
