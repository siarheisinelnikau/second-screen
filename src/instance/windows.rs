use std::{
    fs::{File, TryLockError},
    io,
    os::windows::io::AsRawHandle,
    ptr, thread,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle},
        UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, MSG, PostMessageW,
            RegisterWindowMessageW, SetForegroundWindow,
        },
    },
    core::w,
};
use winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

pub struct Activation {
    pub class_name: String,
    message: u32,
}

impl Activation {
    pub(super) fn new(lock: &File) -> io::Result<Self> {
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        // SAFETY: the open lock owns the handle and info is writable for the call.
        if unsafe { GetFileInformationByHandle(lock.as_raw_handle(), &mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        // Use the lock file's identity so path aliases target the same primary.
        let class_name = format!(
            "SecondScreen.Profile.{:08x}.{:08x}{:08x}",
            info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow,
        );
        // SAFETY: w! supplies a null-terminated string with static storage.
        let message = unsafe { RegisterWindowMessageW(w!("SecondScreen.OpenProfile.1")) };
        if message == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            class_name,
            message,
        })
    }

    pub(super) fn acquire_or_forward(
        &self,
        lock: &File,
        forward: bool,
    ) -> Result<(), TryLockError> {
        let first = lock.try_lock();
        if !matches!(first, Err(TryLockError::WouldBlock)) || !forward {
            return first;
        }
        let class_name: Vec<u16> = self.class_name.encode_utf16().chain([0]).collect();
        // A primary acquiring the lock can still be creating its window. On shutdown,
        // a missing endpoint also gives this launch a chance to take over the lock.
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if self.post_open(&class_name) || Instant::now() >= deadline {
                return Err(TryLockError::WouldBlock);
            }
            thread::sleep(Duration::from_millis(25));
            match lock.try_lock() {
                Err(TryLockError::WouldBlock) => {}
                result => return result,
            }
        }
    }

    fn post_open(&self, class_name: &[u16]) -> bool {
        let mut pid = 0;
        // SAFETY: class_name is null-terminated. Windows validates each borrowed HWND;
        // the posted message carries no pointers or other data from this process.
        unsafe {
            let window = FindWindowW(class_name.as_ptr(), ptr::null());
            if window.is_null() || GetWindowThreadProcessId(window, &mut pid) == 0 {
                return false;
            }
            AllowSetForegroundWindow(pid);
            PostMessageW(window, self.message, 0, 0) != 0
        }
    }

    pub fn message_id(&self) -> u32 {
        self.message
    }

    pub fn matches_message(message_id: u32, message: &MSG) -> bool {
        message.message == message_id && !message.hwnd.is_null()
    }

    pub fn focus(window: &Window) {
        if let Ok(handle) = window.window_handle()
            && let RawWindowHandle::Win32(handle) = handle.as_raw()
        {
            // SAFETY: the borrowed Winit window is alive on its event-loop thread.
            unsafe { SetForegroundWindow(handle.hwnd.get() as _) };
        }
    }
}
