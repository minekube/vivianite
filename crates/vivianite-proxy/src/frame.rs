//! Packets on a socket: a length in front of each, and since 1.8 those that are long enough are compressed

use bytes::{Buf, BytesMut};
use flate2::{Compress, Compression, Decompress, FlushCompress, FlushDecompress, Status};
use std::cell::RefCell;

/// A length has three bytes at most
const MAX_FRAME: usize = (1 << 21) - 1;
/// As large as a packet can be for the game, unpacked
const MAX_PACKET: usize = 1 << 23;

/// Why a connection can't go on. The other side doesn't speak the protocol, or not the one that it should.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Broken(pub &'static str);

impl std::fmt::Display for Broken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

thread_local! {
    // They need 300 KB together, and are only used within a call. So there is one per thread and not one per connection.
    static INFLATE: RefCell<Decompress> = RefCell::new(Decompress::new(true));
    static DEFLATE: RefCell<(Compress, Vec<u8>)> = RefCell::new((Compress::new(Compression::default(), true), Vec::new()));
}

/// A number and how many bytes it has, `None` if there is more to come
pub fn var_int(bytes: &[u8], longest: usize) -> Result<Option<(i32, usize)>, Broken> {
    let mut number = 0_u32;
    for (index, byte) in bytes.iter().take(longest).enumerate() {
        number |= u32::from(byte & 0x7F) << (7 * index);
        if byte & 0x80 == 0 {
            return Ok(Some((number.cast_signed(), index + 1)));
        }
    }
    if bytes.len() >= longest { Err(Broken("a number that is too long")) } else { Ok(None) }
}

pub fn put_var_int(output: &mut impl Extend<u8>, number: i32) {
    let mut rest = number.cast_unsigned();
    while rest > 0x7F {
        output.extend([rest as u8 | 0x80]);
        rest >>= 7;
    }
    output.extend([rest as u8]);
}

/// Takes the next frame out of what has been read, if all of it is there
pub fn next(read: &mut BytesMut) -> Result<Option<BytesMut>, Broken> {
    let Some((length, head)) = var_int(read, 3)? else { return Ok(None) };
    let length = usize::try_from(length).ok().filter(|it| (1..=MAX_FRAME).contains(it)).ok_or(Broken("an empty packet"))?;
    if read.len() < head + length {
        // In one piece, whatever comes in between
        read.reserve(head + length - read.len());
        return Ok(None);
    }
    read.advance(head);
    Ok(Some(read.split_to(length)))
}

/// What is in a frame: the id of a packet and its body
pub fn unpack(frame: &[u8], is_compressed: bool, packet: &mut Vec<u8>) -> Result<(), Broken> {
    const WRONG: Broken = Broken("a packet that is compressed in a wrong way");
    packet.clear();
    if !is_compressed {
        packet.extend_from_slice(frame);
        return Ok(());
    }
    let (length, head) = var_int(frame, 5)?.ok_or(WRONG)?;
    let body = frame.get(head..).ok_or(WRONG)?;
    if length == 0 {
        packet.extend_from_slice(body);
        return Ok(());
    }
    let length = usize::try_from(length).ok().filter(|it| *it <= MAX_PACKET).ok_or(Broken("a packet that is too large"))?;
    packet.reserve_exact(length);
    INFLATE.with_borrow_mut(|inflate| {
        inflate.reset(true);
        let status = inflate.decompress_vec(body, packet, FlushDecompress::Finish).map_err(|_| WRONG)?;
        if status == Status::StreamEnd && packet.len() == length { Ok(()) } else { Err(WRONG) }
    })
}

/// Writes a packet as a frame. With a threshold it says for each packet whether it is compressed.
pub fn pack(packet: &[u8], threshold: Option<usize>, output: &mut BytesMut) -> Result<(), Broken> {
    let head = |output: &mut BytesMut, length: usize| match i32::try_from(length) {
        Ok(it) if length <= MAX_FRAME => {
            put_var_int(output, it);
            Ok(())
        }
        _ => Err(Broken("a packet that is too large to be sent")),
    };
    let Some(threshold) = threshold else {
        head(output, packet.len())?;
        output.extend_from_slice(packet);
        return Ok(());
    };
    if packet.len() < threshold {
        head(output, packet.len() + 1)?;
        output.extend_from_slice(&[0]);
        output.extend_from_slice(packet);
        return Ok(());
    }
    DEFLATE.with_borrow_mut(|(deflate, packed)| {
        const WRONG: Broken = Broken("a packet that can't be compressed");
        deflate.reset();
        packed.clear();
        put_var_int(packed, i32::try_from(packet.len()).map_err(|_| WRONG)?);
        loop {
            packed.reserve(packet.len() / 2 + 64);
            let done = usize::try_from(deflate.total_in()).map_err(|_| WRONG)?;
            let rest = packet.get(done..).ok_or(WRONG)?;
            if deflate.compress_vec(rest, packed, FlushCompress::Finish).map_err(|_| WRONG)? == Status::StreamEnd {
                break;
            }
        }
        head(output, packed.len())?;
        output.extend_from_slice(packed);
        packed.shrink_to(1 << 16);
        Ok(())
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn packets_come_back() {
        for (length, threshold) in [(1, None), (5000, None), (1, Some(256)), (256, Some(256)), (70_000, Some(256)), (3, Some(0))] {
            let packet: Vec<u8> = (0..length).map(|it| (it % 251) as u8 ^ (it / 700) as u8).collect();
            let mut wire = BytesMut::new();
            pack(&packet, threshold, &mut wire).unwrap();
            pack(&packet, threshold, &mut wire).unwrap();
            // In pieces, as a socket gives them
            let (mut read, mut found) = (BytesMut::new(), 0);
            for piece in wire.chunks(777) {
                read.extend_from_slice(piece);
                while let Some(frame) = next(&mut read).unwrap() {
                    let mut unpacked = Vec::new();
                    unpack(&frame, threshold.is_some(), &mut unpacked).unwrap();
                    assert_eq!(unpacked, packet);
                    found += 1;
                }
            }
            assert_eq!((found, read.len()), (2, 0));
        }
    }

    #[test]
    fn nonsense_is_refused() {
        assert!(next(&mut BytesMut::from(&[0x00][..])).is_err());
        assert!(next(&mut BytesMut::from(&[0xFF, 0xFF, 0xFF][..])).is_err());
        assert_eq!(next(&mut BytesMut::from(&[0xFF, 0xFF][..])), Ok(None));
        let mut packet = Vec::new();
        // Says that it is larger than it is, larger than allowed, and below zero
        let mut wire = BytesMut::new();
        pack(&[7; 300], Some(1), &mut wire).unwrap();
        let mut frame = next(&mut wire).unwrap().unwrap();
        assert_eq!(unpack(&frame, true, &mut packet), Ok(()));
        frame[0] = 0xAD;
        assert!(unpack(&frame, true, &mut packet).is_err());
        frame[0] = 0xAB;
        assert!(unpack(&frame, true, &mut packet).is_err());
        assert!(unpack(&[0xFF, 0xFF, 0xFF, 0xFF, 0x07, 1], true, &mut packet).is_err());
        assert!(unpack(&[0xFF, 0xFF, 0xFF, 0xFF, 0x0F, 1], true, &mut packet).is_err());
        assert!(unpack(&[], true, &mut packet).is_err());
        assert!(unpack(&[5, 1, 2, 3], true, &mut packet).is_err());
    }
}
