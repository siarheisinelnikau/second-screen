//! Bounded offscreen rendering of real UI components. No window, app workers or I/O beyond PNGs.
use egui_software_backend::{BufferMutRef, ColorFieldOrder, EguiSoftwareRender};
use second_screen::{
    i18n::Language,
    settings::{Settings, Theme},
    splash::Splash,
    ui::{self, HostView, Page, UpdateView},
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .ok_or("Supply an isolated output directory")?;
    std::fs::create_dir_all(&output)?;
    let started = Instant::now();
    for (name, width, height, scenario) in [
        ("connect", 820, 760, 0),
        ("pairing", 820, 760, 1),
        ("settings", 820, 760, 2),
        ("connect-narrow", 640, 640, 0),
        ("extend-setup", 820, 760, 3),
        ("driver-missing", 820, 760, 4),
        ("startup", 820, 760, 5),
        ("settings-light", 640, 640, 6),
    ] {
        let ctx = egui::Context::default();
        let (_, brand) = ui::brand(&ctx)?;
        // The intro as the tablet's screen comes on and the desktop extends onto it.
        let mut intro = (scenario == 5).then(|| Splash::still(1080.));
        let mut renderer = EguiSoftwareRender::new(ColorFieldOrder::Rgba);
        let mut pixels = vec![[0u8; 4]; width * height];
        let mut settings = Settings {
            bind_ip: "192.168.1.20".into(),
            ..Default::default()
        };
        if scenario == 6 {
            settings.language = Language::German;
            settings.theme = Theme::Light;
            settings.show_splash_on_launch = false;
        }
        ui::apply_theme(&ctx, settings.theme);
        let mut trusted = false;
        if scenario == 3 || scenario == 4 {
            settings.stream.source = second_screen::capture::SourceKind::VirtualDisplay;
        }
        let show_settings = scenario == 2 || scenario == 6;
        let mut page = if show_settings {
            Page::Settings
        } else {
            Page::Connect
        };
        let mut host = HostView {
            address: "http://192.168.1.20:7420".into(),
            code: "7K3M9R2AX4".into(),
            ..Default::default()
        };
        if scenario == 4 {
            host.approved = true;
            host.peer = Some("192.168.1.42".into());
            host.error = Some("SecondScreen virtual-display driver is not installed. See the driver build guide; this app never installs it.".into());
        }
        let update = UpdateView {
            message: second_screen::i18n::tr(
                settings.language,
                "You have the latest published stable version.",
            )
            .into(),
            busy: false,
            available: None,
            progress: None,
            installer_error: None,
        };
        // Four finite frames settle fonts/layout. This never enters a native event loop.
        for frame in 0..4 {
            if started.elapsed() > Duration::from_secs(20) {
                return Err("Offscreen rendering deadline exceeded".into());
            }
            let result = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width as f32, height as f32),
                    )),
                    time: Some(frame as f64 / 60.0),
                    ..Default::default()
                },
                |ctx| {
                    if let Some(intro) = &mut intro {
                        intro.paint(ctx, settings.language);
                        return;
                    }
                    ui::header(ctx, &brand, &mut page, settings.language);
                    ui::content(ctx, |surface| {
                        if show_settings {
                            ui::preferences(surface, &mut settings);
                            ui::updates(
                                surface,
                                &mut settings.startup_updates,
                                &update,
                                settings.language,
                            );
                        } else {
                            ui::connect(
                                surface,
                                &mut settings,
                                &mut trusted,
                                if scenario == 1 || scenario == 4 {
                                    Some(&host)
                                } else {
                                    None
                                },
                                false,
                                "",
                            );
                        }
                    });
                },
            );
            let primitives = ctx.tessellate(result.shapes, result.pixels_per_point);
            renderer.render(
                &mut BufferMutRef::new(&mut pixels, width, height),
                &primitives,
                &result.textures_delta,
                result.pixels_per_point,
            );
        }
        let rgba: Vec<u8> = pixels.into_iter().flatten().collect();
        image::save_buffer(
            output.join(format!("{name}.png")),
            &rgba,
            width as u32,
            height as u32,
            image::ColorType::Rgba8,
        )?;
    }
    std::fs::write(
        output.join("capture.txt"),
        "SecondScreen UI components with isolated fixtures at 1x scale. Four frames per image through the production CPU rasterizer. No native window, GDI presentation, network or devices.\n",
    )?;
    println!(
        "Saved offscreen component captures to {} in {:?}",
        output.display(),
        started.elapsed()
    );
    Ok(())
}
