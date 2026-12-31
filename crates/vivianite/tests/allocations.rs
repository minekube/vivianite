//! Packets that have only numbers need no memory, however many steps they go through
#![allow(unsafe_code, clippy::unwrap_used)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use vivianite::packets::clientbound_play_26_4 as play;
use vivianite::{Connection, ProtocolVersion, Route};

struct Counting;

static COUNT: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        COUNT.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn numbers_need_none_in_fifty_steps() {
    let handlers = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/java-oracle/answers/handlers.txt");
    let handlers = std::fs::read_to_string(handlers).unwrap();
    let route = Route::outline(ProtocolVersion::V1_8, ProtocolVersion::V26_4_1, &handlers).unwrap();
    assert_eq!(route.len(), 50);
    let mut connection = Connection::new(Arc::new(route), Box::new(|| 0), || 0);
    connection.play_at_once().unwrap();
    let packets = [
        vec![play::MOVE_ENTITY_POS.id, 5, 1, 1, 0, 2, 0, 3, 0],
        vec![play::MOVE_ENTITY_POS_ROT.id, 5, 0, 1, 0, 2, 0, 3, 0, 60, 70],
        vec![play::MOVE_ENTITY_ROT.id, 5, 1, 60, 70],
        vec![play::ROTATE_HEAD.id, 5, 60],
        vec![play::SET_ENTITY_MOTION.id, 5, 0],
    ];
    let mut copy = Vec::with_capacity(64);
    let mut output = Vec::new();
    let mut play = |connection: &mut Connection| {
        for packet in &packets {
            copy.clear();
            copy.extend_from_slice(packet);
            connection.clientbound(&mut copy, &mut output).unwrap();
            assert!(output.is_empty() && copy != *packet);
        }
    };
    // The first ones make room for all others
    (0..4).for_each(|_| play(&mut connection));
    let before = COUNT.load(Relaxed);
    (0..100).for_each(|_| play(&mut connection));
    assert_eq!(COUNT.load(Relaxed) - before, 0);
}
