//! The exchange of keys as the owner of a connection sees it. What becomes of the answer is compared with Java in `java.rs`.
#![allow(clippy::unwrap_used)]

use std::sync::Arc;
use vivianite::{Connection, KeyRequest, Output, ProtocolVersion, Route, Verdict};

const KEY: u8 = 1;

fn connection(client: ProtocolVersion, server: ProtocolVersion) -> Connection {
    let mut connection = Connection::new(Arc::new(Route::new(client, server).unwrap()), Box::new(|| 0), || 0);
    let mut handshake = vec![0, 0, 1, b'a', 0, 0, 2];
    connection.serverbound(&mut handshake, &mut Vec::new()).unwrap();
    connection
}

fn hello(connection: &mut Connection) {
    connection.serverbound(&mut [&[0, 2, b'm', b'e'][..], &[0; 16]].concat(), &mut Vec::new()).unwrap();
}

#[test]
fn a_new_server_asks_and_gets_the_answer_once() {
    let mut connection = connection(ProtocolVersion::V26_3, ProtocolVersion::V26_4);
    let request = [&[KEY], &7_i64.to_be_bytes()[..], &[1, b's', 2, 8, 9, 1]].concat();
    let mut output = Vec::new();
    assert!(connection.clientbound(&mut request.clone(), &mut output).is_err(), "nobody has said a name");

    hello(&mut connection);
    assert_eq!(connection.clientbound(&mut request.clone(), &mut output).unwrap(), Verdict::Cancel);
    let expected = KeyRequest::X25519 {
        salt: 7,
        server_id: "s".into(),
        server_key: vec![8, 9],
        username: "me".into(),
        protocol: ProtocolVersion::V26_4,
        should_authenticate: true,
    };
    assert_eq!(output, [Output::ExchangeKeys(Box::new(expected))]);

    output.clear();
    connection.answer_keys(vec![5], vec![6; 32], &mut output).unwrap();
    assert_eq!(output, [Output::ToServer([&[1, 1, 5][..], &[6; 32]].concat())]);
    assert!(connection.answer_keys(vec![5], vec![6; 32], &mut output).is_err());
}

#[test]
fn an_old_server_asks() {
    let mut connection = connection(ProtocolVersion::V26_4, ProtocolVersion::V26_3);
    hello(&mut connection);
    let mut output = Vec::new();
    assert_eq!(connection.clientbound(&mut vec![KEY, 0, 2, 8, 9, 1, 4, 0], &mut output).unwrap(), Verdict::Cancel);
    let expected = KeyRequest::Rsa { server_id: String::new(), server_key: vec![8, 9], challenge: vec![4], should_authenticate: false };
    assert_eq!(output, [Output::ExchangeKeys(Box::new(expected))]);
}
