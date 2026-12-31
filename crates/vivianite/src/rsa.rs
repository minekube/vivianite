//! What a client does with the token of a server that wants encryption, for clients that signed it instead. Nothing here is a secret: the server
//! has sent the token without encryption, and only wants to see that whoever answers has read it.

use crate::{Context, Error, ErrorKind};

const MALFORMED: ErrorKind = ErrorKind::Malformed("a public key");

/// Vanilla has 1,024 bits. Java wants 512, and allows more than we do.
const MODULUS: std::ops::RangeInclusive<usize> = 64..=512;
const MAX_EXPONENT: usize = 8;
/// `rsaEncryption`, with nothing as its parameters
const ALGORITHM: [u8; 13] = [0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x01, 0x05, 0x00];

const INTEGER: u8 = 0x02;
const BITS: u8 = 0x03;
const SEQUENCE: u8 = 0x30;

/// RSA with the padding of PKCS #1 1.5
// Ported from: ViaVersion/common/src/main/java/com/viaversion/viaversion/util/CipherUtil.java
pub(crate) fn encrypt_nonce(context: &mut Context<'_>, public_key: &[u8], nonce: &[u8]) -> Result<Vec<u8>, Error> {
    let (modulus, exponent) = read_key(public_key).ok_or(MALFORMED)?;
    let padding = modulus.len().checked_sub(nonce.len() + 3).filter(|it| *it >= 8).ok_or(ErrorKind::Limit("a token for a login"))?;
    let mut message = vec![0, 2];
    while message.len() < padding + 2 {
        message.extend(context.random_i64().to_be_bytes().map(|it| it % 255 + 1));
    }
    message.truncate(padding + 2);
    message.push(0);
    message.extend_from_slice(nonce);
    Ok(power(&message, exponent, modulus))
}

/// The modulus and the exponent of a `SubjectPublicKeyInfo`, without zeros in front of them
fn read_key(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (info, []) = part(bytes, SEQUENCE)? else { return None };
    let (algorithm, rest) = part(info, SEQUENCE)?;
    let (bits, []) = part(rest, BITS)? else { return None };
    let (key, []) = part(bits.strip_prefix(&[0])?, SEQUENCE)? else { return None };
    let (modulus, rest) = number(key)?;
    let (exponent, []) = number(rest)? else { return None };
    let is_odd = |it: &[u8]| it.last().is_some_and(|it| it & 1 == 1);
    let is_known = algorithm == ALGORITHM
        && MODULUS.contains(&modulus.len())
        && (1..=MAX_EXPONENT).contains(&exponent.len())
        && exponent != [1]
        && is_odd(modulus)
        && is_odd(exponent);
    is_known.then_some((modulus, exponent))
}

/// What is in the first value, which has to be of this kind, and what follows it
fn part(bytes: &[u8], kind: u8) -> Option<(&[u8], &[u8])> {
    let (&[found, length], rest) = bytes.split_first_chunk::<2>()?;
    if found != kind {
        return None;
    }
    let (length, rest) = match length {
        0..=0x7F => (usize::from(length), rest),
        0x81 => rest.split_first().map(|(length, rest)| (usize::from(*length), rest))?,
        0x82 => rest.split_first_chunk::<2>().map(|(length, rest)| (usize::from(u16::from_be_bytes(*length)), rest))?,
        _ => return None,
    };
    rest.split_at_checked(length)
}

fn number(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    let (value, rest) = part(bytes, INTEGER)?;
    match value {
        [0, value @ ..] => Some((value, rest)),
        [1..=0x7F, ..] => Some((value, rest)),
        _ => None,
    }
}

/// `base ^ exponent % modulus`, as long as the modulus, which is odd and greater than the base
fn power(base: &[u8], exponent: &[u8], modulus: &[u8]) -> Vec<u8> {
    let modulus_bytes = modulus.len();
    let modulus = limbs(modulus);
    let size = modulus.len();
    let mut base = limbs(base);
    base.resize(size, 0);
    // Newton's way to `-1 / modulus` modulo 2^32: each round doubles the number of right bits
    let lowest = modulus.first().copied().unwrap_or(1);
    let inverse = (0..5).fold(1_u32, |it, _| it.wrapping_mul(2_u32.wrapping_sub(lowest.wrapping_mul(it)))).wrapping_neg();
    let multiply = |a: &[u32], b: &[u32]| montgomery(a, b, &modulus, inverse);

    let mut one = vec![0; size];
    if let Some(it) = one.first_mut() {
        *it = 1;
    }
    // `2^(64 * size)`, which brings a number to the form that the multiplication wants
    let mut square = one.clone();
    square.push(0);
    for _ in 0..64 * size {
        let mut carry = 0;
        for limb in &mut square {
            (*limb, carry) = (*limb << 1 | carry, *limb >> 31);
        }
        reduce(&mut square, &modulus);
    }
    square.truncate(size);

    let base = multiply(&base, &square);
    let mut result = multiply(&one, &square);
    for bit in exponent.iter().flat_map(|byte| (0..8).rev().map(move |bit| byte >> bit & 1)) {
        result = multiply(&result, &result);
        if bit == 1 {
            result = multiply(&result, &base);
        }
    }
    let bytes: Vec<u8> = multiply(&result, &one).iter().rev().flat_map(|it| it.to_be_bytes()).collect();
    bytes.get(bytes.len().saturating_sub(modulus_bytes)..).unwrap_or_default().to_vec()
}

/// The lowest one first
fn limbs(bytes: &[u8]) -> Vec<u32> {
    bytes.rchunks(4).map(|it| it.iter().fold(0, |all, byte| all << 8 | u32::from(*byte))).collect()
}

/// `a * b / 2^(32 * size) % modulus`
fn montgomery(a: &[u32], b: &[u32], modulus: &[u32], inverse: u32) -> Vec<u32> {
    let mut sum = vec![0; modulus.len() + 2];
    for by in a {
        add(&mut sum, b, *by);
        let by = sum.first().copied().unwrap_or(0).wrapping_mul(inverse);
        add(&mut sum, modulus, by);
        // The lowest one is zero now
        sum.rotate_left(1);
    }
    reduce(&mut sum, modulus);
    sum.truncate(modulus.len());
    sum
}

/// `sum += value * by`
fn add(sum: &mut [u32], value: &[u32], by: u32) {
    let mut carry = 0;
    for (limb, value) in sum.iter_mut().zip(value.iter().copied().chain(std::iter::repeat(0))) {
        let all = u64::from(*limb) + u64::from(value) * u64::from(by) + carry;
        (*limb, carry) = (all as u32, all >> 32);
    }
}

/// Takes the modulus away once if it fits into the number, which can have more limbs
fn reduce(number: &mut [u32], modulus: &[u32]) {
    let padded = || modulus.iter().copied().chain(std::iter::repeat_n(0, number.len().saturating_sub(modulus.len())));
    if number.iter().rev().copied().lt(padded().collect::<Vec<_>>().into_iter().rev()) {
        return;
    }
    let padded: Vec<u32> = padded().collect();
    let mut borrow = 0;
    for (limb, other) in number.iter_mut().zip(padded) {
        let all = i64::from(*limb) - i64::from(other) + borrow;
        (*limb, borrow) = (all as u32, all >> 32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powers_are_those_of_big_numbers() {
        // 2^61 - 1 and a number of two limbs, whose power is known
        let modulus = 0x1FFF_FFFF_FFFF_FFFF_u64;
        let base = 0x0123_4567_89AB_CDEF_u64;
        let mut expected = 1_u128;
        for _ in 0..65_537 {
            expected = expected * u128::from(base) % u128::from(modulus);
        }
        assert_eq!(power(&base.to_be_bytes(), &[1, 0, 1], &modulus.to_be_bytes()), (expected as u64).to_be_bytes());
    }

    #[test]
    fn a_key_has_nothing_else_in_it() {
        assert_eq!(read_key(&[]), None);
        assert_eq!(read_key(&[0x30, 0x82, 0xFF, 0xFF]), None);
        assert_eq!(part(&[0x30, 1, 5, 6], SEQUENCE), Some((&[5][..], &[6][..])));
        assert_eq!(number(&[2, 2, 0, 0x80]), Some((&[0x80][..], &[][..])));
        // A negative one
        assert_eq!(number(&[2, 1, 0x80]), None);
    }
}
