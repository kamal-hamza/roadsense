use std::sync::Arc;

use roadsense_domain::events::{Event, UsageCounters};
use thiserror::Error;
use uuid::Uuid;

use crate::ports::{Clock, DeviceRepository, EventRepository, RateLimiter, StoreError};
use crate::use_cases::{ProcessEvents, ProcessReport};

/// What the app sent: events, or only counts when data sharing is off.
#[derive(Debug, Clone, PartialEq)]
pub enum Upload {
    Events(Vec<Event>),
    Counters(UsageCounters),
}

/// How an upload went. Either way the app can drop the batch.
#[derive(Debug, Clone, PartialEq)]
pub enum UploadOutcome {
    /// Stored and processed (the report is empty for counters).
    Accepted(ProcessReport),
    /// Every id was received before; this was a retry.
    AlreadyReceived,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UploadError {
    #[error("unknown device")]
    UnknownDevice,
    #[error("too many uploads from this device; try again later")]
    RateLimited,
    #[error(transparent)]
    Store(#[from] StoreError),
}

/// Checks an upload, then stores and processes it (activity diagram 7).
pub struct AcceptUpload {
    pub devices: Arc<dyn DeviceRepository>,
    pub events: Arc<dyn EventRepository>,
    pub rate_limiter: Arc<dyn RateLimiter>,
    pub process: Arc<ProcessEvents>,
    pub clock: Arc<dyn Clock>,
}

impl AcceptUpload {
    pub async fn execute(&self, device: Uuid, upload: Upload) -> Result<UploadOutcome, UploadError> {
        let now = self.clock.now();
        if !self.devices.exists(device).await? {
            return Err(UploadError::UnknownDevice);
        }
        // A rejected batch stays queued on the phone, so a 429 here only delays it.
        if !self.rate_limiter.allow(device, now) {
            return Err(UploadError::RateLimited);
        }
        self.devices.record_activity(device, now).await?;
        let (ids, report) = match upload {
            Upload::Counters(counters) => {
                self.events.store_counters(device, &counters).await?;
                (vec![counters.id], ProcessReport::default())
            }
            Upload::Events(events) => {
                let ids: Vec<Uuid> = events.iter().map(|event| event.id).collect();
                (ids, self.process.execute(device, events).await?)
            }
        };
        // Ids are claimed only after the work is done, so a failure above leaves the whole batch to be retried.
        // Processing a retry again is harmless: events and votes are stored once per id and per device.
        if !ids.is_empty() && self.events.claim_new(&ids, now).await?.is_empty() {
            return Ok(UploadOutcome::AlreadyReceived);
        }
        Ok(UploadOutcome::Accepted(report))
    }
}
