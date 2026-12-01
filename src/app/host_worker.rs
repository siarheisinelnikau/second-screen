//! Background controller for sharing and settings persistence.

use second_screen::{
    server::{Host, Shared},
    settings::{self, Settings},
};
use std::{
    net::{Ipv4Addr, SocketAddrV4},
    sync::Arc,
    thread,
};

pub(super) enum HostCommand {
    Start(Settings),
    Stop,
    Save(Settings),
    Quit,
}
pub(super) enum HostEvent {
    Started(String, Arc<Shared>),
    Stopped,
    Error(String),
    Saved,
}
pub(super) struct HostWorker {
    pub(super) sender: crossbeam_channel::Sender<HostCommand>,
    pub(super) events: crossbeam_channel::Receiver<HostEvent>,
    task: Option<thread::JoinHandle<()>>,
}

impl HostWorker {
    pub(super) fn spawn(path: std::path::PathBuf, repaint: Arc<dyn Fn() + Send + Sync>) -> Self {
        let (host_tx, commands) = crossbeam_channel::bounded(8);
        let (events, host_rx) = crossbeam_channel::unbounded();
        let host_worker = thread::spawn(move || {
            let mut host = None;
            while let Ok(command) = commands.recv() {
                let event = match command {
                    HostCommand::Start(settings) => {
                        let result = settings
                            .bind_ip
                            .parse::<Ipv4Addr>()
                            .map_err(|_| "Enter a valid IPv4 address".to_string())
                            .and_then(|ip| {
                                if settings.port == 0 {
                                    return Err("Choose a port from 1 to 65535".into());
                                }
                                let repaint = repaint.clone();
                                Host::start(
                                    SocketAddrV4::new(ip, settings.port),
                                    settings.stream.clone(),
                                    repaint,
                                )
                            });
                        match result {
                            Ok(new_host) => {
                                let event = HostEvent::Started(
                                    format!("http://{}", new_host.address),
                                    new_host.shared.clone(),
                                );
                                host = Some(new_host);
                                event
                            }
                            Err(e) => HostEvent::Error(e),
                        }
                    }
                    HostCommand::Stop => {
                        host = None;
                        HostEvent::Stopped
                    }
                    HostCommand::Save(s) => match settings::save(&path, &s) {
                        Ok(()) => HostEvent::Saved,
                        Err(e) => HostEvent::Error(e),
                    },
                    HostCommand::Quit => break,
                };
                if events.send(event).is_err() {
                    break;
                }
                repaint();
            }
            drop(host);
        });
        Self {
            sender: host_tx,
            events: host_rx,
            task: Some(host_worker),
        }
    }
}

impl Drop for HostWorker {
    fn drop(&mut self) {
        let _ = self.sender.send(HostCommand::Quit);
        if let Some(task) = self.task.take() {
            let _ = task.join();
        }
    }
}
