use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use directories::{ProjectDirs, UserDirs};
use serde::{Deserialize, Serialize};

const HISTORY_LIMIT: usize = 20;

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowSize {
    Compact,
    #[default]
    Standard,
    Large,
}

impl WindowSize {
    pub const CHOICES: [Self; 3] = [Self::Compact, Self::Standard, Self::Large];

    pub fn label(self) -> &'static str {
        match self {
            Self::Compact => "Gọn",
            Self::Standard => "Vừa",
            Self::Large => "Rộng",
        }
    }

    pub fn dimensions(self) -> [f32; 2] {
        match self {
            Self::Compact => [560.0, 620.0],
            Self::Standard => [700.0, 700.0],
            Self::Large => [860.0, 760.0],
        }
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct RecentFile {
    pub path: String,
    pub bytes: u64,
}

/// The lock prevents a newly started app from removing another app's live
/// staging files. Only session directories in the app's cache are recovered.
pub struct StagingRoot {
    root: PathBuf,
    _lock: fs::File,
}

impl StagingRoot {
    pub fn open() -> io::Result<Self> {
        let staging = storage_dir(ProjectDirs::cache_dir, "staging", "staging-v2").ok_or_else(|| io::Error::new(
            io::ErrorKind::NotFound, "application cache directory is unavailable",
        ))?;
        Self::open_in(staging)
    }

    fn open_in(root: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&root)?;
        let lock = fs::File::options().read(true).write(true).create(true).truncate(false)
            .open(root.join(".active.lock"))?;
        lock.try_lock().map_err(io::Error::other)?;
        for entry in fs::read_dir(&root)? {
            let entry = entry?;
            if entry.file_type()?.is_dir()
                && entry.file_name().to_str().is_some_and(|name| name.starts_with(qrdrop_tus_rs_check::STAGING_SESSION_PREFIX))
            {
                // A stale directory that cannot be removed does not prevent
                // creating a new uniquely named session.
                let _ = fs::remove_dir_all(entry.path());
            }
        }
        Ok(Self { root, _lock: lock })
    }

    pub fn path(&self) -> &Path {
        &self.root
    }
}

fn storage_dir(base: fn(&ProjectDirs) -> &Path, name: &str, legacy_name: &str) -> Option<PathBuf> {
    let current = ProjectDirs::from("com", "QRDrop", "QRDrop")?;
    let previous = ProjectDirs::from("com", "QRDrop", "QRDrop V2")?;
    Some(existing_or_current(base(&current).join(name), base(&previous).join(legacy_name)))
}

fn existing_or_current(current: PathBuf, previous: PathBuf) -> PathBuf {
    // Reuse the existing settings or staging lock during an upgrade.
    if !current.is_dir() && previous.is_dir() { previous } else { current }
}

pub struct Settings {
    path: Option<PathBuf>,
}

impl Settings {
    pub fn open() -> Self {
        let path = storage_dir(ProjectDirs::config_dir, "", "")
            .map(|dir| dir.join("receive-folder.json"));
        Self { path }
    }

    pub fn default_folder(&self) -> Option<PathBuf> {
        self.path.as_deref()
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<PathBuf>(&bytes).ok())
            .filter(|folder| folder.is_absolute())
            .or_else(|| UserDirs::new()?.download_dir().filter(|path| path.is_dir()).map(Path::to_owned))
    }

    pub fn save_default_folder(&self, folder: &Path) -> io::Result<PathBuf> {
        let folder = folder.canonicalize()?;
        if !folder.is_dir() {
            return Err(io::Error::new(io::ErrorKind::NotADirectory, "selected path is not a directory"));
        }
        let path = self.path.as_deref().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "configuration directory is unavailable")
        })?;
        write_json(path, &folder)?;
        Ok(folder)
    }

    pub fn window_size(&self) -> WindowSize {
        self.path.as_ref()
            .and_then(|path| fs::read(path.with_file_name("window-size.json")).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub fn save_window_size(&self, size: WindowSize) -> io::Result<()> {
        let path = self.path.as_ref().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "configuration directory is unavailable")
        })?;
        write_json(&path.with_file_name("window-size.json"), &size)
    }

    pub fn recent_files(&self) -> Vec<RecentFile> {
        self.history_path()
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice::<Vec<RecentFile>>(&bytes).ok())
            .unwrap_or_default()
            .into_iter().take(HISTORY_LIMIT).collect()
    }

    pub fn record_files(&self, incoming: Vec<RecentFile>) -> io::Result<Vec<RecentFile>> {
        let history = self.recent_files();
        let recent: Vec<_> = incoming.into_iter().rev().chain(history).take(HISTORY_LIMIT).collect();
        let path = self.history_path().ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "configuration directory is unavailable")
        })?;
        write_json(&path, &recent)?;
        Ok(recent)
    }

    fn history_path(&self) -> Option<PathBuf> {
        Some(self.path.as_ref()?.with_file_name("recent-files.json"))
    }
}

fn write_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let parent = path.parent().unwrap();
    fs::create_dir_all(parent)?;
    let mut staged = tempfile::NamedTempFile::new_in(parent)?;
    serde_json::to_writer(staged.as_file_mut(), value).map_err(io::Error::other)?;
    staged.flush()?;
    staged.as_file().sync_all()?;
    staged.persist(path).map_err(|error| error.error)?;
    Ok(())

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_installs_use_current_paths_and_upgrades_reuse_existing_directories() {
        let root = tempfile::tempdir().unwrap();
        let current = root.path().join("QRDrop");
        let previous = root.path().join("QRDrop V2");
        let selected = || existing_or_current(current.clone(), previous.clone());
        assert_eq!(selected(), current);
        fs::create_dir(&previous).unwrap();
        assert_eq!(selected(), previous);
        fs::create_dir(&current).unwrap();
        assert_eq!(selected(), current);
    }

    #[test]
    fn window_size_is_restored_and_invalid_values_use_default() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("receive-folder.json");
        let settings = Settings { path: Some(path.clone()) };
        assert_eq!(settings.window_size(), WindowSize::Standard);
        settings.save_window_size(WindowSize::Large).unwrap();
        let reopened = Settings { path: Some(path) };
        assert_eq!(reopened.window_size(), WindowSize::Large);
        fs::write(root.path().join("window-size.json"), "\"unrecognized\"").unwrap();
        assert_eq!(reopened.window_size(), WindowSize::Standard);
    }

    #[test]
    fn selected_folder_is_restored_and_can_be_changed() {
        let home = tempfile::tempdir().unwrap();
        let first = home.path().join("Tệp đã nhận");
        let second = home.path().join("Downloads");
        fs::create_dir(&first).unwrap();
        fs::create_dir(&second).unwrap();
        let path = home.path().join("config/receive-folder.json");
        let settings = Settings { path: Some(path.clone()) };
        settings.save_default_folder(&first).unwrap();
        let restarted = Settings { path: Some(path) };
        assert_eq!(restarted.default_folder(), Some(first.canonicalize().unwrap()));
        restarted.save_default_folder(&second).unwrap();
        assert_eq!(settings.default_folder(), Some(second.canonicalize().unwrap()));
    }
    #[test]
    fn history_keeps_only_the_latest_successful_receipts() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("receive-folder.json");
        let settings = Settings { path: Some(path.clone()) };
        let incoming = (0..25).map(|index| RecentFile { path: format!("fixture-{index}"), bytes: 4 }).collect();
        assert_eq!(settings.record_files(incoming).unwrap().len(), 20);
        let restarted = Settings { path: Some(path) };
        assert_eq!(restarted.recent_files()[0].path, "fixture-24");
        assert_eq!(restarted.recent_files()[19].path, "fixture-5");
    }

    #[test]
    fn startup_recovers_its_own_stale_staging_only() {
        let root = tempfile::tempdir().unwrap();
        let staging = root.path().join("staging");
        let unrelated = staging.join("other-data");
        let stale = staging.join("qrdrop-session-test");
        fs::create_dir_all(&unrelated).unwrap();
        fs::create_dir(&stale).unwrap();
        fs::write(stale.join("partial"), b"test").unwrap();

        let live = StagingRoot::open_in(staging.clone()).unwrap();
        assert!(!stale.exists());
        assert!(unrelated.is_dir());
        fs::create_dir(&stale).unwrap();
        assert!(StagingRoot::open_in(staging).is_err());
        assert!(stale.is_dir());
        drop(live);
    }

}
