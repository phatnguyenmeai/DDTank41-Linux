use std::time::Duration;

use bytes::BytesMut;
use ddtank_proto::{
    build_login_packet, CipherState, PackageIn, PackageOut, HEADER_MAGIC, HEADER_SIZE,
    MAX_PACKET_SIZE,
};
use futures_util::{SinkExt, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};
use tracing::{debug, info, warn};

use crate::portal::PortalClient;
use crate::NetError;

/// Transport selection for connecting to the Road game server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportMode {
    /// Try direct TCP first (short timeout), then fall back to WebSocket `/socket/{port}`.
    Auto,
    /// Direct TCP to `<host>:<port>` (requires port 16202 reachable).
    Tcp,
    /// WebSocket tunnel via `Tank.Web` (`/socket/{port}`).
    WebSocket,
}

enum RawTransport {
    Tcp(TcpStream),
    Ws(Box<WebSocketStream<MaybeTlsStream<TcpStream>>>),
}

/// Framed, encrypted connection to a DDTank Road server over TCP or WebSocket.
pub struct GameConnection {
    transport: RawTransport,
    cipher: CipherState,
    read_buf: BytesMut,
    active_mode: TransportMode,
}

impl GameConnection {
    /// Connects to the Road server on `port` using `mode`.
    pub async fn connect(
        portal: &PortalClient,
        port: u16,
        mode: TransportMode,
    ) -> Result<Self, NetError> {
        let host = portal.host()?;
        let (transport, active_mode) = match mode {
            TransportMode::Tcp => (Self::connect_tcp(&host, port).await?, TransportMode::Tcp),
            TransportMode::WebSocket => {
                let ws_url = portal.ws_socket_url(port)?;
                (Self::connect_ws(&ws_url).await?, TransportMode::WebSocket)
            }
            TransportMode::Auto => match timeout(Duration::from_secs(2), Self::connect_tcp(&host, port)).await {
                Ok(Ok(t)) => {
                    info!("Connected directly via TCP to {host}:{port}");
                    (t, TransportMode::Tcp)
                }
                Ok(Err(e)) => {
                    let ws_url = portal.ws_socket_url(port)?;
                    debug!("Direct TCP to {host}:{port} failed ({e}), falling back to {ws_url}");
                    (Self::connect_ws(&ws_url).await?, TransportMode::WebSocket)
                }
                Err(_) => {
                    let ws_url = portal.ws_socket_url(port)?;
                    debug!("Direct TCP to {host}:{port} timed out, falling back to {ws_url}");
                    (Self::connect_ws(&ws_url).await?, TransportMode::WebSocket)
                }
            },
        };

        Ok(Self {
            transport,
            cipher: CipherState::new(true),
            read_buf: BytesMut::with_capacity(16 * 1024),
            active_mode,
        })
    }

    pub fn active_mode(&self) -> TransportMode {
        self.active_mode
    }

    async fn connect_tcp(host: &str, port: u16) -> Result<RawTransport, NetError> {
        let stream = TcpStream::connect((host, port))
            .await
            .map_err(|e| NetError::Connect(format!("TCP {host}:{port}: {e}")))?;
        stream
            .set_nodelay(true)
            .map_err(|e| NetError::Io(e.to_string()))?;
        Ok(RawTransport::Tcp(stream))
    }

    async fn connect_ws(ws_url: &str) -> Result<RawTransport, NetError> {
        let (ws, _resp) = connect_async(ws_url)
            .await
            .map_err(|e| NetError::Connect(format!("WebSocket {ws_url}: {e}")))?;
        if let MaybeTlsStream::Plain(tcp) = ws.get_ref() {
            let _ = tcp.set_nodelay(true);
        }
        info!("Connected via WebSocket to {ws_url}");
        Ok(RawTransport::Ws(Box::new(ws)))
    }

    /// Sends the RSA-encrypted `LOGIN` packet and rotates the rolling XOR session key.
    pub async fn send_login(&mut self, account: &str, one_time_key: &str) -> Result<(), NetError> {
        self.cipher.reset_key();
        let (pkt, session_key) = build_login_packet(account, one_time_key)?;
        self.send_packet(&pkt).await?;
        self.cipher.set_key(session_key);
        Ok(())
    }

    /// Packs, encrypts, and sends a packet over the active transport.
    pub async fn send_packet(&mut self, pkt: &PackageOut) -> Result<(), NetError> {
        let mut wire = pkt.pack()?;
        self.cipher.encrypt_in_place(&mut wire);
        match &mut self.transport {
            RawTransport::Tcp(stream) => {
                stream
                    .write_all(&wire)
                    .await
                    .map_err(|e| NetError::Io(e.to_string()))?;
                stream.flush().await.map_err(|e| NetError::Io(e.to_string()))?;
            }
            RawTransport::Ws(ws) => {
                ws.send(Message::Binary(wire.into()))
                    .await
                    .map_err(|e| NetError::Io(e.to_string()))?;
            }
        }
        Ok(())
    }

    /// Reads and decrypts the next complete packet from the server.
    pub async fn recv_packet(&mut self) -> Result<Option<PackageIn>, NetError> {
        loop {
            if let Some(pkt) = self.try_decode_buffered()? {
                return Ok(Some(pkt));
            }
            if !self.read_more().await? {
                return Ok(None);
            }
        }
    }

    fn try_decode_buffered(&mut self) -> Result<Option<PackageIn>, NetError> {
        if self.read_buf.len() < HEADER_SIZE {
            return Ok(None);
        }

        // Scan forward for HEADER_MAGIC (matching ByteSocket.readPackage).
        let mut offset = 0usize;
        let mut pkt_len = 0usize;
        while offset + 4 <= self.read_buf.len() {
            if let Some((magic, len)) = self.cipher.peek_header(&self.read_buf[offset..]) {
                if magic == HEADER_MAGIC {
                    pkt_len = len as usize;
                    break;
                }
            }
            offset += 1;
        }

        if offset > 0 {
            warn!("Skipped {offset} bytes before packet header magic");
            let _ = self.read_buf.split_to(offset);
        }

        if pkt_len == 0 {
            return Ok(None);
        }
        if pkt_len < HEADER_SIZE || pkt_len > MAX_PACKET_SIZE {
            return Err(NetError::Protocol(ddtank_proto::ProtoError::PacketTooLarge(
                pkt_len,
            )));
        }
        if self.read_buf.len() < pkt_len {
            return Ok(None);
        }

        let raw = self.read_buf.split_to(pkt_len);
        let plain = self.cipher.decrypt_packet(&raw);
        let pkt = PackageIn::from_decrypted(plain)?;
        Ok(Some(pkt))
    }

    async fn read_more(&mut self) -> Result<bool, NetError> {
        match &mut self.transport {
            RawTransport::Tcp(stream) => {
                let mut tmp = [0u8; 8192];
                let n = stream
                    .read(&mut tmp)
                    .await
                    .map_err(|e| NetError::Io(e.to_string()))?;
                if n == 0 {
                    return Ok(false);
                }
                self.read_buf.extend_from_slice(&tmp[..n]);
                Ok(true)
            }
            RawTransport::Ws(ws) => loop {
                match ws.next().await {
                    Some(Ok(Message::Binary(data))) => {
                        self.read_buf.extend_from_slice(&data);
                        return Ok(true);
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        let _ = ws.send(Message::Pong(payload)).await;
                    }
                    Some(Ok(Message::Pong(_))) => {}
                    Some(Ok(Message::Close(_))) | None => return Ok(false),
                    Some(Ok(Message::Text(_))) | Some(Ok(Message::Frame(_))) => {}
                    Some(Err(e)) => return Err(NetError::Io(e.to_string())),
                }
            },
        }
    }
}
