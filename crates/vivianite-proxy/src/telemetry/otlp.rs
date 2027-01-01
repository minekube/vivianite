//! Writes the messages of OTLP, the protocol of OpenTelemetry collectors
//!
//! The names and numbers of the fields are those of `opentelemetry-proto` 1.x, whose messages are stable. The tests read what is
//! written here with the official crate.
// Taken from Geyserite, see NOTICE

/// A message of Protocol Buffers. Fields with their default value may be left out.
#[derive(Default)]
pub struct Message(Vec<u8>);

const VARINT: u32 = 0;
const FIXED_64: u32 = 1;
const BYTES: u32 = 2;

impl Message {
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }

    fn varint(&mut self, mut value: u64) {
        while value >= 0x80 {
            self.0.push(value as u8 | 0x80);
            value >>= 7;
        }
        self.0.push(value as u8);
    }

    fn tag(&mut self, field: u32, wire_type: u32) {
        self.varint(u64::from(field << 3 | wire_type));
    }

    pub fn number(&mut self, field: u32, value: u64) {
        self.tag(field, VARINT);
        self.varint(value);
    }

    pub fn fixed64(&mut self, field: u32, value: u64) {
        self.tag(field, FIXED_64);
        self.0.extend(value.to_le_bytes());
    }

    pub fn double(&mut self, field: u32, value: f64) {
        self.fixed64(field, value.to_bits());
    }

    pub fn bytes(&mut self, field: u32, value: &[u8]) {
        self.tag(field, BYTES);
        self.varint(value.len() as u64);
        self.0.extend_from_slice(value);
    }

    pub fn text(&mut self, field: u32, value: &str) {
        self.bytes(field, value.as_bytes());
    }

    /// A message in this one. Its length comes first, but is only known afterwards.
    pub fn message(&mut self, field: u32, write: impl FnOnce(&mut Self)) {
        self.tag(field, BYTES);
        let start = self.0.len();
        write(self);
        let end = self.0.len();
        self.varint((end - start) as u64);
        let length_size = self.0.len() - end;
        if let Some(message) = self.0.get_mut(start..) {
            message.rotate_right(length_size);
        }
    }

    fn packed(&mut self, field: u32, values: impl ExactSizeIterator<Item = u64>) {
        self.tag(field, BYTES);
        self.varint(values.len() as u64 * 8);
        values.for_each(|value| self.0.extend(value.to_le_bytes()));
    }

    pub fn attribute(&mut self, field: u32, name: &str, value: &Value<'_>) {
        self.message(field, |attribute| {
            attribute.text(1, name);
            attribute.message(2, |any| match value {
                Value::Text(text) => any.text(1, text),
                Value::Flag(flag) => any.number(2, (*flag).into()),
                Value::Number(number) => any.number(3, *number),
                Value::Seconds(seconds) => any.double(4, *seconds),
            });
        });
    }
}

/// The value of an attribute
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value<'a> {
    Text(&'a str),
    Flag(bool),
    Number(u64),
    Seconds(f64),
}

/// The label of a point of a metric. Every combination of values is a series that the collector and whoever stores it keep for weeks. So
/// its value is a constant of this program or the name of a backend from its config: nothing of a single player may be in one, and nothing
/// that a client or a server chooses.
pub type Label<'a> = (&'static str, &'a str);

/// How the values of a metric behave
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Only grows
    Counter,
    /// Can be added up for all instances, but goes up and down
    Amount,
}

pub struct Metric {
    pub name: &'static str,
    pub unit: &'static str,
    pub description: &'static str,
}

/// When the counting began and when it was looked at, in nanoseconds since 1970
#[derive(Clone, Copy)]
pub struct Period {
    pub start: u64,
    pub now: u64,
}

const CUMULATIVE: u64 = 2;

/// The metrics of one request, after each other
pub struct Metrics<'a> {
    pub message: &'a mut Message,
    pub period: Period,
}

impl Metrics<'_> {
    fn metric(&mut self, metric: &Metric, write: impl FnOnce(&mut Message, Period)) {
        let period = self.period;
        self.message.message(2, |message| {
            message.text(1, metric.name);
            message.text(2, metric.description);
            message.text(3, metric.unit);
            write(message, period);
        });
    }

    /// A metric with a point for each combination of labels. Without any it is left out.
    pub fn numbers<'l, L: AsRef<[Label<'l>]>>(&mut self, metric: &Metric, kind: Kind, points: impl IntoIterator<Item = (L, Number)>) {
        let mut points = points.into_iter().peekable();
        if points.peek().is_none() {
            return;
        }
        self.metric(metric, |message, period| {
            message.message(7, |sum| {
                for (labels, number) in points {
                    sum.message(1, |point| {
                        write_period(point, period);
                        match number {
                            Number::Whole(number) => point.fixed64(6, number),
                            Number::Seconds(seconds) => point.double(4, seconds),
                        }
                        write_labels(point, 7, labels.as_ref());
                    });
                }
                sum.number(2, CUMULATIVE);
                sum.number(3, (kind == Kind::Counter).into());
            });
        });
    }

    /// How often something took how long, in seconds
    pub fn durations<'l, L: AsRef<[Label<'l>]>>(&mut self, metric: &Metric, points: impl IntoIterator<Item = (L, Durations)>) {
        self.metric(metric, |message, period| {
            message.message(9, |histogram| {
                for (labels, durations) in points {
                    histogram.message(1, |point| {
                        write_period(point, period);
                        point.fixed64(4, durations.counts.iter().sum());
                        point.double(5, durations.sum);
                        point.packed(6, durations.counts.iter().copied());
                        point.packed(7, durations.bounds.iter().map(|bound| bound.to_bits()));
                        write_labels(point, 9, labels.as_ref());
                    });
                }
                histogram.number(2, CUMULATIVE);
            });
        });
    }
}

pub struct Durations {
    pub bounds: &'static [f64],
    /// One more than `bounds`, for what is longer
    pub counts: Vec<u64>,
    pub sum: f64,
}

#[derive(Debug, Clone, Copy)]
pub enum Number {
    Whole(u64),
    Seconds(f64),
}

fn write_period(point: &mut Message, period: Period) {
    point.fixed64(2, period.start);
    point.fixed64(3, period.now);
}

fn write_labels(point: &mut Message, field: u32, labels: &[Label<'_>]) {
    for (name, value) in labels {
        point.attribute(field, name, &Value::Text(value));
    }
}

/// How many points, spans or records a collector rejects with its answer, which is `partial_success` in it for all of the three signals.
/// Nothing if it can't be read.
pub fn rejected(answer: &[u8]) -> u64 {
    fn varint(rest: &mut &[u8]) -> Option<u64> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let (byte, others) = rest.split_first()?;
            *rest = others;
            value |= u64::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }
    /// The bytes of a message in the field, or the number in it
    fn field(mut message: &[u8], wanted: u64) -> Option<(&[u8], u64)> {
        while !message.is_empty() {
            let tag = varint(&mut message)?;
            let (content, number) = match (tag & 7) as u32 {
                VARINT => (&[][..], varint(&mut message)?),
                BYTES => {
                    let length = usize::try_from(varint(&mut message)?).ok()?;
                    let (content, others) = message.split_at_checked(length)?;
                    message = others;
                    (content, 0)
                }
                _ => return None,
            };
            if tag >> 3 == wanted {
                return Some((content, number));
            }
        }
        None
    }
    let partial_success = field(answer, 1).map_or(&[][..], |(content, _)| content);
    // It is signed
    field(partial_success, 1).and_then(|(_, number)| i64::try_from(number).ok()).unwrap_or(0).unsigned_abs()
}

/// A request for any of the three signals, as they all begin the same: who sends it, and with what
pub fn request(resource: &[(String, String)], write: impl FnOnce(&mut Message)) -> Vec<u8> {
    let mut request = Message::default();
    request.message(1, |of_resource| {
        of_resource.message(1, |message| {
            for (name, value) in resource {
                message.attribute(1, name, &Value::Text(value));
            }
        });
        of_resource.message(2, |of_scope| {
            of_scope.message(1, |scope| {
                scope.text(1, "vivianite");
                scope.text(2, env!("CARGO_PKG_VERSION"));
            });
            write(of_scope);
        });
    });
    request.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_a_collector_rejects() {
        let answer = |rejected, why: &str| {
            let mut message = Message::default();
            message.message(1, |partial| {
                partial.number(1, rejected);
                partial.text(2, why);
            });
            message.into_bytes()
        };
        assert_eq!(rejected(&answer(300, "too old")), 300);
        // Only a warning
        assert_eq!(rejected(&answer(0, "slow down")), 0);
        assert_eq!(rejected(&[]), 0);
        for nonsense in [&b"OK"[..], b"{}", &[0x0A], &[0x0A, 0xFF, 1], &[0xFF; 20], &answer(300, "too old")[..4]] {
            assert_eq!(rejected(nonsense), 0, "{nonsense:?}");
        }
    }
}
