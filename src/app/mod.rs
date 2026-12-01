//! Presentation state and actions for the SecondScreen host.

mod host_worker;
mod update_worker;

use self::{
    host_worker::{HostCommand, HostEvent, HostWorker},
    update_worker::{UpdateCommand, UpdateWorker},
};
use crate::host;
use second_screen::{
    VERSION,
    i18n::{self, Message, tr},
    server::Shared,
    settings::{self, Settings},
    ui::{self, ConnectAction, HostView, UpdateView},
};
use std::{path::PathBuf, sync::Arc};

pub(super) struct Startup {
    brand: egui::TextureHandle,
    pending: Option<(PathBuf, Settings, Message)>,
    app: Option<App>,
}

impl Startup {
    pub(super) fn new(
        ctx: &egui::Context,
        brand: egui::TextureHandle,
        path: PathBuf,
        allow_startup_update: bool,
    ) -> Self {
        let (mut settings, message) = match settings::load(&path) {
            Ok(s) => (s, Message::default()),
            Err(e) => (
                Settings {
                    startup_updates: false,
                    ..Default::default()
                },
                Message::with(
                    "{detail}. Defaults loaded; startup update check skipped.",
                    "detail",
                    e,
                ),
            ),
        };
        if !allow_startup_update {
            settings.startup_updates = false;
        }
        ui::apply_theme(ctx, settings.theme);
        let (pending, app) = if settings.show_splash_on_launch {
            (Some((path, settings, message)), None)
        } else {
            (None, Some(App::new(ctx, path, settings, message)))
        };
        Self {
            brand,
            pending,
            app,
        }
    }
}

impl host::Application for Startup {
    fn close_requested(&self) -> bool {
        self.app.as_ref().is_some_and(App::close_requested)
    }

    fn logic(&mut self, ctx: &egui::Context) {
        if let Some(app) = &mut self.app {
            app.logic(ctx);
        }
    }

    fn ui(&mut self, ctx: &egui::Context) {
        if let Some(app) = &mut self.app {
            app.ui(ctx, &self.brand);
        } else if let Some((_, settings, _)) = &self.pending {
            ui::startup(ctx, &self.brand, settings.language);
        }
    }

    fn presented(&mut self, ctx: &egui::Context) -> bool {
        if let Some((path, settings, message)) = self.pending.take() {
            self.app = Some(App::new(ctx, path, settings, message));
            return false;
        }
        true
    }
}

struct App {
    settings: Settings,
    host: HostWorker,
    updates: UpdateWorker,
    shared: Option<Arc<Shared>>,
    address: String,
    message: Message,
    busy: bool,
    trusted_network: bool,
    page: ui::Page,
    installer_error: Option<String>,
}

impl App {
    fn new(ctx: &egui::Context, path: PathBuf, settings: Settings, message: Message) -> Self {
        let host_context = ctx.clone();
        let host_worker = HostWorker::spawn(
            path.clone(),
            Arc::new(move || host_context.request_repaint()),
        );
        let update_context = ctx.clone();
        let updates = UpdateWorker::spawn(settings.startup_updates, move || {
            update_context.request_repaint()
        });
        let installer_error = path
            .parent()
            .and_then(|p| std::fs::read_to_string(p.join("update-error.txt")).ok())
            .map(|s| s.chars().take(2048).collect());
        Self {
            settings,
            host: host_worker,
            updates,
            shared: None,
            address: String::new(),
            message,
            busy: false,
            trusted_network: false,
            page: ui::Page::Connect,
            installer_error,
        }
    }
    fn send_host(&mut self, command: HostCommand) {
        match self.host.sender.try_send(command) {
            Ok(()) => self.busy = true,
            Err(_) => self.message = Message::new("Host worker is busy; try again shortly."),
        }
    }
    fn host_ui(&mut self, surface: &mut egui::Ui) {
        let host = self.shared.as_ref().map(|shared| {
            let s = shared.state.lock().unwrap();
            HostView {
                address: self.address.clone(),
                code: s.pairing.code.clone(),
                peer: s.pairing.session.as_ref().map(|p| p.ip.to_string()),
                approved: s.pairing.session.as_ref().is_some_and(|p| p.approved),
                has_frame: s.frame.is_some(),
                stopped: s.stopped,
                error: s.error.clone(),
            }
        });
        let message = self.message.render(self.settings.language);
        let actions = ui::connect(
            surface,
            &mut self.settings,
            &mut self.trusted_network,
            host.as_ref(),
            self.busy,
            &message,
        );
        for action in actions {
            match action {
                ConnectAction::Start => self.send_host(HostCommand::Start(self.settings.clone())),
                ConnectAction::Stop => self.send_host(HostCommand::Stop),
                ConnectAction::Save => self.send_host(HostCommand::Save(self.settings.clone())),
                ConnectAction::Approve => {
                    if let Some(shared) = &self.shared {
                        shared.approve();
                        self.message.clear();
                    }
                }
                ConnectAction::Disconnect => {
                    if let Some(shared) = &self.shared {
                        shared.disconnect();
                        self.message.clear();
                    }
                }
                ConnectAction::CopyAddress => surface.ctx().copy_text(self.address.clone()),
            }
        }
    }
    fn update_ui(&mut self, surface: &mut egui::Ui) {
        let theme = self.settings.theme;
        if ui::preferences(surface, &mut self.settings) {
            if self.settings.theme != theme {
                ui::apply_theme(surface.ctx(), self.settings.theme);
            }
            self.send_host(HostCommand::Save(self.settings.clone()));
        }
        let message = self.message.render(self.settings.language);
        if !message.is_empty() {
            surface.label(message);
        }
        let view = {
            let s = self.updates.state.lock().unwrap();
            UpdateView {
                message: s.message.render(self.settings.language),
                busy: s.busy,
                available: s.available.as_ref().map(|a| a.version.to_string()),
                progress: s.progress,
                installer_error: self.installer_error.clone(),
            }
        };
        let actions = ui::updates(
            surface,
            &mut self.settings.startup_updates,
            &view,
            self.settings.language,
        );
        if actions.save {
            self.send_host(HostCommand::Save(self.settings.clone()));
        }
        if actions.check && self.updates.sender.try_send(UpdateCommand::Check).is_ok() {
            self.updates.state.lock().unwrap().busy = true;
        }
        if actions.install {
            let available = self.updates.state.lock().unwrap().available.clone();
            if let Some(available) = available
                && self
                    .updates
                    .sender
                    .try_send(UpdateCommand::Install(Box::new(available)))
                    .is_ok()
            {
                self.updates.state.lock().unwrap().busy = true;
            }
        }
    }

    fn close_requested(&self) -> bool {
        self.updates.state.lock().unwrap().restart
    }
    fn logic(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.host.events.try_recv() {
            self.busy = false;
            match event {
                HostEvent::Started(address, shared) => {
                    self.address = address;
                    self.shared = Some(shared);
                    self.message.clear();
                }
                HostEvent::Stopped => {
                    self.shared = None;
                    self.message =
                        Message::new("Sharing stopped. Tokens revoked and capture released.");
                }
                HostEvent::Error(e) => {
                    self.message = Message::with("Operation failed: {detail}", "detail", e)
                }
                HostEvent::Saved => self.message = Message::new("Settings saved."),
            }
        }
        let restart = self.updates.state.lock().unwrap().restart;
        if restart {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
    fn ui(&mut self, ctx: &egui::Context, brand: &egui::TextureHandle) {
        let available = self
            .updates
            .state
            .lock()
            .unwrap()
            .available
            .as_ref()
            .map(|a| a.version.to_string());
        let language = self.settings.language;
        ui::header(ctx, brand, &mut self.page, language);
        ui::content(ctx, |ui| {
            if self.page != ui::Page::Settings
                && let Some(version) = available
                && ui
                    .button(i18n::format(
                        language,
                        "Update {version} available — open Settings",
                        &[("version", &version)],
                    ))
                    .clicked()
            {
                self.page = ui::Page::Settings;
            }
            match self.page {
                ui::Page::Connect => self.host_ui(ui),
                ui::Page::Settings => self.update_ui(ui),
                ui::Page::About => {
                    ui.heading(tr(language, "Room for another perspective."));
                    ui.label(tr(language, "SecondScreen is an independent, open-source local desktop viewer. No account, cloud relay or remote input."));
                    ui.label(tr(language, "Primary monitor mode mirrors an existing screen. The experimental virtual-display backend requires a separately built, signed and installed SecondScreen IddCx/UMDF driver. It creates a monitor only after explicit pairing/approval and removes it on disconnect. End-to-end driver validation is pending; Windows desktop arrangement is never changed automatically."));
                    ui.label(tr(language, "The capture path and tablet compatibility still require manual validation. GDI may not capture protected content, the secure desktop or the cursor."));
                    ui.label(i18n::format(
                        language,
                        "Version {version} · GPLv3 License",
                        &[("version", VERSION)],
                    ));
                    ui.hyperlink_to(
                        tr(language, "Project repository"),
                        "https://github.com/siarheisinelnikau/second-screen",
                    );
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::Application as _;

    #[test]
    fn new_host_uses_the_saved_splash_preference_on_its_first_frame() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("settings.json");
        for enabled in [false, true] {
            let settings = Settings {
                show_splash_on_launch: enabled,
                startup_updates: false,
                ..Default::default()
            };
            settings::save(&path, &settings).unwrap();
            let ctx = egui::Context::default();
            let (_, brand) = ui::brand(&ctx).unwrap();
            let mut startup = Startup::new(&ctx, brand, path.clone(), false);
            assert_eq!(startup.app.is_none(), enabled);
            assert_eq!(startup.presented(&ctx), !enabled);
            assert!(startup.presented(&ctx));
        }
    }
}
