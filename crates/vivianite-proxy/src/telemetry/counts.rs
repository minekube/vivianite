//! What is counted for a connection, and the metrics that all of them together become
// Partly taken from Geyserite, see NOTICE

use super::otlp::{Durations, Label, Metric};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

const RECEIVED: &[Label<'static>] = &[("network.io.direction", "receive")];
const SENT: &[Label<'static>] = &[("network.io.direction", "transmit")];

/// A number of a connection that only grows
pub struct Counter {
    pub metric: Metric,
    pub labels: &'static [Label<'static>],
    /// What it is called in the record of the session
    pub attribute: &'static str,
}

macro_rules! counters {
    ($($name:ident = $metric:literal $unit:literal $labels:ident $attribute:literal, $description:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Count {
            $($name),*
        }

        /// In the order of [`Count`]. The points of a metric are next to each other, and the first one describes it.
        pub const COUNTERS: &[Counter] = &[$(Counter {
            metric: Metric { name: $metric, unit: $unit, description: $description },
            labels: $labels,
            attribute: $attribute,
        }),*];
    };
}

counters! {
    ClientReceived = "vivianite.client.io" "By" RECEIVED "vivianite.client.received", "Contents of the connections to clients, which have no compression";
    ClientSent = "vivianite.client.io" "By" SENT "vivianite.client.sent", "";
    ClientReceivedPackets = "vivianite.client.packets" "{packet}" RECEIVED "vivianite.client.received.packets", "Packets of clients";
    ClientSentPackets = "vivianite.client.packets" "{packet}" SENT "vivianite.client.sent.packets", "";
    ServerReceived = "vivianite.server.io" "By" RECEIVED "vivianite.server.received", "Contents of the connections to servers, compressed";
    ServerSent = "vivianite.server.io" "By" SENT "vivianite.server.sent", "";
    ServerReceivedUncompressed = "vivianite.server.uncompressed.io" "By" RECEIVED "vivianite.server.received.uncompressed",
        "The same as they would be without compression";
    ServerSentUncompressed = "vivianite.server.uncompressed.io" "By" SENT "vivianite.server.sent.uncompressed", "";
    ServerReceivedPackets = "vivianite.server.packets" "{packet}" RECEIVED "vivianite.server.received.packets", "Packets of servers";
    ServerSentPackets = "vivianite.server.packets" "{packet}" SENT "vivianite.server.sent.packets", "";
    UnreadReceived = "vivianite.unread.io" "By" RECEIVED "vivianite.unread.received",
        "Contents of the connections to servers of the same version as the client, which nobody has to read";
    UnreadSent = "vivianite.unread.io" "By" SENT "vivianite.unread.sent", "";
}

/// The numbers of [`COUNTERS`]
pub type Counts = [u64; COUNTERS.len()];

/// The numbers of one connection. Only its own task writes them, so they need no operation that the processors have to agree on.
#[derive(Default)]
pub struct Counting([AtomicU64; COUNTERS.len()]);

impl Counting {
    pub fn add(&self, count: Count, more: usize) {
        if let Some(it) = self.0.get(count as usize) {
            it.store(it.load(Relaxed) + more as u64, Relaxed);
        }
    }

    pub fn read(&self) -> Counts {
        self.0.each_ref().map(|it| it.load(Relaxed))
    }
}

/// Adds to the sum what is new since the last time
pub fn add_new(sum: &mut Counts, now: Counts, before: &mut Counts) {
    for ((sum, now), before) in sum.iter_mut().zip(now).zip(before) {
        *sum += now.saturating_sub(*before);
        *before = now;
    }
}

/// How often something took how long. Many threads can add to it.
pub struct Histogram {
    /// In seconds
    bounds: &'static [f64],
    counts: Box<[AtomicU64]>,
    nanoseconds: AtomicU64,
}

impl Histogram {
    pub fn new(bounds: &'static [f64]) -> Self {
        Self { bounds, counts: (0..=bounds.len()).map(|_| AtomicU64::default()).collect(), nanoseconds: AtomicU64::default() }
    }

    pub fn add(&self, duration: Duration) {
        let seconds = duration.as_secs_f64();
        if let Some(it) = self.counts.get(self.bounds.partition_point(|bound| *bound < seconds)) {
            it.fetch_add(1, Relaxed);
        }
        self.nanoseconds.fetch_add(duration.as_nanos() as u64, Relaxed);
    }

    pub fn durations(&self) -> Durations {
        Durations {
            bounds: self.bounds,
            counts: self.counts.iter().map(|it| it.load(Relaxed)).collect(),
            sum: Duration::from_nanos(self.nanoseconds.load(Relaxed)).as_secs_f64(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duration_is_in_the_part_that_ends_with_it() {
        let histogram = Histogram::new(&[0.1, 1.0]);
        for milliseconds in [1, 100, 101, 5000] {
            histogram.add(Duration::from_millis(milliseconds));
        }
        let durations = histogram.durations();
        assert_eq!((&durations.counts[..], durations.sum), (&[2, 1, 1][..], 5.202));
    }

    #[test]
    fn each_counter_has_its_place() {
        assert_eq!(COUNTERS.len(), Count::UnreadSent as usize + 1);
        let counting = Counting::default();
        counting.add(Count::ServerSent, 3);
        counting.add(Count::ServerSent, 4);
        let (mut sum, mut before) = (Counts::default(), Counts::default());
        add_new(&mut sum, counting.read(), &mut before);
        add_new(&mut sum, counting.read(), &mut before);
        let found: Vec<_> = COUNTERS.iter().zip(sum).filter(|(_, it)| *it > 0).map(|(it, sum)| (it.attribute, sum)).collect();
        assert_eq!(found, [("vivianite.server.sent", 7)]);
    }
}
