//! Tells an OpenTelemetry collector how the program is doing
//!
//! `docs/telemetry.md` lists what is sent. It is off until somebody names a collector. Then no task runs, no connection is made, and each
//! connection of a player only finds an empty pointer.
//!
//! Each connection counts for itself. What is shared for a packet is only the histogram with the time of its translation, and only for one
//! packet in [`session::SAMPLED`]. Every minute a task adds up what is new for each connection, and sends that. The end of a connection
//! does the same once more, so nothing is counted twice and nothing of a connection is left.
//!
//! What a single player did is in one log record at the end of their session. It is no span, as those are only sent when they end, and what
//! stores traces expects that to be seconds after they began, not hours. The login is a trace of its own, and both have the same trace id.
// The form of all of this is taken from Geyserite, see NOTICE

mod counts;
mod exporter;
mod http;
mod otlp;
mod process;
mod session;
mod settings;
#[cfg(test)]
mod tests;

pub use self::exporter::Running;
pub(crate) use self::session::{EndReason, LoginStep, Meter, Session};

use self::counts::{COUNTERS, Counts, Histogram, add_new};
use self::session::{Facts, Fault, Purpose, Steps, Watched};
use self::settings::Settings;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::hash::{BuildHasher, RandomState};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Notify;
use vivianite::Direction;

/// How many logins, and how many ends of sessions, may wait for the collector
const MOST_WAITING: usize = 512;
/// From so many on the exporter doesn't wait for its time
const MANY_WAITING: usize = MOST_WAITING / 2;

const TRANSLATION_BOUNDS: &[f64] = &[1e-6, 2.5e-6, 5e-6, 1e-5, 2.5e-5, 5e-5, 1e-4, 2.5e-4, 1e-3, 5e-3, 2.5e-2];
const STEP_BOUNDS: &[f64] = &[0.001, 0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0];
const LENGTH_BOUNDS: &[f64] = &[10.0, 60.0, 300.0, 900.0, 1800.0, 3600.0, 7200.0, 14400.0, 28800.0];

/// Everything that is sent, and what isn't sent yet
pub struct Telemetry {
    settings: Settings,
    /// In nanoseconds since 1970
    started_at: u64,
    /// To the client, and to the server
    translations: [Histogram; 2],
    /// In the order of [`LoginStep::ALL`]
    steps: [Histogram; LoginStep::ALL.len()],
    lengths: Histogram,
    /// Only locked when somebody comes, joins or leaves, and by the exporter
    state: Mutex<State>,
    /// There is much to send
    has_many: Notify,
}

#[derive(Default)]
struct State {
    next_id: u64,
    /// Each open connection of a client, with what of it is in the sum already
    sessions: HashMap<u64, (Arc<Watched>, Counts)>,
    counts: Counts,
    joining: u64,
    joins: BTreeMap<Way, Joins>,
    failed_joins: BTreeMap<(Arc<str>, EndReason, LoginStep), u64>,
    disconnects: BTreeMap<(Arc<str>, EndReason), u64>,
    faults: BTreeMap<(&'static str, &'static str, &'static str), u64>,
    logins: VecDeque<Login>,
    ends: VecDeque<End>,
    /// Logins and ends that nobody will hear of
    lost_logins: u64,
    lost_ends: u64,
    /// By signal
    failed_exports: [u64; 3],
}

/// From which version to which one, and to which server of the config. The names of the versions are those that this program knows.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Way {
    backend: Arc<str>,
    client: &'static str,
    server: &'static str,
}

#[derive(Default, Clone, Copy)]
struct Joins {
    all: u64,
    /// Of those who are still there
    now: u64,
}

/// A login that worked or not
#[derive(Clone)]
struct Login {
    trace: [u8; 16],
    /// In nanoseconds since 1970
    started_at: u64,
    length: Duration,
    steps: Steps,
    way: Way,
    failed: Option<EndReason>,
}

/// The end of a session
#[derive(Clone)]
struct End {
    trace: [u8; 16],
    ended_at: u64,
    length: Duration,
    way: Way,
    has_joined: bool,
    reason: EndReason,
    fault: Option<Fault>,
    /// As an attribute, if the settings allow it
    player: Option<(&'static str, String)>,
    counts: Counts,
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64
}

/// The system has given the keys of the standard library, and nobody sees them
fn random_bytes() -> [u8; 16] {
    let [one, two] = [RandomState::new().hash_one(1), RandomState::new().hash_one(2)];
    (u128::from(one) << 64 | u128::from(two)).to_be_bytes()
}

/// Queues something for the collector. Without room the oldest one has to go.
fn queue<T>(waiting: &mut VecDeque<T>, lost: &mut u64, new: T) {
    if waiting.len() >= MOST_WAITING {
        waiting.pop_front();
        *lost += 1;
    }
    waiting.push_back(new);
}

fn place(direction: Direction) -> usize {
    usize::from(direction == Direction::Serverbound)
}

fn name(direction: Direction) -> &'static str {
    ["to_client", "to_server"].get(place(direction)).copied().unwrap_or_default()
}

impl Telemetry {
    fn new(settings: Settings) -> Arc<Self> {
        Arc::new(Self {
            settings,
            started_at: unix_now(),
            translations: [(); 2].map(|()| Histogram::new(TRANSLATION_BOUNDS)),
            steps: LoginStep::ALL.map(|_| Histogram::new(STEP_BOUNDS)),
            lengths: Histogram::new(LENGTH_BOUNDS),
            state: Mutex::default(),
            has_many: Notify::new(),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn watch(self: &Arc<Self>, backend: &Arc<str>) -> Arc<Watched> {
        let mut state = self.state();
        state.next_id += 1;
        let id = state.next_id;
        let watched = Arc::new(Watched::new(Arc::clone(self), id, Arc::clone(backend)));
        state.sessions.insert(id, (Arc::clone(&watched), Counts::default()));
        watched
    }

    fn joined(&self, watched: &Watched, facts: &Facts) {
        let login = watched.login(facts, None);
        self.add_steps(&login.steps);
        let mut state = self.state();
        state.joining = state.joining.saturating_sub(1);
        let joins = state.joins.entry(login.way.clone()).or_default();
        joins.all += 1;
        joins.now += 1;
        self.queue_login(&mut state, login);
    }

    fn add_steps(&self, steps: &Steps) {
        for (step, start, end) in steps.done() {
            if let Some(it) = self.steps.get(step as usize) {
                it.add(end - start);
            }
        }
    }

    fn queue_login(&self, state: &mut State, login: Login) {
        queue(&mut state.logins, &mut state.lost_logins, login);
        self.tell(state);
    }

    fn tell(&self, state: &State) {
        if state.logins.len().max(state.ends.len()) >= MANY_WAITING {
            self.has_many.notify_one();
        }
    }

    /// Counts what a connection did since the last time, and that it ended. Nothing happens if that was done already.
    fn finish(&self, watched: &Watched) {
        let Some((_, mut counted)) = self.state().sessions.remove(&watched.id) else { return };
        let (facts, counts) = (watched.facts(), watched.counts.read());
        let reason = facts.reason.unwrap_or(EndReason::InternalError);
        let login = match facts.purpose {
            Purpose::Login => Some(watched.login(&facts, Some(reason))),
            _ => None,
        };
        let mut state = self.state();
        add_new(&mut state.counts, counts, &mut counted);
        let backend = Arc::clone(&watched.backend);
        let Some(login) = login else {
            // Who sends something else or nothing is no player, but somebody who looks for open ports
            if facts.purpose == Purpose::Unknown && reason != EndReason::Shutdown {
                *state.failed_joins.entry((backend, reason, LoginStep::Handshake)).or_default() += 1;
            }
            return;
        };
        let end = End {
            trace: login.trace,
            ended_at: login.started_at + login.length.as_nanos() as u64,
            length: login.length,
            way: login.way.clone(),
            has_joined: facts.has_joined,
            reason,
            fault: facts.fault,
            player: facts.player.clone(),
            counts,
        };
        if facts.has_joined {
            if let Some(it) = state.joins.get_mut(&login.way) {
                it.now = it.now.saturating_sub(1);
            }
            *state.disconnects.entry((backend, reason)).or_default() += 1;
            self.lengths.add(login.length);
        } else {
            state.joining = state.joining.saturating_sub(1);
            *state.failed_joins.entry((backend, reason, login.steps.current())).or_default() += 1;
            self.add_steps(&login.steps);
            self.queue_login(&mut state, login);
        }
        let State { ends, lost_ends, .. } = &mut *state;
        queue(ends, lost_ends, end);
        self.tell(&state);
    }
}
