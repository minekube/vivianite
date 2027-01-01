//! The players of `benchmarks/` and the server that they play on, both in one program, with the system that is measured in between.
//!
//! `record` stands on both sides of a proxy and writes down what a real client and a real server send. `play` sends the same again, for
//! as many players as it is told to. So every system gets the same bytes, and here is hardly anything to do for it.

// A tool for measuring: if something is wrong it should end, loudly
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod frames;
mod play;
mod record;
mod session;

use std::collections::HashMap;

const USAGE: &str = "Usage: vivianite-load record --client <listen>=<proxy> --server <listen>=<server> --out <folder>
       vivianite-load look --session <folder> [--json yes]
       vivianite-load play --session <folder> --proxy <address> --listen <address> --steps <players>:<warm-up>:<seconds>,...
                           [--idle <seconds>] [--rest <seconds>] [--gap <ms between two joins>]";

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some((command, options)) = arguments.split_first() else { panic!("{USAGE}") };
    let options: HashMap<&str, &str> =
        options.chunks(2).map(|it| (it[0].trim_start_matches("--"), it.get(1).expect(USAGE).as_str())).collect();
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().unwrap();
    runtime.block_on(async {
        match command.as_str() {
            "record" => record::run(&options).await,
            "look" => session::look(options["session"], options.contains_key("json")),
            "play" => play::run(&options).await,
            _ => panic!("{USAGE}"),
        }
    });
}
