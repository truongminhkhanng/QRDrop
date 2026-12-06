//! Internal reads of completed Tus resources for SHA-256 verification.

use std::{io, path::Path, sync::Arc};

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
use futures_util::stream;
use tokio::{fs::File, io::AsyncReadExt};
use tus_protocol::{StateStore, state::file::FileStateStore};

const READ_BYTES: usize = 512 * 1024;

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
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    let file = staged.files.open_with(key, &options)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let metadata = file.metadata().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    if !metadata.is_file() || metadata.len() != upload.offset() {
        return Err(StatusCode::CONFLICT);
    }

    let length = metadata.len();
    let body = stream::try_unfold(
        (File::from_std(file.into_std()), length),
        |(mut file, remaining)| async move {
            if remaining == 0 {
                return Ok(None);
            }
            let mut block = vec![0; remaining.min(READ_BYTES as u64) as usize];
            let count = file.read(&mut block).await?;
            if count == 0 {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "staged chunk is incomplete"));
            }
            block.truncate(count);
            Ok(Some((block, (file, remaining - count as u64))))
        },
    );
    Ok(([(CONTENT_LENGTH, length.to_string())], Body::from_stream(body)).into_response())
}
