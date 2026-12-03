//! Hotspots: places where many different drivers brake hard, or the city recorded many crashes, going one way.

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::geo::{Bearing, Coordinate};

/// What makes a hotspot dangerous: from the road shape around it, or from what drivers report there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotspotKind {
    SharpCurve,
    ShortMerge,
    SuddenStop,
    /// Mostly bumps: potholes, broken pavement, rail crossings.
    BadRoad,
    /// Mostly swerves: something in the road drivers steer around.
    Swerving,
}

/// Candidates collect votes but are never shown to drivers; active ones are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotspotStatus {
    Candidate,
    Active,
}

/// Where a hotspot came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotspotSource {
    /// Hard brakes from RoadSense drivers. Shown once enough different drivers agree.
    Drivers,
    /// The city's collision records, with how many crashes were reported there. Shown without driver votes.
    CityCollisions { crashes: u32 },
}

impl HotspotSource {
    /// Whether the hotspot only counts once enough drivers have voted for it.
    pub fn needs_votes(&self) -> bool {
        matches!(self, Self::Drivers)
    }
}

/// A place and direction of travel where drivers brake hard.
#[derive(Debug, Clone, PartialEq)]
pub struct Hotspot {
    pub id: Uuid,
    /// The label shown to drivers. Starts as the road shape; the mix of reports can change it.
    pub kind: HotspotKind,
    /// What the map says the road does here (curve, merge, or neither), fixed when the hotspot is created.
    pub road_shape: HotspotKind,
    /// Why it has its label, e.g. "Bumps from 6 drivers (75% of reports)". `None` until drivers vote on it.
    pub reason: Option<String>,
    pub status: HotspotStatus,
    pub location: Coordinate,
    /// The direction of travel it applies to; the same spot can be harmless the other way.
    pub bearing: Bearing,
    pub created_at: DateTime<Utc>,
    /// Too many drivers said its warning wasn't helpful; someone should check it (road fixed? bad data?).
    pub flagged_for_review: bool,
    pub source: HotspotSource,
}

impl Hotspot {
    /// A new candidate hotspot at a reported event, labeled by the road shape `kind` until votes say otherwise.
    pub fn candidate(location: Coordinate, bearing: Bearing, kind: HotspotKind, now: DateTime<Utc>) -> Self {
        Self {
            id: Uuid::new_v4(),
            kind,
            road_shape: kind,
            reason: None,
            status: HotspotStatus::Candidate,
            location,
            bearing,
            created_at: now,
            flagged_for_review: false,
            source: HotspotSource::Drivers,
        }
    }

    /// An active hotspot from the city's collision records, where `crashes` crashes were reported.
    pub fn from_collisions(
        location: Coordinate,
        bearing: Bearing,
        kind: HotspotKind,
        crashes: u32,
        now: DateTime<Utc>,
    ) -> Self {
        Self {
            status: HotspotStatus::Active,
            source: HotspotSource::CityCollisions { crashes },
            ..Self::candidate(location, bearing, kind, now)
        }
    }
}

/// A hotspot with how many different drivers flagged it in the consensus window.
#[derive(Debug, Clone, PartialEq)]
pub struct CountedHotspot {
    pub hotspot: Hotspot,
    pub driver_count: u32,
}

/// A hotspot placed on a driver's route.
#[derive(Debug, Clone, PartialEq)]
pub struct RouteHotspot {
    pub hotspot: Hotspot,
    pub driver_count: u32,
    /// Meters from the route's start to the hotspot.
    pub distance_along_route: f64,
}
