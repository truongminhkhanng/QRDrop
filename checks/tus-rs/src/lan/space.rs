//! Check space for both the Tus chunks and the final verified copies.
use std::{io, path::Path};
use axum::http::StatusCode;
use cap_fs_ext::MetadataExt;
use cap_std::{ambient_authority, fs::Dir};

use super::LanState;

struct Volume {
    device: u64,
    available: u64,
}

impl Volume {
    fn probe(path: &Path, dir: &Dir) -> io::Result<Self> {
        Ok(Self { device: dir.dir_metadata()?.dev(), available: fs2::available_space(path)? })
    }
}

fn fits(bytes: u64, staging: &Volume, output: Option<&Volume>) -> bool {
    if staging.available < bytes { return false; }
    match output {
        None => true,
        Some(dest) if dest.device == staging.device =>
            staging.available.min(dest.available) / 2 >= bytes,
        Some(dest) => dest.available >= bytes,
    }
}

pub(super) async fn preflight(state: &LanState, bytes: u64) -> Result<(), StatusCode> {
    let staging = state.receive_staging.clone();
    let output = state.output.as_ref().map(|output| {
        Ok::<_, io::Error>((output.path.clone(), output.directory.try_clone()?))
    }).transpose().map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let enough = tokio::task::spawn_blocking(move || -> io::Result<bool> {
        let dir = Dir::open_ambient_dir(&staging, ambient_authority())?;
        let staging = Volume::probe(&staging, &dir)?;
        let dest = output.map(|(path, dir)| Volume::probe(&path, &dir)).transpose()?;
        Ok(fits(bytes, &staging, dest.as_ref()))
    }).await.ok().and_then(Result::ok).ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
    if enough { Ok(()) } else { Err(StatusCode::INSUFFICIENT_STORAGE) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reserves_both_copies_on_their_respective_volumes() {
        let temp = Volume { device: 1, available: 100 };
        let mut dest = Volume { device: 2, available: 75 };
        assert!(fits(75, &temp, Some(&dest)));
        assert!(!fits(76, &temp, Some(&dest)));
        assert!(!fits(76, &dest, Some(&temp)));
        dest.device = 1;
        assert!(fits(37, &temp, Some(&dest)));
        assert!(!fits(38, &temp, Some(&dest)));
        assert!(!fits(u64::MAX, &temp, Some(&temp)));
    }
}
