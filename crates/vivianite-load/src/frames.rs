//! Packets on a socket, as far as somebody has to understand them who only sends them again. Written without the code that is measured.

use bytes::{Buf, Bytes, BytesMut};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use std::io::{Read, Write};

/// A number and how many bytes it has. `None` if it isn't all there.
pub fn var_int(bytes: &[u8]) -> Option<(usize, usize)> {
    let mut number = 0;
    for (index, byte) in bytes.iter().take(5).enumerate() {
        number |= usize::from(byte & 0x7F) << (7 * index);
        if byte & 0x80 == 0 {
            return Some((number, index + 1));
        }
    }
    assert!(bytes.len() < 5, "a number that is too long");
    None
}

pub fn put_var_int(output: &mut Vec<u8>, mut number: usize) {
    while number > 0x7F {
        output.push(number as u8 | 0x80);
        number >>= 7;
    }
    output.push(number as u8);
}

/// The next frame without its length
pub fn next(read: &mut BytesMut) -> Option<Bytes> {
    let (length, head) = var_int(read)?;
    if read.len() < head + length {
        read.reserve(head + length - read.len());
        return None;
    }
    read.advance(head);
    Some(read.split_to(length).freeze())
}

/// The id of a packet and its body. `None` if it is compressed: nothing that matters here is that long.
pub fn small(frame: &[u8], is_compressed: bool) -> Option<&[u8]> {
    if !is_compressed {
        return Some(frame);
    }
    frame.strip_prefix(&[0])
}

/// How long the packet is that is in this frame
pub fn length(frame: &[u8], is_compressed: bool) -> usize {
    match is_compressed.then(|| var_int(frame)).flatten() {
        Some((0, head)) => frame.len() - head,
        Some((length, _)) => length,
        None => frame.len(),
    }
}

pub fn unpack(frame: &[u8], is_compressed: bool) -> Vec<u8> {
    match small(frame, is_compressed) {
        Some(packet) => packet.to_vec(),
        None => {
            let (_, head) = var_int(frame).unwrap();
            let mut packet = Vec::new();
            ZlibDecoder::new(&frame[head..]).read_to_end(&mut packet).unwrap();
            packet
        }
    }
}

/// With its length, ready for the socket
pub fn pack(packet: &[u8], threshold: Option<usize>) -> Bytes {
    let mut frame = Vec::new();
    match threshold {
        Some(threshold) if packet.len() >= threshold => {
            put_var_int(&mut frame, packet.len());
            let mut encoder = ZlibEncoder::new(&mut frame, Compression::default());
            encoder.write_all(packet).unwrap();
            encoder.finish().unwrap();
        }
        Some(_) => frame.extend([&[0], packet].concat()),
        None => frame.extend(packet),
    }
    with_length(&frame)
}

pub fn with_length(frame: &[u8]) -> Bytes {
    let mut output = Vec::with_capacity(frame.len() + 3);
    put_var_int(&mut output, frame.len());
    output.extend(frame);
    output.into()
}
