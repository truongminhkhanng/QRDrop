use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

use directories::{ProjectDirs, UserDirs};

pub struct Settings {
    path: Option<PathBuf>,
}

impl Settings {
    pub fn open() -> Self {
        let path = ProjectDirs::from("com", "QRDrop", "QRDrop V2")
            .map(|dirs| dirs.config_dir().join("receive-folder.json"));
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
        let parent = path.parent().unwrap();
        fs::create_dir_all(parent)?;
        let mut staged = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer(staged.as_file_mut(), &folder).map_err(io::Error::other)?;
        staged.flush()?;
        staged.as_file().sync_all()?;
        staged.persist(path).map_err(|error| error.error)?;
        Ok(folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
