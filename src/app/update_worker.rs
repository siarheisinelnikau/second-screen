//! Background controller for checking, downloading and handing off updates.

use second_screen::{
    i18n::Message,
    update::{self, Available},
};
use std::{
    sync::{Arc, Mutex},
    thread,
};

pub(super) enum UpdateCommand {
    Check,
    Install(Box<Available>),
}
#[derive(Default)]
pub(super) struct UpdateState {
    pub(super) message: Message,
    pub(super) busy: bool,
    pub(super) available: Option<Available>,
    pub(super) progress: Option<f32>,
    pub(super) restart: bool,
}

pub(super) struct UpdateWorker {
    pub(super) sender: crossbeam_channel::Sender<UpdateCommand>,
    pub(super) state: Arc<Mutex<UpdateState>>,
}

impl UpdateWorker {
    pub(super) fn spawn(startup_updates: bool, repaint: impl Fn() + Send + 'static) -> Self {
        let updates = Arc::new(Mutex::new(UpdateState {
            message: Message::new(
                "No update check yet. Repository and releases may not be published.",
            ),
            ..Default::default()
        }));
        let update_state = updates.clone();
        let (update_tx, commands) = crossbeam_channel::bounded(2);
        thread::spawn(move || {
            while let Ok(command) = commands.recv() {
                {
                    let mut s = update_state.lock().unwrap();
                    s.busy = true;
                    s.progress = None;
                }
                repaint();
                match command {
                    UpdateCommand::Check => {
                        let result = update::check();
                        let mut s = update_state.lock().unwrap();
                        match result {
                            Ok(Some(available)) => {
                                s.message = Message::with(
                                    "Version {version} is available.",
                                    "version",
                                    available.version.to_string(),
                                );
                                s.available = Some(available);
                            }
                            Ok(None) => {
                                s.message =
                                    Message::new("You have the latest published stable version.");
                                s.available = None;
                            }
                            Err(e) => {
                                s.message =
                                    Message::with("Update check failed: {detail}", "detail", e);
                                s.available = None;
                            }
                        }
                    }
                    UpdateCommand::Install(available) => {
                        update_state.lock().unwrap().message =
                            Message::new("Downloading and verifying the update…");
                        let result = (|| {
                            let mut prepared = update::download(&available, |done, total| {
                                update_state.lock().unwrap().progress =
                                    Some(done as f32 / total as f32);
                                repaint();
                            })?;
                            update::launch_helper(&mut prepared)
                        })();
                        let mut s = update_state.lock().unwrap();
                        match result {
                            Ok(()) => {
                                s.restart = true;
                                s.message =
                                    Message::new("Restarting to install the verified update…");
                            }
                            Err(e) => {
                                s.message = Message::with(
                                    "Update installation failed: {detail}",
                                    "detail",
                                    e,
                                )
                            }
                        }
                    }
                }
                update_state.lock().unwrap().busy = false;
                repaint();
            }
        });
        if startup_updates {
            updates.lock().unwrap().busy = true;
            let _ = update_tx.try_send(UpdateCommand::Check);
        }
        Self {
            sender: update_tx,
            state: updates,
        }
    }
}
