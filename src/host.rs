//! Reactive egui CPU rasterization with softbuffer's Win32 GDI presenter.
//! Unchanged expose events reuse the retained bitmap; minimized windows run logic only.
mod diagnostic;
#[cfg(windows)]
mod placement;

use crate::instance;
use anyhow::{Result, anyhow, ensure};
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use second_screen::settings::Theme;
use std::{
    num::NonZeroU32,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, KeyEvent, Touch, TouchPhase, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Window, WindowId},
};

const BACKEND: &str = "egui_software_backend 0.0.2 -> CPU RGBA -> softbuffer Win32 GDI";
const MAX_BITMAP_PIXELS: u64 = 16_777_216;
const MINIMUM_INNER_SIZE: [f64; 2] = [640.0, 540.0];

pub trait Application {
    fn logic(&mut self, ctx: &egui::Context);
    fn ui(&mut self, ctx: &egui::Context);
    fn close_requested(&self) -> bool;
    fn presented(&mut self, now: Instant) -> Presentation;
    fn dismiss_splash(&mut self) -> bool;
    fn reopen(&mut self, ctx: &egui::Context);
    fn theme(&self) -> Theme;
}

#[cfg(windows)]
fn set_cloak(window: &Window, cloaked: bool) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return false;
    };
    let value = i32::from(cloaked);
    // SAFETY: The window lives on this thread through the call, and the attribute reads a
    // Win32 BOOL from `value` only during it.
    unsafe {
        DwmSetWindowAttribute(
            handle.hwnd.get() as _,
            DWMWA_CLOAK as u32,
            (&raw const value).cast(),
            size_of_val(&value) as u32,
        ) >= 0
    }
}

#[derive(Clone, Copy)]
pub enum Presentation {
    Splash { progress: f32, next: Instant },
    Interactive,
}
type Factory = Box<dyn FnOnce(&egui::Context, egui::TextureHandle) -> Box<dyn Application>>;
#[derive(Debug)]
struct Wake(Instant);
#[derive(Clone, Copy, Default)]
struct Counts {
    logic: u64,
    layout: u64,
    raster: u64,
    present: u64,
    splash: u64,
    activations: u64,
    reopens: u64,
}
struct Root {
    window: Arc<Window>,
    surface: softbuffer::Surface<Arc<Window>, Arc<Window>>,
    ctx: egui::Context,
    input: egui_winit::State,
    info: egui::ViewportInfo,
    app: Box<dyn Application>,
    renderer: EguiSoftwareRender,
    /// The last frame was part of the startup intro.
    intro: bool,
    /// The renderer draws straight into the bitmap, without its cache.
    direct: bool,
    pixels: Vec<[u8; 4]>,
    bitmap: Vec<u32>,
    bitmap_size: [u32; 2],
    dirty: bool,
    cleanup_done: bool,
    occluded: bool,
    /// The window stays cloaked until its first frame reaches the compositor.
    cloaked: bool,
    theme: Theme,
    #[cfg(windows)]
    track_bounds: bool,
    #[cfg(windows)]
    placement: placement::Placement,
    counts: Counts,
}
impl Root {
    #[cfg(windows)]
    fn activate(&mut self, requests: u64, event_loop: &ActiveEventLoop) {
        self.counts.activations += requests;
        let hidden = self.window.is_visible() == Some(false);
        let minimized = self.window.is_minimized() == Some(true);
        if hidden || minimized {
            self.counts.reopens += 1;
            self.app.reopen(&self.ctx);
            self.track_bounds = false;
            self.dirty = true;
            if hidden {
                self.window.set_visible(true);
            }
            if minimized {
                self.window.set_minimized(false);
            }
            placement::Placement::keep_in_work_area(&self.window, event_loop);
            self.window.request_redraw();
        }
        instance::Activation::focus(&self.window);
    }

    fn drawable(&self) -> bool {
        let size = self.window.inner_size();
        !self.occluded
            && self.window.is_minimized() != Some(true)
            && self.window.is_visible() != Some(false)
            && size.width > 0
            && size.height > 0
    }
    fn logic(&mut self, event_loop: &ActiveEventLoop) {
        self.counts.logic += 1;
        self.app.logic(&self.ctx);
        if self.app.close_requested() {
            event_loop.exit();
        }
    }
    fn present(&mut self) -> Result<()> {
        let [w, h] = self.bitmap_size;
        if w == 0 || h == 0 {
            return Ok(());
        }
        self.surface
            .resize(NonZeroU32::new(w).unwrap(), NonZeroU32::new(h).unwrap())
            .map_err(|e| anyhow!("GDI bitmap resize: {e}"))?;
        let mut buffer = self
            .surface
            .buffer_mut()
            .map_err(|e| anyhow!("GDI buffer: {e}"))?;
        buffer.copy_from_slice(&self.bitmap);
        self.window.pre_present_notify();
        buffer.present().map_err(|e| anyhow!("GDI present: {e}"))?;
        self.counts.present += 1;
        if std::mem::take(&mut self.cloaked) {
            // Uncloak once the compositor has the first frame.
            #[cfg(windows)]
            {
                // SAFETY: DwmFlush has no arguments or preconditions.
                unsafe { windows_sys::Win32::Graphics::Dwm::DwmFlush() };
                set_cloak(&self.window, false);
            }
        }
        Ok(())
    }
    fn dismiss_splash(&mut self) -> bool {
        if !self.app.dismiss_splash() {
            return false;
        }
        self.dirty = true;
        if self.drawable() {
            self.window.request_redraw();
        }
        true
    }

    fn draw(&mut self, event_loop: &ActiveEventLoop) -> Result<Option<Presentation>> {
        if !self.drawable() {
            return Ok(None);
        }
        if !self.dirty {
            self.present()?;
            return Ok(None);
        }
        self.logic(event_loop);
        if event_loop.exiting() {
            return Ok(None);
        }
        let size = self.window.inner_size();
        ensure!(
            u64::from(size.width) * u64::from(size.height) <= MAX_BITMAP_PIXELS,
            "UI bitmap exceeds the 16-megapixel allocation limit"
        );
        egui_winit::update_viewport_info(&mut self.info, &self.ctx, &self.window, false);
        let mut raw = self.input.take_egui_input(&self.window);
        raw.viewports
            .insert(egui::ViewportId::ROOT, self.info.clone());
        let mut output = self.ctx.run(raw, |ctx| self.app.ui(ctx));
        if self.theme != self.app.theme() {
            self.theme = self.app.theme();
            self.window.set_theme(Some(window_theme(self.theme)));
        }
        self.counts.layout += 1;
        let primitives = self
            .ctx
            .tessellate(std::mem::take(&mut output.shapes), output.pixels_per_point);
        ensure!(
            primitives
                .iter()
                .all(|p| matches!(p.primitive, egui::epaint::Primitive::Mesh(_))),
            "CPU host does not support GPU paint callbacks"
        );
        self.pixels
            .resize(size.width as usize * size.height as usize, [0; 4]);
        // Every frame of the intro changes, so it is drawn straight into the bitmap instead of
        // through the renderer's cache of unchanged shapes, which would only add a pass.
        if self.direct != self.intro {
            self.direct = self.intro;
            self.renderer = std::mem::replace(
                &mut self.renderer,
                EguiSoftwareRender::new(ColorFieldOrder::Rgba),
            )
            .with_caching(!self.direct);
        }
        self.renderer.render(
            &mut BufferMutRef::new(&mut self.pixels, size.width as usize, size.height as usize),
            &primitives,
            &output.textures_delta,
            output.pixels_per_point,
        );
        self.counts.raster += 1;
        self.bitmap.clear();
        self.bitmap
            .extend(self.pixels.iter().copied().map(gdi_pixel));
        self.bitmap_size = [size.width, size.height];
        self.present()?;
        let frame = self.app.presented(Instant::now());
        self.intro = matches!(frame, Presentation::Splash { .. });
        if matches!(frame, Presentation::Splash { .. }) {
            self.counts.splash += 1;
        } else {
            #[cfg(windows)]
            if !self.track_bounds {
                self.track_bounds = true;
                self.placement.record(&self.window);
            }
            if !self.cleanup_done {
                second_screen::update::cleanup_after_update(
                    &std::env::args().skip(1).collect::<Vec<_>>(),
                );
                self.cleanup_done = true;
            }
        }
        self.dirty = false;
        self.input
            .handle_platform_output(&self.window, output.platform_output);
        if let Some(viewport) = output.viewport_output.remove(&egui::ViewportId::ROOT) {
            let close = viewport.commands.contains(&egui::ViewportCommand::Close)
                && !viewport
                    .commands
                    .contains(&egui::ViewportCommand::CancelClose);
            let mut actions = Vec::new();
            egui_winit::process_viewport_commands(
                &self.ctx,
                &mut self.info,
                viewport.commands,
                &self.window,
                &mut actions,
            );
            if close {
                event_loop.exit();
            }
        }
        self.info.events.clear();
        Ok(Some(frame))
    }
}
struct Host {
    ctx: egui::Context,
    factory: Option<Factory>,
    root: Option<Root>,
    next: Deadline,
    error: Option<anyhow::Error>,
    diagnostic: Option<diagnostic::Diagnostic>,
    #[cfg(windows)]
    activation_class: String,
    #[cfg(windows)]
    pending_activation: std::rc::Rc<std::cell::Cell<u64>>,
    #[cfg(windows)]
    placement: Option<placement::Placement>,
}
impl Host {
    fn create(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let (icon, brand) = second_screen::ui::brand(&self.ctx)?;
        let (width, height) = icon.dimensions();
        let icon = winit::window::Icon::from_rgba(icon.into_raw(), width, height)?;
        let app =
            self.factory
                .take()
                .ok_or_else(|| anyhow!("Window already initialized"))?(&self.ctx, brand);
        let theme = app.theme();
        let attributes = Window::default_attributes()
            .with_title("SecondScreen")
            .with_window_icon(Some(icon.clone()))
            .with_theme(Some(window_theme(theme)))
            .with_visible(false)
            .with_inner_size(winit::dpi::LogicalSize::new(820.0, 760.0))
            .with_min_inner_size(winit::dpi::LogicalSize::<f64>::from(MINIMUM_INNER_SIZE));
        #[cfg(windows)]
        let placement = self
            .placement
            .take()
            .ok_or_else(|| anyhow!("Missing window placement"))?;
        #[cfg(windows)]
        let startup_area = placement.startup_area(event_loop);
        #[cfg(windows)]
        let attributes = {
            use winit::platform::windows::WindowAttributesExtWindows;
            let attributes = attributes.with_class_name(self.activation_class.clone());
            if let Some(area) = startup_area {
                attributes.with_position(area.origin())
            } else {
                attributes
            }
        };
        let window = Arc::new(event_loop.create_window(attributes)?);
        // winit's generic icon config assigns ICON_SMALL only on Windows.
        // Explicitly assign ICON_BIG for taskbar and Alt+Tab identity as well.
        #[cfg(windows)]
        {
            use winit::platform::windows::WindowExtWindows;
            window.set_taskbar_icon(Some(icon));
            if let Some(area) = startup_area {
                placement.restore(&window, area);
            }
        }
        let input = egui_winit::State::new(
            self.ctx.clone(),
            egui::ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            window.theme(),
            Some(16384),
        );
        let context =
            softbuffer::Context::new(window.clone()).map_err(|e| anyhow!("GDI context: {e}"))?;
        let surface = softbuffer::Surface::new(&context, window.clone())
            .map_err(|e| anyhow!("GDI surface: {e}"))?;
        self.root = Some(Root {
            window: window.clone(),
            surface,
            ctx: self.ctx.clone(),
            input,
            info: Default::default(),
            app,
            renderer: EguiSoftwareRender::new(ColorFieldOrder::Rgba),
            intro: false,
            direct: false,
            pixels: Vec::new(),
            bitmap: Vec::new(),
            bitmap_size: [0, 0],
            dirty: true,
            cleanup_done: false,
            occluded: false,
            // Windows would otherwise show the unpainted client area until the first present.
            #[cfg(windows)]
            cloaked: set_cloak(&window, true),
            #[cfg(not(windows))]
            cloaked: false,
            theme,
            #[cfg(windows)]
            track_bounds: false,
            #[cfg(windows)]
            placement,
            counts: Counts::default(),
        });
        window.set_visible(true);
        self.next.schedule(Instant::now());
        Ok(())
    }
    fn fail(&mut self, error: anyhow::Error, event_loop: &ActiveEventLoop) {
        self.error = Some(error);
        event_loop.exit();
    }
}
impl ApplicationHandler<Wake> for Host {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.root.is_none()
            && let Err(error) = self.create(event_loop)
        {
            self.fail(error, event_loop);
        }
    }
    fn user_event(&mut self, _: &ActiveEventLoop, event: Wake) {
        self.next.schedule(event.0);
    }
    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(root) = &mut self.root else {
            return;
        };
        if id != root.window.id() {
            return;
        }
        if matches!(event, WindowEvent::CloseRequested) {
            #[cfg(windows)]
            if root.track_bounds {
                root.placement.record(&root.window);
            }
            event_loop.exit();
            return;
        }
        if matches!(event, WindowEvent::RedrawRequested) {
            match root.draw(event_loop) {
                Ok(Some(frame)) => {
                    if let Presentation::Splash { next, .. } = frame {
                        self.next.schedule(next);
                    }
                    if let Some(diagnostic) = &mut self.diagnostic {
                        diagnostic.record_frame(root, frame, Instant::now());
                    }
                }
                Ok(None) => {}
                Err(error) => self.fail(error, event_loop),
            }
            return;
        }
        if dismisses_splash(&event) && root.dismiss_splash() {
            return;
        }
        if let WindowEvent::Occluded(value) = event {
            root.occluded = value;
        }
        #[cfg(windows)]
        if root.track_bounds
            && matches!(
                event,
                WindowEvent::Moved(_)
                    | WindowEvent::Resized(_)
                    | WindowEvent::ScaleFactorChanged { .. }
            )
        {
            root.placement.record(&root.window);
        }
        let response = root.input.on_window_event(&root.window, &event);
        if response.repaint
            || matches!(
                event,
                WindowEvent::Resized(_)
                    | WindowEvent::ScaleFactorChanged { .. }
                    | WindowEvent::Occluded(false)
            )
        {
            root.dirty = true;
            self.next.schedule(Instant::now());
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if event_loop.exiting() {
            return;
        }
        #[cfg(windows)]
        if let Some(root) = &mut self.root {
            let requests = self.pending_activation.take();
            if requests != 0 {
                root.activate(requests, event_loop);
            }
        }
        let now = Instant::now();
        if self.next.take_due(now)
            && let Some(root) = &mut self.root
        {
            root.dirty = true;
            if root.drawable() {
                root.window.request_redraw();
            } else {
                root.logic(event_loop);
            }
        }
        let mut deadline = self.next.0;
        if let Some(diagnostic) = &mut self.diagnostic
            && let Some(root) = &mut self.root
        {
            match diagnostic.update(now, root) {
                Ok(true) => event_loop.exit(),
                Err(error) => self.fail(error, event_loop),
                Ok(false) => {
                    let due = diagnostic.deadline();
                    deadline = Some(deadline.map_or(due, |next| next.min(due)));
                }
            }
        }
        if event_loop.exiting() {
            // Winit's Win32 backend waits once after this callback before checking
            // its exit flag. Give that final wait a zero timeout.
            event_loop.set_control_flow(ControlFlow::Poll);
        } else {
            event_loop.set_control_flow(deadline.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
        }
    }
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.ctx.set_request_repaint_callback(|_| {});
        #[cfg(windows)]
        if self.error.is_none()
            && let Some(root) = &self.root
        {
            let _ = root.placement.save();
        }
        // Optional counters do not log synchronously in the rendering path.
        if let Some(root) = &self.root
            && let Some(path) = std::env::var_os("SECOND_SCREEN_RENDER_METRICS")
        {
            let c = &root.counts;
            let report = serde_json::json!({"backend":BACKEND,
                "logic":c.logic,"layout":c.layout,"raster":c.raster,"present":c.present,"splash":c.splash});
            let _ = std::fs::write(path, report.to_string());
        }
    }
}

fn window_theme(theme: Theme) -> winit::window::Theme {
    match theme {
        Theme::Dark => winit::window::Theme::Dark,
        Theme::Light => winit::window::Theme::Light,
    }
}
fn dismisses_splash(event: &WindowEvent) -> bool {
    matches!(
        event,
        WindowEvent::MouseInput {
            state: ElementState::Pressed,
            ..
        } | WindowEvent::Touch(Touch {
            phase: TouchPhase::Started,
            ..
        }) | WindowEvent::KeyboardInput {
            event: KeyEvent {
                state: ElementState::Pressed,
                ..
            },
            is_synthetic: false,
            ..
        }
    )
}

pub fn animations_enabled() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
        };
        let mut enabled = 0i32;
        // SAFETY: this read-only action writes a BOOL to the supplied pointer.
        let read = unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                (&mut enabled as *mut i32).cast(),
                0,
            )
        };
        read != 0 && enabled != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn run(
    factory: Factory,
    diagnostic_paths: Option<(PathBuf, PathBuf)>,
    primary: &instance::Primary,
    settings_path: &Path,
) -> Result<()> {
    let mut builder = EventLoop::<Wake>::with_user_event();
    #[cfg(windows)]
    let pending_activation = {
        use std::{cell::Cell, rc::Rc};
        use windows_sys::Win32::UI::WindowsAndMessaging::MSG;
        use winit::platform::windows::EventLoopBuilderExtWindows;

        let pending = Rc::new(Cell::new(0_u64));
        let native_pending = pending.clone();
        let id = primary.activation.message_id();
        builder.with_msg_hook(move |message| {
            // SAFETY: Winit passes a live MSG for the duration of this callback.
            let message = unsafe { &*message.cast::<MSG>() };
            if instance::Activation::matches_message(id, message) {
                native_pending.set(native_pending.get().saturating_add(1));
                return true;
            }
            false
        });
        pending
    };
    #[cfg(not(windows))]
    let _ = (primary, settings_path);
    let event_loop = builder.build()?;
    let proxy = event_loop.create_proxy();
    let ctx = egui::Context::default();
    ctx.set_request_repaint_callback(move |info| {
        if info.delay != Duration::MAX
            && let Some(when) = Instant::now().checked_add(info.delay)
        {
            let _ = proxy.send_event(Wake(when));
        }
    });
    let mut host = Host {
        ctx,
        factory: Some(factory),
        root: None,
        next: Deadline::default(),
        error: None,
        diagnostic: diagnostic_paths
            .map(|(profile, report)| diagnostic::Diagnostic::new(profile, report)),
        #[cfg(windows)]
        activation_class: primary.activation.class_name.clone(),
        #[cfg(windows)]
        pending_activation,
        #[cfg(windows)]
        placement: Some(placement::Placement::load(settings_path)),
    };
    event_loop.run_app(&mut host)?;
    if let Some(error) = host.error {
        return Err(error);
    }
    Ok(())
}
fn gdi_pixel([r, g, b, _]: [u8; 4]) -> u32 {
    u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b)
}
#[derive(Default)]
struct Deadline(Option<Instant>);
impl Deadline {
    fn schedule(&mut self, when: Instant) {
        self.0 = Some(self.0.map_or(when, |old| old.min(when)));
    }
    fn take_due(&mut self, now: Instant) -> bool {
        if self.0.is_some_and(|when| when <= now) {
            self.0 = None;
            true
        } else {
            false
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finite_deadlines_expire_without_idle_polling() {
        let now = Instant::now();
        let mut deadline = Deadline::default();
        deadline.schedule(now + Duration::from_secs(10));
        deadline.schedule(now);
        assert!(deadline.take_due(now));
        assert!(deadline.0.is_none());
        assert!(!deadline.take_due(now + Duration::from_secs(60)));
    }
    #[test]
    fn native_bitmap_channel_order_is_rgb() {
        assert_eq!(gdi_pixel([1, 2, 3, 255]), 0x00010203);
    }
}
