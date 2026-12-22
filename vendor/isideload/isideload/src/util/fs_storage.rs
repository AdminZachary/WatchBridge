use std::path::{Path, PathBuf};

use rootcause::prelude::*;

use crate::util::storage::SideloadingStorage;

pub struct FsStorage {
    path: PathBuf,
}

impl FsStorage {
    pub fn new(path: PathBuf) -> Self {
        FsStorage { path }
    }
}

impl Default for FsStorage {
    fn default() -> Self {
        Self::new(PathBuf::from("."))
    }
}

impl SideloadingStorage for FsStorage {
    fn store_data(&self, key: &str, data: &[u8]) -> Result<(), Report> {
        let path = self.path.join(key);
        let parent = path.parent().unwrap_or(Path::new("."));
        isideload_vfs::fs::create_dir_all(parent).context("Failed to create storage directory")?;
        isideload_vfs::fs::write(&path, data).context("Failed to write data to file")?;

        Ok(())
    }

    fn retrieve_data(&self, key: &str) -> Result<Option<Vec<u8>>, Report> {
        let path = self.path.join(key);
        match isideload_vfs::fs::read(&path) {
            Ok(data) => Ok(Some(data)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(report!(e).context("Failed to read data from file").into()),
        }
    }

    fn delete_if_present(&self, key: &str) -> Result<bool, Report> {
        // The reset command only needs a single entry in the storage directory.
        if Path::new(key).file_name() != Some(std::ffi::OsStr::new(key)) {
            bail!("Expected a single storage key");
        }
        match isideload_vfs::fs::remove_file(self.path.join(key)) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(report!(e).context("Failed to delete stored file").into()),
        }
    }

    fn store(&self, key: &str, value: &str) -> Result<(), Report> {
        self.store_data(key, value.as_bytes())
    }

    fn retrieve(&self, key: &str) -> Result<Option<String>, Report> {
        match self.retrieve_data(key) {
            Ok(Some(data)) => Ok(Some(String::from_utf8_lossy(&data).into_owned())),
            Ok(None) => Ok(None),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::anisette::remote_v3::ANISETTE_STATE_KEY;

    #[test]
    fn reset_removes_only_the_selected_state_and_reports_absence() {
        let dir = std::env::temp_dir().join(format!("watchbridge-reset-{}", rand::random::<u64>()));
        std::fs::create_dir(&dir).unwrap();
        let storage = FsStorage::new(dir.clone());
        storage.store_data(ANISETTE_STATE_KEY, &[255, 0]).unwrap();
        storage.store("other", "keep").unwrap();
        assert!(storage.delete_if_present("../outside").is_err());
        assert!(storage.delete_if_present(ANISETTE_STATE_KEY).unwrap());
        assert!(!dir.join(ANISETTE_STATE_KEY).exists());
        assert!(!storage.delete_if_present(ANISETTE_STATE_KEY).unwrap());
        assert_eq!(storage.retrieve("other").unwrap().as_deref(), Some("keep"));
        std::fs::remove_file(dir.join("other")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
