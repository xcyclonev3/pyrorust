//! Telegram data center addresses (port of pyrogram/session/internals/data_center.py).

const TEST: [(i32, &str); 3] = [
    (1, "149.154.175.10"),
    (2, "149.154.167.40"),
    (3, "149.154.175.117"),
];

const PROD: [(i32, &str); 6] = [
    (1, "149.154.175.53"),
    (2, "149.154.167.51"),
    (3, "149.154.175.100"),
    (4, "149.154.167.91"),
    (5, "91.108.56.130"),
    (203, "91.105.192.100"),
];

const PROD_MEDIA: [(i32, &str); 2] = [(2, "149.154.167.151"), (4, "149.154.164.250")];

const TEST_IPV6: [(i32, &str); 3] = [
    (1, "2001:b28:f23d:f001::e"),
    (2, "2001:67c:4e8:f002::e"),
    (3, "2001:b28:f23d:f003::e"),
];

const PROD_IPV6: [(i32, &str); 6] = [
    (1, "2001:b28:f23d:f001::a"),
    (2, "2001:67c:4e8:f002::a"),
    (3, "2001:b28:f23d:f003::a"),
    (4, "2001:67c:4e8:f004::a"),
    (5, "2001:b28:f23f:f005::a"),
    (203, "2a0a:f280:0203:000a:5000:0000:0000:0100"),
];

const PROD_IPV6_MEDIA: [(i32, &str); 2] = [
    (2, "2001:067c:04e8:f002:0000:0000:0000:000b"),
    (4, "2001:067c:04e8:f004:0000:0000:0000:000b"),
];

/// `(dc_id, ip)` pairs.
type Table = [(i32, &'static str)];

fn find(table: &Table, dc_id: i32) -> Option<&'static str> {
    table.iter().find(|(id, _)| *id == dc_id).map(|(_, ip)| *ip)
}

/// The address of a data center: test DCs listen on port 80, production ones on
/// 443 (5222 with `alt_port`); media DCs fall back to the main address.
/// `None` for an unknown DC id.
pub fn dc_address(
    dc_id: i32,
    test_mode: bool,
    ipv6: bool,
    alt_port: bool,
    media: bool,
) -> Option<(&'static str, u16)> {
    if test_mode {
        let ip = find(if ipv6 { &TEST_IPV6 } else { &TEST }, dc_id)?;
        return Some((ip, 80));
    }
    let (main, media_table): (&Table, &Table) = if ipv6 {
        (&PROD_IPV6, &PROD_IPV6_MEDIA)
    } else {
        (&PROD, &PROD_MEDIA)
    };
    let ip = if media {
        find(media_table, dc_id).or_else(|| find(main, dc_id))?
    } else {
        find(main, dc_id)?
    };
    Some((ip, if alt_port { 5222 } else { 443 }))
}

/// `host:port` for [`crate::connection::connect`]; IPv6 hosts are bracketed.
pub fn socket_address(host: &str, port: u16) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}
