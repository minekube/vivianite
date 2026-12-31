//! Plays a connection again that the program has recorded, and says how long each kind of packet has taken
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::expect_used)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use vivianite::{Connection, Direction, ProtocolVersion, Route, Settings, Verdict};

fn main() {
    let path = std::env::args().nth(1).expect("replay <record>");
    let text = std::fs::read_to_string(path).unwrap();
    let mut lines = text.lines();
    let head = lines.next().unwrap();
    let settings = if head.ends_with(" via-proxy") { Settings::VIA_PROXY } else { Settings::default() };
    let head = head.split(' ').skip(1).take(2).map(|it| ProtocolVersion::from_number(it.parse().unwrap())).collect::<Vec<_>>();
    let mut connection = Connection::new(Arc::new(Route::with_settings(head[0], head[1], settings).unwrap()), Box::new(|| 1), || 0);
    let packets = lines.map(|it| {
        let (what, hex) = it.split_once(' ').unwrap_or((it, ""));
        let bytes = (0..hex.len() / 2).map(|it| u8::from_str_radix(&hex[it * 2..][..2], 16).unwrap()).collect::<Vec<_>>();
        (what, bytes)
    });
    let packets = packets.collect::<Vec<_>>();
    let mut times = BTreeMap::<_, (Duration, usize, usize, usize)>::new();
    // Of everything that comes out, to see whether a change of the library changes something
    let mut hasher = std::hash::DefaultHasher::new();
    let (mut output, start) = (Vec::new(), Instant::now());
    for (what, mut packet) in packets {
        let state = connection.state(if what == ">to-server" { Direction::Serverbound } else { Direction::Clientbound });
        let (id, length, start) = (packet.first().copied(), packet.len(), Instant::now());
        let result = match what {
            ">to-server" => connection.serverbound(&mut packet, &mut output).map(|it| it == Verdict::Pass),
            ">to-client" => connection.clientbound(&mut packet, &mut output).map(|it| it == Verdict::Pass),
            _ => connection.tick(&mut output).map(|()| false),
        };
        let time = times.entry((what, format!("{state:?}"), id)).or_default();
        *time = (time.0 + start.elapsed(), time.1 + 1, time.2 + length, time.3 + output.len());
        std::hash::Hash::hash(&format!("{output:?} {:?}", result.as_ref().map(|it| it.then_some(&packet))), &mut hasher);
        output.clear();
        if let Err(it) = result {
            println!("ends: {it}");
            break;
        }
    }
    println!("{:?} in all, {:016x}", start.elapsed(), std::hash::Hasher::finish(&hasher));
    let mut times = times.into_iter().collect::<Vec<_>>();
    times.sort_by_key(|it| std::cmp::Reverse(it.1.0));
    for ((what, state, id), (time, count, bytes, more)) in times.into_iter().take(15) {
        println!(
            "{time:>12.1?} {count:>6} x {:>10.1?} {bytes:>10} bytes {more:>7} more  {what} {state} {}",
            time / count as u32,
            id.map_or_else(String::new, |it| format!("{it:#04x}"))
        );
    }
}
