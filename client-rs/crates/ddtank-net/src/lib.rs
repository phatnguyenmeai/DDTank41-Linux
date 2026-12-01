pub mod portal;
pub mod transport;

use thiserror::Error;

pub use portal::{GameSession, HttpLoginInfo, MailEntry, PortalClient, ServerEntry};
pub use transport::{GameConnection, TransportMode};
pub use url::Url as PortalUrl;

#[derive(Debug, Error)]
pub enum NetError {
    #[error("invalid URL: {0}")]
    InvalidUrl(String),
    #[error("HTTP error: {0}")]
    Http(String),
    #[error("portal rejected request: {0}")]
    PortalRejected(String),
    #[error("XML parse error: {0}")]
    Xml(String),
    #[error("connection failed: {0}")]
    Connect(String),
    #[error("I/O error: {0}")]
    Io(String),
    #[error("protocol error: {0}")]
    Protocol(#[from] ddtank_proto::ProtoError),
}
