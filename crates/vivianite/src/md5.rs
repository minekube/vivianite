//! MD5 (RFC 1321), as Java makes UUIDs of names with it. Nothing here has to be secret.

const SHIFTS: [[u32; 4]; 4] = [[7, 12, 17, 22], [5, 9, 14, 20], [4, 11, 16, 23], [6, 10, 15, 21]];

/// `floor(2^32 * abs(sin(i + 1)))`
#[rustfmt::skip]
const SINES: [u32; 64] = [
    0xD76AA478, 0xE8C7B756, 0x242070DB, 0xC1BDCEEE, 0xF57C0FAF, 0x4787C62A, 0xA8304613, 0xFD469501,
    0x698098D8, 0x8B44F7AF, 0xFFFF5BB1, 0x895CD7BE, 0x6B901122, 0xFD987193, 0xA679438E, 0x49B40821,
    0xF61E2562, 0xC040B340, 0x265E5A51, 0xE9B6C7AA, 0xD62F105D, 0x02441453, 0xD8A1E681, 0xE7D3FBC8,
    0x21E1CDE6, 0xC33707D6, 0xF4D50D87, 0x455A14ED, 0xA9E3E905, 0xFCEFA3F8, 0x676F02D9, 0x8D2A4C8A,
    0xFFFA3942, 0x8771F681, 0x6D9D6122, 0xFDE5380C, 0xA4BEEA44, 0x4BDECFA9, 0xF6BB4B60, 0xBEBFBC70,
    0x289B7EC6, 0xEAA127FA, 0xD4EF3085, 0x04881D05, 0xD9D4D039, 0xE6DB99E5, 0x1FA27CF8, 0xC4AC5665,
    0xF4292244, 0x432AFF97, 0xAB9423A7, 0xFC93A039, 0x655B59C3, 0x8F0CCC92, 0xFFEFF47D, 0x85845DD1,
    0x6FA87E4F, 0xFE2CE6E0, 0xA3014314, 0x4E0811A1, 0xF7537E82, 0xBD3AF235, 0x2AD7D2BB, 0xEB86D391,
];

pub(crate) fn hash(message: &[u8]) -> [u8; 16] {
    let mut all = message.to_vec();
    all.push(0x80);
    all.resize(all.len().next_multiple_of(64), 0);
    if all.len() - message.len() < 9 {
        all.resize(all.len() + 64, 0);
    }
    all.truncate(all.len() - 8);
    all.extend((message.len() as u64).wrapping_mul(8).to_le_bytes());

    let mut state = [0x6745_2301_u32, 0xEFCD_AB89, 0x98BA_DCFE, 0x1032_5476];
    for block in all.as_chunks::<64>().0 {
        let mut words = [0; 16];
        for (word, bytes) in words.iter_mut().zip(block.as_chunks().0) {
            *word = u32::from_le_bytes(*bytes);
        }
        let [mut a, mut b, mut c, mut d] = state;
        for (step, sine) in SINES.iter().enumerate() {
            let (mixed, word) = match step / 16 {
                0 => (b & c | !b & d, step),
                1 => (d & b | !d & c, 5 * step + 1),
                2 => (b ^ c ^ d, 3 * step + 5),
                _ => (c ^ (b | !d), 7 * step),
            };
            let word = words.get(word % 16).copied().unwrap_or(0);
            let shift = SHIFTS.get(step / 16).and_then(|it| it.get(step % 4)).copied().unwrap_or(0);
            let sum = a.wrapping_add(mixed).wrapping_add(*sine).wrapping_add(word);
            (a, d, c, b) = (d, c, b, b.wrapping_add(sum.rotate_left(shift)));
        }
        for (it, by) in state.iter_mut().zip([a, b, c, d]) {
            *it = it.wrapping_add(by);
        }
    }
    let mut hash = [0; 16];
    for (bytes, it) in hash.as_chunks_mut().0.iter_mut().zip(state) {
        *bytes = it.to_le_bytes();
    }
    hash
}

#[cfg(test)]
mod tests {
    /// Those of the RFC, and lengths around a block
    #[test]
    fn known_hashes() {
        let hash = |it: &str| super::hash(it.as_bytes()).iter().map(|it| format!("{it:02x}")).collect::<String>();
        assert_eq!(hash(""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hash("abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(hash("message digest"), "f96b697d7cb7938d525a2f31aaf161d0");
        assert_eq!(hash(&"a".repeat(55)), "ef1772b6dff9a122358552954ad0df65");
        assert_eq!(hash(&"a".repeat(56)), "3b0c8ac703f828b04c6c197006d17218");
        assert_eq!(hash(&"a".repeat(63)), "b06521f39153d618550606be297466d5");
        assert_eq!(hash(&"a".repeat(64)), "014842d480b571495a4a0363793f7367");
        assert_eq!(hash(&"a".repeat(119)), "8a7bd0732ed6a28ce75f6dabc90e1613");
        assert_eq!(hash(&"a".repeat(120)), "5f61c0ccad4cac44c75ff505e1f1e537");
    }
}
