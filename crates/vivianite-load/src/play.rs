//! The players and their server. Each player has a connection of his own on both sides, and a clock of his own.

use crate::frames::{length, next, pack, put_var_int, small};
use crate::session::{BEGIN, Client, Ids, Session, contains, ids, name, named, player_in, versions};
use bytes::{Bytes, BytesMut};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::time::{sleep, sleep_until, timeout};

/// Of what a proxy compresses for its client
const THRESHOLD: usize = 256;
const KEEP_ALIVE: Duration = Duration::from_millis(500);
/// As the game has it, after which a server or a client gives up
const PATIENCE: Duration = Duration::from_secs(30);

/// What both ends of a player know of each other
#[derive(Default)]
struct Player {
    /// The server has sent everything that belongs to the world around the player, and the client has it
    joined: Notify,
    /// The client has answered to that
    answered: Notify,
    /// The number of the last keep-alive, when it was due, and whether it has come back
    asked: Mutex<Option<(u64, Instant)>>,
    sent: AtomicU64,
    received: AtomicU64,
    received_bytes: AtomicU64,
    /// How many packets the client got until it stood in the world, and in the first whole round. These are the same for every proxy
    /// that does the same work, whenever somebody looks.
    join_packets: AtomicU64,
    round_packets: AtomicU64,
    leaves: Notify,
}

struct Play {
    session: Session,
    client: Ids,
    server: Ids,
    players: Vec<Player>,
    trips: Mutex<Vec<(Instant, Duration)>>,
    /// The longest time by which the server was late with what it had to send, in microseconds
    late: AtomicU64,
    gone: Mutex<Vec<String>>,
}

fn now() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis()
}

/// One line for each thing that happens, for run.ts
fn say(event: &str, mut more: serde_json::Value) {
    more["event"] = event.into();
    more["time"] = (now() as u64).into();
    println!("{more}");
}

pub async fn run(options: &HashMap<&str, &str>) {
    let number = |name: &str, usual: u64| options.get(name).map_or(usual, |it| it.parse().unwrap());
    let steps: Vec<[u64; 3]> =
        options["steps"].split(',').map(|it| it.split(':').map(|it| it.parse().unwrap()).collect::<Vec<_>>().try_into().unwrap()).collect();
    let versions = versions(options["session"]);
    let session = Session::read(Path::new(options["session"]), versions);
    let most = steps.iter().map(|it| it[0]).max().unwrap() as usize;
    let play = Arc::new(Play {
        session,
        client: ids(versions[0]),
        server: ids(versions[1]),
        players: (0..most).map(|_| Player::default()).collect(),
        trips: Mutex::default(),
        late: AtomicU64::new(0),
        gone: Mutex::default(),
    });
    let listener = TcpListener::bind(options["listen"]).await.unwrap();
    tokio::spawn(serve(Arc::clone(&play), listener));
    say("loaded", serde_json::json!({}));

    let proxy = options["proxy"];
    let ready = timeout(Duration::from_secs(120), async {
        while TcpStream::connect(proxy).await.is_err() {
            sleep(Duration::from_millis(5)).await;
        }
    });
    ready.await.expect("the proxy doesn't answer");
    say("ready", serde_json::json!({}));
    sleep(Duration::from_secs(number("idle", 0))).await;
    say("idle", serde_json::json!({}));

    let mut count = 0;
    for [players, warm_up, seconds] in steps {
        let mut joins = Vec::new();
        for player in count..players as usize {
            joins.push(join(&play, player, proxy).await.as_secs_f64() * 1e3);
            if player == 0 {
                say("first", serde_json::json!({ "ms": joins[0] }));
            }
            sleep(Duration::from_millis(number("gap", 50))).await;
        }
        count = players as usize;
        sleep(Duration::from_secs(warm_up)).await;
        let (begin, before) = (Instant::now(), play.sum());
        play.late.store(0, Relaxed);
        say("begin", serde_json::json!({ "players": players }));
        sleep(Duration::from_secs(seconds)).await;
        let (after, time) = (play.sum(), begin.elapsed().as_secs_f64());
        let mut trips: Vec<f64> = play.trips.lock().unwrap().iter().filter(|it| it.0 >= begin).map(|it| it.1.as_secs_f64() * 1e3).collect();
        // One that hasn't come back yet has taken so long already
        trips.extend(
            play.players[..count]
                .iter()
                .filter_map(|it| it.asked.lock().unwrap().map(|it| it.1.elapsed().as_secs_f64() * 1e3))
                .filter(|it| *it > 1000.0),
        );
        trips.sort_by(f64::total_cmp);
        joins.sort_by(f64::total_cmp);
        let at = |all: &[f64], part: f64| all.get(((all.len() as f64 * part) as usize).min(all.len().saturating_sub(1))).copied();
        let per = |index: usize| (after[index] - before[index]) as f64 / time / players as f64;
        say(
            "step",
            serde_json::json!({
                "players": players, "seconds": time, "joins": joins.len(), "join_median": at(&joins, 0.5), "join_max": at(&joins, 1.0),
                "trips": trips.len(), "trip_median": at(&trips, 0.5), "trip_p99": at(&trips, 0.99), "trip_max": at(&trips, 1.0),
                "sent": per(0), "received": per(1), "received_bytes": per(2), "late_ms": play.late.load(Relaxed) as f64 / 1e3,
            }),
        );
        assert!(play.gone.lock().unwrap().is_empty(), "players are gone: {:?}", play.gone.lock().unwrap());
    }
    play.players.iter().for_each(|it| it.leaves.notify_one());
    sleep(Duration::from_secs(3)).await;
    let gone = play.gone.lock().unwrap().len();
    assert!(gone == 0, "{gone} players were gone in the end");
    let [sent, received, bytes] = play.sum();
    let each = |value: fn(&Player) -> &AtomicU64| {
        let mut all: Vec<u64> = play.players.iter().map(|it| value(it).load(Relaxed)).filter(|it| *it > 0).collect();
        all.sort_unstable();
        (all.first().copied(), all.get(all.len() / 2).copied(), all.last().copied())
    };
    say(
        "left",
        serde_json::json!({
            "sent": sent, "received": received, "received_bytes": bytes, "join_packets": each(|it| &it.join_packets), "round_packets": each(|it| &it.round_packets),
        }),
    );
    sleep(Duration::from_secs(number("rest", 0))).await;
    say("end", serde_json::json!({}));
}

/// Until the player stands in the world. Nobody answers at the start, so it tries again.
async fn join(play: &Arc<Play>, player: usize, proxy: &str) -> Duration {
    let start = Instant::now();
    let stream = TcpStream::connect(proxy).await.expect("the proxy is there");
    stream.set_nodelay(true).unwrap();
    let (task, proxy) = (Arc::clone(play), proxy.to_owned());
    tokio::spawn(async move {
        if let Err(reason) = (Playing { play: &task, player }).run(stream).await {
            say("gone", serde_json::json!({ "player": name(player), "proxy": proxy, "reason": reason }));
            task.gone.lock().unwrap().push(reason);
            task.players[player].joined.notify_one();
        }
    });
    let joined = timeout(PATIENCE, play.players[player].joined.notified()).await;
    assert!(joined.is_ok(), "a player doesn't get into the world within {} seconds", PATIENCE.as_secs());
    assert!(play.gone.lock().unwrap().is_empty(), "a player doesn't get into the world: {:?}", play.gone.lock().unwrap());
    start.elapsed()
}

impl Play {
    fn sum(&self) -> [u64; 3] {
        let of = |value: fn(&Player) -> &AtomicU64| self.players.iter().map(|it| value(it).load(Relaxed)).sum();
        [of(|it| &it.sent), of(|it| &it.received), of(|it| &it.received_bytes)]
    }

    fn keep_alive(ids: &Ids, number: u64) -> Vec<u8> {
        let mut packet = vec![ids.to_client.id];
        if ids.is_long {
            packet.extend(number.to_be_bytes())
        } else {
            put_var_int(&mut packet, number as usize)
        }
        packet
    }
}

async fn read(stream: &mut OwnedReadHalf, buffer: &mut BytesMut) -> Result<Bytes, String> {
    loop {
        if let Some(frame) = next(buffer) {
            return Ok(frame);
        }
        buffer.reserve(1 << 14);
        match stream.read_buf(buffer).await {
            Ok(0) => return Err("the connection was closed".into()),
            Ok(_) => {}
            Err(it) => return Err(it.to_string()),
        }
    }
}

async fn write(stream: &mut OwnedWriteHalf, bytes: &[u8]) -> Result<(), String> {
    timeout(PATIENCE, stream.write_all(bytes)).await.map_err(|_| "nobody reads anymore".to_owned())?.map_err(|it| it.to_string())
}

/// Sleeps until something in a loop is due, which takes `length` and began with `start`
fn due(start: Instant, round: u32, length: u64, at: u64) -> Instant {
    start + Duration::from_micros(length) * round + Duration::from_micros(at)
}

/// The client of a player
struct Playing<'a> {
    play: &'a Arc<Play>,
    player: usize,
}

impl Playing<'_> {
    async fn run(&self, stream: TcpStream) -> Result<(), String> {
        let (Play { session, client: ids, .. }, me) = (&**self.play, &self.play.players[self.player]);
        let Session { client, length: round_length, .. } = session;
        let (mut from, mut to) = stream.into_split();
        let (mut buffer, mut threshold) = (BytesMut::new(), None);
        let hello = client.login.len() - usize::from(ids.finish.is_some());
        write(&mut to, &Client::packed(&client.login[..hello], self.player, None)).await?;
        loop {
            let frame = read(&mut from, &mut buffer).await?;
            match small(&frame, threshold.is_some()).and_then(|it| it.first()) {
                Some(0) => return Err(format!("the login ends: {}", String::from_utf8_lossy(&frame))),
                Some(3) => threshold = Some(THRESHOLD),
                Some(2) => break,
                _ => {}
            }
        }
        if let Some(finish) = ids.finish {
            write(&mut to, &Client::packed(&client.login[hello..], self.player, threshold)).await?;
            let (last, first) = client.configuration.split_last().unwrap();
            let answer = first.iter().position(|it| it.first() == Some(&ids.known_packs[1])).unwrap_or(first.len());
            write(&mut to, &Client::packed(&first[..answer], self.player, threshold)).await?;
            loop {
                let frame = read(&mut from, &mut buffer).await?;
                let id = small(&frame, threshold.is_some()).and_then(|it| it.first());
                if id == Some(&ids.known_packs[0]) {
                    write(&mut to, &Client::packed(&first[answer..], self.player, threshold)).await?;
                } else if id == Some(&finish) {
                    break;
                }
            }
            write(&mut to, &pack(last, threshold)).await?;
        }

        // Keep-alives are answered where they are read, and everything else is sent at its time
        let (answers, mut answer) = tokio::sync::mpsc::unbounded_channel::<Bytes>();
        let (is_compressed, in_world) = (threshold.is_some(), Notify::new());
        let reads = async {
            let mut is_in_world = false;
            let mut round_began = None;
            loop {
                let frame = read(&mut from, &mut buffer).await?;
                if let Some([id, number @ ..]) = small(&frame, is_compressed)
                    && *id == ids.to_client.id
                {
                    let _ = answers.send(pack(&[&[ids.to_server.id], number].concat(), threshold));
                    if !is_in_world {
                        is_in_world = true;
                        me.join_packets.store(me.received.load(Relaxed), Relaxed);
                        in_world.notify_one();
                        me.joined.notify_one();
                    }
                } else {
                    let count = me.received.fetch_add(1, Relaxed);
                    // It is short, so it isn't compressed
                    if frame.len() < THRESHOLD && me.round_packets.load(Relaxed) == 0 && contains(&frame, BEGIN) {
                        match round_began {
                            None => round_began = Some(count),
                            Some(began) => me.round_packets.store(count - began, Relaxed),
                        }
                    }
                    me.received_bytes.fetch_add(length(&frame, is_compressed) as u64, Relaxed);
                }
            }
        };
        let writes = async {
            in_world.notified().await;
            write(&mut to, &Client::packed(&client.join, self.player, threshold)).await?;
            let round: Vec<(u64, Bytes)> = client.round.iter().map(|(at, it)| (*at, pack(it, threshold))).collect();
            let (start, mut index, mut count) = (Instant::now(), 0, 0);
            loop {
                let wait = round.get(index).map_or(*round_length, |it| it.0);
                tokio::select! {
                    it = answer.recv() => write(&mut to, &it.unwrap()).await?,
                    () = sleep_until(due(start, count, *round_length, wait).into()) => match round.get(index) {
                        Some((_, bytes)) => {
                            write(&mut to, bytes).await?;
                            index += 1;
                        }
                        None => (index, count) = (0, count + 1),
                    },
                }
            }
        };
        tokio::select! {
            it = reads => it,
            it = writes => it,
            () = me.leaves.notified() => Ok(()),
        }
    }
}

async fn serve(play: Arc<Play>, listener: TcpListener) {
    loop {
        let (stream, _) = listener.accept().await.unwrap();
        stream.set_nodelay(true).unwrap();
        let play = Arc::clone(&play);
        tokio::spawn(async move {
            // If it ends, the client sees that as well
            let _ = host(&play, stream).await;
        });
    }
}

/// The server of a player
async fn host(play: &Play, stream: TcpStream) -> Result<(), String> {
    let (Play { session, server: ids, .. }, (mut from, mut to)) = (play, stream.into_split());
    let Session { server, length: round_length, .. } = session;
    let mut buffer = BytesMut::new();
    read(&mut from, &mut buffer).await?;
    let hello = read(&mut from, &mut buffer).await?;
    let player = player_in(&hello).ok_or("a player without a name")?;
    let me = &play.players[player];
    write(&mut to, &server.login.iter().flat_map(|it| named(it, player)).collect::<Vec<_>>()).await?;
    if let Some(finish) = ids.finish {
        // Only a number, with or without a 0 that says that it isn't compressed
        let is = |frame: &[u8], id: u8| frame == [id] || frame == [0, id];
        while !is(&read(&mut from, &mut buffer).await?, 3) {}
        let asks = |it: &Bytes| {
            next(&mut BytesMut::from(&it[..])).is_some_and(|it| small(&it, true).and_then(|it| it.first()) == Some(&ids.known_packs[0]))
        };
        let (first, rest) = server.configuration.split_at(server.configuration.iter().position(asks).map_or(0, |it| it + 1));
        if !first.is_empty() {
            write(&mut to, &first.concat()).await?;
            while small(&read(&mut from, &mut buffer).await?, true).and_then(|it| it.first()) != Some(&ids.known_packs[1]) {}
        }
        write(&mut to, &rest.concat()).await?;
        while !is(&read(&mut from, &mut buffer).await?, finish) {}
    }
    for it in &server.join {
        write(&mut to, it).await?;
    }
    me.sent.fetch_add(server.join_packets, Relaxed);

    let reads = async {
        loop {
            let frame = read(&mut from, &mut buffer).await?;
            let Some([id, number @ ..]) = small(&frame, true) else { continue };
            if *id == ids.to_server.id {
                let mut asked = me.asked.lock().unwrap();
                let expected = asked.map(|it| Play::keep_alive(ids, it.0));
                if expected.is_some_and(|it| it[1..] == *number) {
                    play.trips.lock().unwrap().push((Instant::now(), asked.unwrap().1.elapsed()));
                    *asked = None;
                    me.answered.notify_one();
                }
            }
        }
    };
    let writes = async {
        let ask = async |number: u64, at: Instant, to: &mut OwnedWriteHalf| {
            *me.asked.lock().unwrap() = Some((number, at));
            write(to, &pack(&Play::keep_alive(ids, number), Some(THRESHOLD))).await
        };
        let mut number = 1;
        ask(number, Instant::now(), &mut to).await?;
        me.answered.notified().await;
        let (start, mut index, mut count) = (Instant::now(), 0, 0);
        let mut next_ask = start + KEEP_ALIVE;
        loop {
            let (is_back, at) = (me.asked.lock().unwrap().is_none(), server.round.get(index).map_or(*round_length, |it| it.at));
            tokio::select! {
                biased;
                // As the game does, the next one only goes when the last one is back. It is late then, and that counts.
                () = sleep_until(next_ask.into()), if is_back => {
                    number += 1;
                    ask(number, next_ask, &mut to).await?;
                    next_ask += KEEP_ALIVE;
                }
                () = me.answered.notified(), if !is_back => {}
                () = sleep_until(due(start, count, *round_length, at).into()) => match server.round.get(index) {
                    Some(it) => {
                        write(&mut to, &it.bytes).await?;
                        me.sent.fetch_add(it.packets, Relaxed);
                        play.late.fetch_max(due(start, count, *round_length, at).elapsed().as_micros() as u64, Relaxed);
                        index += 1;
                    }
                    None => (index, count) = (0, count + 1),
                },
            }
        }
    };
    tokio::select! {
        it = reads => it,
        it = writes => it,
    }
}
