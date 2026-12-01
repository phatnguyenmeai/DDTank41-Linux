use crate::config::TransportMode;
use async_channel::{Receiver, Sender, TryRecvError};
use futures::{SinkExt, StreamExt};
use ruffle_core::socket::{ConnectionState, SocketAction, SocketHandle};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use url::Url;

/// Short timeout used when probing direct TCP in `TransportMode::Auto` before falling back to WebSocket.
const AUTO_TCP_PROBE_TIMEOUT: Duration = Duration::from_millis(1500);

/// Periodic WebSocket Ping interval to keep NAT / reverse-proxy (nginx, Cloudflare) connections alive.
const WS_KEEPALIVE_INTERVAL: Duration = Duration::from_secs(30);

static NEXT_CONN_ID: AtomicU64 = AtomicU64::new(1);

/// Live socket status shown in the launcher toolbar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SocketStatus {
    Idle,
    Connecting { target: String },
    ConnectedTcp { endpoint: String },
    ConnectedWebSocket { endpoint: String },
    Error { message: String },
}

impl SocketStatus {
    pub fn display_text(&self) -> String {
        match self {
            SocketStatus::Idle => "Chưa kết nối game server".to_string(),
            SocketStatus::Connecting { target } => format!("Đang kết nối {target}..."),
            SocketStatus::ConnectedTcp { endpoint } => format!("TCP: {endpoint}"),
            SocketStatus::ConnectedWebSocket { endpoint } => format!("WS: {endpoint}"),
            SocketStatus::Error { message } => format!("Lỗi socket: {message}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct SocketStatusState {
    pub active_conn_id: u64,
    pub status: SocketStatus,
}

pub type SharedSocketStatus = Arc<Mutex<SocketStatusState>>;

pub fn new_shared_socket_status() -> SharedSocketStatus {
    Arc::new(Mutex::new(SocketStatusState {
        active_conn_id: 0,
        status: SocketStatus::Idle,
    }))
}

pub fn reset_socket_status(status: &SharedSocketStatus) {
    if let Ok(mut guard) = status.lock() {
        guard.active_conn_id = NEXT_CONN_ID.fetch_add(1, Ordering::Relaxed);
        guard.status = SocketStatus::Idle;
    }
}

pub fn snapshot_socket_status(status: &SharedSocketStatus) -> SocketStatus {
    status
        .lock()
        .map(|g| g.status.clone())
        .unwrap_or(SocketStatus::Idle)
}

fn claim_status(status: &SharedSocketStatus, conn_id: u64, next: SocketStatus) {
    if let Ok(mut guard) = status.lock() {
        guard.active_conn_id = conn_id;
        guard.status = next;
    }
}

fn update_status_if_current(status: &SharedSocketStatus, conn_id: u64, next: SocketStatus) {
    if let Ok(mut guard) = status.lock()
        && guard.active_conn_id == conn_id
    {
        guard.status = next;
    }
}

/// Resolves the direct TCP host to try for a Flash socket connection.
///
/// In Docker deployments `Server_List.IP` is commonly `127.0.0.1` even when players
/// connect to a remote server IP or domain. If the SWF asks for a loopback/wildcard
/// address while the portal URL points to a remote host, use the portal host instead.
pub fn resolve_tcp_host(swf_host: &str, portal_base_url: &Url) -> String {
    let is_loopback_or_any = matches!(
        swf_host.trim(),
        "127.0.0.1" | "localhost" | "0.0.0.0" | "::1" | ""
    );
    if is_loopback_or_any {
        if let Some(portal_host) = portal_base_url.host_str() {
            return portal_host.to_string();
        }
    }
    swf_host.to_string()
}

/// Builds Tank.Web's WebSocket proxy URL (`ws(s)://<portal>/socket/{port}`).
pub fn build_ws_proxy_url(portal_base_url: &Url, port: u16) -> Result<Url, String> {
    let mut url = portal_base_url
        .join(&format!("socket/{port}"))
        .map_err(|e| e.to_string())?;
    let ws_scheme = match url.scheme() {
        "https" => "wss",
        _ => "ws",
    };
    url.set_scheme(ws_scheme)
        .map_err(|_| format!("Cannot convert scheme of {url} to {ws_scheme}"))?;
    Ok(url)
}

async fn send_action(sender: &Sender<SocketAction>, action: SocketAction) -> bool {
    sender
        .send(action)
        .await
        .inspect_err(|err| tracing::warn!("Failed to send SocketAction to Ruffle: {err}"))
        .is_ok()
}

enum EstablishedTransport {
    Tcp {
        stream: TcpStream,
        endpoint: String,
    },
    WebSocket {
        stream: tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<TcpStream>,
        >,
        endpoint: String,
    },
}

enum ConnectFailure {
    TimedOut(String),
    Failed(String),
}

async fn try_connect_tcp(
    host: &str,
    port: u16,
    timeout: Duration,
) -> Result<EstablishedTransport, ConnectFailure> {
    let endpoint = format!("{host}:{port}");
    match tokio::time::timeout(timeout, TcpStream::connect((host, port))).await {
        Ok(Ok(stream)) => {
            if let Err(err) = stream.set_nodelay(true) {
                tracing::warn!("Could not enable TCP_NODELAY on {endpoint}: {err}");
            }
            Ok(EstablishedTransport::Tcp { stream, endpoint })
        }
        Ok(Err(err)) => Err(ConnectFailure::Failed(format!(
            "TCP {endpoint} failed: {err}"
        ))),
        Err(_) => Err(ConnectFailure::TimedOut(format!(
            "TCP {endpoint} timed out"
        ))),
    }
}

async fn try_connect_ws(
    portal_base_url: &Url,
    port: u16,
    timeout: Duration,
) -> Result<EstablishedTransport, ConnectFailure> {
    let ws_url = build_ws_proxy_url(portal_base_url, port).map_err(ConnectFailure::Failed)?;
    let endpoint = ws_url.to_string();
    match tokio::time::timeout(timeout, tokio_tungstenite::connect_async(ws_url.as_str())).await {
        Ok(Ok((stream, _resp))) => Ok(EstablishedTransport::WebSocket { stream, endpoint }),
        Ok(Err(err)) => Err(ConnectFailure::Failed(format!(
            "WebSocket {endpoint} failed: {err}"
        ))),
        Err(_) => Err(ConnectFailure::TimedOut(format!(
            "WebSocket {endpoint} timed out"
        ))),
    }
}

/// Connects a Flash `Socket` using the configured [`TransportMode`] and bridges
/// raw bytes between Ruffle's `receiver`/`sender` channels and the underlying TCP or WebSocket.
pub async fn run_game_socket(
    swf_host: String,
    port: u16,
    timeout: Duration,
    mode: TransportMode,
    portal_base_url: Url,
    handle: SocketHandle,
    receiver: Receiver<Vec<u8>>,
    sender: Sender<SocketAction>,
    status: SharedSocketStatus,
) {
    let conn_id = NEXT_CONN_ID.fetch_add(1, Ordering::Relaxed);
    let tcp_host = resolve_tcp_host(&swf_host, &portal_base_url);
    let effective_timeout = if timeout.is_zero() {
        Duration::from_secs(10)
    } else {
        timeout
    };

    claim_status(
        &status,
        conn_id,
        SocketStatus::Connecting {
            target: format!("{tcp_host}:{port} ({})", mode.short_label()),
        },
    );

    let established = match mode {
        TransportMode::Tcp => try_connect_tcp(&tcp_host, port, effective_timeout).await,
        TransportMode::WebSocket => try_connect_ws(&portal_base_url, port, effective_timeout).await,
        TransportMode::Auto => {
            let probe_timeout = effective_timeout.min(AUTO_TCP_PROBE_TIMEOUT);
            match try_connect_tcp(&tcp_host, port, probe_timeout).await {
                Ok(tcp) => Ok(tcp),
                Err(tcp_err) => {
                    let reason = match tcp_err {
                        ConnectFailure::TimedOut(m) | ConnectFailure::Failed(m) => m,
                    };
                    tracing::info!(
                        "Direct TCP unavailable ({reason}); falling back to WebSocket /socket/{port}"
                    );
                    try_connect_ws(&portal_base_url, port, effective_timeout).await
                }
            }
        }
    };

    let transport = match established {
        Ok(t) => t,
        Err(ConnectFailure::TimedOut(msg)) => {
            tracing::warn!("Socket connect timed out: {msg}");
            update_status_if_current(&status, conn_id, SocketStatus::Error { message: msg });
            let _ = send_action(&sender, SocketAction::Connect(handle, ConnectionState::TimedOut)).await;
            return;
        }
        Err(ConnectFailure::Failed(msg)) => {
            tracing::warn!("Socket connect failed: {msg}");
            update_status_if_current(&status, conn_id, SocketStatus::Error { message: msg });
            let _ = send_action(&sender, SocketAction::Connect(handle, ConnectionState::Failed)).await;
            return;
        }
    };

    match transport {
        EstablishedTransport::Tcp { stream, endpoint } => {
            tracing::info!("Game socket connected via direct TCP: {endpoint}");
            update_status_if_current(
                &status,
                conn_id,
                SocketStatus::ConnectedTcp {
                    endpoint: endpoint.clone(),
                },
            );
            if !send_action(&sender, SocketAction::Connect(handle, ConnectionState::Connected))
                .await
            {
                return;
            }
            pump_tcp(stream, handle, receiver, sender).await;
            tracing::info!("Direct TCP game socket closed: {endpoint}");
        }
        EstablishedTransport::WebSocket { stream, endpoint } => {
            tracing::info!("Game socket connected via WebSocket proxy: {endpoint}");
            update_status_if_current(
                &status,
                conn_id,
                SocketStatus::ConnectedWebSocket {
                    endpoint: endpoint.clone(),
                },
            );
            if !send_action(&sender, SocketAction::Connect(handle, ConnectionState::Connected))
                .await
            {
                return;
            }
            pump_websocket(stream, handle, receiver, sender).await;
            tracing::info!("WebSocket game socket closed: {endpoint}");
        }
    }

    update_status_if_current(&status, conn_id, SocketStatus::Idle);
}

async fn pump_tcp(
    mut stream: TcpStream,
    handle: SocketHandle,
    receiver: Receiver<Vec<u8>>,
    sender: Sender<SocketAction>,
) {
    let mut read_buf = vec![0u8; 16 * 1024];
    loop {
        tokio::select! {
            read_res = stream.read(&mut read_buf) => {
                match read_res {
                    Ok(0) => {
                        let _ = send_action(&sender, SocketAction::Close(handle)).await;
                        break;
                    }
                    Ok(n) => {
                        if !send_action(&sender, SocketAction::Data(handle, read_buf[..n].to_vec())).await {
                            break;
                        }
                    }
                    Err(err) => {
                        tracing::debug!("TCP read error: {err}");
                        let _ = send_action(&sender, SocketAction::Close(handle)).await;
                        break;
                    }
                }
            }
            outgoing = receiver.recv() => {
                match outgoing {
                    Ok(data) => {
                        if let Err(err) = stream.write_all(&data).await {
                            tracing::debug!("TCP write error: {err}");
                            let _ = send_action(&sender, SocketAction::Close(handle)).await;
                            break;
                        }
                        // Drain any queued writes immediately before flushing.
                        while let Ok(more) = receiver.try_recv() {
                            if let Err(err) = stream.write_all(&more).await {
                                tracing::debug!("TCP write error: {err}");
                                let _ = send_action(&sender, SocketAction::Close(handle)).await;
                                return;
                            }
                        }
                        if matches!(receiver.try_recv(), Err(TryRecvError::Closed)) {
                            let _ = stream.shutdown().await;
                            break;
                        }
                    }
                    Err(_) => {
                        // Ruffle closed the socket on AVM side.
                        let _ = stream.shutdown().await;
                        break;
                    }
                }
            }
        }
    }
}

async fn pump_websocket(
    mut ws: tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>,
    handle: SocketHandle,
    receiver: Receiver<Vec<u8>>,
    sender: Sender<SocketAction>,
) {
    let mut keepalive = tokio::time::interval(WS_KEEPALIVE_INTERVAL);
    keepalive.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // Skip the immediate first tick at t=0.
    keepalive.tick().await;

    loop {
        tokio::select! {
            _ = keepalive.tick() => {
                if let Err(err) = ws.send(Message::Ping(Vec::new().into())).await {
                    tracing::debug!("WebSocket keepalive ping failed: {err}");
                    let _ = send_action(&sender, SocketAction::Close(handle)).await;
                    break;
                }
            }
            incoming = ws.next() => {
                match incoming {
                    Some(Ok(Message::Binary(bytes))) => {
                        if !bytes.is_empty()
                            && !send_action(&sender, SocketAction::Data(handle, bytes.to_vec())).await
                        {
                            break;
                        }
                    }
                    Some(Ok(Message::Ping(payload))) => {
                        let _ = ws.send(Message::Pong(payload)).await;
                    }
                    Some(Ok(Message::Pong(_))) | Some(Ok(Message::Frame(_))) => {}
                    Some(Ok(Message::Text(text))) => {
                        if !text.is_empty()
                            && !send_action(&sender, SocketAction::Data(handle, text.as_bytes().to_vec())).await
                        {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => {
                        let _ = send_action(&sender, SocketAction::Close(handle)).await;
                        break;
                    }
                    Some(Err(err)) => {
                        tracing::debug!("WebSocket read error: {err}");
                        let _ = send_action(&sender, SocketAction::Close(handle)).await;
                        break;
                    }
                }
            }
            outgoing = receiver.recv() => {
                match outgoing {
                    Ok(data) => {
                        if let Err(err) = ws.send(Message::Binary(data.into())).await {
                            tracing::debug!("WebSocket write error: {err}");
                            let _ = send_action(&sender, SocketAction::Close(handle)).await;
                            break;
                        }
                    }
                    Err(_) => {
                        let _ = ws.close(None).await;
                        break;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    fn dummy_handle() -> SocketHandle {
        let mut map: slotmap::SlotMap<SocketHandle, ()> = slotmap::SlotMap::with_key();
        map.insert(())
    }

    #[test]
    fn resolve_tcp_host_overrides_loopback_for_remote_portal() {
        let portal = Url::parse("https://gunny.example.com/").unwrap();
        assert_eq!(resolve_tcp_host("127.0.0.1", &portal), "gunny.example.com");
        assert_eq!(resolve_tcp_host("localhost", &portal), "gunny.example.com");
        assert_eq!(resolve_tcp_host("10.0.0.5", &portal), "10.0.0.5");
    }

    #[test]
    fn build_ws_proxy_url_converts_scheme() {
        let http = Url::parse("http://127.0.0.1:16200/").unwrap();
        assert_eq!(
            build_ws_proxy_url(&http, 16202).unwrap().as_str(),
            "ws://127.0.0.1:16200/socket/16202"
        );
        let https = Url::parse("https://gunny.example.com/").unwrap();
        assert_eq!(
            build_ws_proxy_url(&https, 16202).unwrap().as_str(),
            "wss://gunny.example.com/socket/16202"
        );
    }

    #[tokio::test]
    async fn auto_mode_uses_direct_tcp_when_available() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();

        let server_task = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 64];
            let n = sock.read(&mut buf).await.unwrap();
            sock.write_all(&buf[..n]).await.unwrap();
        });

        let (tx_out, rx_out) = async_channel::unbounded();
        let (tx_act, rx_act) = async_channel::unbounded();
        let status = new_shared_socket_status();
        let handle = dummy_handle();
        let portal = Url::parse("http://127.0.0.1:16200/").unwrap();

        let status_clone = status.clone();
        let client_task = tokio::spawn(run_game_socket(
            "127.0.0.1".to_string(),
            port,
            Duration::from_secs(3),
            TransportMode::Auto,
            portal,
            handle,
            rx_out,
            tx_act,
            status_clone,
        ));

        match rx_act.recv().await.unwrap() {
            SocketAction::Connect(_, ConnectionState::Connected) => {}
            other => panic!("expected Connected, got {other:?}"),
        }
        assert!(matches!(
            snapshot_socket_status(&status),
            SocketStatus::ConnectedTcp { .. }
        ));

        tx_out.send(b"ddtank-tcp-ping".to_vec()).await.unwrap();
        match rx_act.recv().await.unwrap() {
            SocketAction::Data(_, data) => assert_eq!(data, b"ddtank-tcp-ping"),
            other => panic!("expected Data, got {other:?}"),
        }

        drop(tx_out);
        client_task.await.unwrap();
        server_task.await.unwrap();
    }

    #[tokio::test]
    async fn auto_mode_falls_back_to_websocket_when_tcp_port_closed() {
        // Bind a port and immediately drop it so TCP connect fails with ConnectionRefused.
        let closed_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let closed_game_port = closed_listener.local_addr().unwrap().port();
        drop(closed_listener);

        // Spin up a mock Tank.Web WebSocket proxy on an ephemeral port.
        let ws_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let ws_port = ws_listener.local_addr().unwrap().port();
        let expected_path = format!("/socket/{closed_game_port}");
        let expected_path_clone = expected_path.clone();

        let ws_server = tokio::spawn(async move {
            let (stream, _) = ws_listener.accept().await.unwrap();
            let mut got_path = String::new();
            let mut ws = tokio_tungstenite::accept_hdr_async(
                stream,
                |req: &tokio_tungstenite::tungstenite::handshake::server::Request,
                 resp: tokio_tungstenite::tungstenite::handshake::server::Response| {
                    got_path = req.uri().path().to_string();
                    Ok(resp)
                },
            )
            .await
            .unwrap();
            assert_eq!(got_path, expected_path_clone);

            if let Some(Ok(Message::Binary(payload))) = ws.next().await {
                ws.send(Message::Binary(payload)).await.unwrap();
            }
        });

        let (tx_out, rx_out) = async_channel::unbounded();
        let (tx_act, rx_act) = async_channel::unbounded();
        let status = new_shared_socket_status();
        let handle = dummy_handle();
        let portal = Url::parse(&format!("http://127.0.0.1:{ws_port}/")).unwrap();

        let status_clone = status.clone();
        let client_task = tokio::spawn(run_game_socket(
            "127.0.0.1".to_string(),
            closed_game_port,
            Duration::from_secs(3),
            TransportMode::Auto,
            portal,
            handle,
            rx_out,
            tx_act,
            status_clone,
        ));

        match rx_act.recv().await.unwrap() {
            SocketAction::Connect(_, ConnectionState::Connected) => {}
            other => panic!("expected Connected via WS fallback, got {other:?}"),
        }
        assert!(matches!(
            snapshot_socket_status(&status),
            SocketStatus::ConnectedWebSocket { .. }
        ));

        tx_out.send(b"ddtank-ws-fallback".to_vec()).await.unwrap();
        match rx_act.recv().await.unwrap() {
            SocketAction::Data(_, data) => assert_eq!(data, b"ddtank-ws-fallback"),
            other => panic!("expected Data via WS fallback, got {other:?}"),
        }

        drop(tx_out);
        client_task.await.unwrap();
        ws_server.await.unwrap();
    }
}
