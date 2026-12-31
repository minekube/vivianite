//! The time and the allocations of a packet through long chains, next to those of Java:
//! `measure <packets that Chains.java has written> <handlers.txt of the oracle> [seconds]`
#![allow(unsafe_code, clippy::unwrap_used)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};
use vivianite::{Connection, ProtocolVersion, Route};

struct Counting;

static COUNT: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNT.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size(), Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        BYTES.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn bytes(hex: &str) -> Vec<u8> {
    let digits: Vec<_> = hex.chars().map(|it| it.to_digit(16).unwrap() as u8).collect();
    digits.chunks(2).map(|it| it.iter().fold(0, |byte, digit| byte << 4 | digit)).collect()
}

const ENTITIES: i32 = 200;

fn connect(route: &Arc<Route>, handlers: &str, entities: i32, is_plain: bool) -> Connection {
    let connect = if is_plain { Connection::plain } else { Connection::new };
    let mut connection = connect(Arc::clone(route), Box::new(|| 0), || 0);
    connection.play_at_once().unwrap();
    let steps: std::collections::BTreeSet<_> = handlers.lines().filter_map(|it| it.split(' ').next()).collect();
    for entity in 0..entities {
        steps.iter().for_each(|step| connection.track(step, entity, "PIG").unwrap());
    }
    connection
}

/// The fastest batch in nanoseconds per packet, as other programs run too, and the allocations of a packet
fn measure(connection: &mut Connection, packets: &[Vec<u8>], time: Duration) -> (f64, f64) {
    const ROUNDS: usize = 16;
    let (mut packet, mut output) = (Vec::with_capacity(256), Vec::new());
    let mut fastest = Duration::MAX;
    let mut count = 0;
    let (start, before) = (Instant::now(), COUNT.load(Relaxed));
    while start.elapsed() < time {
        let batch = Instant::now();
        for _ in 0..ROUNDS {
            for original in packets {
                packet.clear();
                packet.extend_from_slice(original);
                black_box(connection.clientbound(&mut packet, &mut output).unwrap());
                output.clear();
            }
        }
        fastest = fastest.min(batch.elapsed());
        count += ROUNDS * packets.len();
    }
    let allocations = (COUNT.load(Relaxed) - before) as f64 / count as f64;
    (fastest.as_nanos() as f64 / (ROUNDS * packets.len()) as f64, allocations)
}

fn main() {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let lines = std::fs::read_to_string(arguments.first().unwrap()).unwrap();
    let handlers = std::fs::read_to_string(arguments.get(1).unwrap()).unwrap();
    let seconds: f64 = arguments.get(2).map_or(10.0, |it| it.parse().unwrap());
    let part = Duration::from_secs_f64(seconds / (2 * lines.lines().count()) as f64);
    let version = |it: Option<&str>| ProtocolVersion::from_number(it.unwrap().parse().unwrap());
    let mut last: Option<Arc<Route>> = None;
    println!("client steps packet: nanoseconds and allocations, folded; nanoseconds, plain");
    for line in lines.lines() {
        let mut columns = line.split(' ');
        let (client, server, kind) = (version(columns.next()), version(columns.next()), columns.next().unwrap());
        let packets: Vec<_> = columns.map(bytes).collect();
        let route = match last.take().filter(|it| it.client() == client) {
            Some(route) => route,
            None => {
                let route = Arc::new(Route::outline(client, server, &handlers).unwrap());
                for entities in [0, ENTITIES] {
                    let before = BYTES.load(Relaxed);
                    let connection = connect(&route, &handlers, entities, false);
                    println!("{client:?}: {} bytes per connection with {entities} entities", BYTES.load(Relaxed) - before);
                    drop(connection);
                }
                route
            }
        };
        let (folded, allocations) = measure(&mut connect(&route, &handlers, 1, false), &packets, part);
        let (plain, _) = measure(&mut connect(&route, &handlers, 1, true), &packets, part);
        println!("{} {} {kind}: {folded:.0} {allocations:.1} {plain:.0}", client.name().unwrap(), route.len());
        last = Some(route);
    }
}
