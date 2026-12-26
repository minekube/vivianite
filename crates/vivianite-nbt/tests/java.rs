//! The answers of the real ViaNBT, see tools/java-oracle
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::path::PathBuf;
use vivianite_nbt::{Compound, Error, Limiter, Reader, Tag};

fn bytes(hex: &str) -> Vec<u8> {
    let digit = |it: u8| (it as char).to_digit(16).unwrap() as u8;
    hex.as_bytes().chunks(2).map(|it| digit(it[0]) << 4 | digit(it[1])).collect()
}

fn again(input: &[u8], named: bool) -> Result<Vec<u8>, Error> {
    let mut reader = Reader::new(input);
    let mut output = Vec::new();
    if named {
        match Compound::read_root(&mut reader, &mut Limiter::default(), true)? {
            Some(tag) => tag.write_root(&mut output, true)?,
            None => output.push(0),
        }
    } else {
        match Tag::read(&mut reader, &mut Limiter::default())? {
            Some(tag) => tag.write(&mut output)?,
            None => output.push(0),
        }
    }
    assert_eq!(reader.remaining(), 0, "Java read more of {input:x?}");
    Ok(output)
}

#[test]
fn reads_and_writes_as_java() {
    let folder = std::env::var_os("VIVIANITE_ANSWERS").map(PathBuf::from);
    let folder = folder.unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/java-oracle/answers"));
    let answers = std::fs::read_to_string(folder.join("nbt.txt")).unwrap();
    let mut equal = 0;
    for (number, line) in answers.lines().enumerate() {
        let [named, input, expected] = line.split(' ').collect::<Vec<_>>()[..] else { panic!("{line}") };
        let result = again(&bytes(input), named == "named");
        match expected {
            "error" => assert!(result.is_err(), "line {}: Java can't read {input}", number + 1),
            _ => assert_eq!(result, Ok(bytes(expected)), "line {}: {input}", number + 1),
        }
        equal += 1;
    }
    assert!(equal > 400);
    println!("{equal} tags as in Java");
}
