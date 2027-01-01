//! Bytes that are kept for long and seldom read, in less memory

use crate::{Error, ErrorKind};

/// What is shorter stays as it is: nothing would be won
const SHORT: usize = 64;
const PLAIN: u8 = 0;
const PACKED: u8 = 1;

/// Packed by LZ4, which takes some microseconds for the light of a chunk and needs no memory between two calls
#[derive(Debug, Clone)]
pub(crate) struct Squeezed(Box<[u8]>);

impl Squeezed {
    pub(crate) fn new(bytes: &[u8]) -> Self {
        if bytes.len() > SHORT {
            let mut packed = lz4_flex::block::compress_prepend_size(bytes);
            if packed.len() < bytes.len() {
                packed.push(PACKED);
                return Self(packed.into());
            }
        }
        let mut plain = Vec::with_capacity(bytes.len() + 1);
        plain.extend_from_slice(bytes);
        plain.push(PLAIN);
        Self(plain.into())
    }

    pub(crate) fn bytes(&self) -> Result<Vec<u8>, Error> {
        match self.0.split_last() {
            Some((&PACKED, packed)) => {
                lz4_flex::block::decompress_size_prepended(packed).map_err(|_| ErrorKind::Malformed("bytes that were kept").into())
            }
            Some((_, plain)) => Ok(plain.to_vec()),
            None => Ok(Vec::new()),
        }
    }

    /// How many it needs
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn bytes_come_back() {
        let noise = (0..3000_u32).map(|it| (it.wrapping_mul(2_654_435_761) >> 24) as u8).collect::<Vec<_>>();
        for (bytes, most) in [(vec![], 1), (vec![7; 64], 65), (vec![7; 65], 30), (vec![0xF0; 20_000], 200), (noise, 3001)] {
            let squeezed = Squeezed::new(&bytes);
            assert!(squeezed.len() <= most, "{} of {}", squeezed.len(), bytes.len());
            assert_eq!(squeezed.bytes().unwrap(), bytes);
        }
    }
}
