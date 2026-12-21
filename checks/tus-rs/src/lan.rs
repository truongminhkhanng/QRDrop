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

mod space;
mod staged_reads;

pub const STAGING_SESSION_PREFIX: &str = "qrdrop-session-";

const REQUEST_ID: u64 = 1;
const JOIN_TTL: Duration = Duration::from_secs(120);
const DEVICE_SESSION_TIMEOUT: Duration = Duration::from_secs(30 * 60);
const PREPARATION_TIMEOUT: Duration = Duration::from_secs(20 * 60);
const RECEIVE_LIMITS: ManifestLimits = ManifestLimits {
    files: 1_000,
    bytes_per_file: 32 * 1024 * 1024 * 1024,
    bytes_per_transfer: 64 * 1024 * 1024 * 1024,
    path_bytes: 1024,
};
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
    allow_direct_join: bool,
    receiving: bool,
    closing: AtomicBool,
    pub(crate) cancellation: watch::Sender<bool>,
    pub(crate) share: RwLock<Option<Arc<SharedDownload>>>,
    nearby: Mutex<Option<NearbyRequest>>,
    requests: Semaphore,
    receiver: Arc<Receiver>,
    pairing: Mutex<Pairing>,
    approved_device: std::sync::OnceLock<DeviceJoin>,
    output: Option<Output>,
    uploads: Router,
    _staging: tempfile::TempDir,
    receive_staging: PathBuf,
}

struct Output {
    path: PathBuf,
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
    DevicePending(DeviceJoin),
    DeviceApproved { last: Option<RetiredBatch> },
    Pending {
        ticket: [u8; GRANT_BYTES],
        expires: Instant,
        manifest: Manifest,
        needs_hashes: bool,
    },
    Preparing {
        ticket: [u8; GRANT_BYTES],
        expires: Instant,
        manifest: Manifest,
    },
    Approved {
        ticket: [u8; GRANT_BYTES],
        grant: String,
        prepared: bool,
    },
    Cancelled([u8; GRANT_BYTES]),
    Closed,
}

struct RetiredBatch {
    ticket: [u8; GRANT_BYTES],
    completed: bool,
}

struct DeviceJoin {
    ticket: [u8; GRANT_BYTES],
    peer: IpAddr,
    code: u16,
    expires: Instant,
}

#[derive(Serialize)]
struct DeviceTicket {
    ticket: String,
    code: String,
}

pub enum DeviceApproval {
    Pending { peer: IpAddr, code: String, time_left: Duration },
    Approved,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Offer {
    path: String,
    bytes: u64,
    sha256: Option<[u8; 32]>,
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

    /// Offer an independent invitation once a phone has opened the first one.
    pub async fn invite_second_phone(&self, staging: &Path, web: WebAssets) -> io::Result<Option<Self>> {
        let Some(output) = &self.state.output else { return Ok(None) };
        let occupied = matches!(*self.state.pairing.lock().await,
            Pairing::DevicePending(_) | Pairing::DeviceApproved { .. } |
            Pairing::Preparing { .. } | Pairing::Approved { .. });
        if !occupied { return Ok(None); }
        let SocketAddr::V4(address) = self.address() else {
            return Err(io::Error::other("expected IPv4 receiver"));
        };
        Self::bind(*address.ip(), staging, self.state.loopback, Some(web), Some(&output.path), true)
            .await.map(Some)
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
            let path = directory.canonicalize()?;
            let directory = Dir::open_ambient_dir(&path, ambient_authority())?;
            Ok(Output { path, directory, saved: Mutex::default(), count: AtomicUsize::default(), receipts: std::sync::Mutex::default() })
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
            allow_direct_join: cfg!(test) && loopback && web.is_none(),
            receiving,
            closing: AtomicBool::new(false),
            cancellation: watch::channel(false).0,
            share: RwLock::default(),
            nearby: Mutex::default(),
            requests: Semaphore::new(24),
            receiver,
            pairing: Mutex::new(Pairing::Open(random_secret().map_err(io::Error::other)?)),
            approved_device: std::sync::OnceLock::new(),
            output,
            uploads: staged_reads,
            _staging: staging,
            receive_staging,
        });
        let mut app = Router::new()
            .route("/api/pair", post(pair_device))
            .route("/api/pair/status", get(device_status))
            .route("/api/join", post(join))
            .route("/api/status", get(status))
            .route("/api/prepare", post(prepare_receive))
            .route("/api/cancel", post(cancel_receive))
            .route("/api/complete", post(complete_receive))
            .route("/api/share", get(download::listing))
            .route("/api/share/request", post(request_share))
            .route("/api/share/access", get(share_access))
            .route("/api/archive", get(download::archive))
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
        let Pairing::Pending { manifest, expires, .. } = &*pairing else {
            return None;
        };
        let time_left = expires.checked_duration_since(Instant::now())?;
        Some(PendingManifest {
            files: manifest.files().iter().map(|file| (file.path.clone(), file.bytes)).collect(),
            time_left,
        })
    }

    pub async fn device_approval(&self) -> Option<DeviceApproval> {
        let pairing = self.state.pairing.lock().await;
        match &*pairing {
            Pairing::DevicePending(device) => Some(DeviceApproval::Pending {
                peer: device.peer,
                code: format!("{:04}", device.code),
                time_left: device.expires.checked_duration_since(Instant::now())?,
            }),
            Pairing::DeviceApproved { .. } => Some(DeviceApproval::Approved),
            _ => None,
        }
    }

    pub async fn decide_device(&self, accept: bool) -> bool {
        let mut pairing = self.state.pairing.lock().await;
        let Pairing::DevicePending(device) = &*pairing else { return false };
        let now = Instant::now();
        if now >= device.expires {
            return false;
        }
        if accept {
            if self.state.approved_device.set(DeviceJoin {
                ticket: device.ticket,
                peer: device.peer,
                code: device.code,
                expires: now + DEVICE_SESSION_TIMEOUT,
            }).is_err() {
                return false;
            }
            *pairing = Pairing::DeviceApproved { last: None };
        } else {
            *pairing = Pairing::Cancelled(device.ticket);
        }
        true
    }

    /// Rotate an unused, expired or cancelled receive QR. Active shares keep
    /// their socket and must be stopped by the desktop first.
    pub async fn should_renew_receive(&self) -> bool {
        if !self.state.receiving || self.has_live_share().await {
            return false;
        }
        let pairing = self.state.pairing.lock().await;
        if self.state.approved_device.get().is_some_and(|device| Instant::now() >= device.expires) {
            return true;
        }
        match &*pairing {
            Pairing::Open(_) => self.state.started.elapsed() >= JOIN_TTL,
            Pairing::DevicePending(device) => Instant::now() >= device.expires,
            Pairing::Pending { expires, .. } | Pairing::Preparing { expires, .. } => Instant::now() >= *expires,
            Pairing::Cancelled(_) => true,
            Pairing::Approved { .. } | Pairing::DeviceApproved { .. } | Pairing::Closed => false,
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
        let Pairing::Pending { expires, .. } = &*pairing else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no pending request"));
        };
        let now = Instant::now();
        if now >= *expires {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "approval has expired"));
        }
        let Pairing::Pending { ticket, manifest, needs_hashes, .. } =
            std::mem::replace(&mut *pairing, Pairing::Closed) else { unreachable!() };
        if needs_hashes {
            *pairing = Pairing::Preparing { ticket, expires: now + PREPARATION_TIMEOUT, manifest };
        } else {
            match approve_manifest(&self.state, manifest).await {
                Ok(grant) => *pairing = Pairing::Approved { ticket, grant, prepared: false },
                Err(error) => {
                    self.state.receiver.revoke().await;
                    *pairing = Pairing::Cancelled(ticket);
                    return Err(error);
                }
            }
        }
        Ok(())
    }

    pub fn saved_count(&self) -> usize {
        match self.state.output.as_ref() {
            Some(output) => output.count.load(Ordering::Acquire),
            None => 0,
        }
    }

    pub async fn last_batch_completed(&self) -> bool {
        matches!(&*self.state.pairing.lock().await,
            Pairing::DeviceApproved { last: Some(RetiredBatch { completed: true, .. }) })
    }

    pub async fn active_batch_size(&self) -> Option<usize> {
        let pairing = self.state.pairing.lock().await;
        match &*pairing {
            Pairing::Preparing { manifest, .. } => Some(manifest.files().len()),
            Pairing::Approved { .. } => self.state.receiver.state.read().await.approval
                .approved(REQUEST_ID).map(|manifest| manifest.files().len()),
            _ => None,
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
    const LOGO: &[u8] = include_bytes!("../../../crates/qrdrop-desktop/assets/icon-256.png");
    let html = [
        (CONTENT_TYPE, "text/html; charset=utf-8"),
        (axum::http::header::CONTENT_SECURITY_POLICY,
         "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'"),
    ];
    Router::new()
        .route("/", get(move || async move { (html, INDEX).into_response() }))
        .route("/assets/style.css", get(|| async { ([(CONTENT_TYPE, "text/css")], STYLE) }))
        .route("/assets/logo.png", get(|| async { ([(CONTENT_TYPE, "image/png")], LOGO) }))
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
    let path = request.uri().path();
    let receive_only = matches!(path, "/api/join" | "/api/status" | "/api/prepare" | "/api/cancel" | "/api/complete" | "/files")
        || path.starts_with("/files/") || path.starts_with("/api/finish/");
    if receive_only && let Some(device) = state.approved_device.get() {
        if device.peer != peer.ip() {
            return StatusCode::FORBIDDEN.into_response();
        }
        if Instant::now() >= device.expires {
            return StatusCode::GONE.into_response();
        }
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

async fn pair_device(
    State(state): State<Arc<LanState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: axum::http::HeaderMap,
) -> Response {
    if !state.receiving {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(presented) = headers.get(AUTHORIZATION).and_then(decode_bearer) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let mut pairing = state.pairing.lock().await;
    let now = Instant::now();
    if !matches!(&*pairing, Pairing::Open(secret) if bool::from(secret.ct_eq(&presented)))
        || now.duration_since(state.started) >= JOIN_TTL
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let (Ok(ticket), Ok(code_entropy)) = (random_secret(), random_secret()) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let code = u16::from_be_bytes([code_entropy[0], code_entropy[1]]) % 10_000;
    *pairing = Pairing::DevicePending(DeviceJoin {
        ticket, peer: peer.ip(), code, expires: now + APPROVAL_TIMEOUT,
    });
    (StatusCode::CREATED, Json(DeviceTicket {
        ticket: secret_text(&ticket), code: format!("{code:04}"),
    })).into_response()
}

async fn device_status(
    State(state): State<Arc<LanState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: axum::http::HeaderMap,
) -> StatusCode {
    let Some(presented) = headers.get(AUTHORIZATION).and_then(decode_bearer) else {
        return StatusCode::UNAUTHORIZED;
    };
    let pairing = state.pairing.lock().await;
    let (device, status) = match &*pairing {
        Pairing::DevicePending(device) => (device, StatusCode::ACCEPTED),
        _ => match state.approved_device.get() {
            Some(device) => (device, StatusCode::NO_CONTENT),
            None => return StatusCode::UNAUTHORIZED,
        },
    };
    if device.peer != peer.ip() || !bool::from(device.ticket.ct_eq(&presented)) {
        StatusCode::UNAUTHORIZED
    } else if Instant::now() >= device.expires {
        StatusCode::GONE
    } else {
        status
    }
}

async fn join(
    State(state): State<Arc<LanState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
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
    let now = Instant::now();
    let device_authorized = state.approved_device.get().is_some_and(|device| {
        device.peer == peer.ip() && now < device.expires && bool::from(device.ticket.ct_eq(&presented))
    });
    let fixture_authorized = state.allow_direct_join
        && now.duration_since(state.started) < JOIN_TTL
        && matches!(&*pairing, Pairing::Open(secret) if bool::from(secret.ct_eq(&presented)));
    if !device_authorized && !fixture_authorized {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let needs_hashes = files.iter().all(|file| file.sha256.is_none());
    if !needs_hashes && files.iter().any(|file| file.sha256.is_none()) {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    }
    let manifest = Manifest::validate(
        files.into_iter().map(|file| FileOffer {
            path: file.path,
            bytes: file.bytes,
            sha256: file.sha256.unwrap_or_default(),
        }).collect(),
        RECEIVE_LIMITS,
    );
    let Ok(manifest) = manifest else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let joined = |ticket: &[u8; GRANT_BYTES]| {
        (StatusCode::CREATED, Json(Joined {
            ticket: secret_text(ticket),
            chunk_bytes: state.receiver.chunk_bytes.get(),
            parallel_chunks: state.receiver.parallel_chunks,
        })).into_response()
    };
    if device_authorized && !matches!(&*pairing, Pairing::DeviceApproved { .. }) {
        // A phone may lose the response to its first join before learning the ticket.
        if let Pairing::Preparing { ticket, expires, manifest: previous } = &*pairing
            && now < *expires && needs_hashes && previous == &manifest {
            return joined(ticket);
        }
        return StatusCode::CONFLICT.into_response();
    }
    let Ok(ticket) = random_secret() else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    if matches!(&*pairing, Pairing::DeviceApproved { last: Some(_) }) {
        if clear_receive_batch(&state.receive_staging).await.is_err() {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
        state.receiver.reset_batch().await;
    }
    if let Err(status) = space::preflight(&state, manifest.total_bytes()).await {
        return status.into_response();
    }
    if fixture_authorized {
        *pairing = Pairing::Pending { ticket, expires: now + APPROVAL_TIMEOUT, manifest, needs_hashes };
    } else if needs_hashes {
        *pairing = Pairing::Preparing { ticket, expires: now + PREPARATION_TIMEOUT, manifest };
    } else {
        let Ok(grant) = approve_manifest(&state, manifest).await else {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        };
        *pairing = Pairing::Approved { ticket, grant, prepared: false };
    }
    joined(&ticket)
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
        Pairing::DeviceApproved { last: Some(batch) } if bool::from(batch.ticket.ct_eq(&presented)) => {
            if batch.completed { StatusCode::ALREADY_REPORTED } else { StatusCode::GONE }.into_response()
        }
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
        Pairing::Preparing { ticket, expires, .. } if bool::from(ticket.ct_eq(&presented)) => {
            if Instant::now() < *expires { StatusCode::NO_CONTENT } else { StatusCode::GONE }.into_response()
        }
        Pairing::Approved { ticket, grant, prepared } if bool::from(ticket.ct_eq(&presented)) => {
            if *prepared {
                StatusCode::NO_CONTENT.into_response()
            } else {
                Json(TransferGrant { grant }).into_response()
            }
        }
        _ => StatusCode::UNAUTHORIZED.into_response(),
    }
}

async fn approve_manifest(state: &LanState, manifest: Manifest) -> io::Result<String> {
    let now = state.started.elapsed();
    state.receiver.authorize_manifest(REQUEST_ID, now, manifest).await
        .map_err(|_| io::Error::other("could not issue upload grant"))
}

async fn prepare_receive(
    State(state): State<Arc<LanState>>,
    headers: axum::http::HeaderMap,
    Json(hashes): Json<Vec<[u8; 32]>>,
) -> Response {
    let Some(presented) = headers.get(AUTHORIZATION).and_then(decode_bearer) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let mut pairing = state.pairing.lock().await;
    match &*pairing {
        Pairing::Preparing { ticket, expires, manifest } if bool::from(ticket.ct_eq(&presented)) => {
            if Instant::now() >= *expires {
                return StatusCode::GONE.into_response();
            }
            if hashes.len() != manifest.files().len() {
                return StatusCode::UNPROCESSABLE_ENTITY.into_response();
            }
            // The batch registration fixes paths and sizes. Preparation only fills in hashes.
            let manifest = Manifest::validate(
                manifest.files().iter().zip(hashes).map(|(file, sha256)| FileOffer {
                    path: file.path.clone(), bytes: file.bytes, sha256,
                }).collect(),
                RECEIVE_LIMITS,
            ).expect("validated paths and sizes are unchanged");
            let Ok(grant) = approve_manifest(&state, manifest).await else {
                state.receiver.revoke().await;
                *pairing = Pairing::Cancelled(presented);
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            };
            let response = Json(TransferGrant { grant: &grant }).into_response();
            *pairing = Pairing::Approved { ticket: presented, grant, prepared: true };
            response
        }
        Pairing::Approved { ticket, grant, prepared: true } if bool::from(ticket.ct_eq(&presented)) => {
            let session = state.receiver.state.read().await;
            let matches = session.approval.approved(REQUEST_ID)
                .is_some_and(|manifest| manifest.files().iter().map(|file| file.sha256).eq(hashes));
            if matches {
                Json(TransferGrant { grant }).into_response()
            } else {
                StatusCode::CONFLICT.into_response()
            }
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

async fn cancel_receive(State(state): State<Arc<LanState>>, headers: axum::http::HeaderMap) -> StatusCode {
    end_receive_batch(&state, &headers, false).await
}

async fn complete_receive(State(state): State<Arc<LanState>>, headers: axum::http::HeaderMap) -> StatusCode {
    end_receive_batch(&state, &headers, true).await
}

async fn end_receive_batch(state: &LanState, headers: &axum::http::HeaderMap, completed: bool) -> StatusCode {
    let Some(presented) = headers.get(AUTHORIZATION).and_then(decode_bearer) else {
        return StatusCode::UNAUTHORIZED;
    };
    let mut pairing = state.pairing.lock().await;
    match &*pairing {
        Pairing::Pending { ticket, .. } | Pairing::Preparing { ticket, .. } | Pairing::Approved { ticket, .. }
            if bool::from(ticket.ct_eq(&presented)) => {}
        Pairing::DeviceApproved { last: Some(last) } if bool::from(last.ticket.ct_eq(&presented)) => {
            return if !completed || last.completed { StatusCode::NO_CONTENT } else { StatusCode::GONE };
        }
        Pairing::Cancelled(ticket) if !completed && bool::from(ticket.ct_eq(&presented)) => {
            return StatusCode::NO_CONTENT;
        }
        _ => return StatusCode::UNAUTHORIZED,
    }

    let mut saved = match &state.output {
        Some(output) => Some(output.saved.lock().await),
        None => None,
    };
    if completed {
        let session = state.receiver.state.read().await;
        let expected = session.approval.approved(REQUEST_ID).map(|manifest| manifest.files().len());
        if !saved.as_ref().zip(expected).is_some_and(|(saved, expected)| saved.len() == expected) {
            return StatusCode::CONFLICT;
        }
    }
    state.receiver.revoke().await;
    *pairing = if state.approved_device.get().is_some() {
        Pairing::DeviceApproved { last: Some(RetiredBatch { ticket: presented, completed }) }
    } else {
        Pairing::Cancelled(presented)
    };
    if let Some(saved) = saved.as_mut() {
        saved.clear();
    }
    if let Some(output) = &state.output {
        output.count.store(0, Ordering::Release);
    }
    // The grant is already revoked. A later join retries any interrupted cleanup.
    let _ = clear_receive_batch(&state.receive_staging).await;
    StatusCode::NO_CONTENT
}

// Keep the directory handles used by staged reads. Clean their contents only
// after the former grant has been revoked and admitted requests have drained.
async fn clear_receive_batch(staging: &Path) -> io::Result<()> {
    for name in ["storage", "state", "locks"] {
        let mut entries = tokio::fs::read_dir(staging.join(name)).await?;
        while let Some(entry) = entries.next_entry().await? {
            tokio::fs::remove_file(entry.path()).await?;
        }
    }
    Ok(())
}

async fn finish(
    State(state): State<Arc<LanState>>,
    RoutePath(file): RoutePath<usize>,
    headers: axum::http::HeaderMap,
) -> Response {
    let Some(output) = &state.output else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut saved = output.saved.lock().await;
    if !state.receiver.authorized(headers.get(AUTHORIZATION)).await {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Some(receipt) = state.receiver.approved_receipt(REQUEST_ID, file).await else {
        return StatusCode::NOT_FOUND.into_response();
    };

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
                io::ErrorKind::StorageFull => StatusCode::INSUFFICIENT_STORAGE,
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

        let denied = http(address, "GET", "/api/archive?ticket=wrong", &[], b"").await;
        assert!(denied.starts_with("HTTP/1.1 401"));
        let archive = reqwest::Client::builder().no_proxy().build().unwrap()
            .get(format!("http://{address}/api/archive?ticket={ticket}")).send().await.unwrap();
        assert_eq!(archive.status(), StatusCode::OK);
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(archive.bytes().await.unwrap())).unwrap();
        let mut snapshot = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("sample.heic").unwrap(), &mut snapshot).unwrap();
        assert_eq!(snapshot, "original-image");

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
    #[ignore = "requires a temporary volume with less than 128 GiB available"]
    async fn full_destination_rejects_manifest_before_upload() {
        let mount = std::env::var_os("QRDROP_FULL_DISK_MOUNT").expect("temporary volume");
        let root = tempfile::tempdir_in(mount).unwrap();
        // No payload is created. The largest permitted batch requires two copies
        // while staging and publishing on the same volume.
        assert!(fs2::available_space(root.path()).unwrap() < 2 * RECEIVE_LIMITS.bytes_per_transfer);
        let server = LanReceiver::bind(
            Ipv4Addr::LOCALHOST, root.path(), true, None, Some(root.path()), true,
        ).await.unwrap();
        let address = server.address();
        let qr = server.qr_url().await.unwrap();
        let auth = format!("Bearer {}", qr.split_once("#join=").unwrap().1);
        let headers = [("Authorization", auth.as_str()), ("Content-Type", "application/json")];
        let files = ["one.bin", "two.bin"].map(|path|
            serde_json::json!({"path": path, "bytes": RECEIVE_LIMITS.bytes_per_file}));
        let rejected = http(address, "POST", "/api/join", &headers, &serde_json::to_vec(&files).unwrap()).await;
        assert!(rejected.starts_with("HTTP/1.1 507"));
        assert!(server.pending().await.is_none());
        assert!(server.active_batch_size().await.is_none());
        let small = http(address, "POST", "/api/join", &headers, br#"[{"path":"small.bin","bytes":1}]"#).await;
        assert!(small.starts_with("HTTP/1.1 201"));
        server.disable().await.unwrap();
    }

    #[tokio::test]
    async fn metadata_approval_gates_and_pins_prepared_hashes() {
        let root = tempfile::tempdir().unwrap();
        let server = LanReceiver::bind(
            Ipv4Addr::LOCALHOST, root.path(), true, None, Some(root.path()), true,
        ).await.unwrap();
        let address = server.address();
        let qr = server.qr_url().await.unwrap();
        let join_auth = format!("Bearer {}", qr.split_once("#join=").unwrap().1);
        let joined = http(address, "POST", "/api/join", &[
            ("Authorization", &join_auth), ("Content-Type", "application/json"),
        ], br#"[{"path":"photo.dng","bytes":8}]"#).await;
        assert!(joined.starts_with("HTTP/1.1 201"));
        assert_eq!(server.pending().await.unwrap().files, [("photo.dng".into(), 8)]);
        let auth = format!("Bearer {}", response_body(&joined)["ticket"].as_str().unwrap());
        let headers = [("Authorization", auth.as_str()), ("Content-Type", "application/json")];
        let sha256: [u8; 32] = Sha256::digest(b"original").into();
        let hashes = serde_json::to_vec(&[sha256]).unwrap();

        let before_approval = http(address, "POST", "/api/prepare", &headers, &hashes).await;
        assert!(before_approval.starts_with("HTTP/1.1 401"));
        server.approve().await.unwrap();
        let status = http(address, "GET", "/api/status", &headers, b"").await;
        assert!(status.starts_with("HTTP/1.1 204"));
        assert!(server.receive_progress().await.is_none());
        let wrong_count = http(address, "POST", "/api/prepare", &headers, b"[]").await;
        assert!(wrong_count.starts_with("HTTP/1.1 422"));
        let prepared = http(address, "POST", "/api/prepare", &headers, &hashes).await;
        assert!(prepared.starts_with("HTTP/1.1 200"));
        let retry = http(address, "POST", "/api/prepare", &headers, &hashes).await;
        assert_eq!(response_body(&prepared), response_body(&retry));
        let different = serde_json::to_vec(&[[0_u8; 32]]).unwrap();
        let conflict = http(address, "POST", "/api/prepare", &headers, &different).await;
        assert!(conflict.starts_with("HTTP/1.1 409"));
        assert_eq!(server.receive_progress().await, Some((0, 8)));
        assert!(!root.path().join("photo.dng").exists());
        server.disable().await.unwrap();
    }

    #[tokio::test]
    async fn device_rejection_or_expiry_requires_a_new_qr() {
        for expired in [false, true] {
            let root = tempfile::tempdir().unwrap();
            let server = LanReceiver::bind(
                Ipv4Addr::LOCALHOST, root.path(), true, None, None, true,
            ).await.unwrap();
            let address = server.address();
            let qr = server.qr_url().await.unwrap();
            let auth = format!("Bearer {}", qr.split_once("#join=").unwrap().1);
            let pair = http(address, "POST", "/api/pair", &[("Authorization", &auth)], b"").await;
            assert!(pair.starts_with("HTTP/1.1 201"));
            let ticket = format!("Bearer {}", response_body(&pair)["ticket"].as_str().unwrap());
            let status = http(address, "GET", "/api/pair/status", &[("Authorization", &ticket)], b"").await;
            assert!(status.starts_with("HTTP/1.1 202"));
            if expired {
                let mut pairing = server.state.pairing.lock().await;
                let Pairing::DevicePending(device) = &mut *pairing else { panic!("missing device request") };
                device.expires = Instant::now();
            } else {
                assert!(server.decide_device(false).await);
            }
            assert!(!server.decide_device(true).await);
            assert!(server.should_renew_receive().await);
            let join = http(address, "POST", "/api/join", &[
                ("Authorization", &ticket), ("Content-Type", "application/json"),
            ], br#"[{"path":"photo.dng","bytes":8}]"#).await;
            assert!(join.starts_with("HTTP/1.1 401"));
            assert!(server.pending().await.is_none());
            server.disable().await.unwrap();
        }
    }

    #[tokio::test]
    async fn two_phones_pair_transfer_and_disable_over_actual_tcp() {
        let root = tempfile::tempdir().unwrap();
        let destination = root.path().join("received");
        std::fs::create_dir(&destination).unwrap();
        let web = WebAssets { module: b"export default function() {}", wasm: b"test asset" };
        let server = LanReceiver::bind(
            Ipv4Addr::LOCALHOST,
            root.path(),
            true,
            Some(web),
            Some(&destination),
            true,
        ).await.unwrap();
        let address = server.address();
        let page = http(address, "GET", "/", &[], b"").await;
        assert!(page.contains("Gửi tệp đến máy tính"));
        let wasm = http(address, "GET", "/assets/qrdrop_web_bg.wasm", &[], b"").await;
        assert!(wasm.contains("content-type: application/wasm"));
        assert!(server.invite_second_phone(root.path(), web).await.unwrap().is_none());
        let first_auth = pair_phone(&server).await;
        let second = server.invite_second_phone(root.path(), web).await.unwrap().unwrap();
        assert_ne!(server.address(), second.address());
        let second_auth = pair_phone(&second).await;
        assert!(server.decide_device(true).await);
        assert!(matches!(second.device_approval().await, Some(DeviceApproval::Pending { .. })));
        assert!(second.decide_device(true).await);
        let active = tokio::sync::Barrier::new(2);
        tokio::join!(
            transfer_file(&server, first_auth, &destination, "Album/first.dng", b"original", &active),
            transfer_file(&second, second_auth, &destination, "Album/second.dng", b"second!!", &active)
        );
        server.disable().await.unwrap();
        assert!(TcpStream::connect(address).await.is_err());
        assert!(matches!(second.device_approval().await, Some(DeviceApproval::Approved)));
        second.disable().await.unwrap();
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
        assert_eq!(std::fs::read_dir(destination.join("Album")).unwrap().count(), 2);
    }

    async fn pair_phone(server: &LanReceiver) -> (String, String) {
        let address = server.address();
        let qr = server.qr_url().await.unwrap();
        let secret = qr.split_once("#join=").unwrap().1;
        let join_auth = format!("Bearer {secret}");
        let manifest = br#"[{"path":"pending.dng","bytes":8}]"#.as_slice();
        let join_headers = [
            ("Authorization", join_auth.as_str()),
            ("Content-Type", "application/json"),
        ];
        let bypass = http(address, "POST", "/api/join", &join_headers, manifest).await;
        assert!(bypass.starts_with("HTTP/1.1 401"));
        let pair = http(address, "POST", "/api/pair", &join_headers, b"").await;
        assert!(pair.starts_with("HTTP/1.1 201"));
        assert!(http(address, "POST", "/api/pair", &join_headers, b"").await.starts_with("HTTP/1.1 401"));
        let device_auth = format!("Bearer {}", response_body(&pair)["ticket"].as_str().unwrap());
        let device_headers = [
            ("Authorization", device_auth.as_str()),
            ("Content-Type", "application/json"),
        ];
        let before_approval = http(address, "POST", "/api/join", &device_headers, manifest).await;
        assert!(before_approval.starts_with("HTTP/1.1 401"));
        assert!(server.pending().await.is_none());
        (join_auth, device_auth)
    }

    async fn transfer_file(
        server: &LanReceiver, (join_auth, device_auth): (String, String), directory: &Path,
        file: &str, payload: &[u8; 8], active: &tokio::sync::Barrier,
    ) {
        let address = server.address();
        let device_headers = [("Authorization", device_auth.as_str()), ("Content-Type", "application/json")];
        let sha256: [u8; 32] = Sha256::digest(payload).into();
        let manifest = serde_json::to_vec(&serde_json::json!([
            { "path": file, "bytes": 8, "sha256": sha256 }
        ])).unwrap();
        let joined = http(address, "POST", "/api/join", &device_headers, &manifest).await;
        assert!(joined.starts_with("HTTP/1.1 201"));
        let response = response_body(&joined);
        let ticket_auth = format!("Bearer {}", response["ticket"].as_str().unwrap());
        let replay = http(address, "POST", "/api/join", &device_headers, &manifest).await;
        assert!(replay.starts_with("HTTP/1.1 409"));
        assert!(server.qr_url().await.is_none());
        let status_headers = [("Authorization", ticket_auth.as_str())];
        assert_eq!(server.active_batch_size().await, Some(1));
        active.wait().await;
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
        assert!(!directory.join(file).exists());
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
            payload,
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
        let destination = directory.join(file);
        let saved = http(address, "POST", "/api/finish/0", &finish_headers, b"").await;
        assert!(saved.starts_with("HTTP/1.1 204"));
        let retry = http(address, "POST", "/api/finish/0", &finish_headers, b"").await;
        assert!(retry.starts_with("HTTP/1.1 204"));
        let saved = server.take_saved_files();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].path, file);
        assert_eq!(saved[0].bytes, 8);
        assert_eq!(std::fs::read(&destination).unwrap(), payload);
        let denied = http(address, "POST", "/api/cancel", &[("Authorization", &join_auth)], b"").await;
        assert!(denied.starts_with("HTTP/1.1 401"));
        for _ in 0..2 {
            let completed = http(address, "POST", "/api/complete", &status_headers, b"").await;
            assert!(completed.starts_with("HTTP/1.1 204"));
        }
        let retired = http(address, "GET", "/api/status", &status_headers, b"").await;
        assert!(retired.starts_with("HTTP/1.1 208"));
        let revoked = http(address, "HEAD", path, &[("Authorization", &upload_auth), ("Tus-Resumable", "1.0.0")], b"").await;
        assert!(revoked.starts_with("HTTP/1.1 401"));
        assert_eq!(std::fs::read(&destination).unwrap(), payload);
    }
}

#[cfg(test)]
mod benchmark;

#[cfg(test)]
mod browser;
