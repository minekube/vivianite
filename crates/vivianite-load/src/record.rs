//! Two ways through, one on each side of a proxy. What the client and the server send is written down with its time.

use crate::frames;
use bytes::{Bytes, BytesMut};
use std::collections::HashMap;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{TcpListener, TcpStream};

/// What came in, and when, in microseconds
type Pieces = Vec<(u64, Bytes)>;

pub async fn run(options: &HashMap<&str, &str>) {
    let (folder, start) = (PathBuf::from(options["out"]), Instant::now());
    std::fs::create_dir_all(&folder).unwrap();
    for side in ["client", "server"] {
        let (listen, target) = options[side].split_once('=').expect("<listen>=<target>");
        let (listener, target, file) = (TcpListener::bind(listen).await.unwrap(), target.to_owned(), folder.join(format!("{side}.rec")));
        tokio::spawn(async move {
            loop {
                let (near, _) = listener.accept().await.unwrap();
                let (target, file) = (target.clone(), file.clone());
                tokio::spawn(async move {
                    let Ok(far) = TcpStream::connect(target).await else { return };
                    near.set_nodelay(true).unwrap();
                    far.set_nodelay(true).unwrap();
                    let ((from_near, to_near), (from_far, to_far)) = (near.into_split(), far.into_split());
                    let (sent, received) = tokio::join!(copy(from_near, to_far, start), copy(from_far, to_near, start));
                    // Others only look whether the server is there
                    if is_login(&sent) {
                        save(&file, if side == "client" { &sent } else { &received });
                    }
                });
            }
        });
    }
    std::future::pending::<()>().await;
}

async fn copy(mut from: OwnedReadHalf, mut to: OwnedWriteHalf, start: Instant) -> Pieces {
    let mut pieces = Vec::new();
    loop {
        let mut buffer = BytesMut::with_capacity(1 << 16);
        if from.read_buf(&mut buffer).await.unwrap_or(0) == 0 || to.write_all(&buffer).await.is_err() {
            return pieces;
        }
        pieces.push((start.elapsed().as_micros() as u64, buffer.freeze()));
    }
}

/// The last byte of the handshake, the first packet of a client, says what it wants
fn is_login(sent: &Pieces) -> bool {
    let mut read = BytesMut::new();
    sent.iter().take(5).for_each(|(_, it)| read.extend_from_slice(it));
    !read.is_empty() && frames::next(&mut read).is_some_and(|it| it.last() == Some(&2))
}

/// For each frame its time, its length and what is in it
fn save(file: &Path, pieces: &Pieces) {
    let mut output = BufWriter::new(std::fs::File::create(file).unwrap());
    let (mut read, mut count) = (BytesMut::new(), 0);
    for (time, piece) in pieces {
        read.extend_from_slice(piece);
        while let Some(frame) = frames::next(&mut read) {
            output.write_all(&time.to_le_bytes()).unwrap();
            output.write_all(&(frame.len() as u32).to_le_bytes()).unwrap();
            output.write_all(&frame).unwrap();
            count += 1;
        }
    }
    output.flush().unwrap();
    println!("{}: {count} packets", file.display());
}
