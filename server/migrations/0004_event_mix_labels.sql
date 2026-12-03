-- Hotspots are labeled from the mix of what drivers report (brakes, accelerations, swerves, bumps, turns) as
-- well as the road shape. Votes gain a kind; a driver can vote once per kind at each hotspot.
ALTER TABLE hotspots DROP CONSTRAINT hotspots_kind_check;
ALTER TABLE hotspots ADD CONSTRAINT hotspots_kind_check
    CHECK (kind IN ('sharp_curve', 'short_merge', 'sudden_stop', 'bad_road', 'swerving'));
-- What the map says the road does there, fixed at creation. Existing labels all came from it (or from curve
-- votes, which only confirm a bend).
ALTER TABLE hotspots
    ADD COLUMN road_shape text NOT NULL DEFAULT 'sudden_stop'
        CHECK (road_shape IN ('sharp_curve', 'short_merge', 'sudden_stop')),
    ADD COLUMN reason text;
UPDATE hotspots SET road_shape = kind;

ALTER TABLE votes
    ADD COLUMN kind text NOT NULL DEFAULT 'hard_brake'
        CHECK (kind IN ('hard_brake', 'hard_acceleration', 'swerve', 'bump'));
ALTER TABLE votes DROP CONSTRAINT votes_pkey;
ALTER TABLE votes ADD PRIMARY KEY (device_id, hotspot_id, kind);
