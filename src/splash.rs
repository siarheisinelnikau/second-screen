//! The opening illustration carries a desktop preview from the PC to the tablet.

use crate::i18n::{Language, tr};
use egui::{
    Align2, Color32, Context, FontId, Id, LayerId, Order, Painter, Rect, Stroke, StrokeKind,
    TextureHandle, TextureOptions, pos2, vec2,
};

pub const HANDOFF: f32 = 0.81;
const INK: Color32 = Color32::from_rgb(12, 21, 39);
const PORCELAIN: Color32 = Color32::from_rgb(227, 236, 255);
const SILVER_BLUE: Color32 = Color32::from_rgb(146, 174, 231);
const UV: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

pub fn backdrop(ctx: &Context) -> image::ImageResult<TextureHandle> {
    let image =
        image::load_from_memory(include_bytes!("../assets/SecondScreen-splash.jpg"))?.into_rgba8();
    let colors = egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    );
    Ok(ctx.load_texture(
        "SecondScreen splash backdrop",
        colors,
        TextureOptions::LINEAR,
    ))
}

pub fn paint(
    ctx: &Context,
    brand: &TextureHandle,
    backdrop: &TextureHandle,
    language: Language,
    progress: f32,
) {
    let viewport = ctx.content_rect();
    let reveal = ease(HANDOFF, 1.0, progress);
    let clip = Rect::from_min_max(
        pos2(viewport.left(), egui::lerp(viewport.y_range(), reveal)),
        viewport.max,
    );
    let painter = ctx
        .layer_painter(LayerId::new(
            Order::Foreground,
            Id::new("launch-illustration"),
        ))
        .with_clip_rect(clip);
    let style = ctx.style();
    painter.rect_filled(viewport, 0, style.visuals.panel_fill);
    let width = (viewport.width() - 64.0).clamp(1.0, 694.0);
    let height = (width * 0.49).min((viewport.height() - 150.0).max(1.0));
    let stage = Rect::from_center_size(viewport.center(), vec2(width, height));
    let mark = Rect::from_min_size(stage.left_top() - vec2(0.0, 43.0), vec2(28.0, 28.0));
    painter.image(brand.id(), mark, UV, Color32::WHITE);
    painter.text(
        mark.right_center() + vec2(10.0, 0.0),
        Align2::LEFT_CENTER,
        "SecondScreen",
        FontId::proportional(22.0),
        style.visuals.text_color(),
    );
    let footer = stage.left_bottom() + vec2(0.0, 22.0);
    let footer_color = if style.visuals.dark_mode {
        Color32::from_rgb(163, 183, 212)
    } else {
        Color32::from_rgb(61, 82, 114)
    };
    painter.text(
        footer,
        Align2::LEFT_CENTER,
        tr(language, "Starting…"),
        FontId::proportional(15.0),
        footer_color,
    );
    painter.text(
        pos2(stage.right(), footer.y),
        Align2::RIGHT_CENTER,
        tr(language, "Click or press a key to skip"),
        FontId::proportional(14.0),
        footer_color,
    );
    painter.rect_filled(stage.translate(vec2(0.0, 6.0)), 4, INK.gamma_multiply(0.3));
    painter.image(backdrop.id(), stage, UV, Color32::WHITE);
    devices(&painter.with_clip_rect(stage), stage, progress);
    painter.rect_stroke(
        stage,
        0,
        Stroke::new(1.0_f32, SILVER_BLUE.gamma_multiply(0.52)),
        StrokeKind::Inside,
    );
    if reveal > 0.0 {
        painter.line_segment(
            [clip.left_top(), clip.right_top()],
            Stroke::new(1.0_f32, SILVER_BLUE.gamma_multiply(1.0 - reveal)),
        );
    }
}

fn devices(painter: &Painter, stage: Rect, progress: f32) {
    let point = |x, y| {
        pos2(
            egui::lerp(stage.x_range(), x),
            egui::lerp(stage.y_range(), y),
        )
    };
    let monitor = Rect::from_min_max(point(0.09, 0.24), point(0.48, 0.71));
    let tablet = Rect::from_min_max(point(0.69, 0.23), point(0.91, 0.80));
    let foot = monitor.center_bottom();
    painter.rect_filled(
        Rect::from_center_size(foot + vec2(0.0, 8.0), vec2(22.0, 19.0)),
        3,
        INK,
    );
    painter.rect_filled(
        Rect::from_center_size(foot + vec2(0.0, 23.0), vec2(70.0, 5.0)),
        2,
        SILVER_BLUE.gamma_multiply(0.65),
    );
    bezel(painter, monitor, SILVER_BLUE);
    let glow = ease(0.62, 0.79, progress);
    let tablet_edge = SILVER_BLUE.lerp_to_gamma(PORCELAIN, glow);
    let halo = glow * (1.0 - ease(0.74, 0.90, progress));
    painter.rect_stroke(
        tablet.expand(7.0 + glow * 5.0),
        16,
        Stroke::new(3.0_f32, SILVER_BLUE.gamma_multiply(halo)),
        StrokeKind::Inside,
    );
    bezel(painter, tablet, tablet_edge);
    painter.circle_filled(
        tablet.center_top() + vec2(0.0, 5.0),
        1.4,
        tablet_edge.gamma_multiply(0.8),
    );

    let start = monitor.center() + vec2(0.0, -9.0);
    let end = tablet.center() + vec2(0.0, -13.0);
    let travel = ease(0.17, 0.70, progress);
    let arc = |t: f32| start.lerp(end, t) - vec2(0.0, 43.0 * (std::f32::consts::PI * t).sin());
    if travel > 0.02 {
        let trail: Vec<_> = (0..=16).map(|i| arc(travel * i as f32 / 16.0)).collect();
        painter.add(egui::Shape::line(
            trail,
            Stroke::new(2.0_f32, PORCELAIN.gamma_multiply(0.62 * (1.0 - glow))),
        ));
        for offset in [0.09, 0.17, 0.26] {
            painter.circle_filled(
                arc((travel - offset).max(0.0)),
                2.5,
                SILVER_BLUE.gamma_multiply(0.88 * (1.0 - glow)),
            );
        }
    }

    let desktop_size = vec2(monitor.width() * 0.65, monitor.height() * 0.62);
    let tablet_size = vec2(tablet.width() * 0.73, tablet.height() * 0.43);
    if travel > 0.0 {
        preview(painter, Rect::from_center_size(start, desktop_size), false);
    }
    let moving = Rect::from_center_size(
        arc(travel),
        desktop_size + (tablet_size - desktop_size) * travel,
    );
    preview(painter, moving, true);
}

fn bezel(painter: &Painter, frame: Rect, edge: Color32) {
    painter.rect_filled(
        frame.translate(vec2(0.0, 6.0)),
        10,
        INK.gamma_multiply(0.85),
    );
    painter.rect_filled(frame, 10, INK);
    painter.rect_stroke(frame, 10, Stroke::new(1.3_f32, edge), StrokeKind::Inside);
    painter.rect_filled(frame.shrink(8.0), 5, Color32::from_rgb(20, 33, 59));
}

fn preview(painter: &Painter, window: Rect, active: bool) {
    let (body, header, ink) = if active {
        (
            PORCELAIN,
            Color32::from_rgb(171, 197, 250),
            Color32::from_rgb(61, 93, 162),
        )
    } else {
        (
            Color32::from_rgb(45, 67, 109),
            Color32::from_rgb(59, 83, 132),
            SILVER_BLUE,
        )
    };
    let top = Rect::from_min_max(
        window.min,
        pos2(window.right(), window.top() + window.height() * 0.24),
    );
    painter.rect_filled(
        window.translate(vec2(0.0, 4.0)),
        6,
        INK.gamma_multiply(0.55),
    );
    painter.rect_filled(window, 6, body);
    painter.rect_filled(
        top,
        egui::CornerRadius {
            nw: 6,
            ne: 6,
            ..Default::default()
        },
        header,
    );
    for i in 0..3 {
        painter.circle_filled(
            top.left_center() + vec2(7.0 + i as f32 * 6.0, 0.0),
            1.5,
            ink,
        );
    }
    let center = window.center() + vec2(0.0, window.height() * 0.12);
    let thumbnail = Rect::from_center_size(
        pos2(window.left() + window.width() * 0.27, center.y),
        vec2(window.width() * 0.36, window.height() * 0.48),
    );
    painter.rect_filled(thumbnail, 3, ink.gamma_multiply(0.27));
    painter.add(egui::Shape::line(
        vec![
            thumbnail.left_bottom() - vec2(0.0, 3.0),
            thumbnail.center() - vec2(3.0, 3.0),
            thumbnail.center_bottom() + vec2(5.0, -6.0),
            thumbnail.right_top() + vec2(-3.0, 4.0),
        ],
        Stroke::new(1.5_f32, ink),
    ));
    for (row, length) in [0.38, 0.25, 0.32].into_iter().enumerate() {
        let from = pos2(
            window.left() + window.width() * 0.52,
            center.y + (row as f32 - 1.0) * window.height() * 0.14,
        );
        painter.line_segment(
            [from, from + vec2(window.width() * length, 0.0)],
            Stroke::new(1.4_f32, ink.gamma_multiply(0.68)),
        );
    }
}

fn ease(start: f32, end: f32, progress: f32) -> f32 {
    let t = ((progress - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
