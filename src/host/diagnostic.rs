//! Bounded app-native renderer check for an isolated settings profile.

use super::{Counts, Presentation, Root};
use std::{
    io::{BufWriter, Write},
    path::PathBuf,
    time::{Duration, Instant},
};
use winit::dpi::PhysicalSize;

const IDLE: Duration = Duration::from_secs(5);
const SETTLE: Duration = Duration::from_secs(1);
const MAX_CAPTURE_FRAMES: usize = 96;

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
    first_splash: Option<Instant>,
    first_interactive: Option<Instant>,
    skip_requested: bool,
    skip_at: Option<Instant>,
    skipped: bool,
    capture_dir: Option<PathBuf>,
    captures: Vec<Capture>,
    capture_finished: bool,
}

struct Capture {
    stage: Option<&'static str>,
    elapsed: Duration,
    size: [u32; 2],
    rgba: Vec<u8>,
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
            first_splash: None,
            first_interactive: None,
            skip_requested: std::env::var_os("SECOND_SCREEN_DIAGNOSTIC_SKIP_SPLASH").is_some(),
            skip_at: None,
            skipped: false,
            capture_dir: std::env::var_os("SECOND_SCREEN_DIAGNOSTIC_CAPTURES").map(PathBuf::from),
            captures: Vec::new(),
            capture_finished: false,
        }
    }

    pub(super) fn deadline(&self) -> Instant {
        self.skip_at.map_or(self.due, |skip| skip.min(self.due))
    }

    pub(super) fn record_frame(&mut self, root: &Root, frame: Presentation, now: Instant) {
        let stage = match frame {
            Presentation::Splash { progress, .. } => {
                if self.first_splash.is_none() {
                    self.first_splash = Some(now);
                    if self.skip_requested {
                        self.skip_at = Some(now + Duration::from_millis(180));
                    }
                    Some("01-opening")
                } else if (0.50..0.63).contains(&progress) {
                    Some("02-transfer")
                } else if (0.73..0.81).contains(&progress) {
                    Some("03-tablet")
                } else if progress >= 0.90 {
                    Some("04-handoff")
                } else {
                    None
                }
            }
            Presentation::Interactive if self.first_interactive.is_none() => {
                self.first_interactive = Some(now);
                self.skip_at = None;
                Some("05-connect")
            }
            Presentation::Interactive => None,
        };
        if self.capture_dir.is_none() || self.capture_finished {
            return;
        }
        self.capture_finished = matches!(frame, Presentation::Interactive);
        if self.captures.len() == MAX_CAPTURE_FRAMES {
            return;
        }
        let stage = stage.filter(|name| {
            !self
                .captures
                .iter()
                .any(|capture| capture.stage == Some(*name))
        });
        self.captures.push(Capture {
            stage,
            elapsed: self
                .first_splash
                .map_or(Duration::ZERO, |start| now - start),
            size: root.bitmap_size,
            rgba: root.pixels.as_flattened().to_vec(),
        });
    }

    pub(super) fn update(&mut self, now: Instant, root: &mut Root) -> anyhow::Result<bool> {
        if self.skip_at.is_some_and(|skip| now >= skip) {
            self.skip_at = None;
            self.skipped = root.dismiss_splash();
        }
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
                self.write_captures()?;
                let visible_ms = self
                    .first_splash
                    .zip(self.first_interactive)
                    .map_or(0, |(start, end)| end.duration_since(start).as_millis());
                let report = serde_json::json!({
                    "pid": std::process::id(),
                    "backend": super::BACKEND,
                    "splash_visible_ms": visible_ms,
                    "splash_skipped": self.skipped,
                    "samples": self.results,
                });
                std::fs::write(&self.report, serde_json::to_vec_pretty(&report)?)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn write_captures(&self) -> anyhow::Result<()> {
        let Some(directory) = &self.capture_dir else {
            return Ok(());
        };
        std::fs::create_dir_all(directory)?;
        let mut frames = BufWriter::new(std::fs::File::create(directory.join("frames.rgba"))?);
        let mut timeline = Vec::with_capacity(self.captures.len());
        for capture in &self.captures {
            frames.write_all(&capture.rgba)?;
            timeline.push(serde_json::json!({
                "elapsed_us": capture.elapsed.as_micros(),
                "size": capture.size,
                "stage": capture.stage,
            }));
            if let Some(name) = capture.stage {
                image::save_buffer(
                    directory.join(format!("{name}.png")),
                    &capture.rgba,
                    capture.size[0],
                    capture.size[1],
                    image::ColorType::Rgba8,
                )?;
            }
        }
        frames.flush()?;
        std::fs::write(
            directory.join("timeline.json"),
            serde_json::to_vec_pretty(&timeline)?,
        )?;
        Ok(())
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
