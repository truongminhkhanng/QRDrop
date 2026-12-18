//! Verified, no-clobber publication of an assembled file.

use std::{ffi::OsString, io, path::{Component, Path}};

use axum::body::Bytes;
use cap_fs_ext::DirExt;
use cap_std::{ambient_authority, fs::Dir};
use futures_util::{StreamExt, TryStream, TryStreamExt};
use qrdrop_core::FileOffer;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncWriteExt, BufWriter};

#[cfg(test)]
pub(crate) mod timing {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Instant;
    pub(crate) static SOURCE: AtomicU64 = AtomicU64::new(0);
    pub(crate) static HASH: AtomicU64 = AtomicU64::new(0);
    pub(crate) static WRITE: AtomicU64 = AtomicU64::new(0);

    pub(super) fn record(counter: &AtomicU64, start: Instant) {
        counter.fetch_add(start.elapsed().as_nanos() as u64, Ordering::Relaxed);
    }
}

const WRITE_BUFFER_BYTES: usize = 512 * 1024;

pub(crate) struct Destination {
    dir: Dir,
    leaf: OsString,
}

impl Destination {
    pub(crate) fn trusted(path: &Path) -> io::Result<Self> {
        let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing destination directory"))?;
        let root = Dir::open_ambient_dir(parent, ambient_authority())?;
        Self::relative(&root, Path::new(path.file_name().ok_or_else(invalid_path)?))
    }

    pub(crate) fn relative(root: &Dir, path: &Path) -> io::Result<Self> {
        let mut dir = root.try_clone()?;
        if path.components().any(|component| !matches!(component, Component::Normal(_))) {
            return Err(invalid_path());
        }
        let leaf = path.file_name().ok_or_else(invalid_path)?.to_owned();
        let parent = path.parent().ok_or_else(invalid_path)?;
        for component in parent.components() {
            let name = component.as_os_str();
            match dir.create_dir(name) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
            dir = dir.open_dir_nofollow(name)?;
        }
        Ok(Self { dir, leaf })
    }
}

fn invalid_path() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "invalid receiving path")
}

/// Publish exactly the approved bytes to a destination path resolved by the
/// desktop. For sender-supplied relative paths, use a directory capability.
pub async fn publish_verified(
    source: impl TryStream<Ok = Bytes, Error = io::Error>,
    expected: &FileOffer,
    destination: &Path,
) -> io::Result<()> {
    publish_at(source, expected, Destination::trusted(destination)?).await
}

pub(crate) async fn publish_at(
    source: impl TryStream<Ok = Bytes, Error = io::Error>,
    expected: &FileOffer,
    destination: Destination,
) -> io::Result<()> {
    let staging = cap_tempfile::tempdir_in(&destination.dir)?;
    let file = staging.create("data")?.into_std();
    // Tus and HTTP streams can yield small frames. Batch them before handing
    // writes to Tokio's blocking filesystem pool.
    let mut writer = BufWriter::with_capacity(WRITE_BUFFER_BYTES, tokio::fs::File::from_std(file));
    let mut hash = Sha256::new();
    let mut remaining = expected.bytes;
    let mut source = std::pin::pin!(source.into_stream());
    loop {
        #[cfg(test)]
        let start = std::time::Instant::now();
        let result = source.next().await;
        #[cfg(test)]
        timing::record(&timing::SOURCE, start);
        let Some(result) = result else { break };
        let bytes = result?;
        remaining = remaining
            .checked_sub(bytes.len() as u64)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "file exceeds approved length"))?;
        #[cfg(test)]
        let start = std::time::Instant::now();
        hash.update(&bytes);
        #[cfg(test)]
        timing::record(&timing::HASH, start);
        #[cfg(test)]
        let start = std::time::Instant::now();
        writer.write_all(&bytes).await?;
        #[cfg(test)]
        timing::record(&timing::WRITE, start);
    }

    let hash: [u8; 32] = hash.finalize().into();
    if remaining != 0 || hash != expected.sha256 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file does not match the approved manifest",
        ));
    }
    #[cfg(test)]
    let start = std::time::Instant::now();
    writer.flush().await?;
    let writer = writer.into_inner();
    writer.sync_all().await?;
    #[cfg(test)]
    timing::record(&timing::WRITE, start);
    drop(writer);
    staging.hard_link("data", &destination.dir, &destination.leaf)?;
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

    #[cfg(target_os = "linux")]
    #[tokio::test]
    #[ignore = "requires the CI 4 MiB destination mount"]
    async fn full_destination_does_not_publish_partial_file() {
        let mount = std::env::var_os("QRDROP_FULL_DISK_MOUNT").expect("destination mount");
        let root = tempfile::tempdir_in(mount).unwrap();
        let destination = root.path().join("video.bin");
        let block = Bytes::from(vec![7; 1024 * 1024]);
        let blocks = 8;
        let mut digest = Sha256::new();
        for _ in 0..blocks {
            digest.update(&block);
        }
        let expected = FileOffer {
            path: "video.bin".into(),
            bytes: (block.len() * blocks) as u64,
            sha256: digest.finalize().into(),
        };
        let source = stream::iter((0..blocks).map(|_| Ok(block.clone())));
        let error = publish_verified(source, &expected, &destination).await.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::StorageFull);
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);

        let expected = FileOffer {
            path: "video.bin".into(),
            bytes: block.len() as u64,
            sha256: Sha256::digest(&block).into(),
        };
        publish_verified(stream::iter([Ok(block)]), &expected, &destination).await.unwrap();
        assert_eq!(std::fs::metadata(destination).unwrap().len(), expected.bytes);
    }
    #[cfg(unix)]
    #[tokio::test]
    async fn relative_destination_creates_folders_without_following_symlinks() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        symlink(outside.path(), root.path().join("linked")).unwrap();
        let dir = Dir::open_ambient_dir(root.path(), ambient_authority()).unwrap();
        assert!(Destination::relative(&dir, Path::new("linked/file")).is_err());
        assert!(Destination::relative(&dir, Path::new("../file")).is_err());
        let destination = Destination::relative(&dir, Path::new("Album/A/file")).unwrap();
        let expected = FileOffer { path: "Album/A/file".into(), bytes: 3, sha256: Sha256::digest(b"abc").into() };
        publish_at(stream::iter([Ok(Bytes::from_static(b"abc"))]), &expected, destination).await.unwrap();
        assert_eq!(std::fs::read(root.path().join("Album/A/file")).unwrap(), b"abc");
        assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
    }

}
