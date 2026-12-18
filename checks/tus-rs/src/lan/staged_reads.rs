//! Internal reads of completed Tus resources for SHA-256 verification.

use std::{io::{self, Read}, path::Path, sync::Arc};

use axum::{
    Router,
    body::Body,
    extract::{Path as RoutePath, State},
    http::{StatusCode, header::CONTENT_LENGTH},
    response::{IntoResponse, Response},
    routing::get,
};
use cap_fs_ext::{FollowSymlinks, OpenOptionsFollowExt};
use cap_std::{ambient_authority, fs::{Dir, OpenOptions}};
use qrdrop_core::BENCHMARK_CHUNK_SIZES;
use tus_protocol::{StateStore, state::file::FileStateStore};

struct StagedReads {
    files: Dir,
    states: FileStateStore,
}

pub(super) async fn router(staging: &Path) -> io::Result<Router> {
    let files = Dir::open_ambient_dir(staging.join("storage"), ambient_authority())?;
    let states = FileStateStore::new(staging.join("state")).await.map_err(io::Error::other)?;
    Ok(Router::new()
        .route("/files/{id}", get(read_completed))
        .with_state(Arc::new(StagedReads { files, states })))
}

async fn read_completed(
    State(staged): State<Arc<StagedReads>>,
    RoutePath(id): RoutePath<String>,
) -> Result<Response, StatusCode> {
    let upload = staged.states.get(&id).await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .filter(|state| state.is_complete())
        .ok_or(StatusCode::NOT_FOUND)?;
    let handle = upload.storage_handle().ok_or(StatusCode::NOT_FOUND)?;
    // This is FileStorage's generated key format at our pinned revision.
    // Only the Tus state store can supply the key for this upload ID.
    let key = handle.key();
    if !key.strip_suffix(".upload").is_some_and(|stem| {
        stem.len() == 32 && stem.bytes().all(|byte| byte.is_ascii_hexdigit())
    }) {
        return Err(StatusCode::INTERNAL_SERVER_ERROR);
    }
    let key = key.to_owned();
    let length = upload.offset();
    if length > u64::from(*BENCHMARK_CHUNK_SIZES.iter().max().unwrap()) {
        return Err(StatusCode::CONFLICT);
    }
    // Only internal, protocol-sized chunks reach this route. Read one into its
    // final buffer on the blocking pool, avoiding per-frame Tokio read/copy hops.
    let bytes = tokio::task::spawn_blocking(move || {
        let mut options = OpenOptions::new();
        options.read(true).follow(FollowSymlinks::No);
        let mut file = staged.files.open_with(&key, &options)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.len() != length {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "staged chunk length changed"));
        }
        let mut bytes = vec![0; length as usize];
        file.read_exact(&mut bytes)?;
        Ok(bytes)
    }).await.map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map_err(|_: io::Error| StatusCode::CONFLICT)?;
    Ok(([(CONTENT_LENGTH, length.to_string())], Body::from(bytes)).into_response())
}
