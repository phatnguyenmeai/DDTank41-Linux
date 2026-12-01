use crate::config::TransportMode;
use crate::socket::{SharedSocketStatus, run_game_socket};
use async_channel::{Receiver, Sender};
use ruffle_core::backend::navigator::{
    ErrorResponse, NavigationMethod, NavigatorBackend, OwnedFuture, Request, SocketMode,
    SuccessResponse,
};
use ruffle_core::indexmap::IndexMap;
use ruffle_core::loader::Error;
use ruffle_core::socket::{SocketAction, SocketHandle};
use ruffle_frontend_utils::backends::navigator::{
    ExternalNavigatorBackend, FutureSpawner, NavigatorInterface,
};
use ruffle_frontend_utils::content::PlayingContent;
use std::collections::HashSet;
use std::fs::File;
use std::io;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;
use url::{ParseError, Url};

/// Minimal `NavigatorInterface` for the DDTank launcher: opens external URLs in
/// the system browser and allows game socket connections without modal prompts.
#[derive(Clone)]
pub struct LauncherNavigatorInterface;

impl NavigatorInterface for LauncherNavigatorInterface {
    fn navigate_to_website(&self, url: Url) {
        if let Err(err) = webbrowser::open(url.as_str()) {
            tracing::warn!("Could not open URL {url}: {err}");
        }
    }

    async fn open_file(&self, path: &Path) -> io::Result<File> {
        File::open(path)
    }

    async fn confirm_socket(&self, _host: &str, _port: u16) -> bool {
        true
    }
}

/// Custom `NavigatorBackend` that delegates HTTP/resource fetches to Ruffle's
/// `ExternalNavigatorBackend`, while routing Flash `Socket` connections through
/// our smart **Auto (TCP → WebSocket `/socket/{port}`)** transport layer.
pub struct DdtankNavigatorBackend<F: FutureSpawner<Error> + 'static> {
    inner: ExternalNavigatorBackend<F, LauncherNavigatorInterface>,
    portal_base_url: Url,
    transport_mode: TransportMode,
    socket_status: SharedSocketStatus,
    tokio_handle: tokio::runtime::Handle,
}

impl<F: FutureSpawner<Error> + 'static> DdtankNavigatorBackend<F> {
    pub fn new(
        base_url: Url,
        portal_base_url: Url,
        future_spawner: F,
        content: Rc<PlayingContent>,
        transport_mode: TransportMode,
        socket_status: SharedSocketStatus,
        tokio_handle: tokio::runtime::Handle,
    ) -> Self {
        let inner = ExternalNavigatorBackend::new(
            base_url,
            Some(portal_base_url.clone()),
            None,
            future_spawner,
            None,
            false,
            HashSet::new(),
            SocketMode::Allow,
            content,
            LauncherNavigatorInterface,
        );

        Self {
            inner,
            portal_base_url,
            transport_mode,
            socket_status,
            tokio_handle,
        }
    }
}

impl<F: FutureSpawner<Error> + 'static> NavigatorBackend for DdtankNavigatorBackend<F> {
    fn navigate_to_url(
        &self,
        url: &str,
        target: &str,
        vars_method: Option<(NavigationMethod, IndexMap<String, String>)>,
    ) {
        self.inner.navigate_to_url(url, target, vars_method);
    }

    fn fetch(&self, request: Request) -> OwnedFuture<Box<dyn SuccessResponse>, ErrorResponse> {
        self.inner.fetch(request)
    }

    fn resolve_url(&self, url: &str) -> Result<Url, ParseError> {
        self.inner.resolve_url(url)
    }

    fn spawn_future(&mut self, future: OwnedFuture<(), Error>) {
        self.inner.spawn_future(future);
    }

    fn pre_process_url(&self, url: Url) -> Url {
        self.inner.pre_process_url(url)
    }

    fn connect_socket(
        &mut self,
        host: String,
        port: u16,
        timeout: Duration,
        handle: SocketHandle,
        receiver: Receiver<Vec<u8>>,
        sender: Sender<SocketAction>,
    ) {
        let portal_base_url = self.portal_base_url.clone();
        let mode = self.transport_mode;
        let status = self.socket_status.clone();

        self.tokio_handle.spawn(run_game_socket(
            host,
            port,
            timeout,
            mode,
            portal_base_url,
            handle,
            receiver,
            sender,
            status,
        ));
    }
}
