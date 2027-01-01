//! Where the telemetry goes, from the standard variables of OpenTelemetry
//!
//! <https://opentelemetry.io/docs/specs/otel/protocol/exporter/>
// Partly taken from Geyserite, see NOTICE

use super::http::{Address, Header};
use super::random_bytes;
use std::time::Duration;

/// What is sent to an address of its own
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    Metrics,
    Traces,
    Logs,
}

impl Signal {
    pub const ALL: [Self; 3] = [Self::Metrics, Self::Traces, Self::Logs];

    pub fn name(self) -> &'static str {
        match self {
            Self::Metrics => "metrics",
            Self::Traces => "traces",
            Self::Logs => "logs",
        }
    }
}

/// Has no `Debug`, as the headers are secrets
pub struct Target {
    pub address: Address,
    pub headers: Vec<Header>,
    pub timeout: Duration,
    pub is_compressed: bool,
}

/// What a record may say about who the player was
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Players {
    Unnamed,
    Uuid,
    Name,
}

/// Has no `Debug` either
pub struct Settings {
    /// In the order of [`Signal::ALL`]. Missing for what nobody wants.
    pub targets: [Option<Target>; 3],
    pub interval: Duration,
    /// What tells this instance apart from others
    pub resource: Vec<(String, String)>,
    pub players: Players,
}

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);
/// A collector that never answers must not keep the rest waiting for much longer
const LONGEST_TIMEOUT: Duration = Duration::from_secs(60);
const DEFAULT_INTERVAL: Duration = Duration::from_secs(60);
/// More often would only cost time
const SHORTEST_INTERVAL: Duration = Duration::from_secs(1);
const LONGEST_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
const PLAYERS: &str = "VIVIANITE_TELEMETRY_PLAYERS";

impl Settings {
    /// `None` if nobody asked for telemetry. What is wrong with the variables goes to `warn`, without their values.
    pub fn read(variable: impl Fn(&str) -> Option<String>, warn: &mut dyn FnMut(String)) -> Option<Self> {
        // Nobody asks for it in most programs, which then need nothing of the rest
        const ENDPOINTS: [&str; 4] = [
            "OTEL_EXPORTER_OTLP_ENDPOINT",
            "OTEL_EXPORTER_OTLP_METRICS_ENDPOINT",
            "OTEL_EXPORTER_OTLP_TRACES_ENDPOINT",
            "OTEL_EXPORTER_OTLP_LOGS_ENDPOINT",
        ];
        if !ENDPOINTS.iter().any(|it| variable(it).is_some()) {
            return None;
        }
        // As the specification wants it, an empty one is as good as none
        let variable = |name: &str| variable(name).map(|it| it.trim().to_owned()).filter(|it| !it.is_empty());
        if variable("OTEL_SDK_DISABLED").is_some_and(|it| it.eq_ignore_ascii_case("true")) {
            return None;
        }
        let targets = Signal::ALL.map(|signal| target(signal, &variable, warn));
        if targets.iter().all(Option::is_none) {
            return None;
        }
        let interval = number("OTEL_METRIC_EXPORT_INTERVAL", &variable, warn).map_or(DEFAULT_INTERVAL, Duration::from_millis);
        let players = match variable(PLAYERS).as_deref() {
            None | Some("none") => Players::Unnamed,
            Some("uuid") => Players::Uuid,
            Some("name") => Players::Name,
            Some(_) => {
                warn(format!("{PLAYERS} is ignored, as it is neither none, uuid nor name"));
                Players::Unnamed
            }
        };
        Some(Self { targets, interval: interval.clamp(SHORTEST_INTERVAL, LONGEST_INTERVAL), resource: resource(&variable), players })
    }
}

fn number(name: &str, variable: &impl Fn(&str) -> Option<String>, warn: &mut dyn FnMut(String)) -> Option<u64> {
    let number = variable(name)?.parse().ok();
    if number.is_none() {
        warn(format!("{name} is ignored, as it is no number"));
    }
    number
}

fn target(signal: Signal, variable: &impl Fn(&str) -> Option<String>, warn: &mut dyn FnMut(String)) -> Option<Target> {
    let (what, name) = (signal.name(), signal.name().to_uppercase());
    // The one for a single signal comes before the one for all of them
    let option = |option: &str| {
        let names = [format!("OTEL_EXPORTER_OTLP_{name}_{option}"), format!("OTEL_EXPORTER_OTLP_{option}")];
        names.into_iter().find_map(|name| Some((variable(&name)?, name)))
    };
    let (address, setting) = option("ENDPOINT")?;
    match variable(&format!("OTEL_{name}_EXPORTER")).as_deref() {
        None | Some("otlp") => {}
        Some("none") => return None,
        Some(_) => {
            warn(format!("OTEL_{name}_EXPORTER is neither otlp nor none, so no {what} are sent"));
            return None;
        }
    }
    // The address of a single signal is used as it is
    let below = if setting.contains(&name) { String::new() } else { format!("/v1/{what}") };
    let address = match Address::parse(&address, &below) {
        Ok(it) => it,
        Err(reason) => {
            warn(format!("{setting} {reason}, so no {what} are sent"));
            return None;
        }
    };
    let protocol = option("PROTOCOL");
    if let Some((_, setting)) = protocol.as_ref().filter(|(it, _)| it != "http/protobuf") {
        warn(format!("{setting} has to be http/protobuf, so no {what} are sent. Collectors expect it on port 4318."));
        return None;
    }
    if protocol.is_none() && address.port == 4317 {
        warn(format!("{setting} has port 4317, where collectors expect gRPC. Vivianite speaks http/protobuf, usually on port 4318."));
    }
    let compression = option("COMPRESSION");
    if let Some((_, setting)) = compression.as_ref().filter(|(it, _)| !matches!(it.as_str(), "gzip" | "none")) {
        warn(format!("{setting} is ignored, as it is neither gzip nor none"));
    }
    let timeout = option("TIMEOUT").and_then(|(_, setting)| number(&setting, variable, warn));
    Some(Target {
        address,
        headers: option("HEADERS").map(|(headers, setting)| read_headers(&headers, &setting, warn)).unwrap_or_default(),
        timeout: timeout.map_or(DEFAULT_TIMEOUT, Duration::from_millis).min(LONGEST_TIMEOUT),
        is_compressed: compression.is_some_and(|(it, _)| it == "gzip"),
    })
}

/// `name=value,name=value`, with percent signs for special characters. Of two with the same name the last one counts.
fn read_headers(text: &str, setting: &str, warn: &mut dyn FnMut(String)) -> Vec<Header> {
    let mut headers: Vec<Header> = Vec::new();
    for header in text.split(',').filter(|it| !it.trim().is_empty()) {
        let read = header.split_once('=').and_then(|(name, value)| Header::new(name.trim(), &percent_decoded(value.trim())));
        match read {
            Some(header) => {
                headers.retain(|it| it.name != header.name);
                headers.push(header);
            }
            None => warn(format!("One of the headers in {setting} is ignored, as it isn't written as name=value or can't be set")),
        }
    }
    headers
}

fn percent_decoded(text: &str) -> Vec<u8> {
    let mut decoded = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&byte, others)) = rest.split_first() {
        let hex = others.split_at_checked(2).filter(|_| byte == b'%');
        let special = hex.and_then(|(hex, others)| Some((u8::from_str_radix(str::from_utf8(hex).ok()?, 16).ok()?, others)));
        let (byte, others) = special.unwrap_or((byte, others));
        decoded.push(byte);
        rest = others;
    }
    decoded
}

/// Who sends this. The variables come first, and nothing of the machine is added.
fn resource(variable: &impl Fn(&str) -> Option<String>) -> Vec<(String, String)> {
    let own = [
        ("service.name", "vivianite".to_owned()),
        ("service.version", env!("CARGO_PKG_VERSION").to_owned()),
        // Tells several instances with the same name apart
        ("service.instance.id", instance()),
        ("telemetry.sdk.name", "vivianite".to_owned()),
        ("telemetry.sdk.language", "rust".to_owned()),
    ];
    let mut resource: Vec<(String, String)> = own.map(|(name, value)| (name.to_owned(), value)).into();
    let mut set = |name: &str, value: String| match resource.iter_mut().find(|(other, _)| other == name) {
        Some(attribute) => attribute.1 = value,
        None => resource.push((name.to_owned(), value)),
    };
    for attribute in variable("OTEL_RESOURCE_ATTRIBUTES").iter().flat_map(|it| it.split(',')) {
        if let Some((name, value)) = attribute.split_once('=').filter(|(name, _)| !name.trim().is_empty()) {
            set(name.trim(), String::from_utf8_lossy(&percent_decoded(value.trim())).into_owned());
        }
    }
    if let Some(name) = variable("OTEL_SERVICE_NAME") {
        set("service.name", name);
    }
    resource
}

/// A random UUID, as the specification asks for
fn instance() -> String {
    let number = u128::from_be_bytes(random_bytes()) & !(0xF << 76 | 0b11 << 62) | 4 << 76 | 0b10 << 62;
    uuid(number)
}

pub fn uuid(number: u128) -> String {
    let part = |shift: u32, digits: u32| number >> shift & ((1 << (4 * digits)) - 1);
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", part(96, 8), part(80, 4), part(64, 4), part(48, 4), part(0, 12))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(variables: &[(&str, &str)]) -> (Option<Settings>, Vec<String>) {
        let find = |name: &str| variables.iter().find(|(other, _)| *other == name).map(|(_, value)| (*value).to_owned());
        let mut warnings = Vec::new();
        (Settings::read(find, &mut |it| warnings.push(it)), warnings)
    }

    fn addresses(variables: &[(&str, &str)]) -> Vec<String> {
        let settings = read(variables).0.expect("it is on");
        settings.targets.iter().map(|it| it.as_ref().map_or(String::new(), |it| it.address.to_string())).collect()
    }

    const ENDPOINT: &str = "OTEL_EXPORTER_OTLP_ENDPOINT";
    const HERE: (&str, &str) = (ENDPOINT, "http://a");

    #[test]
    fn is_off_until_somebody_names_a_collector() {
        // These are often set for everything on a machine
        let usual = [("OTEL_SERVICE_NAME", "proxy"), ("OTEL_RESOURCE_ATTRIBUTES", "a=b"), ("OTEL_TRACES_EXPORTER", "jaeger")];
        for (variables, warnings) in [
            (&[][..], 0),
            (&usual, 0),
            (&[(ENDPOINT, " ")], 0),
            (&[HERE, ("OTEL_SDK_DISABLED", "True")], 0),
            (&[(ENDPOINT, "collector:4318")], 3),
            (&[(ENDPOINT, "ftp://collector")], 3),
            (&[(ENDPOINT, "http://")], 3),
            (&[(ENDPOINT, "http://user:hunter2@collector")], 3),
            (&[HERE, ("OTEL_EXPORTER_OTLP_PROTOCOL", "grpc")], 3),
        ] {
            let (settings, said) = read(variables);
            assert!(settings.is_none() && said.len() == warnings, "{variables:?}: {said:?}");
            assert!(!said.iter().any(|it| it.contains("hunter2")));
        }
        assert!(read(&[HERE]).0.is_some());
        // As Gate sends it, without saying so
        assert!(read(&[(ENDPOINT, "http://a:4317")]).1[0].contains("gRPC"));
    }

    #[test]
    fn finds_the_address_of_each_signal() {
        let all = ["metrics", "traces", "logs"];
        assert_eq!(addresses(&[(ENDPOINT, "http://a:4318")]), all.map(|it| format!("http://a:4318/v1/{it}")));
        assert_eq!(addresses(&[(ENDPOINT, "https://b/otlp/")]), all.map(|it| format!("https://b:443/otlp/v1/{it}")));
        let some =
            [(ENDPOINT, "http://b:4318"), ("OTEL_EXPORTER_OTLP_TRACES_ENDPOINT", "http://traces:4318"), ("OTEL_LOGS_EXPORTER", "none")];
        assert_eq!(addresses(&some), ["http://b:4318/v1/metrics", "http://traces:4318/", ""]);
    }

    #[test]
    fn reads_the_options_of_a_signal_before_those_of_all() {
        let (settings, warnings) = read(&[
            HERE,
            ("OTEL_EXPORTER_OTLP_HEADERS", "authorization=Basic%20abc%3D, x-tenant=1,broken,host=b,x=a%0D%0Ab: c"),
            ("OTEL_EXPORTER_OTLP_LOGS_HEADERS", "x-tenant=2"),
            ("OTEL_EXPORTER_OTLP_TIMEOUT", "1500"),
            ("OTEL_EXPORTER_OTLP_TRACES_TIMEOUT", "99999999"),
            ("OTEL_EXPORTER_OTLP_METRICS_TIMEOUT", "soon"),
            ("OTEL_EXPORTER_OTLP_COMPRESSION", "gzip"),
            ("OTEL_METRIC_EXPORT_INTERVAL", "15000"),
        ]);
        let settings = settings.unwrap();
        let [metrics, traces, logs] = settings.targets.map(Option::unwrap);
        let headers = |target: &Target| target.headers.iter().map(|it| format!("{}={}", it.name, it.value)).collect::<Vec<_>>();
        assert_eq!(headers(&metrics), ["authorization=Basic abc=", "x-tenant=1"]);
        assert_eq!(headers(&logs), ["x-tenant=2"]);
        assert_eq!([metrics.timeout, traces.timeout, logs.timeout], [DEFAULT_TIMEOUT, LONGEST_TIMEOUT, Duration::from_millis(1500)]);
        assert!(metrics.is_compressed);
        assert_eq!(settings.interval, Duration::from_secs(15));
        // Three headers for two signals each, and the timeout
        assert_eq!(warnings.len(), 7, "{warnings:?}");
        assert_eq!(read(&[HERE, ("OTEL_METRIC_EXPORT_INTERVAL", "1")]).0.unwrap().interval, SHORTEST_INTERVAL);
    }

    #[test]
    fn players_are_unnamed_if_nobody_asks() {
        for (setting, players) in [
            ("", Players::Unnamed),
            ("none", Players::Unnamed),
            ("all", Players::Unnamed),
            ("uuid", Players::Uuid),
            ("name", Players::Name),
        ] {
            assert_eq!(read(&[HERE, (PLAYERS, setting)]).0.unwrap().players, players, "{setting}");
        }
    }

    #[test]
    fn tells_who_it_is() {
        let find = |variables: &[(&str, &str)], name: &str| {
            let resource = read(&[&[HERE], variables].concat()).0.unwrap().resource;
            resource.into_iter().find(|(other, _)| other == name).map(|(_, value)| value)
        };
        assert_eq!(find(&[], "service.name").unwrap(), "vivianite");
        let attributes = ("OTEL_RESOURCE_ATTRIBUTES", "service.name=a,deployment.environment.name=my%20test,=b,c");
        assert_eq!(find(&[attributes], "service.name").unwrap(), "a");
        assert_eq!(find(&[attributes], "deployment.environment.name").unwrap(), "my test");
        assert_eq!(find(&[attributes, ("OTEL_SERVICE_NAME", "b")], "service.name").unwrap(), "b");
        let instances = [0; 2].map(|_| find(&[], "service.instance.id").unwrap());
        assert_ne!(instances[0], instances[1]);
        let parts: Vec<_> = instances[0].split('-').collect();
        assert_eq!(parts.iter().map(|it| it.len()).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
        assert!(parts[2].starts_with('4') && parts[3].starts_with(['8', '9', 'a', 'b']));
    }
}
