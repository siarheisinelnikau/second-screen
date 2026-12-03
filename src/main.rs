#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod host;
mod instance;

use anyhow::Context as _;
use second_screen::{settings, update};
use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|s| s == "--apply-update") {
        if let Err(error) = update::apply_helper() {
            update::record_helper_error(&error);
        }
        return Ok(());
    }
    let (path, diagnostic) = match args.as_slice() {
        [command, profile, report] if command == "--diagnose-render" => (
            PathBuf::from(profile).join("SecondScreen/settings.json"),
            Some((PathBuf::from(profile), PathBuf::from(report))),
        ),
        [command, ..] if command == "--diagnose-render" => {
            anyhow::bail!("Expected --diagnose-render <isolated-profile> <report.json>")
        }
        _ => (settings::path(), None),
    };
    let Some(primary) = instance::acquire(&path, diagnostic.is_none())
        .context("Acquire SecondScreen profile lock")?
    else {
        return Ok(());
    };
    let allow_startup_update = diagnostic.is_none();
    let diagnostic_motion = diagnostic.as_ref().and_then(|_| {
        match std::env::var("SECOND_SCREEN_DIAGNOSTIC_MOTION")
            .ok()
            .as_deref()
        {
            Some("on") => Some(true),
            Some("off") => Some(false),
            _ => None,
        }
    });
    host::run(
        Box::new(move |ctx, brand| {
            Box::new(app::Startup::new(
                ctx,
                brand,
                path,
                allow_startup_update,
                diagnostic_motion,
            ))
        }),
        diagnostic,
        &primary,
    )
}
