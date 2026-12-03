//! Naming a hotspot from its mix of reports and the road shape (capstone plan, "Hazard labels"): mostly hard
//! turns = tight curve, mostly bumps = bad road, mostly swerves = something in the road. Otherwise the road
//! shape decides.

use crate::hotspot::HotspotKind;

/// What drivers reported at a hotspot that counts toward its label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VoteKind {
    HardBrake,
    HardAcceleration,
    Swerve,
    Bump,
}

/// Distinct drivers per kind of report at one hotspot, within the consensus window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VoteCounts {
    /// Different drivers across brakes, accelerations, swerves, and bumps: what activates a hotspot.
    pub drivers: u32,
    pub hard_brakes: u32,
    pub hard_accelerations: u32,
    pub swerves: u32,
    pub bumps: u32,
    /// Drivers who cornered hard through it while staying on one road (curve votes).
    pub sharp_turns: u32,
}

impl VoteCounts {
    /// Every report, counting a driver once per kind.
    pub fn total(&self) -> u32 {
        self.hard_brakes + self.hard_accelerations + self.swerves + self.bumps + self.sharp_turns
    }
}

/// A label and the facts that decided it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub kind: HotspotKind,
    pub reason: String,
}

/// When reports outweigh the road shape. Starting values, to tune with real data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HazardLabels {
    /// A kind of report needs this many different drivers before it can name a hotspot (the consensus).
    pub minimum_drivers: u32,
    /// ...and at least this share of all reports there.
    pub majority_share: f64,
}

impl Default for HazardLabels {
    fn default() -> Self {
        Self {
            minimum_drivers: 5,
            majority_share: 0.5,
        }
    }
}

impl HazardLabels {
    pub fn label(&self, road_shape: HotspotKind, counts: &VoteCounts) -> Label {
        let total = counts.total();
        let share = |count: u32| {
            if total == 0 {
                0.0
            } else {
                f64::from(count) / f64::from(total)
            }
        };
        let percent = |count: u32| (share(count) * 100.0).round();
        let leads = |count: u32| count >= self.minimum_drivers && share(count) >= self.majority_share;

        if leads(counts.bumps) {
            return Label {
                kind: HotspotKind::BadRoad,
                reason: format!(
                    "Bumps from {} drivers ({}% of reports)",
                    counts.bumps,
                    percent(counts.bumps)
                ),
            };
        }
        if leads(counts.swerves) {
            return Label {
                kind: HotspotKind::Swerving,
                reason: format!(
                    "Swerves from {} drivers ({}% of reports)",
                    counts.swerves,
                    percent(counts.swerves)
                ),
            };
        }
        // At a merge the ramp is the hazard, even if drivers also corner hard there.
        if leads(counts.sharp_turns) && road_shape != HotspotKind::ShortMerge {
            return Label {
                kind: HotspotKind::SharpCurve,
                reason: format!(
                    "Hard turns from {} drivers ({}% of reports)",
                    counts.sharp_turns,
                    percent(counts.sharp_turns)
                ),
            };
        }
        Label {
            kind: road_shape,
            reason: format!("{}. {}", shape_phrase(road_shape), most_reported(counts)),
        }
    }
}

fn shape_phrase(road_shape: HotspotKind) -> &'static str {
    match road_shape {
        HotspotKind::SharpCurve => "The road bends sharply here",
        HotspotKind::ShortMerge => "A ramp joins the road here",
        // Hotspots are only created with a road shape, so the last two can't happen; treat them as plain road.
        HotspotKind::SuddenStop | HotspotKind::BadRoad | HotspotKind::Swerving => "Traffic stops suddenly here",
    }
}

/// The kind most drivers reported, e.g. "Hard brakes from 7 drivers".
fn most_reported(counts: &VoteCounts) -> String {
    let kinds = [
        (counts.hard_brakes, "Hard brakes"),
        (counts.hard_accelerations, "Hard accelerations"),
        (counts.swerves, "Swerves"),
        (counts.bumps, "Bumps"),
        (counts.sharp_turns, "Hard turns"),
    ];
    // The first of equal counts wins, so brakes lead a tie.
    let (count, name) = kinds
        .into_iter()
        .rev()
        .max_by_key(|(count, _)| *count)
        .unwrap_or((0, "Hard brakes"));
    let drivers = if count == 1 { "driver" } else { "drivers" };
    format!("{name} from {count} {drivers}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(hard_brakes: u32, swerves: u32, bumps: u32, sharp_turns: u32) -> VoteCounts {
        VoteCounts {
            drivers: hard_brakes + swerves + bumps,
            hard_brakes,
            hard_accelerations: 0,
            swerves,
            bumps,
            sharp_turns,
        }
    }

    #[test]
    fn mostly_bumps_is_bad_road_whatever_the_shape() {
        let label = HazardLabels::default().label(HotspotKind::SharpCurve, &counts(2, 0, 6, 0));
        assert_eq!(label.kind, HotspotKind::BadRoad);
        assert_eq!(label.reason, "Bumps from 6 drivers (75% of reports)");
    }

    #[test]
    fn mostly_swerves_is_swerving() {
        let label = HazardLabels::default().label(HotspotKind::SuddenStop, &counts(3, 5, 0, 0));
        assert_eq!(label.kind, HotspotKind::Swerving);
    }

    #[test]
    fn mostly_turns_is_a_curve_except_at_a_merge() {
        let labels = HazardLabels::default();
        assert_eq!(
            labels.label(HotspotKind::SuddenStop, &counts(1, 0, 0, 5)).kind,
            HotspotKind::SharpCurve
        );
        assert_eq!(
            labels.label(HotspotKind::ShortMerge, &counts(1, 0, 0, 5)).kind,
            HotspotKind::ShortMerge
        );
    }

    #[test]
    fn mostly_brakes_keeps_the_road_shape() {
        let label = HazardLabels::default().label(HotspotKind::ShortMerge, &counts(7, 1, 1, 0));
        assert_eq!(label.kind, HotspotKind::ShortMerge);
        assert_eq!(label.reason, "A ramp joins the road here. Hard brakes from 7 drivers");
    }

    #[test]
    fn a_kind_needs_the_consensus_and_a_majority() {
        let labels = HazardLabels::default();
        // Four bump drivers: all the reports, but short of five drivers.
        assert_eq!(
            labels.label(HotspotKind::SuddenStop, &counts(0, 0, 4, 0)).kind,
            HotspotKind::SuddenStop
        );
        // Five bump drivers, but outnumbered by brakes.
        assert_eq!(
            labels.label(HotspotKind::SuddenStop, &counts(6, 0, 5, 0)).kind,
            HotspotKind::SuddenStop
        );
    }

    #[test]
    fn one_driver_reads_naturally() {
        let label = HazardLabels::default().label(HotspotKind::SuddenStop, &counts(1, 0, 0, 0));
        assert_eq!(label.reason, "Traffic stops suddenly here. Hard brakes from 1 driver");
    }
}
