//! A collector for OpenTelemetry that remembers what it gets
//!
//! It reads the messages with those of the official crate, so it notices if the program writes them in another way.
// Taken from Geyserite, see NOTICE

use flate2::read::GzDecoder;
use opentelemetry_proto::tonic::collector::logs::v1::ExportLogsServiceRequest;
use opentelemetry_proto::tonic::collector::metrics::v1::ExportMetricsServiceRequest;
use opentelemetry_proto::tonic::collector::trace::v1::{ExportTracePartialSuccess, ExportTraceServiceRequest, ExportTraceServiceResponse};
use opentelemetry_proto::tonic::common::v1::KeyValue;
use opentelemetry_proto::tonic::common::v1::any_value::Value as AnyValue;
use opentelemetry_proto::tonic::metrics::v1::metric::Data;
use opentelemetry_proto::tonic::metrics::v1::number_data_point::Value as Number;
use prost::Message;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Read;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

pub type Attributes = BTreeMap<String, Value>;

/// The value of a metric for some labels
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    /// Of a histogram it is the sum
    pub value: f64,
    /// How often something was measured, only of a histogram
    pub count: Option<u64>,
    pub only_grows: bool,
}

#[derive(Debug, Clone)]
pub struct Span {
    pub name: String,
    pub trace: Vec<u8>,
    pub id: Vec<u8>,
    pub parent: Vec<u8>,
    /// In nanoseconds since 1970
    pub time: (u64, u64),
    pub failed: bool,
    pub attributes: Attributes,
}

#[derive(Debug, Clone)]
pub struct Record {
    pub name: String,
    pub trace: Vec<u8>,
    pub attributes: Attributes,
}

/// Everything the collector got so far
#[derive(Debug, Default)]
pub struct Collected {
    /// The newest points by the name of their metric and their labels
    pub points: BTreeMap<(String, Vec<(String, String)>), Point>,
    pub spans: Vec<Span>,
    pub records: Vec<Record>,
    /// Who sent it
    pub resource: Attributes,
    /// The head of each request
    pub heads: Vec<String>,
    /// The path and the body, as it was before compression
    pub bodies: Vec<(String, Vec<u8>)>,
}

impl Collected {
    /// The value of a metric for exactly these labels
    pub fn value(&self, name: &str, labels: &[(&str, &str)]) -> Option<f64> {
        self.point(name, labels).map(|it| it.value)
    }

    pub fn point(&self, name: &str, labels: &[(&str, &str)]) -> Option<&Point> {
        let mut labels: Vec<_> = labels.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())).collect();
        labels.sort();
        self.points.get(&(name.to_owned(), labels))
    }

    /// Where a text is in what was sent
    pub fn paths_with(&self, text: &str) -> Vec<&str> {
        let has = |body: &[u8]| body.windows(text.len()).any(|it| it == text.as_bytes());
        self.bodies.iter().filter(|(_, body)| has(body)).map(|(path, _)| path.as_str()).collect()
    }

    fn add(&mut self, path: &str, body: &[u8]) {
        match path {
            "/v1/metrics" => {
                for of_resource in ExportMetricsServiceRequest::decode(body).unwrap().resource_metrics {
                    self.resource = attributes(of_resource.resource.unwrap().attributes);
                    for metric in of_resource.scope_metrics.into_iter().flat_map(|it| it.metrics) {
                        assert!(!metric.unit.is_empty() && !metric.description.is_empty(), "{} is not described", metric.name);
                        self.add_metric(&metric.name, metric.data.unwrap());
                    }
                }
            }
            "/v1/traces" => {
                for of_resource in ExportTraceServiceRequest::decode(body).unwrap().resource_spans {
                    for span in of_resource.scope_spans.into_iter().flat_map(|it| it.spans) {
                        assert!(span.start_time_unix_nano <= span.end_time_unix_nano);
                        self.spans.push(Span {
                            name: span.name,
                            trace: span.trace_id,
                            id: span.span_id,
                            parent: span.parent_span_id,
                            time: (span.start_time_unix_nano, span.end_time_unix_nano),
                            failed: span.status.is_some_and(|it| it.code == 2),
                            attributes: attributes(span.attributes),
                        });
                    }
                }
            }
            "/v1/logs" => {
                for of_resource in ExportLogsServiceRequest::decode(body).unwrap().resource_logs {
                    for record in of_resource.scope_logs.into_iter().flat_map(|it| it.log_records) {
                        assert!(record.time_unix_nano > 0 && record.body.is_some(), "an empty record");
                        let attributes = attributes(record.attributes);
                        self.records.push(Record { name: record.event_name, trace: record.trace_id, attributes });
                    }
                }
            }
            other => panic!("nothing is at {other}"),
        }
    }

    fn add_metric(&mut self, name: &str, data: Data) {
        const CUMULATIVE: i32 = 2;
        let mut points = Vec::new();
        match data {
            Data::Sum(sum) => {
                assert_eq!(sum.aggregation_temporality, CUMULATIVE, "{name}");
                for point in sum.data_points {
                    let value = match point.value.unwrap() {
                        Number::AsDouble(value) => value,
                        Number::AsInt(value) => value as f64,
                    };
                    assert!(0 < point.start_time_unix_nano && point.start_time_unix_nano <= point.time_unix_nano);
                    points.push((point.attributes, Point { value, count: None, only_grows: sum.is_monotonic }));
                }
            }
            Data::Histogram(histogram) => {
                assert_eq!(histogram.aggregation_temporality, CUMULATIVE, "{name}");
                for point in histogram.data_points {
                    assert_eq!(point.bucket_counts.len(), point.explicit_bounds.len() + 1, "{name}");
                    assert!(point.explicit_bounds.is_sorted());
                    assert_eq!(point.bucket_counts.iter().sum::<u64>(), point.count, "{name}");
                    points.push((point.attributes, Point { value: point.sum.unwrap(), count: Some(point.count), only_grows: true }));
                }
            }
            _ => panic!("{name} is neither a sum nor a histogram"),
        }
        for (labels, point) in points {
            let labels = attributes(labels).into_iter().map(|(name, value)| (name, value.as_str().unwrap().to_owned())).collect();
            self.points.insert((name.to_owned(), labels), point);
        }
    }
}

fn attributes(list: Vec<KeyValue>) -> Attributes {
    let mut attributes = Attributes::new();
    for KeyValue { key, value, .. } in list {
        let value = match value.and_then(|it| it.value).unwrap() {
            AnyValue::StringValue(value) => value.into(),
            AnyValue::BoolValue(value) => value.into(),
            AnyValue::IntValue(value) => value.into(),
            AnyValue::DoubleValue(value) => value.into(),
            other => panic!("{key} is {other:?}"),
        };
        assert!(attributes.insert(key.clone(), value).is_none(), "{key} is there twice");
    }
    attributes
}

#[derive(Default)]
struct Shared {
    collected: Mutex<Collected>,
    /// The status it answers with, or one of the others below
    answer: AtomicU16,
    /// How many points, spans or records of each request it says that it doesn't want
    rejects: AtomicU64,
    requests: AtomicU64,
}

/// Listens until it is dropped
pub struct Collector {
    pub address: SocketAddr,
    shared: Arc<Shared>,
    task: tokio::task::JoinHandle<()>,
}

/// For [`Collector::answer_with`]: takes everything and says nothing
pub const NOTHING: u16 = 0;
/// Says that it is well, and then never stops talking
pub const ENDLESS: u16 = 1;
/// Doesn't even read
pub const ASLEEP: u16 = 2;

impl Collector {
    pub async fn start() -> Self {
        Self::start_with(None).await
    }

    pub async fn start_with(tls: Option<TlsAcceptor>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let shared = Arc::new(Shared { answer: AtomicU16::new(200), ..Default::default() });
        let task = tokio::spawn({
            let shared = Arc::clone(&shared);
            async move {
                while let Ok((stream, _)) = listener.accept().await {
                    let (shared, tls) = (Arc::clone(&shared), tls.clone());
                    tokio::spawn(async move {
                        match tls {
                            // Whoever doesn't trust it is gone
                            Some(tls) => {
                                if let Ok(stream) = tls.accept(stream).await {
                                    serve(stream, &shared).await;
                                }
                            }
                            None => serve(stream, &shared).await,
                        }
                    });
                }
            }
        });
        Self { address, shared, task }
    }

    pub fn endpoint(&self) -> String {
        format!("http://{}", self.address)
    }

    /// The status of the next answers, or one of the others
    pub fn answer_with(&self, status: u16) {
        self.shared.answer.store(status, Ordering::Relaxed);
    }

    /// Takes the next requests, but says that it doesn't want so many of the things in them
    pub fn reject(&self, count: u64) {
        self.shared.rejects.store(count, Ordering::Relaxed);
    }

    /// How many requests have come, with those that it didn't take
    pub fn requests(&self) -> u64 {
        self.shared.requests.load(Ordering::Relaxed)
    }

    /// Fails if one of the requests was wrong
    pub fn collected(&self) -> MutexGuard<'_, Collected> {
        self.shared.collected.lock().unwrap()
    }

    pub async fn until<T>(&self, what: &str, find: impl Fn(&Collected) -> Option<T>) -> T {
        for _ in 0..1000 {
            if let Some(it) = find(&self.collected()) {
                return it;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("the collector waits for {what}, but only has {:#?}", self.collected().points)
    }
}

impl Drop for Collector {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Answers one request. Whoever gives up in the middle of it isn't wrong.
async fn serve(mut stream: impl AsyncRead + AsyncWrite + Unpin, shared: &Shared) {
    let answer = shared.answer.load(Ordering::Relaxed);
    shared.requests.fetch_add(1, Ordering::Relaxed);
    if answer == ASLEEP {
        return std::future::pending().await;
    }
    let mut received = Vec::new();
    let end = loop {
        if let Some(end) = received.windows(4).position(|it| it == b"\r\n\r\n") {
            break end;
        }
        if stream.read_buf(&mut received).await.unwrap_or(0) == 0 {
            return;
        }
    };
    let head = String::from_utf8(received[..end].to_vec()).unwrap();
    let mut lines = head.lines();
    let path = lines.next().unwrap().strip_prefix("POST ").unwrap().strip_suffix(" HTTP/1.1").unwrap().to_owned();
    let headers: BTreeMap<_, _> = lines.map(|it| it.split_once(": ").unwrap()).collect();
    assert_eq!(headers["content-type"], "application/x-protobuf");
    assert!(!headers["host"].is_empty());
    let length: usize = headers["content-length"].parse().unwrap();
    let mut body = received.split_off(end + 4);
    while body.len() < length {
        if stream.read_buf(&mut body).await.unwrap_or(0) == 0 {
            return;
        }
    }
    assert_eq!(body.len(), length);
    if headers.get("content-encoding") == Some(&"gzip") {
        let mut whole = Vec::new();
        GzDecoder::new(&body[..]).read_to_end(&mut whole).unwrap();
        body = whole;
    }
    if answer == NOTHING {
        return std::future::pending().await;
    }
    if answer == ENDLESS {
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n").await;
        while stream.write_all(&[b"400\r\n", &[0xFF; 0x400][..], b"\r\n"].concat()).await.is_ok() {}
        return;
    }
    if answer == 200 {
        let mut collected = shared.collected.lock().unwrap();
        collected.add(&path, &body);
        collected.heads.push(head.clone());
        collected.bodies.push((path, body));
    }
    // The messages for all three signals are the same
    let partial_success = match shared.rejects.load(Ordering::Relaxed) as i64 {
        0 => None,
        rejected_spans => Some(ExportTracePartialSuccess { rejected_spans, error_message: "They are too old".into() }),
    };
    let body = ExportTraceServiceResponse { partial_success }.encode_to_vec();
    let head = format!("HTTP/1.1 {answer} Answer\r\nContent-Length: {}\r\n\r\n", body.len());
    let _ = stream.write_all(&[head.as_bytes(), &body].concat()).await;
}
