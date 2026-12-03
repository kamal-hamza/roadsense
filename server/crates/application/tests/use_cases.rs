//! Use-case tests against in-memory fakes of the ports.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use roadsense_application::ports::*;
use roadsense_application::use_cases::*;
use roadsense_domain::classify::{Classifier, RoadWay};
use roadsense_domain::collisions::{CrashClustering, CrashRecord};
use roadsense_domain::curves::CurveEvidence;
use roadsense_domain::events::{Event, EventKind, HardBrake, Jolt, Plausibility, SharpTurn, TracePoint, UsageCounters};
use roadsense_domain::geo::{Bearing, Coordinate, Polyline};
use roadsense_domain::hotspot::{CountedHotspot, Hotspot, HotspotKind, HotspotSource, HotspotStatus};
use roadsense_domain::labels::{HazardLabels, VoteCounts, VoteKind};
use roadsense_domain::lookup::RouteLookup;
use roadsense_domain::metrics::PassCounts;
use roadsense_domain::rules::{Consensus, FeedbackReview, HotspotMatch};
use uuid::Uuid;

const ORIGIN: Coordinate = Coordinate {
    latitude: 47.6,
    longitude: -122.3,
};

fn now() -> DateTime<Utc> {
    DateTime::from_timestamp(1_800_000_000, 0).expect("valid time")
}

fn north(meters: f64) -> Coordinate {
    ORIGIN.offset(meters, Bearing::new(0.0))
}

// --- Fakes ---

struct FixedClock(DateTime<Utc>);
impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        self.0
    }
}

#[derive(Default)]
struct Devices(Mutex<HashSet<Uuid>>, Mutex<Vec<Uuid>>);
#[async_trait]
impl DeviceRepository for Devices {
    async fn register(&self, id: Uuid, _: DateTime<Utc>) -> StoreResult<()> {
        self.0.lock().unwrap().insert(id);
        Ok(())
    }
    async fn exists(&self, id: Uuid) -> StoreResult<bool> {
        Ok(self.0.lock().unwrap().contains(&id))
    }
    async fn record_activity(&self, id: Uuid, _: DateTime<Utc>) -> StoreResult<()> {
        self.1.lock().unwrap().push(id);
        Ok(())
    }
}

#[derive(Default)]
struct Hotspots {
    hotspots: Mutex<Vec<Hotspot>>,
    votes: Mutex<HashMap<(Uuid, Uuid, VoteKind), DateTime<Utc>>>,
    curve_votes: Mutex<HashMap<(Uuid, Uuid), DateTime<Utc>>>,
}
impl Hotspots {
    fn all(&self) -> Vec<Hotspot> {
        self.hotspots.lock().unwrap().clone()
    }
    fn drivers(&self, hotspot: Uuid, since: DateTime<Utc>) -> u32 {
        let votes = self.votes.lock().unwrap();
        let devices: HashSet<Uuid> = votes
            .iter()
            .filter(|((_, h, _), at)| *h == hotspot && **at >= since)
            .map(|((device, _, _), _)| *device)
            .collect();
        devices.len() as u32
    }
    fn votes_of(&self, hotspot: Uuid, kind: VoteKind, since: DateTime<Utc>) -> u32 {
        self.votes
            .lock()
            .unwrap()
            .iter()
            .filter(|((_, h, k), at)| *h == hotspot && *k == kind && **at >= since)
            .count() as u32
    }
}
#[async_trait]
impl HotspotRepository for Hotspots {
    async fn active_near_route(
        &self,
        route: &Polyline,
        corridor: f64,
        since: DateTime<Utc>,
    ) -> StoreResult<Vec<CountedHotspot>> {
        Ok(self
            .all()
            .into_iter()
            .filter(|h| h.status == HotspotStatus::Active && route.project(&h.location).distance_away <= corridor)
            .map(|h| CountedHotspot {
                driver_count: self.drivers(h.id, since),
                hotspot: h,
            })
            .collect())
    }
    async fn near(&self, location: Coordinate, radius: f64) -> StoreResult<Vec<Hotspot>> {
        Ok(self
            .all()
            .into_iter()
            .filter(|h| h.location.distance_to(&location) <= radius)
            .collect())
    }
    async fn insert(&self, hotspot: &Hotspot) -> StoreResult<()> {
        self.hotspots.lock().unwrap().push(hotspot.clone());
        Ok(())
    }
    async fn record_vote(&self, device: Uuid, hotspot: Uuid, kind: VoteKind, at: DateTime<Utc>) -> StoreResult<()> {
        self.votes.lock().unwrap().insert((device, hotspot, kind), at);
        Ok(())
    }
    async fn vote_counts(&self, hotspot: Uuid, since: DateTime<Utc>) -> StoreResult<VoteCounts> {
        let sharp_turns = self
            .curve_votes
            .lock()
            .unwrap()
            .iter()
            .filter(|((_, h), at)| *h == hotspot && **at >= since)
            .count() as u32;
        Ok(VoteCounts {
            drivers: self.drivers(hotspot, since),
            hard_brakes: self.votes_of(hotspot, VoteKind::HardBrake, since),
            hard_accelerations: self.votes_of(hotspot, VoteKind::HardAcceleration, since),
            swerves: self.votes_of(hotspot, VoteKind::Swerve, since),
            bumps: self.votes_of(hotspot, VoteKind::Bump, since),
            sharp_turns,
        })
    }
    async fn set_status(&self, hotspot: Uuid, status: HotspotStatus) -> StoreResult<()> {
        self.hotspots
            .lock()
            .unwrap()
            .iter_mut()
            .filter(|h| h.id == hotspot)
            .for_each(|h| h.status = status);
        Ok(())
    }
    async fn set_label(&self, hotspot: Uuid, kind: HotspotKind, reason: &str) -> StoreResult<()> {
        self.hotspots
            .lock()
            .unwrap()
            .iter_mut()
            .filter(|h| h.id == hotspot)
            .for_each(|h| {
                h.kind = kind;
                h.reason = Some(reason.to_owned());
            });
        Ok(())
    }
    async fn record_curve_vote(&self, device: Uuid, hotspot: Uuid, at: DateTime<Utc>) -> StoreResult<()> {
        self.curve_votes.lock().unwrap().insert((device, hotspot), at);
        Ok(())
    }
    async fn active_with_driver_counts(&self, since: DateTime<Utc>) -> StoreResult<Vec<CountedHotspot>> {
        Ok(self
            .all()
            .into_iter()
            .filter(|h| h.status == HotspotStatus::Active)
            .map(|h| CountedHotspot {
                driver_count: self.drivers(h.id, since),
                hotspot: h,
            })
            .collect())
    }
    async fn flag_for_review(&self, hotspot: Uuid) -> StoreResult<()> {
        self.hotspots
            .lock()
            .unwrap()
            .iter_mut()
            .filter(|h| h.id == hotspot)
            .for_each(|h| h.flagged_for_review = true);
        Ok(())
    }

    async fn replace_city_collision_hotspots(&self, hotspots: &[Hotspot]) -> StoreResult<()> {
        let mut stored = self.hotspots.lock().unwrap();
        stored.retain(|h| h.source.needs_votes());
        stored.extend_from_slice(hotspots);
        Ok(())
    }
}

#[derive(Default)]
struct Events {
    seen: Mutex<HashSet<Uuid>>,
    stored: Mutex<Vec<(Uuid, Event)>>,
    counters: Mutex<Vec<UsageCounters>>,
    feedback: Mutex<(u32, u32)>,
}
#[async_trait]
impl EventRepository for Events {
    async fn claim_new(&self, ids: &[Uuid], _: DateTime<Utc>) -> StoreResult<Vec<Uuid>> {
        let mut seen = self.seen.lock().unwrap();
        Ok(ids.iter().copied().filter(|id| seen.insert(*id)).collect())
    }
    async fn store_event(&self, device: Uuid, event: &Event) -> StoreResult<()> {
        let mut stored = self.stored.lock().unwrap();
        // Once per id, like the real stores.
        if !stored.iter().any(|(_, kept)| kept.id == event.id) {
            stored.push((device, event.clone()));
        }
        Ok(())
    }
    async fn store_counters(&self, _: Uuid, counters: &UsageCounters) -> StoreResult<()> {
        self.counters.lock().unwrap().push(*counters);
        Ok(())
    }
    async fn feedback_counts(&self, _: Uuid) -> StoreResult<(u32, u32)> {
        Ok(*self.feedback.lock().unwrap())
    }
    async fn pass_counts(&self, _: DateTime<Utc>) -> StoreResult<PassCounts> {
        Ok(PassCounts {
            warned: 20,
            warned_with_hard_brake: 2,
            unwarned: 10,
            unwarned_with_hard_brake: 4,
        })
    }
    async fn mute_counts(&self, _: DateTime<Utc>) -> StoreResult<(u32, u32)> {
        Ok((50, 5))
    }
    async fn week_one_retention_counts(&self, _: DateTime<Utc>) -> StoreResult<(u32, u32)> {
        Ok((0, 0))
    }
}

struct Roads(Vec<RoadWay>);
#[async_trait]
impl RoadNetwork for Roads {
    async fn ways_near(&self, _: Coordinate, _: f64) -> StoreResult<Vec<RoadWay>> {
        Ok(self.0.clone())
    }
}

struct Limiter(bool);
impl RateLimiter for Limiter {
    fn allow(&self, _: Uuid, _: DateTime<Utc>) -> bool {
        self.0
    }
}

// --- Helpers ---

fn process_events(hotspots: Arc<Hotspots>, events: Arc<Events>, roads: Vec<RoadWay>) -> ProcessEvents {
    ProcessEvents {
        hotspots,
        events,
        roads: Arc::new(Roads(roads)),
        clock: Arc::new(FixedClock(now())),
        plausibility: Plausibility::default(),
        matching: HotspotMatch::default(),
        consensus: Consensus::default(),
        classifier: Classifier::default(),
        review: FeedbackReview::default(),
        curves: CurveEvidence::default(),
        labels: HazardLabels::default(),
        one_batch_at_a_time: tokio::sync::Mutex::default(),
    }
}

fn hard_brake_at(meters: f64) -> Event {
    let trace = [meters - 20.0, meters, meters + 20.0]
        .iter()
        .map(|&m| TracePoint {
            location: north(m),
            course: Some(0.0),
        })
        .collect();
    Event {
        id: Uuid::new_v4(),
        hour: now() - Duration::hours(2),
        kind: EventKind::HardBrake(HardBrake {
            course: Some(0.0),
            speed_before: Some(18.0),
            speed_after: Some(6.0),
            peak_deceleration: 0.5,
            nearest_hotspot_id: None,
            was_warned: false,
            seconds_since_warning: None,
            trace,
        }),
    }
}

/// A hard acceleration, swerve, or bump (`kind` wraps it) at `meters` north, heading north.
fn jolt_at(meters: f64, kind: fn(Jolt) -> EventKind) -> Event {
    let trace = [meters - 20.0, meters, meters + 20.0]
        .iter()
        .map(|&m| TracePoint {
            location: north(m),
            course: Some(0.0),
        })
        .collect();
    Event {
        id: Uuid::new_v4(),
        hour: now() - Duration::hours(2),
        kind: kind(Jolt {
            course: Some(0.0),
            speed: Some(12.0),
            peak_acceleration: 0.8,
            trace,
        }),
    }
}

/// A sharp turn through the given fixes, heading north.
fn sharp_turn_through(fixes: &[Coordinate]) -> Event {
    Event {
        id: Uuid::new_v4(),
        hour: now() - Duration::hours(2),
        kind: EventKind::SharpTurn(SharpTurn {
            peak_lateral_acceleration: 0.4,
            trace: fixes
                .iter()
                .map(|&location| TracePoint {
                    location,
                    course: Some(0.0),
                })
                .collect(),
        }),
    }
}

fn north_road() -> RoadWay {
    RoadWay {
        line: Polyline::new(vec![ORIGIN, north(2000.0)]).unwrap(),
        is_link: false,
    }
}

fn active_hotspot(meters: f64) -> Hotspot {
    let mut hotspot = Hotspot::candidate(north(meters), Bearing::new(0.0), HotspotKind::SuddenStop, now());
    hotspot.status = HotspotStatus::Active;
    hotspot
}

// --- Tests ---

#[tokio::test]
async fn five_different_drivers_braking_at_one_spot_make_an_active_hotspot() {
    let hotspots = Arc::new(Hotspots::default());
    let process = process_events(hotspots.clone(), Arc::new(Events::default()), vec![]);

    let mut reports = Vec::new();
    for _ in 0..5 {
        reports.push(
            process
                .execute(Uuid::new_v4(), vec![hard_brake_at(500.0)])
                .await
                .unwrap(),
        );
    }

    let all = hotspots.all();
    assert_eq!(all.len(), 1, "every brake matched the first hotspot");
    assert_eq!(all[0].status, HotspotStatus::Active);
    assert_eq!(reports[0].hotspots_created, 1);
    assert_eq!(reports[3].hotspots_activated, 0);
    assert_eq!(reports[4].hotspots_activated, 1);
}

#[tokio::test]
async fn one_driver_braking_five_times_is_still_one_vote() {
    let hotspots = Arc::new(Hotspots::default());
    let process = process_events(hotspots.clone(), Arc::new(Events::default()), vec![]);
    let driver = Uuid::new_v4();

    for _ in 0..5 {
        process.execute(driver, vec![hard_brake_at(500.0)]).await.unwrap();
    }

    assert_eq!(hotspots.all()[0].status, HotspotStatus::Candidate);
}

#[tokio::test]
async fn five_drivers_cornering_hard_through_a_hotspot_make_it_a_curve() {
    let hotspots = Arc::new(Hotspots::default());
    let stop = active_hotspot(500.0);
    let mut merge = active_hotspot(1500.0);
    merge.kind = HotspotKind::ShortMerge;
    merge.road_shape = HotspotKind::ShortMerge;
    hotspots.insert(&stop).await.unwrap();
    hotspots.insert(&merge).await.unwrap();
    let process = process_events(hotspots.clone(), Arc::new(Events::default()), vec![north_road()]);
    let through = |meters: f64| sharp_turn_through(&[north(meters - 20.0), north(meters), north(meters + 20.0)]);

    let mut reports = Vec::new();
    for _ in 0..5 {
        let driver = Uuid::new_v4();
        reports.push(
            process
                .execute(driver, vec![through(520.0), through(1500.0)])
                .await
                .unwrap(),
        );
    }

    let kinds: HashMap<Uuid, HotspotKind> = hotspots.all().into_iter().map(|h| (h.id, h.kind)).collect();
    assert_eq!(kinds[&stop.id], HotspotKind::SharpCurve);
    // The ramp is still the hazard there.
    assert_eq!(kinds[&merge.id], HotspotKind::ShortMerge);
    assert_eq!(reports.iter().map(|r| r.relabeled).sum::<u32>(), 1);
    assert_eq!(reports[3].relabeled, 0, "four drivers aren't enough");
}

#[tokio::test]
async fn bumps_from_five_drivers_make_an_active_bad_road_hotspot_with_a_reason() {
    let hotspots = Arc::new(Hotspots::default());
    let process = process_events(hotspots.clone(), Arc::new(Events::default()), vec![north_road()]);

    let mut reports = Vec::new();
    for _ in 0..5 {
        reports.push(
            process
                .execute(Uuid::new_v4(), vec![jolt_at(500.0, EventKind::Bump)])
                .await
                .unwrap(),
        );
    }

    let all = hotspots.all();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].status, HotspotStatus::Active);
    assert_eq!(all[0].kind, HotspotKind::BadRoad);
    assert_eq!(all[0].road_shape, HotspotKind::SuddenStop);
    assert_eq!(all[0].reason.as_deref(), Some("Bumps from 5 drivers (100% of reports)"));
    assert_eq!(reports[4].relabeled, 1);
}

#[tokio::test]
async fn brakes_and_swerves_at_one_spot_share_a_hotspot_and_the_majority_names_it() {
    let hotspots = Arc::new(Hotspots::default());
    let process = process_events(hotspots.clone(), Arc::new(Events::default()), vec![]);

    for _ in 0..2 {
        process
            .execute(Uuid::new_v4(), vec![hard_brake_at(500.0)])
            .await
            .unwrap();
    }
    for _ in 0..5 {
        process
            .execute(Uuid::new_v4(), vec![jolt_at(505.0, EventKind::Swerve)])
            .await
            .unwrap();
    }

    let all = hotspots.all();
    assert_eq!(all.len(), 1, "every report matched the first hotspot");
    assert_eq!(all[0].kind, HotspotKind::Swerving);
}

#[tokio::test]
async fn one_driver_braking_and_swerving_is_one_driver_toward_activation() {
    let hotspots = Arc::new(Hotspots::default());
    let process = process_events(hotspots.clone(), Arc::new(Events::default()), vec![]);
    let driver = Uuid::new_v4();
    let others = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];

    process
        .execute(driver, vec![hard_brake_at(500.0), jolt_at(500.0, EventKind::Swerve)])
        .await
        .unwrap();
    for other in others {
        process.execute(other, vec![hard_brake_at(500.0)]).await.unwrap();
    }

    assert_eq!(
        hotspots.all()[0].status,
        HotspotStatus::Candidate,
        "four drivers, five votes"
    );
}

#[tokio::test]
async fn turning_off_the_road_at_a_junction_is_not_curve_evidence() {
    let hotspots = Arc::new(Hotspots::default());
    let stop = active_hotspot(500.0);
    hotspots.insert(&stop).await.unwrap();
    let process = process_events(hotspots.clone(), Arc::new(Events::default()), vec![north_road()]);
    let east = |meters: f64| north(500.0).offset(meters, Bearing::new(90.0));
    // Up to the hotspot on the road, then away along a street the map line doesn't follow.
    let right_turn = sharp_turn_through(&[north(480.0), north(500.0), east(40.0), east(80.0)]);

    let mut votes = 0;
    for _ in 0..5 {
        votes += process
            .execute(Uuid::new_v4(), vec![right_turn.clone()])
            .await
            .unwrap()
            .curve_votes;
    }

    assert_eq!(votes, 0);
    assert_eq!(hotspots.all()[0].kind, HotspotKind::SuddenStop);
}

#[tokio::test]
async fn a_new_hotspot_gets_its_type_from_the_road_shape() {
    let hotspots = Arc::new(Hotspots::default());
    let ramp = RoadWay {
        line: Polyline::new(vec![north(480.0), north(520.0)]).unwrap(),
        is_link: true,
    };
    let process = process_events(hotspots.clone(), Arc::new(Events::default()), vec![ramp]);

    process
        .execute(Uuid::new_v4(), vec![hard_brake_at(500.0)])
        .await
        .unwrap();

    assert_eq!(hotspots.all()[0].kind, HotspotKind::ShortMerge);
}

#[tokio::test]
async fn implausible_events_are_discarded_and_not_stored() {
    let events = Arc::new(Events::default());
    let process = process_events(Arc::new(Hotspots::default()), events.clone(), vec![]);
    let mut future = hard_brake_at(500.0);
    future.hour = now() + Duration::hours(5);

    let report = process.execute(Uuid::new_v4(), vec![future]).await.unwrap();

    assert_eq!(report.discarded, 1);
    assert!(events.stored.lock().unwrap().is_empty());
}

#[tokio::test]
async fn too_much_not_helpful_feedback_flags_a_hotspot() {
    let hotspots = Arc::new(Hotspots::default());
    let hotspot = active_hotspot(500.0);
    hotspots.insert(&hotspot).await.unwrap();
    let events = Arc::new(Events::default());
    // 12 warned passes, 4 of them marked not helpful: 33%.
    *events.feedback.lock().unwrap() = (12, 4);
    let process = process_events(hotspots.clone(), events, vec![]);
    let feedback = Event {
        id: Uuid::new_v4(),
        hour: now(),
        kind: EventKind::Feedback {
            helpful: false,
            not_helpful_hotspot: Some(hotspot.id),
        },
    };

    let report = process.execute(Uuid::new_v4(), vec![feedback]).await.unwrap();

    assert_eq!(report.flagged_for_review, 1);
    assert!(hotspots.all()[0].flagged_for_review);
}

#[tokio::test]
async fn lookup_returns_hotspots_with_enough_drivers_on_the_route() {
    let devices = Arc::new(Devices::default());
    let device = Uuid::new_v4();
    devices.register(device, now()).await.unwrap();
    let hotspots = Arc::new(Hotspots::default());
    let busy = active_hotspot(800.0);
    let quiet = active_hotspot(1500.0);
    hotspots.insert(&busy).await.unwrap();
    hotspots.insert(&quiet).await.unwrap();
    for _ in 0..6 {
        hotspots
            .record_vote(Uuid::new_v4(), busy.id, VoteKind::HardBrake, now())
            .await
            .unwrap();
    }
    hotspots
        .record_vote(Uuid::new_v4(), quiet.id, VoteKind::HardBrake, now())
        .await
        .unwrap();
    let lookup = LookupRouteHotspots {
        devices,
        hotspots,
        lookup: RouteLookup::default(),
        clock: Arc::new(FixedClock(now())),
    };

    let found = lookup.execute(device, vec![north(0.0), north(2000.0)]).await.unwrap();

    assert_eq!(found.len(), 1);
    assert_eq!(found[0].hotspot.id, busy.id);
    assert_eq!(found[0].driver_count, 6);
}

#[tokio::test]
async fn lookup_rejects_unknown_devices_and_broken_routes() {
    let devices = Arc::new(Devices::default());
    let known = Uuid::new_v4();
    devices.register(known, now()).await.unwrap();
    let lookup = LookupRouteHotspots {
        devices,
        hotspots: Arc::new(Hotspots::default()),
        lookup: RouteLookup::default(),
        clock: Arc::new(FixedClock(now())),
    };

    assert_eq!(
        lookup.execute(Uuid::new_v4(), vec![north(0.0), north(10.0)]).await,
        Err(LookupError::UnknownDevice)
    );
    assert_eq!(
        lookup.execute(known, vec![north(0.0)]).await,
        Err(LookupError::InvalidRoute)
    );
}

fn accept_upload(devices: Arc<Devices>, events: Arc<Events>, hotspots: Arc<Hotspots>, allowed: bool) -> AcceptUpload {
    AcceptUpload {
        devices,
        events: events.clone(),
        rate_limiter: Arc::new(Limiter(allowed)),
        process: Arc::new(process_events(hotspots, events, vec![])),
        clock: Arc::new(FixedClock(now())),
    }
}

#[tokio::test]
async fn uploads_check_the_device_and_answer_retries() {
    let devices = Arc::new(Devices::default());
    let device = Uuid::new_v4();
    devices.register(device, now()).await.unwrap();
    let events = Arc::new(Events::default());
    let hotspots = Arc::new(Hotspots::default());
    let accept = accept_upload(devices, events.clone(), hotspots, true);
    let batch = vec![hard_brake_at(500.0)];

    let unknown = accept.execute(Uuid::new_v4(), Upload::Events(batch.clone())).await;
    let first = accept.execute(device, Upload::Events(batch.clone())).await;
    let again = accept.execute(device, Upload::Events(batch)).await;

    assert_eq!(unknown, Err(UploadError::UnknownDevice));
    assert!(matches!(first, Ok(UploadOutcome::Accepted(report)) if report.votes == 1));
    assert_eq!(again, Ok(UploadOutcome::AlreadyReceived));
    assert_eq!(events.stored.lock().unwrap().len(), 1, "a retry isn't stored twice");
}

#[tokio::test]
async fn a_rate_limited_batch_is_processed_when_sent_again() {
    let devices = Arc::new(Devices::default());
    let device = Uuid::new_v4();
    devices.register(device, now()).await.unwrap();
    let events = Arc::new(Events::default());
    let hotspots = Arc::new(Hotspots::default());
    let batch = vec![hard_brake_at(900.0)];

    let limited = accept_upload(devices.clone(), events.clone(), hotspots.clone(), false)
        .execute(device, Upload::Events(batch.clone()))
        .await;
    let retried = accept_upload(devices, events, hotspots, true)
        .execute(device, Upload::Events(batch))
        .await;

    assert_eq!(limited, Err(UploadError::RateLimited));
    assert!(
        matches!(retried, Ok(UploadOutcome::Accepted(report)) if report.votes == 1),
        "the 429 must not mark the batch as received: {retried:?}"
    );
}

#[tokio::test]
async fn counters_are_stored_right_away() {
    let devices = Arc::new(Devices::default());
    let device = Uuid::new_v4();
    devices.register(device, now()).await.unwrap();
    let events = Arc::new(Events::default());
    let accept = accept_upload(devices, events.clone(), Arc::new(Hotspots::default()), true);
    let counters = UsageCounters {
        id: Uuid::new_v4(),
        hour: now(),
        warnings_shown: 3,
        warnings_suppressed: 0,
        mutes: 1,
        hotspots_passed: 3,
    };

    let outcome = accept.execute(device, Upload::Counters(counters)).await;

    assert_eq!(outcome, Ok(UploadOutcome::Accepted(ProcessReport::default())));
    assert_eq!(events.counters.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn nightly_demotes_active_hotspots_whose_votes_aged_out() {
    let hotspots = Arc::new(Hotspots::default());
    let stale = active_hotspot(500.0);
    let busy = active_hotspot(900.0);
    // From the city's crash records: no votes, and it should stay that way.
    let imported = Hotspot::from_collisions(north(1300.0), Bearing::new(0.0), HotspotKind::SuddenStop, 7, now());
    hotspots.insert(&stale).await.unwrap();
    hotspots.insert(&busy).await.unwrap();
    hotspots.insert(&imported).await.unwrap();
    for _ in 0..5 {
        hotspots
            .record_vote(
                Uuid::new_v4(),
                stale.id,
                VoteKind::HardBrake,
                now() - Duration::days(400),
            )
            .await
            .unwrap();
        hotspots
            .record_vote(Uuid::new_v4(), busy.id, VoteKind::HardBrake, now() - Duration::days(10))
            .await
            .unwrap();
    }
    let demote = DemoteStaleHotspots {
        hotspots: hotspots.clone(),
        consensus: Consensus::default(),
        clock: Arc::new(FixedClock(now())),
    };

    let demoted = demote.execute().await.unwrap();

    assert_eq!(demoted, 1);
    let statuses: HashMap<Uuid, HotspotStatus> = hotspots.all().into_iter().map(|h| (h.id, h.status)).collect();
    assert_eq!(statuses[&stale.id], HotspotStatus::Candidate);
    assert_eq!(statuses[&busy.id], HotspotStatus::Active);
    assert_eq!(statuses[&imported.id], HotspotStatus::Active);
}

#[tokio::test]
async fn importing_crashes_replaces_the_last_import_and_keeps_driver_hotspots() {
    let hotspots = Arc::new(Hotspots::default());
    let from_drivers = active_hotspot(200.0);
    let last_import = Hotspot::from_collisions(north(1800.0), Bearing::new(0.0), HotspotKind::SuddenStop, 9, now());
    hotspots.insert(&from_drivers).await.unwrap();
    hotspots.insert(&last_import).await.unwrap();
    let crashes = |at: Coordinate, count: usize| {
        vec![
            CrashRecord {
                location: at,
                heading: None
            };
            count
        ]
    };
    let mut records = crashes(north(500.0), 6);
    // Too few to count.
    records.extend(crashes(north(1500.0), 2));
    // Enough, but nowhere near a road.
    records.extend(crashes(north(1000.0).offset(300.0, Bearing::new(90.0)), 5));
    let import = ImportCityCollisions {
        hotspots: hotspots.clone(),
        roads: Arc::new(Roads(vec![RoadWay {
            line: Polyline::new(vec![ORIGIN, north(2000.0)]).unwrap(),
            is_link: false,
        }])),
        clock: Arc::new(FixedClock(now())),
        clustering: CrashClustering::default(),
        classifier: Classifier::default(),
    };

    let report = import.execute(&records).await.unwrap();

    assert_eq!(
        report,
        ImportReport {
            crashes: 13,
            places: 2,
            places_without_roads: 1,
            hotspots: 2,
        }
    );
    let all = hotspots.all();
    assert!(all.iter().any(|h| h.id == from_drivers.id));
    assert!(all.iter().all(|h| h.id != last_import.id));
    // One each way along the road, both active and carrying the crash count.
    let imported: Vec<&Hotspot> = all.iter().filter(|h| !h.source.needs_votes()).collect();
    assert_eq!(imported.len(), 2);
    assert!(imported.iter().all(|h| h.status == HotspotStatus::Active
        && h.source == HotspotSource::CityCollisions { crashes: 6 }
        && h.location.distance_to(&north(500.0)) < 1.0));
}

#[tokio::test]
async fn metrics_turn_counts_into_rates() {
    let metrics = ComputeMetrics {
        events: Arc::new(Events::default()),
        clock: Arc::new(FixedClock(now())),
    };

    let result = metrics.execute().await.unwrap();

    assert_eq!(result.passes.warned_hard_brake_rate(), Some(0.1));
    assert_eq!(result.passes.unwarned_hard_brake_rate(), Some(0.4));
    assert_eq!(result.mute_rate, Some(0.1));
    assert_eq!(result.week_one_retention, None);
}
