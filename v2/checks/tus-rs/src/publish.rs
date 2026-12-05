//! Verified, no-clobber publication of an assembled file.

use std::{io, path::Path};

use axum::body::Bytes;
use futures_util::{StreamExt, TryStream, TryStreamExt};
use qrdrop_core::FileOffer;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

/// Publish exactly the approved bytes using staging on the same filesystem.
/// The destination comes from the desktop's validated storage layer.
pub async fn publish_verified(
    source: impl TryStream<Ok = Bytes, Error = io::Error>,
    expected: &FileOffer,
    destination: &Path,
) -> io::Result<()> {
    let parent = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing destination directory"))?;

    let (file, staging) = tempfile::NamedTempFile::new_in(parent)?.into_parts();
    let mut writer = tokio::fs::File::from_std(file);
    let mut hash = Sha256::new();
    let mut remaining = expected.bytes;
    let mut source = std::pin::pin!(source.into_stream());
    while let Some(result) = source.next().await {
        let bytes = result?;
        remaining = remaining
            .checked_sub(bytes.len() as u64)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "file exceeds approved length"))?;
        hash.update(&bytes);
        writer.write_all(&bytes).await?;
    }

    let hash: [u8; 32] = hash.finalize().into();
    if remaining != 0 || hash != expected.sha256 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file does not match the approved manifest",
        ));
    }
    writer.flush().await?;
    writer.sync_all().await?;
    drop(writer);
    staging.persist_noclobber(destination).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::stream;

    #[tokio::test]
    async fn corrupt_data_stays_hidden_and_existing_files_are_not_replaced() {
        let root = tempfile::tempdir().unwrap();
        let destination = root.path().join("photo.heic");
        let expected = FileOffer {
            path: "photo.heic".into(),
            bytes: 3,
            sha256: Sha256::digest(b"abc").into(),
        };
        let corrupt = publish_verified(
            stream::iter([Ok(Bytes::from_static(b"abd"))]),
            &expected,
            &destination,
        ).await.unwrap_err();
        assert_eq!(corrupt.kind(), io::ErrorKind::InvalidData);
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);

        std::fs::write(&destination, b"existing").unwrap();
        let collision = publish_verified(
            stream::iter([Ok(Bytes::from_static(b"abc"))]),
            &expected,
            &destination,
        ).await.unwrap_err();
        assert_eq!(collision.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(destination).unwrap(), b"existing");
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    }
}
