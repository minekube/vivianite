//! Sends the telemetry to the collector, now and then
//!
//! Nothing waits for this. If the collector is slow or gone, only what waits here is lost, and that is counted. The metrics are sums since
//! the start, so a request that fails loses nothing of them.
// Partly taken from Geyserite, see NOTICE

use super::http::{Client, Problem};
use super::otlp::{self, Kind, Label, Message, Metric, Metrics, Number, Period, Value, request};
use super::process::Process;
use super::settings::{Settings, Signal, Target};
use super::{COUNTERS, End, EndReason, Fault, Login, LoginStep, Telemetry, Way, add_new, name, unix_now};
use flate2::Compression;
use flate2::write::GzEncoder;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::task::JoinHandle;
use tokio::time::{Instant, MissedTickBehavior, interval_at, timeout};
use vivianite::Direction;

/// How many logins or ends of sessions are sent at once
const TOGETHER: usize = 64;
/// How long the program waits for the collector when it ends
const LAST_EXPORT: Duration = Duration::from_secs(2);

/// Sends the telemetry until it is stopped
pub struct Running {
    exporter: Arc<Exporter>,
    task: JoinHandle<()>,
}

pub(super) struct Exporter {
    pub telemetry: Arc<Telemetry>,
    client: Client,
    /// Whether the last request failed, by signal, so that this is only logged once
    fails: [AtomicBool; 3],
}

/// The next message with logins or ends
struct Waiting {
    /// How many are in it
    count: usize,
    /// How many were lost up to now
    lost_before: u64,
    message: Vec<u8>,
}

/// What became of a request
enum Outcome {
    /// The collector took all but so many of the points, spans or records
    Sent { rejected: u64 },
    /// The collector will never take this
    Refused,
    /// It may work later
    Failed,
}

impl Running {
    /// Starts if the variables name a collector. It needs the runtime of tokio.
    pub fn start(variable: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let settings = Settings::read(variable, &mut |it| eprintln!("WARN telemetry: {it}"))?;
        let exporter = match Exporter::new(settings) {
            Ok(it) => Arc::new(it),
            Err(reason) => {
                eprintln!("WARN telemetry: nothing is sent, as TLS doesn't work: {reason}");
                return None;
            }
        };
        // Not where, as the address can have a secret in it
        eprintln!("INFO telemetry goes to an OpenTelemetry collector every {:?}", exporter.telemetry.settings.interval);
        Some(Self { task: tokio::spawn(Arc::clone(&exporter).run()), exporter })
    }

    /// For [`crate::listen`]
    pub fn telemetry(&self) -> Arc<Telemetry> {
        Arc::clone(&self.exporter.telemetry)
    }

    /// Whoever is still there counts as gone. Sends the rest, unless the collector takes too long.
    pub async fn stop(self) {
        self.task.abort();
        // It must not send anything at the same time
        let _ = self.task.await;
        self.exporter.stop().await;
    }
}

impl Exporter {
    pub fn new(settings: Settings) -> Result<Self, String> {
        let client = Client::new(settings.targets.iter().flatten().map(|it| &it.address))?;
        Ok(Self::with(settings, client))
    }

    pub fn with(settings: Settings, client: Client) -> Self {
        Self { telemetry: Telemetry::new(settings), client, fails: Default::default() }
    }

    async fn run(self: Arc<Self>) {
        let period = self.telemetry.settings.interval;
        let mut interval = interval_at(Instant::now() + period, period);
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = interval.tick() => self.export().await,
                // While the collector is gone, not each player who leaves should be a reason to try it again
                () = self.telemetry.has_many.notified(), if !self.fails_with_records() => self.export_records().await,
            }
        }
    }

    fn fails_with_records(&self) -> bool {
        self.fails.iter().skip(Signal::Traces as usize).any(|it| it.load(Ordering::Relaxed))
    }

    pub async fn stop(&self) {
        let sessions: Vec<_> = self.telemetry.state().sessions.values().map(|(it, _)| Arc::clone(it)).collect();
        sessions.iter().for_each(|it| it.shut_down());
        // Together, as one of them alone could need all of the time
        let all = async { tokio::join!(self.export_all(Signal::Traces), self.export_all(Signal::Logs), self.export_metrics()) };
        let _ = timeout(LAST_EXPORT, all).await;
    }

    pub async fn export(&self) {
        self.export_records().await;
        // Last, as they tell what became of the others
        self.export_metrics().await;
    }

    async fn export_metrics(&self) {
        if let [Some(target), ..] = &self.telemetry.settings.targets {
            self.send(Signal::Metrics, target, self.telemetry.metrics(Path::new("/"))).await;
        }
    }

    async fn export_records(&self) {
        self.export_all(Signal::Traces).await;
        self.export_all(Signal::Logs).await;
    }

    /// Sends what waits for a signal until nothing is left or it fails
    async fn export_all(&self, signal: Signal) {
        while let Some(Waiting { count, lost_before, message }) = self.telemetry.waiting(signal) {
            let outcome = match self.telemetry.settings.targets.get(signal as usize) {
                Some(Some(target)) => self.send(signal, target, message).await,
                _ => Outcome::Sent { rejected: 0 },
            };
            match outcome {
                // A login has several spans
                Outcome::Sent { rejected } => self.telemetry.done(signal, count, lost_before, rejected.min(count as u64)),
                Outcome::Refused => self.telemetry.done(signal, count, lost_before, count as u64),
                Outcome::Failed => return,
            }
        }
    }

    async fn send(&self, signal: Signal, target: &Target, message: Vec<u8>) -> Outcome {
        let message = if target.is_compressed { compressed(&message) } else { message };
        let request = self.client.post(&target.address, &target.headers, target.is_compressed, &message);
        // Not why a collector rejects something, as anything can be in that text
        let (outcome, problem) = match timeout(target.timeout, request).await {
            Ok(Ok((200..300, answer))) => match otlp::rejected(&answer) {
                0 => (Outcome::Sent { rejected: 0 }, None),
                rejected => (Outcome::Sent { rejected }, Some(format!("it rejects {rejected} of them"))),
            },
            // As the specification says, only these are tried again
            Ok(Ok((status @ (429 | 502 | 503 | 504), _))) => (Outcome::Failed, Some(format!("it answered {status}"))),
            Ok(Ok((status, _))) => (Outcome::Refused, Some(format!("it answered {status}"))),
            Ok(Err(Problem::Unreachable)) => (Outcome::Failed, Some("it can't be reached".to_owned())),
            Ok(Err(Problem::Encryption)) => (
                Outcome::Failed,
                Some("there is no encrypted connection to it, or no known authority has signed its certificate".to_owned()),
            ),
            Ok(Err(Problem::Nonsense)) => (Outcome::Failed, Some("it doesn't answer with HTTP. Is this its port for gRPC?".to_owned())),
            Err(_) => (Outcome::Failed, Some("it takes too long".to_owned())),
        };
        if problem.is_some()
            && let Some(it) = self.telemetry.state().failed_exports.get_mut(signal as usize)
        {
            *it += 1;
        }
        let failed_before = self.fails.get(signal as usize).is_some_and(|it| it.swap(problem.is_some(), Ordering::Relaxed));
        match problem {
            Some(problem) if !failed_before => eprintln!("WARN telemetry: the collector doesn't get the {}, {problem}", signal.name()),
            None if failed_before => eprintln!("INFO telemetry: the collector gets the {} again", signal.name()),
            _ => {}
        }
        outcome
    }
}

fn compressed(message: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    // A Vec takes everything
    let _ = encoder.write_all(message);
    encoder.finish().unwrap_or_default()
}

const fn metric(name: &'static str, unit: &'static str, description: &'static str) -> Metric {
    Metric { name, unit, description }
}

const BACKEND: &str = "vivianite.backend";
const CLIENT: &str = "vivianite.client.version";
const SERVER: &str = "vivianite.server.version";
const REASON: &str = "vivianite.disconnect.reason";
const STEP: &str = "vivianite.login.step";
const ERROR: &str = "error.type";

impl Way {
    fn labels(&self) -> [Label<'_>; 3] {
        [(BACKEND, &self.backend), (CLIENT, self.client), (SERVER, self.server)]
    }
}

impl Telemetry {
    /// The next logins or ends for a signal
    fn waiting(&self, signal: Signal) -> Option<Waiting> {
        let state = self.state();
        let (logins, ends, lost_before): (Vec<Login>, Vec<End>, u64) = match signal {
            Signal::Traces => (state.logins.iter().take(TOGETHER).cloned().collect(), Vec::new(), state.lost_logins),
            _ => (Vec::new(), state.ends.iter().take(TOGETHER).cloned().collect(), state.lost_ends),
        };
        drop(state);
        let count = logins.len() + ends.len();
        (count > 0).then(|| {
            let message = request(&self.settings.resource, |scope| {
                logins.iter().for_each(|it| write_login(scope, it));
                ends.iter().for_each(|it| write_end(scope, it));
            });
            Waiting { count, lost_before, message }
        })
    }

    /// The first ones that waited are gone, and `lost` of them for good
    fn done(&self, signal: Signal, count: usize, lost_before: u64, lost: u64) {
        let state = &mut *self.state();
        let (lost_sum, waiting) = match signal {
            Signal::Traces => (&mut state.lost_logins, state.logins.len()),
            _ => (&mut state.lost_ends, state.ends.len()),
        };
        // The first of them had to go already if too many came meanwhile
        let gone = *lost_sum - lost_before;
        let left = count.saturating_sub(usize::try_from(gone).unwrap_or(usize::MAX)).min(waiting);
        // Those count as lost already
        *lost_sum += lost.min(left as u64);
        if signal == Signal::Traces {
            state.logins.drain(..left);
        } else {
            state.ends.drain(..left);
        }
    }

    pub(super) fn metrics(&self, root: &Path) -> Vec<u8> {
        let process = Process::read(root);
        request(&self.settings.resource, |scope| {
            let metrics = &mut Metrics { message: scope, period: Period { start: self.started_at, now: unix_now() } };
            self.write_players(metrics);
            self.write_counts(metrics);
            self.write_durations(metrics);
            write_process(metrics, &process);
        })
    }

    fn write_players(&self, metrics: &mut Metrics<'_>) {
        const CONNECTIONS: Metric = metric("vivianite.connections", "{connection}", "Open connections of clients, whatever they want");
        const PLAYERS: Metric = metric("vivianite.players", "{player}", "Players in the game");
        const JOINING: Metric = metric("vivianite.players.joining", "{player}", "Players who aren't in the game yet");
        const JOINS: Metric = metric("vivianite.joins", "{player}", "Players who got into the game");
        const FAILED: Metric = metric("vivianite.joins.failed", "{player}", "Connections that ended before that, by why and in which step");
        const DISCONNECTS: Metric = metric("vivianite.disconnects", "{player}", "Players who left the game, by why");
        const FAULTS: Metric =
            metric("vivianite.translation.errors", "{packet}", "Packets that could not be translated, which ends the connection");

        let whole = Number::Whole;
        let state = self.state();
        metrics.numbers(&CONNECTIONS, Kind::Amount, [([], whole(state.sessions.len() as u64))]);
        metrics.numbers(&JOINING, Kind::Amount, [([], whole(state.joining))]);
        // A collector goes on with the last number for minutes if there is none anymore, so those that have left count as 0
        metrics.numbers(&PLAYERS, Kind::Amount, state.joins.iter().map(|(way, it)| (way.labels(), whole(it.now))));
        metrics.numbers(&JOINS, Kind::Counter, state.joins.iter().map(|(way, it)| (way.labels(), whole(it.all))));
        let failed = state.failed_joins.iter();
        let failed =
            failed.map(|((backend, reason, step), it)| ([(BACKEND, &**backend), (ERROR, reason.name()), (STEP, step.name())], whole(*it)));
        metrics.numbers(&FAILED, Kind::Counter, failed);
        let disconnects = state.disconnects.iter();
        let disconnects = disconnects.map(|((backend, reason), it)| ([(BACKEND, &**backend), (REASON, reason.name())], whole(*it)));
        metrics.numbers(&DISCONNECTS, Kind::Counter, disconnects);
        let faults = state.faults.iter();
        let faults = faults.map(|((to, step, kind), it)| ([(DIRECTION, *to), (TRANSLATION, *step), (ERROR, *kind)], whole(*it)));
        metrics.numbers(&FAULTS, Kind::Counter, faults);
    }

    fn write_counts(&self, metrics: &mut Metrics<'_>) {
        const LOST: Metric = metric("vivianite.telemetry.lost", "{record}", "Logins and ends of sessions that the collector never got");
        const FAILED: Metric = metric("vivianite.telemetry.failed", "{request}", "Requests to the collector that failed");

        let (counts, lost, failed) = {
            let state = &mut *self.state();
            for (watched, counted) in state.sessions.values_mut() {
                add_new(&mut state.counts, watched.counts.read(), counted);
            }
            (state.counts, [state.lost_logins, state.lost_ends], state.failed_exports)
        };
        let mut counts = counts.into_iter();
        for counters in COUNTERS.chunk_by(|one, other| one.metric.name == other.metric.name) {
            if let Some(first) = counters.first() {
                let points = counters.iter().zip(counts.by_ref().take(counters.len()));
                metrics.numbers(&first.metric, Kind::Counter, points.map(|(it, count)| (it.labels, Number::Whole(count))));
            }
        }
        let signal = |(signal, count): (Signal, u64)| ([("signal", signal.name())], Number::Whole(count));
        metrics.numbers(&LOST, Kind::Counter, [Signal::Traces, Signal::Logs].into_iter().zip(lost).map(signal));
        metrics.numbers(&FAILED, Kind::Counter, Signal::ALL.into_iter().zip(failed).map(signal));
    }

    fn write_durations(&self, metrics: &mut Metrics<'_>) {
        const TRANSLATIONS: Metric =
            metric("vivianite.translation.duration", "s", "How long it takes to translate a packet, for one of 16 packets");
        const LENGTHS: Metric = metric("vivianite.session.duration", "s", "How long players stayed");
        const STEPS: Metric = metric("vivianite.login.step.duration", "s", "How long the steps of a login take");

        let directions = [Direction::Clientbound, Direction::Serverbound].into_iter().zip(&self.translations);
        metrics.durations(&TRANSLATIONS, directions.map(|(to, it)| ([(DIRECTION, name(to))], it.durations())));
        metrics.durations(&LENGTHS, [([], self.lengths.durations())]);
        metrics.durations(&STEPS, LoginStep::ALL.into_iter().zip(&self.steps).map(|(step, it)| ([(STEP, step.name())], it.durations())));
    }
}

const DIRECTION: &str = "vivianite.translation.direction";
const TRANSLATION: &str = "vivianite.translation.step";

fn write_process(metrics: &mut Metrics<'_>, process: &Process) {
    const MEMORY: Metric = metric("process.memory.usage", "By", "Memory that the process has");
    const PEAK: Metric = metric("vivianite.memory.peak", "By", "The most it ever had");
    const LIMIT: Metric = metric("vivianite.memory.limit", "By", "The limit of its container");
    const LIMITED: Metric = metric("vivianite.memory.limited", "By", "What counts for that limit");
    const PROCESSOR: Metric = metric("process.cpu.time", "s", "Time of the processor since the start");

    let limit = process.limit.as_ref();
    let amounts =
        [(MEMORY, process.memory), (PEAK, process.peak), (LIMIT, limit.map(|it| it.bytes)), (LIMITED, limit.and_then(|it| it.used))];
    for (metric, bytes) in &amounts {
        metrics.numbers(metric, Kind::Amount, bytes.map(|it| ([], Number::Whole(it))));
    }
    metrics.numbers(&PROCESSOR, Kind::Counter, process.time.map(|it| ([], Number::Seconds(it.as_secs_f64()))));
}

const INTERNAL: u64 = 1;
const ANSWERS: u64 = 2;

struct Span<'a> {
    id: &'a [u8],
    parent: &'a [u8],
    name: &'a str,
    kind: u64,
    /// After the begin of the login
    time: (Duration, Duration),
}

fn write_span(scope: &mut Message, login: &Login, span: &Span<'_>, attributes: &[(&str, Value<'_>)]) {
    let time = |it: Duration| login.started_at + it.as_nanos() as u64;
    let has_failed = attributes.iter().any(|(name, _)| *name == ERROR);
    scope.message(2, |message| {
        message.bytes(1, &login.trace);
        message.bytes(2, span.id);
        message.bytes(4, span.parent);
        message.text(5, span.name);
        message.number(6, span.kind);
        message.fixed64(7, time(span.time.0));
        message.fixed64(8, time(span.time.1));
        attributes.iter().for_each(|(name, value)| message.attribute(9, name, value));
        // Error, or not set
        message.message(15, |status| status.number(3, if has_failed { 2 } else { 0 }));
    });
}

/// The login is a span with one for each step in it
fn write_login(scope: &mut Message, login: &Login) {
    let (root, other) = login.trace.split_at(8);
    let failed = login.failed.map(|it: EndReason| (ERROR, Value::Text(it.name())));
    let mut attributes: Vec<_> = login.way.labels().map(|(name, value)| (name, Value::Text(value))).into();
    attributes.extend(failed);
    let span = Span { id: root, parent: &[], name: "login", kind: ANSWERS, time: (Duration::ZERO, login.length) };
    write_span(scope, login, &span, &attributes);

    // Always the same, as the collector may get it twice
    let id = |step: LoginStep| u64::from_be_bytes(other.try_into().unwrap_or_default()).wrapping_add(step as u64).to_be_bytes();
    let mut last = Duration::ZERO;
    for (step, start, end) in login.steps.done() {
        write_span(scope, login, &Span { id: &id(step), parent: root, name: step.name(), kind: INTERNAL, time: (start, end) }, &[]);
        last = end;
    }
    if let Some(failed) = failed {
        let step = login.steps.current();
        let time = (last, login.length.max(last));
        write_span(scope, login, &Span { id: &id(step), parent: root, name: step.name(), kind: INTERNAL, time }, &[failed]);
    }
}

fn write_end(scope: &mut Message, end: &End) {
    const INFO: u64 = 9;
    const NAME: &str = "vivianite.session.end";

    let mut attributes: Vec<(&str, Value<'_>)> = end.way.labels().map(|(name, value)| (name, Value::Text(value))).into();
    attributes.extend([
        ("vivianite.session.duration", Value::Seconds(end.length.as_secs_f64())),
        ("vivianite.session.joined", Value::Flag(end.has_joined)),
        (REASON, Value::Text(end.reason.name())),
    ]);
    // Most have only half of them, as they are translated or not
    let counts = COUNTERS.iter().zip(end.counts).filter(|(_, count)| *count > 0);
    attributes.extend(counts.map(|(counter, count)| (counter.attribute, Value::Number(count))));
    let packet;
    if let Some(Fault { direction, step, kind, packet: of }) = end.fault {
        attributes.extend([(DIRECTION, direction), (TRANSLATION, step), (ERROR, kind)].map(|(name, it)| (name, Value::Text(it))));
        if let Some((state, id)) = of {
            packet = format!("{state:?} {id:#04x}").to_lowercase();
            attributes.push(("vivianite.translation.packet", Value::Text(&packet)));
        }
    }
    if let Some((name, value)) = &end.player {
        attributes.push((name, Value::Text(value)));
    }
    let (span, _) = end.trace.split_at(8);
    scope.message(2, |record| {
        record.fixed64(1, end.ended_at);
        record.number(2, INFO);
        record.text(3, "INFO");
        record.message(5, |body| body.text(1, "A session ended"));
        attributes.iter().for_each(|(name, value)| record.attribute(6, name, value));
        record.bytes(9, &end.trace);
        record.bytes(10, span);
        record.fixed64(11, end.ended_at);
        record.text(12, NAME);
    });
}
