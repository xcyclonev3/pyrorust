//! A TCP connection to a data center over a transport, optionally through a SOCKS4/SOCKS5/HTTP
//! proxy.
//!
//! [`connect`] returns separate reader and writer halves so a session can
//! receive while it sends. [`ConnectionReader::recv`] is cancel-safe: bytes
//! read before a cancellation stay buffered for the next call.

use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadHalf, WriteHalf};
use tokio::net::TcpStream;

use crate::transport::{Decoder, Encoder, TransportError, TransportKind};

/// Proxy protocols (`scheme` SOCKS4, SOCKS5, HTTP).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProxyKind {
    /// SOCKS4 (`username` is sent as the user id).
    Socks4,
    /// SOCKS5, with optional username/password authentication.
    Socks5,
    /// HTTP `CONNECT`, with optional basic authentication.
    Http,
}

/// A proxy server.
#[derive(Clone, PartialEq, Eq)]
pub struct Proxy {
    /// Protocol.
    pub kind: ProxyKind,
    /// Proxy host name or IP.
    pub host: String,
    /// Proxy port.
    pub port: u16,
    /// Optional user name.
    pub username: Option<String>,
    /// Optional password.
    pub password: Option<String>,
}

impl std::fmt::Debug for Proxy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Proxy")
            .field("kind", &self.kind)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

/// How to connect.
#[derive(Debug, Clone)]
pub struct ConnectionConfig {
    /// Framing (default abridged).
    pub transport: TransportKind,
    /// Optional proxy.
    pub proxy: Option<Proxy>,
    /// Timeout of one connection attempt (10 s).
    pub connect_timeout: Duration,
    /// A read gives up after this long without data (10 s).
    pub read_timeout: Duration,
    /// Connection attempts before giving up (3, one second apart).
    pub attempts: u32,
}

impl Default for ConnectionConfig {
    fn default() -> Self {
        ConnectionConfig {
            transport: TransportKind::default(),
            proxy: None,
            connect_timeout: Duration::from_secs(10),
            read_timeout: Duration::from_secs(10),
            attempts: 3,
        }
    }
}

/// Connection failures. Any error means the connection is unusable.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ConnectionError {
    /// A socket error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// Connecting, or waiting for data, took too long.
    #[error("timed out")]
    Timeout,
    /// The peer closed the connection.
    #[error("connection closed")]
    Closed,
    /// Invalid framing from the peer.
    #[error("transport error: {0}")]
    Transport(#[from] TransportError),
    /// The proxy refused or failed the handshake.
    #[error("proxy error: {0}")]
    Proxy(String),
}

trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

/// The receiving half of a connection.
pub struct ConnectionReader {
    reader: ReadHalf<Box<dyn Stream>>,
    decoder: Box<dyn Decoder>,
    buf: Vec<u8>,
    read_timeout: Duration,
}

/// The sending half of a connection.
pub struct ConnectionWriter {
    writer: WriteHalf<Box<dyn Stream>>,
    encoder: Box<dyn Encoder>,
}

impl std::fmt::Debug for ConnectionReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectionReader")
            .field("buffered", &self.buf.len())
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for ConnectionWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConnectionWriter").finish_non_exhaustive()
    }
}

/// Bytes read from the socket at a time, at most.
const READ_CHUNK: usize = 16 * 1024;

impl ConnectionReader {
    /// The next packet. Fails with [`ConnectionError::Timeout`] after
    /// `read_timeout` without data and [`ConnectionError::Closed`] at end of stream.
    pub async fn recv(&mut self) -> Result<Vec<u8>, ConnectionError> {
        loop {
            if let Some(packet) = self.decoder.decode(&mut self.buf)? {
                // After a big packet (a downloaded part), an idle connection keeps a small buffer.
                if self.buf.is_empty() && self.buf.capacity() > READ_CHUNK {
                    self.buf = Vec::new();
                }
                return Ok(packet);
            }
            // Straight into the buffer's spare room: no chunk to allocate and zero per packet.
            self.buf.reserve(READ_CHUNK);
            let n = tokio::time::timeout(self.read_timeout, self.reader.read_buf(&mut self.buf))
                .await
                .map_err(|_| ConnectionError::Timeout)??;
            if n == 0 {
                return Err(ConnectionError::Closed);
            }
        }
    }
}

impl ConnectionWriter {
    /// Sends one packet. Not cancel-safe: a cancelled send leaves a partial
    /// packet on the wire, so the connection must be dropped.
    pub async fn send(&mut self, payload: &[u8]) -> Result<(), ConnectionError> {
        let mut out = Vec::with_capacity(payload.len() + 8);
        self.encoder.encode(payload, &mut out)?;
        self.writer.write_all(&out).await?;
        self.writer.flush().await?;
        Ok(())
    }

    /// Shuts the connection down.
    pub async fn close(&mut self) -> Result<(), ConnectionError> {
        self.writer.shutdown().await?;
        Ok(())
    }
}

/// Connects to `address` (`host:port`, IPv6 in brackets) and sends the
/// transport's initial bytes. Tries `config.attempts` times, one second apart.
pub async fn connect(
    address: &str,
    config: &ConnectionConfig,
) -> Result<(ConnectionReader, ConnectionWriter), ConnectionError> {
    let attempts = config.attempts.max(1);
    let mut last_error = ConnectionError::Timeout;
    for attempt in 0..attempts {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        match tokio::time::timeout(config.connect_timeout, open(address, config)).await {
            Ok(Ok(halves)) => {
                tracing::info!(address, "connected");
                return Ok(halves);
            }
            Ok(Err(e)) => {
                tracing::warn!(address, error = %e, "unable to connect");
                last_error = e;
            }
            Err(_) => {
                tracing::warn!(address, "connection timed out");
                last_error = ConnectionError::Timeout;
            }
        }
    }
    Err(last_error)
}

async fn open(
    address: &str,
    config: &ConnectionConfig,
) -> Result<(ConnectionReader, ConnectionWriter), ConnectionError> {
    let mut stream: Box<dyn Stream> = match &config.proxy {
        None => Box::new(TcpStream::connect(address).await?),
        Some(proxy) => through_proxy(proxy, address).await?,
    };
    let codec = config.transport.codec()?;
    if !codec.init.is_empty() {
        stream.write_all(&codec.init).await?;
        stream.flush().await?;
    }
    let (reader, writer) = tokio::io::split(stream);
    Ok((
        ConnectionReader {
            reader,
            decoder: codec.decoder,
            buf: Vec::new(),
            read_timeout: config.read_timeout,
        },
        ConnectionWriter {
            writer,
            encoder: codec.encoder,
        },
    ))
}

fn split_host_port(address: &str) -> Result<(String, u16), ConnectionError> {
    let (host, port) = address
        .rsplit_once(':')
        .ok_or_else(|| ConnectionError::Proxy(format!("bad address {address}")))?;
    let port = port
        .parse()
        .map_err(|_| ConnectionError::Proxy(format!("bad port in {address}")))?;
    Ok((
        host.trim_start_matches('[')
            .trim_end_matches(']')
            .to_string(),
        port,
    ))
}

async fn through_proxy(proxy: &Proxy, target: &str) -> Result<Box<dyn Stream>, ConnectionError> {
    let socket = TcpStream::connect((proxy.host.as_str(), proxy.port)).await?;
    let (host, port) = split_host_port(target)?;
    let proxy_error = |e: tokio_socks::Error| ConnectionError::Proxy(e.to_string());
    Ok(match proxy.kind {
        ProxyKind::Socks5 => {
            let target = (host.as_str(), port);
            match (&proxy.username, &proxy.password) {
                (Some(user), Some(pass)) => Box::new(
                    tokio_socks::tcp::Socks5Stream::connect_with_password_and_socket(
                        socket, target, user, pass,
                    )
                    .await
                    .map_err(proxy_error)?,
                ),
                _ => Box::new(
                    tokio_socks::tcp::Socks5Stream::connect_with_socket(socket, target)
                        .await
                        .map_err(proxy_error)?,
                ),
            }
        }
        ProxyKind::Socks4 => {
            let target = (host.as_str(), port);
            match &proxy.username {
                Some(user) => Box::new(
                    tokio_socks::tcp::Socks4Stream::connect_with_userid_and_socket(
                        socket, target, user,
                    )
                    .await
                    .map_err(proxy_error)?,
                ),
                None => Box::new(
                    tokio_socks::tcp::Socks4Stream::connect_with_socket(socket, target)
                        .await
                        .map_err(proxy_error)?,
                ),
            }
        }
        ProxyKind::Http => Box::new(http_connect(socket, &host, port, proxy).await?),
    })
}

/// HTTP `CONNECT` handshake.
async fn http_connect(
    mut socket: TcpStream,
    host: &str,
    port: u16,
    proxy: &Proxy,
) -> Result<TcpStream, ConnectionError> {
    let target = if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };
    let mut request = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n");
    if let Some(user) = &proxy.username {
        let credentials = format!("{user}:{}", proxy.password.as_deref().unwrap_or(""));
        request.push_str(&format!(
            "Proxy-Authorization: Basic {}\r\n",
            base64(credentials.as_bytes())
        ));
    }
    request.push_str("\r\n");
    socket.write_all(request.as_bytes()).await?;

    // Read the response headers byte by byte so no tunnelled data is consumed.
    let mut response = Vec::new();
    while !response.ends_with(b"\r\n\r\n") {
        if response.len() > 8192 {
            return Err(ConnectionError::Proxy(
                "HTTP proxy response too long".into(),
            ));
        }
        let mut byte = [0u8; 1];
        if socket.read(&mut byte).await? == 0 {
            return Err(ConnectionError::Proxy(
                "HTTP proxy closed the connection".into(),
            ));
        }
        response.push(byte[0]);
    }
    let status = String::from_utf8_lossy(&response);
    let status_line = status.lines().next().unwrap_or_default();
    let code = status_line.split_whitespace().nth(1);
    if !status_line.starts_with("HTTP/1.") || code != Some("200") {
        return Err(ConnectionError::Proxy(format!(
            "HTTP proxy refused: {status_line}"
        )));
    }
    Ok(socket)
}

fn base64(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(TABLE[(n >> (18 - 6 * i) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_rfc_4648() {
        for (input, expected) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("user:pass", "dXNlcjpwYXNz"),
        ] {
            assert_eq!(super::base64(input.as_bytes()), expected);
        }
    }
}
