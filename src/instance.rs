//! Exclusive ownership of a SecondScreen settings profile.

use std::{
    fs::{self, File, TryLockError},
    io,
    path::Path,
};

pub fn acquire(settings: &Path) -> io::Result<Option<File>> {
    let profile = settings
        .parent()
        .ok_or_else(|| io::Error::other("Missing settings folder"))?;
    fs::create_dir_all(profile)?;
    let mut options = File::options();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};

        options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
    }

    // Keep the file in place between runs so all contenders lock the same file.
    // Closing the handle, including on process termination, releases the OS lock.
    let lock = options.open(profile.join("instance.lock"))?;
    match lock.try_lock() {
        Ok(()) => Ok(Some(lock)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ownership_is_exclusive_and_reusable_with_an_existing_file() {
        let directory = tempfile::tempdir().unwrap();
        let settings = directory.path().join("SecondScreen/settings.json");
        let primary = acquire(&settings).unwrap().unwrap();
        assert!(acquire(&settings).unwrap().is_none());
        assert!(
            acquire(&directory.path().join("AnotherProfile/settings.json"))
                .unwrap()
                .is_some()
        );
        assert!(!settings.exists());
        drop(primary);
        assert!(acquire(&settings).unwrap().is_some());
    }
}
