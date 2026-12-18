//! Temporary, explicitly shared files for browser streaming downloads.

use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    Json,
    body::Body,
    extract::{Path as RoutePath, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::stream;
use serde::{Deserialize, Serialize};
use qrdrop_core::{FileOffer, Manifest, ManifestLimits};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt},
    sync::Semaphore,
};

use crate::{GRANT_BYTES, decode_bearer, lan::LanState, random_secret, secret_text};

const SHARE_TTL: Duration = Duration::from_secs(30 * 60);
const TOTAL_SHARE_BYTES: u64 = 64 * 1024 * 1024 * 1024;
const BUFFER: usize = 64 * 1024;
const FILE_LIMIT: usize = 1000;

pub(crate) struct SharedDownload {
    secret: [u8; GRANT_BYTES],
    expires: Instant,
    files: Vec<Entry>,
    directory: tempfile::TempDir,
    active: Arc<Semaphore>,
}

#[derive(Serialize)]
struct Entry {
    name: String,
    bytes: u64,
    sha256: [u8; 32],
}

#[derive(Serialize)]
struct Listing<'a> {
    files: &'a [Entry],
}

#[derive(Deserialize)]
pub(crate) struct DownloadQuery {
    ticket: String,
}

impl SharedDownload {
    pub(crate) async fn stage(root: &std::path::Path, paths: Vec<PathBuf>) -> io::Result<Self> {
        let sources = collect_files(paths).await?;
        let directory = tempfile::tempdir_in(root)?;
        let mut files = Vec::with_capacity(sources.len());
        let mut total = 0_u64;
        let mut buffer = vec![0; BUFFER];
        for (index, (path, name)) in sources.into_iter().enumerate() {
            let listed = tokio::fs::symlink_metadata(&path).await?;
            if !listed.is_file() {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "select regular files"));
            }
            let mut source = File::open(&path).await?;
            let before = source.metadata().await?;
            if !before.is_file() || before.len() != listed.len() {
                return Err(file_changed());
            }
            total += before.len().min(TOTAL_SHARE_BYTES + 1);
            if total > TOTAL_SHARE_BYTES {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "share size limit exceeded"));
            }
            let mut staged = File::create(directory.path().join(index.to_string())).await?;
            let mut remaining = before.len();
            let mut hash = Sha256::new();
            while remaining > 0 {
                let limit = remaining.min(BUFFER as u64) as usize;
                let count = source.read(&mut buffer[..limit]).await?;
                if count == 0 {
                    return Err(file_changed());
                }
                hash.update(&buffer[..count]);
                staged.write_all(&buffer[..count]).await?;
                remaining -= count as u64;
            }
            if source.read(&mut buffer[..1]).await? != 0 || source.metadata().await?.modified()? != before.modified()? {
                return Err(file_changed());
            }
            staged.flush().await?;
            files.push(Entry { name, bytes: before.len(), sha256: hash.finalize().into() });
        }
        Manifest::validate(
            files.iter().map(|file| FileOffer {
                path: file.name.clone(), bytes: file.bytes, sha256: file.sha256,
            }).collect(),
            ManifestLimits {
                files: FILE_LIMIT,
                bytes_per_file: TOTAL_SHARE_BYTES,
                bytes_per_transfer: TOTAL_SHARE_BYTES,
                path_bytes: 1024,
            },
        ).map_err(|_| invalid_selection())?;
        Ok(Self {
            secret: random_secret().map_err(io::Error::other)?,
            expires: Instant::now() + SHARE_TTL,
            files,
            directory,
            active: Arc::new(Semaphore::new(4)),
        })
    }

    pub(crate) fn token(&self) -> String {
        secret_text(&self.secret)
    }

    pub(crate) fn is_live(&self) -> bool {
        Instant::now() < self.expires
    }

    fn accepts(&self, candidate: &[u8; GRANT_BYTES]) -> bool {
        self.is_live() && bool::from(self.secret.ct_eq(candidate))
    }
}

async fn collect_files(paths: Vec<PathBuf>) -> io::Result<Vec<(PathBuf, String)>> {
    if paths.is_empty() || paths.len() > FILE_LIMIT {
        return Err(invalid_selection());
    }
    let mut pending = paths
        .into_iter()
        .map(|path| {
            let name = file_name(&path)?.to_owned();
            Ok((path, name))
        })
        .collect::<io::Result<Vec<_>>>()?;
    let mut files = Vec::new();
    let mut scanned = 0;
    while let Some((path, name)) = pending.pop() {
        scanned += 1;
        if scanned > 4 * FILE_LIMIT || name.len() > 1024 {
            return Err(invalid_selection());
        }
        let meta = tokio::fs::symlink_metadata(&path).await?;
        if meta.is_dir() {
            let mut entries = tokio::fs::read_dir(&path).await?;
            while let Some(entry) = entries.next_entry().await? {
                if pending.len() + scanned >= 4 * FILE_LIMIT {
                    return Err(invalid_selection());
                }
                let child = entry.path();
                let child_name = format!("{name}/{}", file_name(&child)?);
                pending.push((child, child_name));
            }
        } else if meta.is_file() && files.len() < FILE_LIMIT {
            files.push((path, name));
        } else {
            return Err(invalid_selection());
        }
    }
    if files.is_empty() {
        return Err(invalid_selection());
    }
    files.sort_unstable_by(|left, right| left.1.cmp(&right.1));
    Ok(files)
}

fn file_name(path: &Path) -> io::Result<&str> {
    path.file_name().and_then(|name| name.to_str()).ok_or_else(invalid_selection)
}

fn invalid_selection() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "invalid file or folder selection")
}

fn file_changed() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "source file changed while staging")
}

pub(crate) async fn listing(State(state): State<Arc<LanState>>, headers: HeaderMap) -> Response {
    let Some(ticket) = headers.get(header::AUTHORIZATION).and_then(decode_bearer) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let share = state.share.read().await;
    match share.as_ref().filter(|share| share.accepts(&ticket)) {
        Some(share) => Json(Listing { files: &share.files }).into_response(),
        None => StatusCode::UNAUTHORIZED.into_response(),
    }
}

pub(crate) async fn download(
    State(state): State<Arc<LanState>>,
    RoutePath(index): RoutePath<usize>,
    Query(query): Query<DownloadQuery>,
    headers: HeaderMap,
) -> Response {
    let Some(share) = authorized_share(&state, &query).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Some(entry) = share.files.get(index) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(permit) = share.active.clone().try_acquire_owned() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };

    let requested = headers.get(header::RANGE);
    let range = match requested {
        Some(value) => value.to_str().ok().and_then(|range| byte_range(range, entry.bytes)),
        None => Some((0, entry.bytes)),
    };
    let Some((start, end)) = range else {
        return (StatusCode::RANGE_NOT_SATISFIABLE,
            [(header::CONTENT_RANGE, format!("bytes */{}", entry.bytes))]).into_response();
    };
    let Ok(mut file) = File::open(share.directory.path().join(index.to_string())).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if file.seek(std::io::SeekFrom::Start(start)).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    let mut response = Response::builder()
        .status(if requested.is_some() { StatusCode::PARTIAL_CONTENT } else { StatusCode::OK })
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CONTENT_DISPOSITION, disposition(entry.name.rsplit('/').next().unwrap_or(&entry.name)))
        .header(header::REFERRER_POLICY, "no-referrer")
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, end - start);
    if requested.is_some() {
        response = response.header(header::CONTENT_RANGE, format!("bytes {start}-{}/{}", end - 1, entry.bytes));
    }
    let cancellation = state.cancellation.subscribe();
    let body = stream::try_unfold(
        (file.take(end - start), end - start, share, permit, cancellation),
        |(mut file, remaining, share, permit, mut cancellation)| async move {
            if remaining == 0 {
                return Ok::<_, io::Error>(None);
            }
            let mut bytes = vec![0; remaining.min(BUFFER as u64) as usize];
            let count = tokio::select! {
                biased;
                _ = cancellation.wait_for(|stopped| *stopped) => {
                    return Err(io::Error::new(io::ErrorKind::Interrupted, "sharing stopped"));
                }
                result = file.read(&mut bytes) => result?,
            };
            if count == 0 {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "file is incomplete"));
            }
            bytes.truncate(count);
            Ok(Some((bytes, (file, remaining - count as u64, share, permit, cancellation))))
        },
    );
    response.body(Body::from_stream(body)).unwrap()
}

async fn authorized_share(state: &LanState, query: &DownloadQuery) -> Option<Arc<SharedDownload>> {
    let token = axum::http::HeaderValue::from_str(&format!("Bearer {}", query.ticket))
        .ok().as_ref().and_then(decode_bearer);
    let token = token?;
    state.share.read().await.as_ref().filter(|share| share.accepts(&token)).cloned()
}

// ZipWriter is synchronous. Backpressure from the HTTP body limits the producer
// to two queued blocks; dropping the body wakes it on a client disconnect.
struct ArchiveSink(tokio::sync::mpsc::Sender<Vec<u8>>);

impl io::Write for ArchiveSink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let count = bytes.len().min(BUFFER);
        self.0.blocking_send(bytes[..count].to_vec())
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "download closed"))?;
        Ok(count)
    }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

pub(crate) async fn archive(State(state): State<Arc<LanState>>, Query(query): Query<DownloadQuery>) -> Response {
    use io::Write;
    let Some(share) = authorized_share(&state, &query).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let Ok(permit) = share.active.clone().try_acquire_owned() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let (tx, rx) = tokio::sync::mpsc::channel(2);
    let cancel = state.cancellation.subscribe();
    let worker = tokio::task::spawn_blocking(move || -> io::Result<()> {
        let _permit = permit;
        let sink = io::BufWriter::with_capacity(BUFFER, ArchiveSink(tx));
        let mut zip = zip::ZipWriter::new_stream(sink);
        for (index, entry) in share.files.iter().enumerate() {
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored)
                .large_file(entry.bytes >= u32::MAX.into());
            zip.start_file(&entry.name, options)?;
            let mut file = std::fs::File::open(share.directory.path().join(index.to_string()))?;
            if io::copy(&mut file, &mut zip)? != entry.bytes {
                return Err(file_changed());
            }
        }
        zip.finish()?.flush()
    });
    let body = stream::try_unfold((rx, worker, cancel), |(mut rx, worker, mut cancel)| async move {
        let block = tokio::select! {
            biased;
            _ = cancel.wait_for(|stopped| *stopped) =>
                return Err(io::Error::new(io::ErrorKind::Interrupted, "sharing stopped")),
            block = rx.recv() => block,
        };
        match block {
            Some(block) => Ok(Some((block, (rx, worker, cancel)))),
            None => { worker.await.map_err(io::Error::other)??; Ok(None) }
        }
    });
    ([(header::CONTENT_TYPE, "application/zip"),
      (header::CONTENT_DISPOSITION, "attachment; filename=QRDrop.zip"),
      (header::REFERRER_POLICY, "no-referrer")], Body::from_stream(body)).into_response()
}

fn byte_range(header: &str, size: u64) -> Option<(u64, u64)> {
    let (first, last) = header.strip_prefix("bytes=")?.split_once('-')?;
    if size == 0 {
        return None;
    }
    if first.is_empty() {
        let suffix: u64 = last.parse().ok()?;
        return (suffix > 0).then(|| (size.saturating_sub(suffix), size));
    }
    let first: u64 = first.parse().ok()?;
    let end = if last.is_empty() { size } else { last.parse::<u64>().ok()?.saturating_add(1).min(size) };
    (first < end).then_some((first, end))
}

fn disposition(name: &str) -> String {
    use std::fmt::Write;
    let mut value = String::from("attachment; filename=\"download\"; filename*=UTF-8''");
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_') {
            value.push(char::from(byte));
        } else {
            let _ = write!(value, "%{byte:02X}");
        }
    }
    value
}
