# Telemetry

Vivianite can tell an [OpenTelemetry](https://opentelemetry.io) collector how it is doing. It sends:

- **metrics**, such as how many players are online and with which versions, how many bytes they need and how long a translation takes,
- **a trace for each login**, which shows how long every step took and where it failed,
- **one log record at the end of each session**, with everything that the player used.

It is off until you say where the collector is. Then nothing runs for it, and no connection is made.

![The dashboard with players of several versions, their traffic, sessions, errors and the steps of their logins](images/telemetry.png)

## Turn it on

Use the environment variables that all programs with OpenTelemetry have:

```bash
OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:4318 OTEL_SERVICE_NAME=lobby-versions \
  ./vivianite --server 127.0.0.1:25565 --listen 127.0.0.1:25566
```

Vivianite speaks OTLP over HTTP with Protocol Buffers (`http/protobuf`), which collectors expect on port 4318. It doesn't speak gRPC, which is on port 4317.

| Variable | What it does |
| --- | --- |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | The address of the collector. `/v1/metrics`, `/v1/traces` and `/v1/logs` are added to it |
| `OTEL_EXPORTER_OTLP_HEADERS` | Headers for each request, as `name=value,name=value`. This is the place for a token |
| `OTEL_EXPORTER_OTLP_TIMEOUT` | How many milliseconds a request may take. 10000 by default, 60000 at most |
| `OTEL_EXPORTER_OTLP_COMPRESSION` | `gzip` or `none`, which is the default |
| `OTEL_EXPORTER_OTLP_PROTOCOL` | Only `http/protobuf`. With anything else nothing is sent, and a warning says so |
| `OTEL_METRIC_EXPORT_INTERVAL` | How many milliseconds are between two reports. 60000 by default, 1000 at least |
| `OTEL_METRICS_EXPORTER`, `OTEL_TRACES_EXPORTER`, `OTEL_LOGS_EXPORTER` | `none` turns one of the three off |
| `OTEL_SERVICE_NAME` | The name of this Vivianite, `vivianite` by default |
| `OTEL_RESOURCE_ATTRIBUTES` | More about it, as `name=value,name=value` |
| `OTEL_SDK_DISABLED` | `true` turns everything off |
| `VIVIANITE_TELEMETRY_PLAYERS` | `none`, which is the default, `uuid` or `name`, see [who the players are](#who-the-players-are) |

Each `OTEL_EXPORTER_OTLP_...` also exists for one signal alone, such as `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`. That address is used as it is, without `/v1/traces` added.
Other variables of OpenTelemetry do nothing, such as those for samplers, certificates and the batch processors. Neither do those for an HTTP proxy, such as `HTTPS_PROXY`.

With `https://` the collector needs a certificate that one of the usual authorities has signed. Vivianite brings their list with it and doesn't look at the one of the system. If your
collector has a certificate of your own, put a collector next to Vivianite, which passes everything on. A connection that can't be encrypted is a warning in the log, and nothing is sent without it.

There is nothing for this in the config file. It is the one of vialite, Gate writes it, and a token doesn't belong there. The variables work with and without a file.

### With Gate

Gate starts Vivianite with its own environment. If these variables are set for Gate, they are set for Vivianite, too. Three things to know:

- `OTEL_SERVICE_NAME` of Gate would be the name of both. What Vivianite sends is still told apart by `telemetry.sdk.name`, which is `vivianite`, and by the names of its metrics.
- Gate also speaks gRPC and does so by default, Vivianite doesn't. Set `OTEL_EXPORTER_OTLP_PROTOCOL=http/protobuf` and an address with port 4318, which both understand.
- `OTEL_METRICS_ENABLED` and `OTEL_TRACES_ENABLED` are only for Gate.

## Try it

With Docker, this starts a collector and a dashboard on your machine:

```bash
docker compose -f docs/telemetry/compose.yaml up
```

Then start Vivianite, here with a report every 5 seconds, so that there is something to see soon:

```bash
OTEL_EXPORTER_OTLP_ENDPOINT=http://127.0.0.1:4318 OTEL_METRIC_EXPORT_INTERVAL=5000 ./vivianite --server 127.0.0.1:25565
```

Open <http://127.0.0.1:3000>. The dashboard shows the players by version, the traffic, joins, login errors, memory and the time of translations, and a table of who left.

Only programs on your machine can reach it, and nobody has to log in. The first start downloads about 1 GB. `docker compose -f docs/telemetry/compose.yaml down` deletes it with everything it
stored. It is there to try things out: for a real server, use a collector and a storage of your own. The dashboard is `docs/telemetry/dashboard.json`, and can be imported into any Grafana that
has Prometheus, Loki and Tempo.

## Metrics

All counters are sums since the start of Vivianite. For the direction, `receive` is what Vivianite gets and `transmit` is what it sends. The client is whoever connects to Vivianite, which
usually is the proxy in front of it, with one connection for each player.

| Metric | Type | Unit | Labels | What it is |
| --- | --- | --- | --- | --- |
| `vivianite.connections` | amount | `{connection}` | | Open connections of clients, also those that only ask for the status |
| `vivianite.players` | amount | `{player}` | `vivianite.backend`, `vivianite.client.version`, `vivianite.server.version` | Players in the game |
| `vivianite.players.joining` | amount | `{player}` | | Players who aren't in the game yet |
| `vivianite.joins` | counter | `{player}` | the same three | Players who got into the game |
| `vivianite.joins.failed` | counter | `{player}` | `vivianite.backend`, `error.type`, `vivianite.login.step` | Connections that ended before that, by why and in which step |
| `vivianite.disconnects` | counter | `{player}` | `vivianite.backend`, `vivianite.disconnect.reason` | Players who left the game, by why |
| `vivianite.session.duration` | histogram | `s` | | How long players stayed |
| `vivianite.login.step.duration` | histogram | `s` | `vivianite.login.step` | How long the steps of a login take |
| `vivianite.client.io` | counter | `By` | `network.io.direction` | Contents of the TCP connections to clients, which are never compressed here |
| `vivianite.client.packets` | counter | `{packet}` | `network.io.direction` | Packets of clients |
| `vivianite.server.io` | counter | `By` | `network.io.direction` | Contents of the TCP connections to servers, compressed |
| `vivianite.server.uncompressed.io` | counter | `By` | `network.io.direction` | The same as they would be without compression |
| `vivianite.server.packets` | counter | `{packet}` | `network.io.direction` | Packets of servers |
| `vivianite.unread.io` | counter | `By` | `network.io.direction` | Contents of the TCP connections to servers of the same version as the client, see below |
| `vivianite.translation.duration` | histogram | `s` | `vivianite.translation.direction` | How long it takes to translate a packet, measured for one of 16 |
| `vivianite.translation.errors` | counter | `{packet}` | `vivianite.translation.direction`, `vivianite.translation.step`, `error.type` | Packets that could not be translated. Each of them ends a connection |
| `process.memory.usage` | amount | `By` | | Memory that the process has |
| `vivianite.memory.peak` | amount | `By` | | The most it ever had |
| `vivianite.memory.limit` | amount | `By` | | The limit of its container. Missing without a limit |
| `vivianite.memory.limited` | amount | `By` | | What counts for that limit |
| `process.cpu.time` | counter | `s` | | Time of the processor since the start |
| `vivianite.telemetry.lost` | counter | `{record}` | `signal` | Logins and ends of sessions that the collector never got |
| `vivianite.telemetry.failed` | counter | `{request}` | `signal` | Requests to the collector that failed |

"Amount" is an `UpDownCounter`: it goes up and down, and can be added up for several instances. The last five about the process come from Linux, so on macOS and Windows they are missing.

**No label has anything about a single player**, and nothing that a client or a server can choose. `vivianite.backend` is the name of a server in the config, or `server` without a file. The versions are those
that Vivianite knows, such as `1.20.5-1.20.6`, as both of them speak the same protocol. All others are `unknown`. A step is one of the
protocols of ViaVersion, such as `Protocol1_21_4To1_21_5`.

**Who has the version of the server isn't translated.** Their bytes go through unread, so only how many there are is known, in `vivianite.unread.io`. They count as joined as soon as the
server is reached, also if it refuses them a moment later, and their trace ends there. Whether the server kicked them can't be seen either: whoever closes the connection first is the reason.

How many bytes are saved by compression is `1 - vivianite.server.io / vivianite.server.uncompressed.io`. The bytes are the contents of TCP, without the headers of the network, and with status pings. When
Vivianite itself asks a server for its version, that isn't counted.

In Prometheus, `increase` misses the first one of a new label, such as an error that happened once. The queries of the dashboard don't, as they subtract the number of before, or 0. That is right because each start of
Vivianite has a `service.instance.id` of its own. When Vivianite ends, Prometheus still shows its last amounts for 5 minutes.

## The trace of a login

It is a span `login` with one for each step below it. Each step begins when the one before it ends.

| Step | Until |
| --- | --- |
| `handshake` | the first packet of the client is there |
| `server_version` | the version of the server is known, from the config, from the last 30 seconds or from the server |
| `server_dial` | there is a connection to the server |
| `login` | the server has let the player in |
| `configuration` | the server has sent everything that the game needs to start, only since 1.20.2 |
| `play` | the first packet of the game is there and translated. Now the player has joined |

If the login fails, the step it was in has `error.type` with one of the reasons below. Whoever leaves before they say what they want is only in `vivianite.joins.failed`, so nobody can fill the storage of traces by
opening connections. Who connects and says nothing at all, as Gate does to see whether Vivianite is there, isn't counted. There are no spans for packets.

## The record of a session

When a player leaves, one log record with the name `vivianite.session.end` is sent. It has the trace id of the login. It is no span, because a span is only sent when it ends, and most programs that store traces expect
that within seconds and not after hours.

| Attribute | What it is |
| --- | --- |
| `vivianite.session.duration` | How many seconds it was |
| `vivianite.session.joined` | Whether they got into the game |
| `vivianite.disconnect.reason` | One of the reasons below |
| `vivianite.backend`, `vivianite.client.version`, `vivianite.server.version` | As in the metrics |
| `vivianite.client.received`, `.sent`, and both with `.packets` | Bytes and packets of the client |
| `vivianite.server.received`, `.sent`, and both with `.uncompressed` and `.packets` | The same for the server |
| `vivianite.unread.received`, `.sent` | Bytes, if the client has the version of the server. All numbers that are 0 are left out |
| `vivianite.translation.direction`, `.step`, `.packet` and `error.type` | Only if a packet could not be translated: which one, such as `play 0x2b` |

### Reasons

| Reason | What has happened |
| --- | --- |
| `client_left` | The client or the proxy in front has closed the connection. Also when a proxy sends the player to another server |
| `client_error` | The client has sent what isn't the protocol |
| `handshake_timed_out` | It hasn't said what it wants in time |
| `unsupported_version` | Nobody knows its version |
| `no_route` | Both versions are known, but there is no way between them, such as to a server older than 1.8 |
| `server_unreachable` | Nobody answers at the address of the server |
| `server_timed_out` | It took longer to reach it than the config allows |
| `server_version_unknown` | It doesn't say its version, or one that isn't supported |
| `server_online_mode` | It wants to check the account of the player itself |
| `kicked_by_server` | It has told the player why they have to go |
| `server_closed` | It has closed the connection without a word |
| `server_error` | It has sent what isn't the protocol |
| `transferred` | It sends the player to another server, which an old client can't do |
| `translation_failed` | A packet could not be translated. `error.type` is `not_ported`, `malformed`, `limit`, `wrong_type`, `no_such_value` or `no_path` |
| `translation_refused` | A step between the versions ends the connection, as it does in ViaVersion |
| `shutdown` | Vivianite was stopped |
| `internal_error` | Anything else |

Only the first one counts, as it causes the others. The text that the player saw is never sent, as anything can be in it.

## Who the players are

Nothing that is sent tells who a player is: no name, UUID, address or chat, and no address of a server either. With `VIVIANITE_TELEMETRY_PLAYERS` the record of each session also has:

- `uuid`: `vivianite.player.uuid`, the UUID that the server has given the player,
- `name`: `vivianite.player.name`, their name, at most 32 characters.

Metrics and traces never have either of them. It is what the server says at the end of the login, so it is missing if that wasn't reached, and if the client has the version of the server. These are personal data
in many countries, so think about how long your storage keeps them.

The log of Vivianite never has the headers for the collector or its address, only that it can't be reached.

## If the collector is slow or gone

Players don't notice. A single task sends everything, and nothing waits for it. The metrics are sums, so a report that is lost is made up for by the next one. What a collector takes but rejects, with `partial_success`
in its answer, counts as lost and is a warning in the log. At most 512 logins and 512 ends of sessions wait for a collector. If there are more, the oldest ones are lost and `vivianite.telemetry.lost` counts them. Of
an answer, 20 KiB are read at most. The log says it once when a signal fails and once when it works again.

When Vivianite is asked to stop, it takes no new players, sends the rest and waits up to 2 seconds for that.

## What it costs

Measured with the release build on 1 January 2027:

| | Before | With telemetry in it |
| --- | --- | --- |
| The program, Linux on ARM with musl, stripped | 10.2 MB | 11.4 MB |
| The program, macOS on ARM | 12.2 MB | 13.6 MB. 0.2 MB of it are the telemetry, 1.1 MB are TLS with its list of authorities |
| Memory without players, telemetry off | 1.3 MiB | 1.7 MiB. 0.03 MiB of it is memory of its own, the rest are parts of the larger file that Linux shows as used |
| Memory without players, telemetry on, with `https` | | 2.1 MiB |

- **Off:** for each packet only an empty pointer is looked at, 0.25 ns in a loop. Each player has two of them.
- **On:** 5 ns for each packet on average, with the clock for one of 16. In the runs with real clients, the median time to translate a packet was 1 to 3 µs to the client and 5 to 9 µs to the server. Each connection needs about 540 bytes, and a report with 1,000 connections is made in 0.1 ms.

The time in a loop is from `what_it_costs` in `src/telemetry/tests.rs`, on an M-series Mac. What many players at once need with and without telemetry wasn't compared.
