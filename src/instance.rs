//! Exclusive ownership of a settings profile and forwarding of explicit launches.

#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub use windows::Activation;

use std::{
    fs::{self, File, TryLockError},
    io,
    path::Path,
};

pub struct Primary {
    _lock: File,
    #[cfg(windows)]
    pub activation: Activation,
}

pub fn acquire(settings: &Path, forward_launch: bool) -> io::Result<Option<Primary>> {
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
    #[cfg(windows)]
    let activation = Activation::new(&lock)?;
    #[cfg(windows)]
    let acquired = activation.acquire_or_forward(&lock, forward_launch);
    #[cfg(not(windows))]
    let acquired = {
        let _ = forward_launch;
        lock.try_lock()
    };
    match acquired {
        Ok(()) => Ok(Some(Primary {
            _lock: lock,
            #[cfg(windows)]
            activation,
        })),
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
        let primary = acquire(&settings, false).unwrap().unwrap();
        assert!(acquire(&settings, false).unwrap().is_none());
        assert!(
            acquire(
                &directory.path().join("AnotherProfile/settings.json"),
                false
            )
            .unwrap()
            .is_some()
        );
        assert!(!settings.exists());
        drop(primary);
        assert!(acquire(&settings, false).unwrap().is_some());
    }
}
