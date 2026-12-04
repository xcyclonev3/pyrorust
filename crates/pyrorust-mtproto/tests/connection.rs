//! TCP connection over a transport (port of pyrofork tests/test_tcp.py) and
//! proxies, against local servers.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::time::{Duration, Instant};

use pyrorust_mtproto::connection::{connect, ConnectionConfig, ConnectionError, Proxy, ProxyKind};
use pyrorust_mtproto::dc::dc_address;
use pyrorust_mtproto::transport::TransportKind;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn abridged(payload: &[u8]) -> Vec<u8> {
    let n = payload.len() / 4;
    let mut out = if n <= 126 {
        vec![n as u8]
    } else {
        vec![0x7f, n as u8, (n >> 8) as u8, (n >> 16) as u8]
    };
    out.extend_from_slice(payload);
    out
}

fn config(transport: TransportKind) -> ConnectionConfig {
    ConnectionConfig {
        transport,
        attempts: 1,
        ..ConnectionConfig::default()
    }
}

async fn listener() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    (listener, addr)
}

/// test_recv_matches_the_old_recv: packets split at arbitrary points arrive whole.
#[tokio::test]
async fn packets_split_anywhere_arrive_whole() {
    let mut seed = 7u64;
    let mut rand = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let sizes = [1usize, 2, 16, 126, 127, 1000, 40000, 300000];
    let payloads: Vec<Vec<u8>> = (0..25)
        .map(|i| {
            let words = sizes[rand() as usize % sizes.len()];
            (0..words * 4).map(|j| (i * 31 + j) as u8).collect()
        })
        .collect();
    let stream: Vec<u8> = payloads.iter().flat_map(|p| abridged(p)).collect();
    let mut cuts: Vec<usize> = (0..60)
        .map(|_| 1 + rand() as usize % (stream.len() - 1))
        .collect();
    cuts.sort_unstable();
    cuts.dedup();

    let (listener, addr) = listener().await;
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut tag = [0u8; 1];
        socket.read_exact(&mut tag).await.unwrap();
        assert_eq!(tag, [0xef]);
        let mut start = 0;
        for cut in cuts.into_iter().chain([stream.len()]) {
            socket.write_all(&stream[start..cut]).await.unwrap();
            socket.flush().await.unwrap();
            tokio::task::yield_now().await;
            start = cut;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    });

    let (mut reader, _writer) = connect(&addr, &config(TransportKind::Abridged))
        .await
        .unwrap();
    for expected in &payloads {
        assert_eq!(&reader.recv().await.unwrap(), expected);
    }
    server.await.unwrap();
}

async fn stalling_server(data: Vec<u8>) -> String {
    let (listener, addr) = listener().await;
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut tag = [0u8; 4];
        socket.read_exact(&mut tag).await.unwrap();
        socket.write_all(&data).await.unwrap();
        tokio::time::sleep(Duration::from_secs(5)).await;
        drop(socket);
    });
    addr
}

/// test_recv_times_out_without_data
#[tokio::test]
async fn recv_times_out_without_data() {
    let mut partial = 40i32.to_le_bytes().to_vec();
    partial.extend_from_slice(&[b'x'; 10]);
    let addr = stalling_server(partial).await;
    let cfg = ConnectionConfig {
        read_timeout: Duration::from_millis(200),
        ..config(TransportKind::Intermediate)
    };
    let (mut reader, _writer) = connect(&addr, &cfg).await.unwrap();
    let start = Instant::now();
    assert!(matches!(reader.recv().await, Err(ConnectionError::Timeout)));
    let elapsed = start.elapsed();
    assert!(
        elapsed > Duration::from_millis(150) && elapsed < Duration::from_secs(2),
        "{elapsed:?}"
    );
}

/// test_recv_cancelled_from_outside: a cancelled recv loses nothing.
#[tokio::test]
async fn a_cancelled_recv_loses_no_bytes() {
    let (listener, addr) = listener().await;
    let (go_tx, go_rx) = tokio::sync::oneshot::channel::<()>();
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut tag = [0u8; 4];
        socket.read_exact(&mut tag).await.unwrap();
        // Half a packet, then wait for the client to give up once, then the rest.
        let mut packet = 8i32.to_le_bytes().to_vec();
        packet.extend_from_slice(b"abcdefgh");
        socket.write_all(&packet[..6]).await.unwrap();
        go_rx.await.unwrap();
        socket.write_all(&packet[6..]).await.unwrap();
        tokio::time::sleep(Duration::from_secs(1)).await;
    });
    let (mut reader, _writer) = connect(&addr, &config(TransportKind::Intermediate))
        .await
        .unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(100), reader.recv())
            .await
            .is_err()
    );
    go_tx.send(()).unwrap();
    assert_eq!(reader.recv().await.unwrap(), b"abcdefgh");
}

/// test_recv_end_of_stream_in_a_packet
#[tokio::test]
async fn end_of_stream_in_a_packet_is_closed() {
    let (listener, addr) = listener().await;
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut tag = [0u8; 1];
        socket.read_exact(&mut tag).await.unwrap();
        socket
            .write_all(&abridged(&[b'a'; 40])[..20])
            .await
            .unwrap();
    });
    let (mut reader, _writer) = connect(&addr, &config(TransportKind::Abridged))
        .await
        .unwrap();
    assert!(matches!(reader.recv().await, Err(ConnectionError::Closed)));
}

#[tokio::test]
async fn send_frames_with_the_transport() {
    let (listener, addr) = listener().await;
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut got = vec![0u8; 4 + 4 + 8];
        socket.read_exact(&mut got).await.unwrap();
        got
    });
    let (_reader, mut writer) = connect(&addr, &config(TransportKind::Intermediate))
        .await
        .unwrap();
    writer.send(b"12345678").await.unwrap();
    let got = server.await.unwrap();
    assert_eq!(&got[..4], &[0xee; 4]);
    assert_eq!(&got[4..8], &8u32.to_le_bytes());
    assert_eq!(&got[8..], b"12345678");
}

#[tokio::test]
async fn refused_connections_fail_after_the_attempts() {
    let (listener, addr) = listener().await;
    drop(listener);
    assert!(matches!(
        connect(&addr, &config(TransportKind::Abridged)).await,
        Err(ConnectionError::Io(_))
    ));
}

/// A minimal SOCKS5 (no auth) or HTTP CONNECT proxy that checks the target and
/// then plays the server: reads the transport tag and sends one packet.
async fn proxy_server(kind: ProxyKind, expected_target: String) -> String {
    let (listener, addr) = listener().await;
    tokio::spawn(async move {
        let (mut s, _) = listener.accept().await.unwrap();
        match kind {
            ProxyKind::Socks5 => {
                let mut hello = [0u8; 3];
                s.read_exact(&mut hello).await.unwrap();
                assert_eq!(hello[0], 5);
                s.write_all(&[5, 0]).await.unwrap();
                let mut head = [0u8; 4];
                s.read_exact(&mut head).await.unwrap();
                assert_eq!(&head[..3], &[5, 1, 0]);
                assert_eq!(head[3], 1, "IPv4 target");
                let mut target = [0u8; 6];
                s.read_exact(&mut target).await.unwrap();
                let port = u16::from_be_bytes([target[4], target[5]]);
                let got = format!(
                    "{}.{}.{}.{}:{port}",
                    target[0], target[1], target[2], target[3]
                );
                assert_eq!(got, expected_target);
                s.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await.unwrap();
            }
            ProxyKind::Http => {
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let mut byte = [0u8; 1];
                    s.read_exact(&mut byte).await.unwrap();
                    request.push(byte[0]);
                }
                let request = String::from_utf8(request).unwrap();
                assert!(
                    request.starts_with(&format!("CONNECT {expected_target} HTTP/1.1\r\n")),
                    "{request}"
                );
                assert!(
                    request.contains("Proxy-Authorization: Basic dXNlcjpwYXNz\r\n"),
                    "{request}"
                );
                s.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
                    .await
                    .unwrap();
            }
            ProxyKind::Socks4 => unreachable!(),
        }
        let mut tag = [0u8; 1];
        s.read_exact(&mut tag).await.unwrap();
        s.write_all(&abridged(b"pong")).await.unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;
    });
    addr
}

#[tokio::test]
async fn connects_through_socks5_and_http_proxies() {
    for (kind, user) in [
        (ProxyKind::Socks5, None),
        (ProxyKind::Http, Some(("user", "pass"))),
    ] {
        let target = "10.1.2.3:443".to_string();
        let proxy_addr = proxy_server(kind, target.clone()).await;
        let (host, port) = proxy_addr.rsplit_once(':').unwrap();
        let proxy = Proxy {
            kind,
            host: host.to_string(),
            port: port.parse().unwrap(),
            username: user.map(|u| u.0.to_string()),
            password: user.map(|u| u.1.to_string()),
        };
        let cfg = ConnectionConfig {
            proxy: Some(proxy),
            ..config(TransportKind::Abridged)
        };
        let (mut reader, _writer) = connect(&target, &cfg).await.unwrap();
        assert_eq!(reader.recv().await.unwrap(), b"pong", "{kind:?}");
    }
}

#[test]
fn data_center_addresses_match_pyrofork() {
    assert_eq!(
        dc_address(2, false, false, false, false),
        Some(("149.154.167.51", 443))
    );
    assert_eq!(
        dc_address(2, false, false, true, false),
        Some(("149.154.167.51", 5222))
    );
    assert_eq!(
        dc_address(2, false, false, false, true),
        Some(("149.154.167.151", 443))
    );
    assert_eq!(
        dc_address(1, false, false, false, true),
        Some(("149.154.175.53", 443)),
        "no media DC: main one"
    );
    assert_eq!(
        dc_address(3, true, false, false, false),
        Some(("149.154.175.117", 80))
    );
    assert_eq!(
        dc_address(4, false, true, false, true),
        Some(("2001:067c:04e8:f004:0000:0000:0000:000b", 443))
    );
    assert_eq!(
        dc_address(203, false, true, false, false),
        Some(("2a0a:f280:0203:000a:5000:0000:0000:0100", 443))
    );
    assert_eq!(dc_address(9, false, false, false, false), None);
    assert_eq!(
        dc_address(4, true, false, false, false),
        None,
        "test mode has DCs 1-3"
    );
}
