//! Whole connections over sockets of this machine: a client, the program, and a server that says what the test tells it to

#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod common;

use common::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use vivianite::ProtocolVersion as Version;

/// To the client nothing is compressed, whatever the server wants
#[tokio::test]
async fn compression_ends_here() {
    let (address, server) = start("1.21.4").await;
    let mut client = client(&address).await;
    client.send(&handshake(Version::V1_21, "gate\0more", 1, 2)).await;
    let [hello, finished] = login();
    client.send(&hello).await;

    let port = server.local_addr().unwrap().port();
    let mut server = accept(&server).await;
    server.expect(&handshake(Version::V1_21_4, "127.0.0.1\0more", port, 2)).await;
    server.expect(&hello).await;
    server.send(&[3, THRESHOLD]).await;
    (server.reads_compressed, server.writes_compressed) = (true, true);
    server.send(&finished).await;

    // 1.21 has one byte more, which 1.21.2 has taken away
    client.expect(&[&finished[..], &[1]].concat()).await;
    client.send(&[3]).await;
    server.expect(&[3]).await;
    // Configuration: a message of a plugin, long enough to be compressed on one side
    let message = [&[1][..], &string("a:b"), &[9; 500]].concat();
    server.send(&message).await;
    client.expect(&message).await;
    let answer = [&[2][..], &string("a:b"), &[8; 500]].concat();
    client.send(&answer).await;
    server.expect(&answer).await;
    drop(client);
    assert_eq!(server.next().await, None);
}

/// Since 26.4 it begins later, and in each direction on its own
#[tokio::test]
async fn options_of_26_4() {
    for version in [Version::V26_4, Version::V1_21_11] {
        let (address, server) = start("26.4.1").await;
        let mut client = client(&address).await;
        client.send(&handshake(version, "gate", 1, 2)).await;
        let [hello, finished] = login();
        client.send(&hello).await;

        let mut server = accept(&server).await;
        server.next().await.unwrap();
        server.expect(&hello).await;
        server.send(&[3, THRESHOLD]).await;
        server.send(&[&finished[..], &[1; 16], &[2]].concat()).await;
        server.writes_compressed = true;

        let finished = client.next().await.unwrap();
        // The client isn't told of it
        assert_eq!(finished.last(), Some(&if version == Version::V26_4 { 0 } else { *login()[1].last().unwrap() }), "{version}");
        client.send(&[3]).await;
        server.expect(&[3]).await;
        server.reads_compressed = true;
        let message = [&[1][..], &string("a:b"), &[9; 500]].concat();
        server.send(&message).await;
        client.expect(&message).await;
        let answer = [&[2][..], &string("a:b"), &[8; 500]].concat();
        client.send(&answer).await;
        assert_eq!(server.next().await.unwrap(), answer, "{version}");
    }
}

#[tokio::test]
async fn the_server_says_its_version() {
    let (address, server) = start("auto").await;
    for is_known in [false, true] {
        let mut client = client(&address).await;
        client.send(&handshake(Version::V1_20, "gate", 1, 2)).await;
        if !is_known {
            let mut asked = accept(&server).await;
            let own = server.local_addr().unwrap();
            asked.expect(&handshake(Version::V1_20, "127.0.0.1", own.port(), 1)).await;
            asked.expect(&[0]).await;
            asked.send(&[&[0][..], &string(r#"{"version":{"name":"Paper 1.8.8","protocol":47}}"#)].concat()).await;
        }
        let mut server = accept(&server).await;
        let packet = server.next().await.unwrap();
        assert_eq!(packet[..2], [0, 47]);
    }
}

/// Bytes go through as they are, also those that no packet begins with
#[tokio::test]
async fn the_same_version_is_left_alone() {
    let (address, server) = start("1.21.4").await;
    let mut client = client(&address).await;
    client.send(&handshake(Version::V1_21_4, "gate", 1, 2)).await;
    client.stream.write_all(&[0xFF; 5000]).await.unwrap();
    let mut server = accept(&server).await;
    server.next().await.unwrap();
    let mut bytes = [0; 5000];
    server.stream.read_exact(&mut bytes).await.unwrap();
    server.stream.write_all(&[0xFE; 3]).await.unwrap();
    assert_eq!(bytes, [0xFF; 5000]);
    let mut bytes = [0; 3];
    client.stream.read_exact(&mut bytes).await.unwrap();
    assert_eq!(bytes, [0xFE; 3]);
}

/// The client gets to know why it can't join
#[tokio::test]
async fn reasons() {
    let reason = async |client: &mut Peer| {
        let packet = client.next().await.unwrap();
        assert_eq!(packet[0], 0);
        assert_eq!(client.next().await, None);
        String::from_utf8_lossy(&packet[1..]).into_owned()
    };
    // Online mode
    let (address, server) = start("1.21.4").await;
    let mut asks = client(&address).await;
    asks.send(&handshake(Version::V1_21, "gate", 1, 2)).await;
    asks.send(&login()[0]).await;
    let mut server_side = accept(&server).await;
    server_side.send(&[&[1][..], &string(""), &[1, 1, 1, 1, 1]].concat()).await;
    assert!(reason(&mut asks).await.contains("online mode"));
    // Nobody knows this version
    let mut unknown = client(&address).await;
    unknown.send(&handshake(Version::from_number(1), "gate", 1, 2)).await;
    assert!(reason(&mut unknown).await.contains("not supported"));
    // Nonsense
    server_side = {
        let mut client = client(&address).await;
        client.send(&handshake(Version::V1_21, "gate", 1, 2)).await;
        let mut server = accept(&server).await;
        server.send(&[2, 1]).await;
        assert!(reason(&mut client).await.contains("can't be translated"));
        server
    };
    // The server is gone
    drop((server, server_side));
    let mut late = client(&address).await;
    late.send(&handshake(Version::V1_21, "gate", 1, 2)).await;
    assert!(reason(&mut late).await.contains("can't connect"));
}
