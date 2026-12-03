//! Normal window bounds for the Windows host, stored beside the settings file.

use super::{MAX_BITMAP_PIXELS, MINIMUM_INNER_SIZE};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    ptr,
};
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{
        GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO,
        MonitorFromRect,
    },
    UI::WindowsAndMessaging::{SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos},
};
use winit::{
    dpi::PhysicalPosition,
    event_loop::ActiveEventLoop,
    platform::windows::MonitorHandleExtWindows,
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
struct Bounds {
    position: [i32; 2],
    outer_size: [i32; 2],
    scale_factor: f64,
}

pub(super) struct Placement {
    path: PathBuf,
    initial: Option<Bounds>,
    last_normal: Option<Bounds>,
}

#[derive(Clone, Copy)]
pub(super) struct WorkArea {
    bounds: RECT,
    scale_factor: f64,
}

impl Placement {
    pub(super) fn load(settings: &Path) -> Self {
        let path = settings.with_file_name("window-placement.json");
        let initial: Option<Bounds> = fs::read(&path)
            .ok()
            .filter(|data| data.len() <= 4096)
            .and_then(|data| serde_json::from_slice(&data).ok())
            .filter(Bounds::valid);
        Self {
            path,
            initial,
            last_normal: initial,
        }
    }

    pub(super) fn startup_area(&self, event_loop: &ActiveEventLoop) -> Option<WorkArea> {
        self.initial?.work_area(event_loop)
    }

    pub(super) fn restore(&self, window: &Window, area: WorkArea) {
        if let Some(bounds) = self.initial {
            bounds.apply(window, area);
        }
    }

    pub(super) fn keep_in_work_area(window: &Window, event_loop: &ActiveEventLoop) {
        if let Some(bounds) = Bounds::normal(window)
            && let Some(area) = bounds.work_area(event_loop)
        {
            bounds.apply(window, area);
        }
    }

    pub(super) fn record(&mut self, window: &Window) {
        if let Some(bounds) = Bounds::normal(window)
            && let Some(work) = monitor_work_area(bounds.monitor(MONITOR_DEFAULTTONULL))
            && intersects(bounds.rect(), work)
        {
            self.last_normal = Some(bounds);
        }
    }

    pub(super) fn save(&self) -> anyhow::Result<()> {
        if let Some(bounds) = self
            .last_normal
            .filter(|bounds| Some(*bounds) != self.initial)
        {
            let temp = self.path.with_extension("json.tmp");
            fs::write(&temp, serde_json::to_vec(&bounds)?)?;
            fs::rename(temp, &self.path)?;
        }
        Ok(())
    }

    pub(super) fn current_work_area(window: &Window) -> Option<[i32; 4]> {
        let monitor = window.current_monitor()?;
        let bounds = monitor_work_area(monitor.hmonitor() as HMONITOR)?;
        Some([bounds.left, bounds.top, bounds.right, bounds.bottom])
    }
}

impl Bounds {
    fn valid(&self) -> bool {
        self.outer_size.iter().all(|size| *size > 0) && valid_scale(self.scale_factor)
    }

    fn rect(self) -> RECT {
        let [left, top] = self.position;
        let [width, height] = self.outer_size;
        RECT {
            left,
            top,
            right: left.saturating_add(width),
            bottom: top.saturating_add(height),
        }
    }

    fn normal(window: &Window) -> Option<Self> {
        if window.is_visible() != Some(true)
            || window.is_minimized() == Some(true)
            || window.is_maximized()
        {
            return None;
        }
        let position = window.outer_position().ok()?;
        let size = window.outer_size();
        let bounds = Self {
            position: [position.x, position.y],
            outer_size: [
                i32::try_from(size.width).ok()?,
                i32::try_from(size.height).ok()?,
            ],
            scale_factor: window.scale_factor(),
        };
        bounds.valid().then_some(bounds)
    }

    fn monitor(self, flags: u32) -> HMONITOR {
        // SAFETY: the screen rectangle is initialized and valid for this query.
        unsafe { MonitorFromRect(&self.rect(), flags) }
    }

    fn work_area(self, event_loop: &ActiveEventLoop) -> Option<WorkArea> {
        let handle = self.monitor(MONITOR_DEFAULTTONEAREST);
        let monitor = event_loop
            .available_monitors()
            .find(|monitor| monitor.hmonitor() as HMONITOR == handle)
            .or_else(|| event_loop.primary_monitor())?;
        let area = WorkArea {
            bounds: monitor_work_area(monitor.hmonitor() as HMONITOR)?,
            scale_factor: monitor.scale_factor(),
        };
        area.available_size()?;
        valid_scale(area.scale_factor).then_some(area)
    }

    fn fit(self, area: WorkArea, frame: [u32; 2]) -> Option<Self> {
        let limit = area.available_size()?;
        let ratio = area.scale_factor / self.scale_factor;
        let mut size = [0; 2];
        for axis in 0..2 {
            let minimum = (MINIMUM_INNER_SIZE[axis] * area.scale_factor).round() as i32;
            let minimum = minimum.saturating_add(frame[axis] as i32).min(limit[axis]);
            size[axis] = ((f64::from(self.outer_size[axis]) * ratio).round() as i32)
                .clamp(minimum, limit[axis]);
        }
        let pixels = i64::from(size[0]) * i64::from(size[1]);
        if pixels > MAX_BITMAP_PIXELS as i64 {
            let ratio = (MAX_BITMAP_PIXELS as f64 / pixels as f64).sqrt();
            size = size.map(|dimension| ((f64::from(dimension) * ratio).floor() as i32).max(1));
        }
        let work = area.bounds;
        Some(Self {
            position: [
                self.position[0].clamp(work.left, work.right - size[0]),
                self.position[1].clamp(work.top, work.bottom - size[1]),
            ],
            outer_size: size,
            scale_factor: area.scale_factor,
        })
    }

    fn apply(self, window: &Window, area: WorkArea) {
        let inner = window.inner_size();
        let outer = window.outer_size();
        let frame = [
            outer.width.saturating_sub(inner.width),
            outer.height.saturating_sub(inner.height),
        ];
        if let Some(bounds) = self.fit(area, frame)
            && Bounds::normal(window) != Some(bounds)
            && let Ok(handle) = window.window_handle()
            && let RawWindowHandle::Win32(handle) = handle.as_raw()
        {
            let [x, y] = bounds.position;
            let [width, height] = bounds.outer_size;
            // SAFETY: the window is alive on its event-loop thread.
            unsafe {
                SetWindowPos(
                    handle.hwnd.get() as _,
                    ptr::null_mut(),
                    x,
                    y,
                    width,
                    height,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    }
}

impl WorkArea {
    pub(super) fn origin(self) -> PhysicalPosition<i32> {
        PhysicalPosition::new(self.bounds.left, self.bounds.top)
    }

    fn available_size(self) -> Option<[i32; 2]> {
        let width = self.bounds.right.checked_sub(self.bounds.left)?;
        let height = self.bounds.bottom.checked_sub(self.bounds.top)?;
        (width > 0 && height > 0).then_some([width, height])
    }
}

fn valid_scale(scale_factor: f64) -> bool {
    (0.5..=8.0).contains(&scale_factor)
}

fn monitor_work_area(handle: HMONITOR) -> Option<RECT> {
    if handle.is_null() {
        return None;
    }
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the handle came from the windowing APIs and info is writable with the required size.
    (unsafe { GetMonitorInfoW(handle, &mut info) } != 0).then_some(info.rcWork)
}

fn intersects(first: RECT, second: RECT) -> bool {
    first.left < second.right
        && second.left < first.right
        && first.top < second.bottom
        && second.top < first.bottom
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(left: i32, top: i32, right: i32, bottom: i32, scale_factor: f64) -> WorkArea {
        WorkArea {
            bounds: RECT {
                left,
                top,
                right,
                bottom,
            },
            scale_factor,
        }
    }

    #[test]
    fn keeps_normal_bounds_on_a_monitor_with_negative_coordinates() {
        let bounds = Bounds {
            position: [-1800, -180],
            outer_size: [850, 790],
            scale_factor: 1.0,
        };
        assert_eq!(
            bounds.fit(work(-1920, -240, 0, 800, 1.0), [16, 40]),
            Some(bounds)
        );
    }

    #[test]
    fn uses_new_dpi_and_keeps_the_window_above_the_taskbar() {
        let bounds = Bounds {
            position: [1_000, 440],
            outer_size: [840, 760],
            scale_factor: 1.0,
        };
        let restored = bounds.fit(work(0, 0, 1920, 1040, 1.25), [20, 50]).unwrap();
        assert_eq!(restored.position, [870, 90]);
        assert_eq!(restored.outer_size, [1050, 950]);
    }

    #[test]
    fn clamps_disconnected_monitor_and_oversized_saved_bounds() {
        let bounds = Bounds {
            position: [i32::MIN, i32::MAX],
            outer_size: [i32::MAX, i32::MAX],
            scale_factor: 1.0,
        };
        let restored = bounds.fit(work(0, 36, 1024, 740, 1.0), [16, 40]).unwrap();
        assert_eq!(restored.position, [0, 36]);
        assert_eq!(restored.outer_size, [1024, 704]);
    }
}
