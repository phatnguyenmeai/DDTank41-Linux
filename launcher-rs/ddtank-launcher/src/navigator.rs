use crate::cache::{AssetCache, is_cacheable_resource_url};
use crate::config::TransportMode;
use crate::socket::{SharedSocketStatus, run_game_socket};
use async_channel::{Receiver, Sender};
use ruffle_core::backend::navigator::{
    ErrorResponse, NavigationMethod, NavigatorBackend, OwnedFuture, Request, SocketMode,
    SuccessResponse, async_return,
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

/// Dead 2012 legacy telemetry / SNS hosts hardcoded in `Tank.Flash/config.xml`.
/// Blocking them immediately avoids multi-minute hanging TCP SYNs and leaked fetch tasks.
const DEAD_LEGACY_HOSTS: &[&str] = &[
    "gamebihandler.7road.com",
    "assist6.gn.zing.vn",
    "me.zing.vn",
    "ddt.the9.com",
    "s19.ddt.kaixin001.com.cn",
    "fb.egame.hk",
    "diendan.zing.vn",
    "id.zing.vn",
    "quickpay.zing.vn",
];

fn is_loopback_host(host: &str) -> bool {
    matches!(host, "127.0.0.1" | "localhost" | "0.0.0.0" | "::1")
}

/// Returns `true` if `host` is a dead legacy telemetry/SNS endpoint from `config.xml`.
pub fn is_dead_legacy_host(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    DEAD_LEGACY_HOSTS.iter().any(|&dead| lower == dead)
}

/// When a remote server's `config.xml` still advertises `http://127.0.0.1...` (common in local
/// Docker setups accessed over LAN/Tailscale), rewrite `/flash/`, `/resource/`, and `/Request/`
/// URLs to the portal host/scheme/port the user actually connected to.
pub fn rewrite_loopback_asset_url(mut url: Url, portal_base_url: &Url) -> Url {
    let Some(req_host) = url.host_str() else {
        return url;
    };
    let Some(portal_host) = portal_base_url.host_str() else {
        return url;
    };

    if is_loopback_host(req_host) && !is_loopback_host(portal_host) {
        let path_lower = url.path().to_ascii_lowercase();
        if path_lower.starts_with("/flash/")
            || path_lower.starts_with("/resource/")
            || path_lower.starts_with("/request/")
            || path_lower == "/crossdomain.xml"
        {
            let _ = url.set_scheme(portal_base_url.scheme());
            let _ = url.set_host(Some(portal_host));
            let _ = url.set_port(portal_base_url.port());
        }
    }
    url
}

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
/// `ExternalNavigatorBackend`, while:
/// - blocking dead legacy telemetry/SNS domains immediately,
/// - rewriting misconfigured `127.0.0.1` asset URLs to the connected portal host, and
/// - routing Flash `Socket` connections through our smart **Auto (TCP → WebSocket `/socket/{port}`)** transport layer.
pub struct DdtankNavigatorBackend<F: FutureSpawner<Error> + 'static> {
    inner: ExternalNavigatorBackend<F, LauncherNavigatorInterface>,
    portal_base_url: Url,
    transport_mode: TransportMode,
    socket_status: SharedSocketStatus,
    tokio_handle: tokio::runtime::Handle,
    asset_cache: Option<AssetCache>,
}

impl<F: FutureSpawner<Error> + 'static> DdtankNavigatorBackend<F> {
    #[expect(clippy::too_many_arguments)]
    pub fn new(
        base_url: Url,
        portal_base_url: Url,
        session_cookie: Option<String>,
        future_spawner: F,
        content: Rc<PlayingContent>,
        transport_mode: TransportMode,
        socket_status: SharedSocketStatus,
        tokio_handle: tokio::runtime::Handle,
        asset_cache: Option<AssetCache>,
    ) -> Self {
        let inner = ExternalNavigatorBackend::new(
            base_url,
            Some(portal_base_url.clone()),
            session_cookie,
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
            asset_cache,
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

    fn fetch(&self, mut request: Request) -> OwnedFuture<Box<dyn SuccessResponse>, ErrorResponse> {
        if let Ok(resolved) = self.inner.resolve_url(request.url()) {
            if let Some(host) = resolved.host_str()
                && is_dead_legacy_host(host)
            {
                tracing::debug!("Short-circuiting dead legacy request: {resolved}");
                return async_return(Err(ErrorResponse {
                    url: resolved.to_string(),
                    error: Error::FetchError(format!("Blocked legacy telemetry host: {host}")),
                }));
            }

            let target_url = rewrite_loopback_asset_url(resolved.clone(), &self.portal_base_url);
            if target_url != resolved {
                tracing::debug!("Rewrote loopback asset URL {resolved} -> {target_url}");
                request.set_url(target_url.to_string());
            }

            if let Some(cache) = &self.asset_cache
                && is_cacheable_resource_url(&target_url, request.method())
            {
                return cache.fetch_cached(target_url, &request);
            }
        }
        self.inner.fetch(request)
    }

    fn resolve_url(&self, url: &str) -> Result<Url, ParseError> {
        let resolved = self.inner.resolve_url(url)?;
        Ok(rewrite_loopback_asset_url(resolved, &self.portal_base_url))
    }

    fn spawn_future(&mut self, future: OwnedFuture<(), Error>) {
        self.inner.spawn_future(future);
    }

    fn pre_process_url(&self, url: Url) -> Url {
        let processed = self.inner.pre_process_url(url);
        rewrite_loopback_asset_url(processed, &self.portal_base_url)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dead_legacy_hosts_are_detected() {
        assert!(is_dead_legacy_host("gamebihandler.7road.com"));
        assert!(is_dead_legacy_host("ASSIST6.GN.ZING.VN"));
        assert!(!is_dead_legacy_host("127.0.0.1"));
        assert!(!is_dead_legacy_host("gunny.vcdn.vn"));
    }

    #[test]
    fn rewrites_loopback_asset_urls_for_remote_portal() {
        let portal = Url::parse("https://gunny.example.com:8443/").unwrap();
        let req = Url::parse("http://127.0.0.1:16200/flash/2.png?v=1").unwrap();
        let out = rewrite_loopback_asset_url(req, &portal);
        assert_eq!(out.as_str(), "https://gunny.example.com:8443/flash/2.png?v=1");

        // Local portal stays unchanged.
        let local_portal = Url::parse("http://127.0.0.1:16200/").unwrap();
        let req2 = Url::parse("http://127.0.0.1:16200/resource/ui.swf").unwrap();
        assert_eq!(
            rewrite_loopback_asset_url(req2.clone(), &local_portal),
            req2
        );
    }
}
