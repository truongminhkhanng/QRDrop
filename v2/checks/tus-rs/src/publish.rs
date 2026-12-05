//! Verified, no-clobber publication of an assembled file.

use std::{
    io::{self, Read, Write},
    path::Path,
};

use qrdrop_core::FileOffer;
use sha2::{Digest, Sha256};

/// Publish exactly the approved bytes using a temporary file on the same
/// filesystem. The destination path comes from the desktop's storage layer,
/// which must own and validate the directory, including any parent folders.
/// Never pass an unvalidated sender path here.
pub fn publish_verified(
    mut source: impl Read,
    expected: &FileOffer,
    destination: &Path,
) -> io::Result<()> {
    let parent = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing destination directory"))?;

    let mut staging = tempfile::NamedTempFile::new_in(parent)?;
    let mut hash = Sha256::new();
    let mut remaining = expected.bytes;
    let mut buffer = [0; 64 * 1024];
    while remaining != 0 {
        let limit = usize::try_from(remaining.min(buffer.len() as u64)).unwrap();
        let count = source.read(&mut buffer[..limit])?;
        if count == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "file is incomplete"));
        }
        hash.update(&buffer[..count]);
        staging.write_all(&buffer[..count])?;
        remaining -= count as u64;
    }

    let hash: [u8; 32] = hash.finalize().into();
    if source.read(&mut buffer[..1])? != 0 || hash != expected.sha256 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "file does not match the approved manifest",
        ));
    }
    staging.as_file().sync_all()?;
    staging.persist_noclobber(destination).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_data_stays_hidden_and_existing_files_are_not_replaced() {
        let root = tempfile::tempdir().unwrap();
        let destination = root.path().join("photo.heic");
        let expected = FileOffer {
            path: "photo.heic".into(),
            bytes: 3,
            sha256: Sha256::digest(b"abc").into(),
        };
        let corrupt = publish_verified(&b"abd"[..], &expected, &destination).unwrap_err();
        assert_eq!(corrupt.kind(), io::ErrorKind::InvalidData);
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);

        publish_verified(&b"abc"[..], &expected, &destination).unwrap();
        let collision = publish_verified(&b"abc"[..], &expected, &destination).unwrap_err();
        assert_eq!(collision.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(destination).unwrap(), b"abc");
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    }
}
