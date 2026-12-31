//! Writes down what comes in on a connection, in the form in which the comparison with Java has its sessions

use std::fs::File;
use std::io::{BufWriter, Result, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use vivianite::Route;

pub struct Record(BufWriter<File>);

impl Record {
    pub fn new(folder: &Path, route: &Route) -> Result<Self> {
        static COUNT: AtomicU64 = AtomicU64::new(1);
        let (client, server) = (route.client().number(), route.server().number());
        std::fs::create_dir_all(folder)?;
        let name = format!("{}-{}-{client}-on-{server}.txt", crate::now(), COUNT.fetch_add(1, Ordering::Relaxed));
        let mut file = BufWriter::new(File::create_new(folder.join(name))?);
        writeln!(file, "session {client} {server} via-proxy")?;
        Ok(Self(file))
    }

    pub fn write(&mut self, what: &str, packet: &[u8]) -> Result<()> {
        write!(self.0, ">{what} ")?;
        for byte in packet {
            write!(self.0, "{byte:02x}")?;
        }
        self.0.write_all(b"\n")
    }
}
