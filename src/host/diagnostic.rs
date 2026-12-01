//! Bounded app-native renderer check for an isolated settings profile.

use super::{Counts, Root};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use winit::dpi::PhysicalSize;

const IDLE: Duration = Duration::from_secs(5);
const SETTLE: Duration = Duration::from_secs(1);

enum Phase {
    Startup,
    Warmup,
    VisibleIdle,
    Resize,
    Minimize,
    MinimizedIdle,
    Restore,
    RestoredIdle,
}

pub(super) struct Diagnostic {
    report: PathBuf,
    phase: Phase,
    start: Instant,
    due: Instant,
    previous: Counts,
    results: Vec<serde_json::Value>,
}

impl Diagnostic {
    pub(super) fn new(report: PathBuf) -> Self {
        let start = Instant::now();
        Self {
            report,
            phase: Phase::Startup,
            start,
            due: start + IDLE,
            previous: Counts::default(),
            results: Vec::new(),
        }
    }

    pub(super) fn deadline(&self) -> Instant {
        self.due
    }

    pub(super) fn update(&mut self, now: Instant, root: &Root) -> anyhow::Result<bool> {
        if matches!(self.phase, Phase::Startup) && root.cleanup_done {
            self.sample("startup", now, root);
            self.advance(Phase::Warmup, now, SETTLE);
        }
        if now < self.due {
            return Ok(false);
        }
        match self.phase {
            Phase::Startup => {
                anyhow::bail!("Renderer diagnostic did not present an interactive frame")
            }
            Phase::Warmup => {
                self.previous = root.counts;
                self.advance(Phase::VisibleIdle, now, IDLE);
            }
            Phase::VisibleIdle => {
                self.sample("visible_idle", now, root);
                let size = root.window.inner_size();
                let _ = root
                    .window
                    .request_inner_size(PhysicalSize::new(size.width + 20, size.height));
                self.advance(Phase::Resize, now, SETTLE);
            }
            Phase::Resize => {
                self.sample("resize", now, root);
                root.window.set_minimized(true);
                self.advance(Phase::Minimize, now, SETTLE);
            }
            Phase::Minimize => {
                self.previous = root.counts;
                self.advance(Phase::MinimizedIdle, now, IDLE);
            }
            Phase::MinimizedIdle => {
                self.sample("minimized_idle", now, root);
                root.window.set_minimized(false);
                self.advance(Phase::Restore, now, SETTLE);
            }
            Phase::Restore => {
                self.sample("restore", now, root);
                self.advance(Phase::RestoredIdle, now, IDLE);
            }
            Phase::RestoredIdle => {
                self.sample("restored_idle", now, root);
                let report = serde_json::json!({
                    "pid": std::process::id(),
                    "backend": super::BACKEND,
                    "samples": self.results,
                });
                std::fs::write(&self.report, serde_json::to_vec_pretty(&report)?)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn advance(&mut self, phase: Phase, now: Instant, wait: Duration) {
        self.phase = phase;
        self.start = now;
        self.due = now + wait;
    }

    fn sample(&mut self, state: &str, now: Instant, root: &Root) {
        let counts = root.counts;
        self.results.push(serde_json::json!({
            "state": state,
            "elapsed_ms": now.duration_since(self.start).as_millis(),
            "drawable": root.drawable(),
            "minimized": root.window.is_minimized(),
            "logic": counts.logic - self.previous.logic,
            "layout": counts.layout - self.previous.layout,
            "raster": counts.raster - self.previous.raster,
            "present": counts.present - self.previous.present,
            "splash": counts.splash - self.previous.splash,
        }));
        self.previous = counts;
    }
}
