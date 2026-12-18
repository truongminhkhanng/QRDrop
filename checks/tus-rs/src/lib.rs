//! Receiver-side admission for a single QRDrop upload session.

use std::{collections::HashMap, io, num::{NonZeroU32, NonZeroUsize}, path::Path, sync::Arc, time::Duration};

use axum::{
    Router,
    body::Body,
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header::{AUTHORIZATION, LOCATION}},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use futures_util::{StreamExt, TryStreamExt, stream};
use qrdrop_core::{Approval, ApprovalError, BENCHMARK_CHUNK_SIZES, BENCHMARK_CONCURRENCY, ChunkLayout, MIB, Manifest};
use subtle::ConstantTimeEq;
use tokio::sync::{Mutex, RwLock, Semaphore};
use tower::ServiceExt;

mod download;
mod lan;
mod peer;
mod publish;

pub use lan::{DeviceApproval, LanReceiver, NearbyAccess, PendingManifest, STAGING_SESSION_PREFIX, SavedFile, WebAssets};
pub use peer::PeerShare;
pub use publish::publish_verified;
use publish::{Destination, publish_at};

const GRANT_BYTES: usize = 32;
const CHUNK_BYTES: NonZeroU32 = NonZeroU32::new(2 * MIB).unwrap();

#[derive(Clone, Copy, Debug)]
pub struct TransferProfile {
    chunk_bytes: NonZeroU32,
    concurrency: NonZeroUsize,
}

impl TransferProfile {
    pub fn new(chunk_bytes: u32, concurrency: usize) -> Option<Self> {
        if !BENCHMARK_CHUNK_SIZES.contains(&chunk_bytes) || !BENCHMARK_CONCURRENCY.contains(&concurrency) {
            return None;
        }
        Some(Self {
            chunk_bytes: NonZeroU32::new(chunk_bytes)?,
            concurrency: NonZeroUsize::new(concurrency)?,
        })
    }
}

impl Default for TransferProfile {
    fn default() -> Self {
        Self { chunk_bytes: CHUNK_BYTES, concurrency: NonZeroUsize::new(4).unwrap() }
    }
}

#[derive(Default)]
struct Uploads {
    by_chunk: HashMap<(usize, u64), HeaderValue>,
    by_path: HashMap<String, ChunkProgress>,
    received_bytes: u64,
}

struct ChunkProgress {
    size: u64,
    offset: u64,
}

pub struct Receiver {
    state: RwLock<Session>,
    requests: Semaphore,
    parallel_chunks: usize,
    chunk_bytes: NonZeroU32,
    uploads: Mutex<Uploads>,
}

#[derive(Default)]
struct Session {
    approval: Approval,
    grant: Option<([u8; GRANT_BYTES], u64)>,
}

#[derive(Debug)]
pub enum GrantError {
    Randomness(getrandom::Error),
    Approval(ApprovalError),
}

impl Receiver {
    pub fn new(concurrency: NonZeroUsize) -> Self {
        Self::with_profile(TransferProfile { chunk_bytes: CHUNK_BYTES, concurrency })
    }

    pub fn with_profile(profile: TransferProfile) -> Self {
        let parallel_chunks = profile.concurrency.get().min(16);
        Self {
            state: RwLock::default(),
            requests: Semaphore::new(parallel_chunks),
            parallel_chunks,
            chunk_bytes: profile.chunk_bytes,
            uploads: Mutex::default(),
        }
    }

    /// Wrap the session-owned Tus router. Construct a separate storage
    /// namespace for each session before attaching this router.
    pub fn protect(self: &Arc<Self>, uploads: Router) -> Router {
        uploads.layer(middleware::from_fn_with_state(self.clone(), admit))
    }

    /// Called by the QR join endpoint after consuming its join credential.
    pub async fn submit(
        &self,
        request: u64,
        now: Duration,
        manifest: Manifest,
    ) -> Result<(), ApprovalError> {
        self.state
            .write()
            .await
            .approval
            .submit(request, now, manifest)
    }

    /// Called from the desktop confirmation path. The join endpoint may
    /// deliver the result only to the authenticated submitter.
    pub async fn approve(&self, request: u64, now: Duration) -> Result<String, GrantError> {
        let secret = random_secret().map_err(GrantError::Randomness)?;

        let mut state = self.state.write().await;
        state
            .approval
            .approve(request, now)
            .map_err(GrantError::Approval)?;
        state.grant = Some((secret, request));
        Ok(secret_text(&secret))
    }

    async fn authorize_manifest(
        &self,
        request: u64,
        now: Duration,
        manifest: Manifest,
    ) -> Result<String, GrantError> {
        let secret = random_secret().map_err(GrantError::Randomness)?;
        let mut state = self.state.write().await;
        state.approval.submit(request, now, manifest).map_err(GrantError::Approval)?;
        state.approval.approve(request, now).map_err(GrantError::Approval)?;
        state.grant = Some((secret, request));
        Ok(secret_text(&secret))
    }

    async fn authorized(&self, header: Option<&HeaderValue>) -> bool {
        let Some(presented) = header.and_then(decode_bearer) else {
            return false;
        };
        let session = self.state.read().await;
        session.grant.as_ref().is_some_and(|(secret, request)| {
            bool::from(secret.ct_eq(&presented)) && session.approval.approved(*request).is_some()
        })
    }

    async fn approved_receipt(&self, request: u64, file: usize) -> Option<SavedFile> {
        let session = self.state.read().await;
        let file = session.approval.approved(request)?.files().get(file)?;
        Some(SavedFile { path: file.path.clone(), bytes: file.bytes })
    }

    /// Complete one approved file by reading its registered Tus resources in
    /// manifest order. This is a receiver-internal operation.
    ///
    /// Use the unwrapped Tus router for this session and a destination from
    /// the validated local storage layer. Never mount this router publicly.
    pub async fn finish_file(
        &self,
        request: u64,
        file: usize,
        uploads: &Router,
        destination: &Path,
    ) -> io::Result<()> {
        self.finish_at(request, file, uploads, Destination::trusted(destination)?).await
    }

    async fn finish_at(
        &self,
        request: u64,
        file: usize,
        uploads: &Router,
        destination: Destination,
    ) -> io::Result<()> {
        let _permit = self.requests.try_acquire().map_err(|_| {
            io::Error::new(io::ErrorKind::WouldBlock, "receiver is busy")
        })?;
        let session = self.state.read().await;
        let manifest = session.approval.approved(request).ok_or_else(|| {
            io::Error::new(io::ErrorKind::PermissionDenied, "session is not approved")
        })?;
        let expected = manifest.files().get(file).ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "file is not in the approved manifest")
        })?;

        let layout = ChunkLayout::new(expected.bytes, self.chunk_bytes);
        let locations = {
            let registered = self.uploads.lock().await;
            (0..layout.count())
                .map(|chunk| {
                    registered.by_chunk.get(&(file, chunk)).cloned().ok_or_else(|| {
                        io::Error::new(io::ErrorKind::UnexpectedEof, "upload chunk is missing")
                    })
                })
                .collect::<io::Result<Vec<_>>>()?
        };
        let uploads = uploads.clone();
        let contents = stream::iter(locations.into_iter().enumerate())
            .map(move |(index, location)| {
                let uploads = uploads.clone();
                async move {
                    let range = layout.range(index as u64).unwrap();
                    let request = Request::builder()
                        .method(Method::GET)
                        .uri(location.to_str().map_err(io::Error::other)?)
                        .header("tus-resumable", "1.0.0")
                        .body(Body::empty())
                        .map_err(io::Error::other)?;
                    let response = uploads.clone().oneshot(request).await.unwrap();
                    let length = numeric_header::<u64>(response.headers(), "content-length");
                    if response.status() != StatusCode::OK || length != Some(range.end - range.start) {
                        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "upload chunk is incomplete"));
                    }
                    Ok(response.into_body().into_data_stream().map_err(io::Error::other))
                }
            })
            .buffered(2)
            .try_flatten();
        let result = publish_at(contents, expected, destination).await;
        drop(session);
        result
    }

    /// Stop new operations and wait for already admitted operations to return.
    pub async fn revoke(&self) {
        let mut state = self.state.write().await;
        state.approval.revoke();
        state.grant = None;
        *self.uploads.lock().await = Uploads::default();
    }

    async fn reset_batch(&self) {
        let mut state = self.state.write().await;
        *state = Session::default();
        *self.uploads.lock().await = Uploads::default();
    }
}

fn random_secret() -> Result<[u8; GRANT_BYTES], getrandom::Error> {
    let mut secret = [0; GRANT_BYTES];
    getrandom::fill(&mut secret)?;
    Ok(secret)
}

fn secret_text(secret: &[u8; GRANT_BYTES]) -> String {
    URL_SAFE_NO_PAD.encode(secret)
}

fn decode_bearer(header: &HeaderValue) -> Option<[u8; GRANT_BYTES]> {
    let mut secret = [0; GRANT_BYTES];
    let value = header.as_bytes().strip_prefix(b"Bearer ")?;
    let length = URL_SAFE_NO_PAD.decode_slice(value, &mut secret).ok()?;
    (length == GRANT_BYTES).then_some(secret)
}

async fn admit(
    State(receiver): State<Arc<Receiver>>,
    request: Request,
    next: Next,
) -> Response {
    let Some(presented) = request.headers().get(AUTHORIZATION).and_then(decode_bearer) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };

    let Ok(_permit) = receiver.requests.try_acquire() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let session = receiver.state.read().await;
    let Some((secret, request_id)) = &session.grant else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if !bool::from(secret.ct_eq(&presented)) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Some(manifest) = session.approval.approved(*request_id) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };

    // Keep the session read lock through the operation so revocation drains
    // admitted writes before the owner can remove the staging directory.
    let response = match *request.method() {
        Method::POST => create_chunk(&receiver, manifest, request, next).await,
        Method::HEAD | Method::PATCH => access_chunk(&receiver, request, next).await,
        _ => StatusCode::METHOD_NOT_ALLOWED.into_response(),
    };
    drop(session);
    response
}

fn numeric_header<T: std::str::FromStr>(headers: &HeaderMap, name: &'static str) -> Option<T> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?.parse().ok()?;
    values.next().is_none().then_some(value)
}

async fn create_chunk(
    receiver: &Receiver,
    manifest: &Manifest,
    mut request: Request,
    next: Next,
) -> Response {
    if request.uri().path() != "/files" || request.uri().query().is_some() {
        return StatusCode::NOT_FOUND.into_response();
    }

    let headers = request.headers();
    let (Some(file), Some(chunk)) = (
        numeric_header::<usize>(headers, "qrdrop-file"),
        numeric_header::<u64>(headers, "qrdrop-chunk"),
    ) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let Some(range) = manifest
        .files()
        .get(file)
        .and_then(|file| ChunkLayout::new(file.bytes, receiver.chunk_bytes).range(chunk))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let size = range.end - range.start;
    if numeric_header::<u64>(headers, "upload-length") != Some(size)
        || ["upload-concat", "upload-defer-length", "upload-metadata", "upload-checksum"]
            .iter()
            .any(|header| headers.contains_key(*header))
    {
        return StatusCode::BAD_REQUEST.into_response();
    }

    // This control request never forwards a body. Serialize only creation so
    // retries return the same Location, while PATCH operations run in parallel.
    *request.body_mut() = Body::empty();
    let mut uploads = receiver.uploads.lock().await;
    if let Some(location) = uploads.by_chunk.get(&(file, chunk)) {
        return (
            StatusCode::CREATED,
            [(LOCATION, location.clone()), (axum::http::HeaderName::from_static("tus-resumable"), HeaderValue::from_static("1.0.0"))],
        )
            .into_response();
    }

    let response = next.run(request).await;
    if response.status() != StatusCode::CREATED {
        return response;
    }
    let Some(location) = response.headers().get(LOCATION) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let Some(uri) = location.to_str().ok().and_then(|value| value.parse::<Uri>().ok()) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let path = uri.path();
    if !path
        .strip_prefix("/files/")
        .is_some_and(|id| !id.is_empty() && !id.contains('/'))
    {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    let Ok(relative_location) = HeaderValue::from_str(path) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    uploads.by_path.insert(path.to_owned(), ChunkProgress { size, offset: 0 });
    uploads.by_chunk.insert((file, chunk), relative_location.clone());
    let mut response = response;
    response.headers_mut().insert(LOCATION, relative_location);
    // Advertise zero only for a newly created chunk. A replay must read
    // the current offset because a previous PATCH may already have landed.
    response.headers_mut().insert("upload-offset", HeaderValue::from_static("0"));
    response
}

async fn access_chunk(receiver: &Receiver, request: Request, next: Next) -> Response {
    if request.uri().query().is_some() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let progress_path = (request.method() == Method::PATCH).then(|| request.uri().path().to_owned());
    let size = {
        let uploads = receiver.uploads.lock().await;
        uploads.by_path.get(request.uri().path()).map(|chunk| chunk.size)
    };
    let Some(size) = size else {
        return StatusCode::NOT_FOUND.into_response();
    };

    if request.method() == Method::PATCH {
        let headers = request.headers();
        let sha256 = headers
            .get("upload-checksum")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("sha256 "));
        if !sha256.is_some_and(|value| value.len() == 44)
            || !numeric_header::<u64>(headers, "upload-offset").is_some_and(|offset| offset < size)
            || headers.contains_key("upload-length")
            || headers.contains_key("upload-defer-length")
            || headers.contains_key("upload-concat")
        {
            return StatusCode::BAD_REQUEST.into_response();
        }
    }
    let response = next.run(request).await;
    if let Some(path) = progress_path
        && response.status() == StatusCode::NO_CONTENT
        && let Some(offset) = numeric_header::<u64>(response.headers(), "upload-offset")
    {
        let mut uploads = receiver.uploads.lock().await;
        if let Some(chunk) = uploads.by_path.get_mut(&path)
            && offset > chunk.offset && offset <= chunk.size
        {
            let delta = offset - chunk.offset;
            chunk.offset = offset;
            uploads.received_bytes += delta;
        }
    }
    response
}
