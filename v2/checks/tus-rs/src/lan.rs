//! Explicitly enabled LAN listener and desktop-controlled pairing.

use std::{
    collections::{HashSet, VecDeque},
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::{ConnectInfo, DefaultBodyLimit, Path as RoutePath, Request, State},
    http::{HeaderValue, StatusCode, header::{AUTHORIZATION, CACHE_CONTROL, CONTENT_TYPE, HOST, ORIGIN}},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use cap_std::{ambient_authority, fs::Dir};
use crate::publish::Destination;
use qrdrop_core::{APPROVAL_TIMEOUT, FileOffer, Manifest, ManifestLimits};
use serde::{Deserialize, Serialize};
use tokio::{net::TcpListener, sync::{Mutex, RwLock, Semaphore, oneshot, watch}, task::JoinHandle};
use tus_axum::{RouterOptions, TusState, create_router};
use tus_protocol::{
    Config, NoopHookExecutor, ProtocolHandle, locking::file::FileLocker,
    state::file::FileStateStore, storage::file::FileStorage,
};

use crate::download::{self, SharedDownload};
use crate::{GRANT_BYTES, Receiver, TransferProfile, decode_bearer, random_secret, secret_text};
use subtle::ConstantTimeEq;

mod staged_reads;

pub const STAGING_SESSION_PREFIX: &str = "qrdrop-session-";

const REQUEST_ID: u64 = 1;
const JOIN_TTL: Duration = Duration::from_secs(120);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);

pub struct LanReceiver {
    state: Arc<LanState>,
    stop: Option<oneshot::Sender<()>>,
    task: Option<JoinHandle<io::Result<()>>>,
}

pub(crate) struct LanState {
    address: SocketAddr,
    origin: String,
    started: Instant,
    loopback: bool,
    receiving: bool,
    closing: AtomicBool,
    pub(crate) cancellation: watch::Sender<bool>,
    pub(crate) share: RwLock<Option<Arc<SharedDownload>>>,
    nearby: Mutex<Option<NearbyRequest>>,
    requests: Semaphore,
    receiver: Arc<Receiver>,
    pairing: Mutex<Pairing>,
    output: Option<Output>,
    uploads: Router,
    _staging: tempfile::TempDir,
    receive_staging: PathBuf,
}

struct Output {
    directory: Dir,
    saved: Mutex<HashSet<usize>>,
    count: AtomicUsize,
    receipts: std::sync::Mutex<VecDeque<SavedFile>>,
}

#[derive(Clone, Debug)]
pub struct SavedFile {
    pub path: String,
    pub bytes: u64,
}

#[derive(Clone)]
pub struct NearbyAccess {
    pub peer: IpAddr,
    ticket: [u8; GRANT_BYTES],
}

struct NearbyRequest {
    peer: IpAddr,
    ticket: [u8; GRANT_BYTES],
    expires: Instant,
    approved: bool,
}

enum Pairing {
    Open([u8; GRANT_BYTES]),
    Pending {
        ticket: [u8; GRANT_BYTES],
        expires: Instant,
        files: Vec<Offer>,
    },
    Approved {
        ticket: [u8; GRANT_BYTES],
        grant: String,
    },
    Cancelled([u8; GRANT_BYTES]),
    Closed,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Offer {
    path: String,
    bytes: u64,
    sha256: [u8; 32],
}

#[derive(Serialize)]
struct Joined {
    ticket: String,
    chunk_bytes: u32,
    parallel_chunks: usize,
}

#[derive(Serialize)]
struct NearbyTicket {
    ticket: String,
}

#[derive(Serialize)]
struct TransferGrant<'a> {
    grant: &'a str,
}

/// Build-generated WASM and its wasm-bindgen JavaScript module.
#[derive(Clone, Copy)]
pub struct WebAssets {
    pub module: &'static [u8],
    pub wasm: &'static [u8],
}

pub struct PendingManifest {
    pub files: Vec<(String, u64)>,
    pub time_left: Duration,
}

impl LanReceiver {
    pub async fn enable(ip: Ipv4Addr, staging_root: &Path) -> io::Result<Self> {
        Self::bind(ip, staging_root, false, None, None, true).await
    }

    pub async fn enable_with_web(
        ip: Ipv4Addr,
        staging_root: &Path,
        web: WebAssets,
        destination: &Path,
    ) -> io::Result<Self> {
        Self::bind(ip, staging_root, false, Some(web), Some(destination), true).await
    }

    pub async fn enable_sharing(ip: Ipv4Addr, staging_root: &Path, web: WebAssets) -> io::Result<Self> {
        Self::bind(ip, staging_root, false, Some(web), None, false).await
    }

    pub fn is_receiving(&self) -> bool {
        self.state.receiving
    }

    async fn bind(
        ip: Ipv4Addr,
        staging_root: &Path,
        loopback: bool,
        web: Option<WebAssets>,
        destination: Option<&Path>,
        receiving: bool,
    ) -> io::Result<Self> {
        Self::bind_profile(ip, staging_root, loopback, web, destination, receiving, TransferProfile::default()).await
    }

    async fn bind_profile(
        ip: Ipv4Addr,
        staging_root: &Path,
        loopback: bool,
        web: Option<WebAssets>,
        destination: Option<&Path>,
        receiving: bool,
        profile: TransferProfile,
    ) -> io::Result<Self> {
        if !(ip.is_private() || loopback && ip.is_loopback()) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "select a private LAN address"));
        }

        let output = destination.map(|directory| -> io::Result<_> {
            let directory = Dir::open_ambient_dir(directory.canonicalize()?, ambient_authority())?;
            Ok(Output { directory, saved: Mutex::default(), count: AtomicUsize::default(), receipts: std::sync::Mutex::default() })
        }).transpose()?;
        let listener = TcpListener::bind((ip, 0)).await?;
        let address = listener.local_addr()?;
        let staging = tempfile::Builder::new().prefix(STAGING_SESSION_PREFIX).tempdir_in(staging_root)?;
        let receive_staging = staging.path().join("incoming");
        let protocol = ProtocolHandle::new(
            Config::all_extensions()
                .with_base_path("/files")
                .with_max_size(u64::from(profile.chunk_bytes.get()))
                .with_max_chunk_size(u64::from(profile.chunk_bytes.get()))
                .with_max_intake_buffer(u64::from(profile.chunk_bytes.get())),
            FileStorage::new(receive_staging.join("storage")).await.map_err(io::Error::other)?,
            FileStateStore::new(receive_staging.join("state")).await.map_err(io::Error::other)?,
            FileLocker::new(receive_staging.join("locks")).await.map_err(io::Error::other)?,
            NoopHookExecutor::new(),
        );
        let uploads = create_router(TusState::new(protocol), RouterOptions::default())
            .map_err(io::Error::other)?;
        let staged_reads = staged_reads::router(&receive_staging).await?;
        let receiver = Arc::new(Receiver::with_profile(profile));
        let state = Arc::new(LanState {
            address,
            origin: format!("http://{address}"),
            started: Instant::now(),
            loopback,
            receiving,
            closing: AtomicBool::new(false),
            cancellation: watch::channel(false).0,
            share: RwLock::default(),
            nearby: Mutex::default(),
            requests: Semaphore::new(24),
            receiver,
            pairing: Mutex::new(Pairing::Open(random_secret().map_err(io::Error::other)?)),
            output,
            uploads: staged_reads,
            _staging: staging,
            receive_staging,
        });
        let mut app = Router::new()
            .route("/api/join", post(join))
            .route("/api/status", get(status))
            .route("/api/cancel", post(cancel_receive))
            .route("/api/share", get(download::listing))
            .route("/api/share/request", post(request_share))
            .route("/api/share/access", get(share_access))
            .route("/api/download/{index}", get(download::download))
            .route("/api/finish/{file}", post(finish))
            .layer(DefaultBodyLimit::max(1024 * 1024))
            .with_state(state.clone())
            .merge(state.receiver.protect(uploads));
        if let Some(web) = web {
            app = app.merge(web_routes(web));
        }
        let app = app.layer(middleware::from_fn_with_state(state.clone(), lan_only));
        let (stop, stopping) = oneshot::channel();
        let task = tokio::spawn(async move {
            axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
                .with_graceful_shutdown(async { let _ = stopping.await; })
                .await
        });
        Ok(Self { state, stop: Some(stop), task: Some(task) })
    }

    pub fn address(&self) -> SocketAddr {
        self.state.address
    }

    /// Place the join secret in the URL fragment, outside HTTP request URLs.
    pub async fn qr_url(&self) -> Option<String> {
        if !self.state.receiving || self.state.started.elapsed() >= JOIN_TTL {
            return None;
        }
        let pairing = self.state.pairing.lock().await;
        match &*pairing {
            Pairing::Open(secret) => Some(format!("{}/#join={}", self.state.origin, secret_text(secret))),
            _ => None,
        }
    }

    pub async fn pending(&self) -> Option<PendingManifest> {
        let pairing = self.state.pairing.lock().await;
        let Pairing::Pending { files, expires, .. } = &*pairing else {
            return None;
        };
        let time_left = expires.checked_duration_since(Instant::now())?;
        Some(PendingManifest {
            files: files.iter().map(|file| (file.path.clone(), file.bytes)).collect(),
            time_left,
        })
    }

    /// Rotate an unused, expired or cancelled receive QR. Active shares keep
    /// their socket and must be stopped by the desktop first.
    pub async fn should_renew_receive(&self) -> bool {
        if !self.state.receiving || self.has_live_share().await {
            return false;
        }
        let pairing = self.state.pairing.lock().await;
        match &*pairing {
            Pairing::Open(_) => self.state.started.elapsed() >= JOIN_TTL,
            Pairing::Pending { expires, .. } => Instant::now() >= *expires,
            Pairing::Cancelled(_) => true,
            Pairing::Approved { .. } | Pairing::Closed => false,
        }
    }

    pub async fn reject(&self) -> bool {
        let mut pairing = self.state.pairing.lock().await;
        let Pairing::Pending { ticket, expires, .. } = &*pairing else {
            return false;
        };
        if Instant::now() >= *expires {
            return false;
        }
        let ticket = *ticket;
        self.state.receiver.revoke().await;
        *pairing = Pairing::Cancelled(ticket);
        true
    }

    /// This method is available to the native desktop only.
    pub async fn approve(&self) -> io::Result<()> {
        let mut pairing = self.state.pairing.lock().await;
        let Pairing::Pending { ticket, .. } = &*pairing else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no pending request"));
        };
        let ticket = *ticket;
        let grant = self.state.receiver.approve(REQUEST_ID, self.state.started.elapsed())
            .await.map_err(|_| io::Error::new(io::ErrorKind::PermissionDenied, "approval has expired"))?;
        *pairing = Pairing::Approved { ticket, grant };
        Ok(())
    }

    pub fn saved_count(&self) -> usize {
        match self.state.output.as_ref() {
            Some(output) => output.count.load(Ordering::Acquire),
            None => 0,
        }
    }

    pub async fn receive_progress(&self) -> Option<(u64, u64)> {
        let session = self.state.receiver.state.read().await;
        let total = session.approval.approved(REQUEST_ID)?.total_bytes();
        let received = self.state.receiver.uploads.lock().await.received_bytes;
        Some((received, total))
    }

    /// Prepare a fresh QR for explicitly selected desktop files.
    pub fn prepare_share(&self, files: Vec<PathBuf>) -> impl Future<Output = io::Result<String>> + use<> {
        let state = self.state.clone();
        async move {
            let new = SharedDownload::stage(state._staging.path(), files).await?;
            let mut share = state.share.write().await;
            if state.closing.load(Ordering::Acquire) {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "receiver has stopped"));
            }
            let url = format!("{}/#share={}", state.origin, new.token());
            *state.nearby.lock().await = None;
            *share = Some(Arc::new(new));
            Ok(url)
        }
    }

    pub async fn has_live_share(&self) -> bool {
        self.state.share.read().await.as_ref().is_some_and(|share| share.is_live())
    }

    pub async fn pending_share_access(&self) -> Option<NearbyAccess> {
        let request = self.state.nearby.lock().await;
        request.as_ref().filter(|request| !request.approved && Instant::now() < request.expires)
            .map(|request| NearbyAccess { peer: request.peer, ticket: request.ticket })
    }

    pub async fn approve_share_access(&self, access: NearbyAccess) -> bool {
        let mut requests = self.state.nearby.lock().await;
        let Some(request) = requests.as_mut() else {
            return false;
        };
        if request.peer != access.peer
            || !bool::from(request.ticket.ct_eq(&access.ticket))
            || request.approved
            || Instant::now() >= request.expires
        {
            return false;
        }
        request.approved = true;
        true
    }

    pub fn take_saved_files(&self) -> Vec<SavedFile> {
        self.state.output.as_ref().map_or_else(Vec::new, |output| {
            output.receipts.lock().unwrap_or_else(std::sync::PoisonError::into_inner).drain(..).collect()
        })
    }

    /// The desktop provides a path resolved inside its chosen destination.
    pub async fn finish_file(&self, file: usize, destination: &Path) -> io::Result<()> {
        self.state.receiver.finish_file(REQUEST_ID, file, &self.state.uploads, destination).await
    }

    pub async fn disable(self) -> io::Result<()> {
        self.disable_and_collect().await.map(drop)
    }

    pub async fn disable_and_collect(mut self) -> io::Result<Vec<SavedFile>> {
        self.signal_stop();
        self.state.receiver.revoke().await;
        *self.state.pairing.lock().await = Pairing::Closed;
        *self.state.share.write().await = None;
        if let Some(task) = self.task.take() {
            task.await.map_err(io::Error::other)??;
        }
        Ok(self.take_saved_files())
    }

    fn signal_stop(&mut self) {
        self.state.closing.store(true, Ordering::Release);
        self.state.cancellation.send_replace(true);
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

impl Drop for LanReceiver {
    fn drop(&mut self) {
        self.signal_stop();
    }
}

fn web_routes(web: WebAssets) -> Router {
    const INDEX: &[u8] = include_bytes!("../../../crates/qrdrop-web/static/index.html");
    const STYLE: &[u8] = include_bytes!("../../../crates/qrdrop-web/static/style.css");
    const START: &[u8] = include_bytes!("../../../crates/qrdrop-web/static/start.js");
    let html = [
        (CONTENT_TYPE, "text/html; charset=utf-8"),
        (axum::http::header::CONTENT_SECURITY_POLICY,
         "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'"),
    ];
    Router::new()
        .route("/", get(move || async move { (html, INDEX).into_response() }))
        .route("/assets/style.css", get(|| async { ([(CONTENT_TYPE, "text/css")], STYLE) }))
        .route("/assets/start.js", get(|| async { ([(CONTENT_TYPE, "text/javascript")], START) }))
        .route("/assets/qrdrop_web.js", get(move || async move { ([(CONTENT_TYPE, "text/javascript")], web.module) }))
        .route("/assets/qrdrop_web_bg.wasm", get(move || async move { ([(CONTENT_TYPE, "application/wasm")], web.wasm) }))
}

async fn lan_only(
    State(state): State<Arc<LanState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    if state.closing.load(Ordering::Acquire) {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    let host = state.address.to_string();
    if !matches!(peer.ip(), std::net::IpAddr::V4(ip) if ip.is_private() || state.loopback && ip.is_loopback())
        || request.headers().get(HOST).and_then(|v| v.to_str().ok()) != Some(host.as_str())
        || request.headers().get(ORIGIN).is_some_and(|origin| origin.as_bytes() != state.origin.as_bytes())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(_slot) = state.requests.try_acquire() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let long_save = request.uri().path().starts_with("/api/finish/");
    let mut cancellation = state.cancellation.subscribe();
    let handled = async {
        if long_save {
            return next.run(request).await;
        }
        match tokio::time::timeout(REQUEST_TIMEOUT, next.run(request)).await {
            Ok(response) => response,
            Err(_) => StatusCode::REQUEST_TIMEOUT.into_response(),
        }
    };
    let mut response = tokio::select! {
        biased;
        _ = cancellation.wait_for(|closed| *closed) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
        response = handled => response,
    };
    response.headers_mut().insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

async fn join(
    State(state): State<Arc<LanState>>,
    headers: axum::http::HeaderMap,
    Json(files): Json<Vec<Offer>>,
) -> Response {
    if !state.receiving {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(presented) = headers.get(AUTHORIZATION).and_then(decode_bearer) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let mut pairing = state.pairing.lock().await;
    let Pairing::Open(secret) = &*pairing else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let now = Instant::now();
    if now.duration_since(state.started) >= JOIN_TTL || !bool::from(secret.ct_eq(&presented)) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let manifest = Manifest::validate(
        files.iter().map(|file| FileOffer {
            path: file.path.clone(),
            bytes: file.bytes,
            sha256: file.sha256,
        }).collect(),
        ManifestLimits {
            files: 1_000,
            bytes_per_file: 32 * 1024 * 1024 * 1024,
            bytes_per_transfer: 64 * 1024 * 1024 * 1024,
            path_bytes: 1024,
        },
    );
    let Ok(manifest) = manifest else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let Ok(ticket) = random_secret() else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    if state.receiver.submit(REQUEST_ID, now.duration_since(state.started), manifest).await.is_err() {
        return StatusCode::CONFLICT.into_response();
    }
    *pairing = Pairing::Pending { ticket, expires: now + APPROVAL_TIMEOUT, files };
    (StatusCode::CREATED, Json(Joined { ticket: secret_text(&ticket), chunk_bytes: state.receiver.chunk_bytes.get(), parallel_chunks: state.receiver.parallel_chunks })).into_response()
}

async fn status(
    State(state): State<Arc<LanState>>,
    headers: axum::http::HeaderMap,
) -> Response {
    let Some(presented) = headers.get(AUTHORIZATION).and_then(decode_bearer) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let pairing = state.pairing.lock().await;
    match &*pairing {
        Pairing::Pending { ticket, expires, .. } if bool::from(ticket.ct_eq(&presented)) => {
            if Instant::now() < *expires {
                StatusCode::ACCEPTED.into_response()
            } else {
                StatusCode::GONE.into_response()
            }
        }
        Pairing::Cancelled(ticket) if bool::from(ticket.ct_eq(&presented)) => {
            StatusCode::GONE.into_response()
        }
        Pairing::Approved { ticket, grant } if bool::from(ticket.ct_eq(&presented)) => {
            Json(TransferGrant { grant }).into_response()
        }
        _ => StatusCode::UNAUTHORIZED.into_response(),
    }
}

async fn request_share(
    State(state): State<Arc<LanState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
) -> Response {
    let share = state.share.read().await;
    if !share.as_ref().is_some_and(|share| share.is_live()) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mut requests = state.nearby.lock().await;
    let now = Instant::now();
    if requests.as_ref().is_some_and(|request| now < request.expires) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let Ok(ticket) = random_secret() else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    *requests = Some(NearbyRequest { peer: peer.ip(), ticket, expires: now + APPROVAL_TIMEOUT, approved: false });
    (StatusCode::CREATED, Json(NearbyTicket { ticket: secret_text(&ticket) })).into_response()
}

async fn share_access(
    State(state): State<Arc<LanState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: axum::http::HeaderMap,
) -> Response {
    let Some(presented) = headers.get(AUTHORIZATION).and_then(decode_bearer) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let share = state.share.read().await;
    let requests = state.nearby.lock().await;
    let Some(request) = requests.as_ref().filter(|request|
        request.peer == peer.ip() && bool::from(request.ticket.ct_eq(&presented))
    ) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(share) = share.as_ref().filter(|share| share.is_live() && Instant::now() < request.expires) else {
        return StatusCode::GONE.into_response();
    };
    if !request.approved {
        return StatusCode::ACCEPTED.into_response();
    }
    let grant = share.token();
    Json(TransferGrant { grant: &grant }).into_response()
}

async fn cancel_receive(
    State(state): State<Arc<LanState>>,
    headers: axum::http::HeaderMap,
) -> Response {
    let Some(presented) = headers.get(AUTHORIZATION).and_then(decode_bearer) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let mut pairing = state.pairing.lock().await;
    match &*pairing {
        Pairing::Pending { ticket, .. } | Pairing::Approved { ticket, .. }
            if bool::from(ticket.ct_eq(&presented)) =>
        {
            state.receiver.revoke().await;
            *pairing = Pairing::Cancelled(presented);
        }
        Pairing::Cancelled(ticket) if bool::from(ticket.ct_eq(&presented)) => {}
        _ => return StatusCode::UNAUTHORIZED.into_response(),
    }
    match tokio::fs::remove_dir_all(&state.receive_staging).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => StatusCode::NO_CONTENT.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn finish(
    State(state): State<Arc<LanState>>,
    RoutePath(file): RoutePath<usize>,
    headers: axum::http::HeaderMap,
) -> Response {
    let Some(output) = &state.output else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !state.receiver.authorized(headers.get(AUTHORIZATION)).await {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Some(receipt) = state.receiver.approved_receipt(REQUEST_ID, file).await else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let mut saved = output.saved.lock().await;
    if saved.contains(&file) {
        return StatusCode::NO_CONTENT.into_response();
    }

    let destination = match Destination::relative(&output.directory, Path::new(&receipt.path)) {
        Ok(destination) => destination,
        Err(_) => return StatusCode::FORBIDDEN.into_response(),
    };
    match state.receiver.finish_at(REQUEST_ID, file, &state.uploads, destination).await {
        Ok(()) => {
            saved.insert(file);
            let mut receipts = output.receipts.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            if receipts.len() >= 20 {
                receipts.pop_front();
            }
            receipts.push_back(receipt);
            output.count.store(saved.len(), Ordering::Release);
            StatusCode::NO_CONTENT.into_response()
        }
        Err(error) => {
            let status = match error.kind() {
                io::ErrorKind::AlreadyExists => StatusCode::CONFLICT,
                io::ErrorKind::InvalidData | io::ErrorKind::UnexpectedEof => StatusCode::UNPROCESSABLE_ENTITY,
                io::ErrorKind::WouldBlock => StatusCode::TOO_MANY_REQUESTS,
                io::ErrorKind::PermissionDenied => StatusCode::FORBIDDEN,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            status.into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use sha2::{Digest, Sha256};
    use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpStream};

    async fn http(
        address: SocketAddr,
        method: &str,
        path: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> String {
        let mut wire = format!(
            "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Length: {}\r\n",
            body.len()
        );
        for (name, value) in headers {
            wire.push_str(&format!("{name}: {value}\r\n"));
        }
        wire.push_str("\r\n");
        let mut stream = TcpStream::connect(address).await.unwrap();
        stream.write_all(wire.as_bytes()).await.unwrap();
        stream.write_all(body).await.unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).await.unwrap();
        response
    }

    fn response_body(response: &str) -> serde_json::Value {
        let body = response.split_once("\r\n\r\n").unwrap().1;
        serde_json::from_str(body).unwrap()
    }

    #[tokio::test]
    async fn desktop_share_streams_immutable_snapshot_and_resumes_a_range() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("sample.heic");
        std::fs::write(&source, b"original-image").unwrap();
        let server = LanReceiver::bind(Ipv4Addr::LOCALHOST, root.path(), true, None, None, false)
            .await.unwrap();
        let address = server.address();
        assert!(server.qr_url().await.is_none());
        let rejected = http(address, "POST", "/api/join", &[("Content-Type", "application/json")], b"[]").await;
        assert!(rejected.starts_with("HTTP/1.1 403"));

        let url = server.prepare_share(vec![source.clone()]).await.unwrap();
        let ticket = url.split_once("#share=").unwrap().1;
        std::fs::write(source, b"changed").unwrap();
        let denied = http(address, "GET", "/api/download/0?ticket=wrong", &[], b"").await;
        assert!(denied.starts_with("HTTP/1.1 401"));
        let auth = format!("Bearer {ticket}");
        let listed = http(address, "GET", "/api/share", &[("Authorization", &auth)], b"").await;
        assert_eq!(response_body(&listed)["files"][0]["name"], "sample.heic");

        let path = format!("/api/download/0?ticket={ticket}");
        let downloaded = http(address, "GET", &path, &[], b"").await;
        assert!(downloaded.starts_with("HTTP/1.1 200"));
        assert_eq!(downloaded.split_once("\r\n\r\n").unwrap().1, "original-image");
        let resumed = http(address, "GET", &path, &[("Range", "bytes=9-")], b"").await;
        assert!(resumed.starts_with("HTTP/1.1 206"));
        assert_eq!(resumed.split_once("\r\n\r\n").unwrap().1, "image");
        server.disable().await.unwrap();
        assert!(TcpStream::connect(address).await.is_err());
    }

    #[tokio::test]
    async fn rejecting_request_revokes_pairing_and_requests_a_new_qr() {
        let root = tempfile::tempdir().unwrap();
        let server = LanReceiver::bind(Ipv4Addr::LOCALHOST, root.path(), true, None, None, true).await.unwrap();
        let qr = server.qr_url().await.unwrap();
        let join = format!("Bearer {}", qr.split_once("#join=").unwrap().1);
        let sha256: [u8; 32] = Sha256::digest(b"").into();
        let manifest = serde_json::to_vec(&serde_json::json!([
            { "path": "sample.bin", "bytes": 0, "sha256": sha256 }
        ])).unwrap();
        let response = http(server.address(), "POST", "/api/join",
            &[("Authorization", &join), ("Content-Type", "application/json")], &manifest).await;
        assert!(response.starts_with("HTTP/1.1 201"));
        let response = response_body(&response);
        let ticket = format!("Bearer {}", response["ticket"].as_str().unwrap());
        assert!(!server.should_renew_receive().await);
        assert!(server.reject().await);
        assert!(server.should_renew_receive().await);
        assert!(server.approve().await.is_err());
        let status = http(server.address(), "GET", "/api/status", &[("Authorization", &ticket)], b"").await;
        assert!(status.starts_with("HTTP/1.1 410"));
        server.disable().await.unwrap();
    }

    #[tokio::test]
    async fn nearby_share_requires_explicit_desktop_confirmation() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("sample.bin");
        std::fs::write(&source, b"share").unwrap();
        let server = LanReceiver::bind(Ipv4Addr::LOCALHOST, root.path(), true, None, None, false).await.unwrap();
        server.prepare_share(vec![source]).await.unwrap();
        let address = server.address();
        let requested = http(address, "POST", "/api/share/request", &[], b"").await;
        assert!(requested.starts_with("HTTP/1.1 201"));
        let ticket = response_body(&requested);
        let auth = format!("Bearer {}", ticket["ticket"].as_str().unwrap());
        let headers = [("Authorization", auth.as_str())];
        let pending = http(address, "GET", "/api/share/access", &headers, b"").await;
        assert!(pending.starts_with("HTTP/1.1 202"));
        let denied = http(address, "GET", "/api/share", &headers, b"").await;
        assert!(denied.starts_with("HTTP/1.1 401"));
        let pending = server.pending_share_access().await.unwrap();
        let mut wrong = pending.clone();
        wrong.ticket[0] ^= 0x01;
        assert!(!server.approve_share_access(wrong).await);
        assert!(server.approve_share_access(pending).await);
        let response = http(address, "GET", "/api/share/access", &headers, b"").await;
        assert!(response.starts_with("HTTP/1.1 200"));
        let grant = response_body(&response);
        let auth = format!("Bearer {}", grant["grant"].as_str().unwrap());
        let listed = http(address, "GET", "/api/share", &[("Authorization", &auth)], b"").await;
        assert_eq!(response_body(&listed)["files"][0]["name"], "sample.bin");
        server.disable().await.unwrap();
    }

    #[tokio::test]
    async fn native_peer_verifies_file_across_multiple_ranges() {
        let root = tempfile::tempdir().unwrap();
        let received = tempfile::tempdir().unwrap();
        let folder = root.path().join("Album");
        std::fs::create_dir(&folder).unwrap();
        let source = folder.join("peer.dng");
        let mut bytes = vec![0x39; 2 * 1024 * 1024 + 93];
        bytes[2 * 1024 * 1024..].fill(0xA5);
        std::fs::write(&source, &bytes).unwrap();
        let server = LanReceiver::bind(Ipv4Addr::LOCALHOST, root.path(), true, None, None, false).await.unwrap();
        let url = server.prepare_share(vec![folder]).await.unwrap();
        let peer = crate::PeerShare::connect_inner(&url, true).await.unwrap();
        let (control, paused) = tokio::sync::watch::channel(true);
        let mut downloading = std::pin::pin!(peer.save_with_progress(0, received.path(), paused, |done, total| {
            assert_eq!(total, bytes.len() as u64);
            assert!(done <= total);
        }));
        assert!(tokio::time::timeout(Duration::from_millis(100), &mut downloading).await.is_err());
        assert!(!received.path().join("Album/peer.dng").exists());
        control.send(false).unwrap();
        tokio::time::timeout(Duration::from_secs(10), downloading).await.unwrap().unwrap();
        assert_eq!(std::fs::read(received.path().join("Album/peer.dng")).unwrap(), bytes);
        server.disable().await.unwrap();
    }

    #[tokio::test]
    async fn receiver_pairs_transfers_and_disables_over_actual_tcp() {
        let root = tempfile::tempdir().unwrap();
        let server = LanReceiver::bind(
            Ipv4Addr::LOCALHOST,
            root.path(),
            true,
            Some(WebAssets { module: b"export default function() {}", wasm: b"test asset" }),
            Some(root.path()),
            true,
        ).await.unwrap();
        let address = server.address();
        let page = http(address, "GET", "/", &[], b"").await;
        assert!(page.contains("Gửi tệp đến máy tính"));
        let wasm = http(address, "GET", "/assets/qrdrop_web_bg.wasm", &[], b"").await;
        assert!(wasm.contains("content-type: application/wasm"));
        let qr = server.qr_url().await.unwrap();
        let secret = qr.split_once("#join=").unwrap().1;
        let join_auth = format!("Bearer {secret}");
        let sha256: [u8; 32] = Sha256::digest(b"original").into();
        let manifest = serde_json::to_vec(&serde_json::json!([
            { "path": "Album/original.dng", "bytes": 8, "sha256": sha256 }
        ])).unwrap();
        let join_headers = [
            ("Authorization", join_auth.as_str()),
            ("Content-Type", "application/json"),
        ];
        let joined = http(address, "POST", "/api/join", &join_headers, &manifest).await;
        assert!(joined.starts_with("HTTP/1.1 201"));
        let response = response_body(&joined);
        let ticket_auth = format!("Bearer {}", response["ticket"].as_str().unwrap());
        let replay = http(address, "POST", "/api/join", &join_headers, &manifest).await;
        assert!(replay.starts_with("HTTP/1.1 401"));
        assert!(server.qr_url().await.is_none());
        let status_headers = [("Authorization", ticket_auth.as_str())];
        let status = http(address, "GET", "/api/status", &status_headers, b"").await;
        assert!(status.starts_with("HTTP/1.1 202"));
        assert_eq!(server.pending().await.unwrap().files, [("Album/original.dng".into(), 8)]);
        server.approve().await.unwrap();

        let status = http(address, "GET", "/api/status", &status_headers, b"").await;
        let response = response_body(&status);
        let upload_auth = format!("Bearer {}", response["grant"].as_str().unwrap());
        let create_headers = [
            ("Authorization", upload_auth.as_str()),
            ("Tus-Resumable", "1.0.0"),
            ("Upload-Length", "8"),
            ("QRDrop-File", "0"),
            ("QRDrop-Chunk", "0"),
        ];
        let created = http(
            address,
            "POST",
            "/files",
            &create_headers,
            b"",
        ).await;
        assert!(created.starts_with("HTTP/1.1 201"));
        assert!(created.lines().any(|line| line == "upload-offset: 0"));
        let path = created.lines().find_map(|line| line.strip_prefix("location: ")).unwrap();
        let finish_headers = [("Authorization", upload_auth.as_str())];
        let incomplete = http(address, "POST", "/api/finish/0", &finish_headers, b"").await;
        assert!(incomplete.starts_with("HTTP/1.1 422"));
        assert!(!root.path().join("Album/original.dng").exists());
        let checksum = format!("sha256 {}", STANDARD.encode(sha256));
        let uploaded = http(
            address,
            "PATCH",
            path,
            &[
                ("Authorization", &upload_auth),
                ("Tus-Resumable", "1.0.0"),
                ("Content-Type", "application/offset+octet-stream"),
                ("Upload-Offset", "0"),
                ("Upload-Checksum", &checksum),
            ],
            b"original",
        ).await;
        assert!(uploaded.starts_with("HTTP/1.1 204"));
        assert_eq!(server.receive_progress().await, Some((8, 8)));
        let replayed = http(address, "POST", "/files", &create_headers, b"").await;
        assert!(replayed.starts_with("HTTP/1.1 201"));
        assert_eq!(replayed.lines().find_map(|line| line.strip_prefix("location: ")), Some(path));
        assert!(!replayed.lines().any(|line| line.starts_with("upload-offset:")));
        let resumed = http(address, "HEAD", path, &[ ("Authorization", &upload_auth), ("Tus-Resumable", "1.0.0") ], b"").await;
        assert!(resumed.lines().any(|line| line == "upload-offset: 8"));
        assert_eq!(server.receive_progress().await, Some((8, 8)));
        let destination = root.path().join("Album/original.dng");
        let saved = http(address, "POST", "/api/finish/0", &finish_headers, b"").await;
        assert!(saved.starts_with("HTTP/1.1 204"));
        let retry = http(address, "POST", "/api/finish/0", &finish_headers, b"").await;
        assert!(retry.starts_with("HTTP/1.1 204"));
        let saved = server.take_saved_files();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].path, "Album/original.dng");
        assert_eq!(saved[0].bytes, 8);
        assert_eq!(std::fs::read(&destination).unwrap(), b"original");
        let denied = http(address, "POST", "/api/cancel", &[("Authorization", &join_auth)], b"").await;
        assert!(denied.starts_with("HTTP/1.1 401"));
        let cancelled = http(address, "POST", "/api/cancel", &status_headers, b"").await;
        assert!(cancelled.starts_with("HTTP/1.1 204"));
        assert!(!server.state.receive_staging.exists());
        let revoked = http(address, "HEAD", path, &[("Authorization", &upload_auth), ("Tus-Resumable", "1.0.0")], b"").await;
        assert!(revoked.starts_with("HTTP/1.1 401"));
        assert_eq!(std::fs::read(&destination).unwrap(), b"original");
        server.disable().await.unwrap();
        assert!(TcpStream::connect(address).await.is_err());
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    }
}

#[cfg(test)]
mod benchmark;

#[cfg(test)]
mod browser;
