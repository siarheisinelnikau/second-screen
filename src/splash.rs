//! The startup intro: a steel monitor and a tablet settle in, a window lifts off the monitor and
//! glides to the tablet, the tablet's screen comes on like a picture tube and the wallpaper
//! extends across both screens. The tablet has become a second display.
//!
//! The intro follows the family of the Desktop Radio and YouTube Web intros: the window colour
//! as backdrop with quiet corner lights, polished steel with bevels and a glint, an accent charge
//! with two pulse rings, the name over a link rule and a caption, then an iris from the tablet's
//! screen onto the app, which steps forward into place. The steel and the screens are shaded per
//! pixel into a texture at the window's physical resolution; glows, rings, text and the iris are
//! egui shapes.

use crate::{
    i18n::{Language, tr},
    ui,
};
use egui::{
    Align2, Color32, ColorImage, Context, FontId, Id, LayerId, Mesh, Order, Painter, Pos2, Rect,
    Shape, Stroke, TextureHandle, TextureId, TextureOptions, Vec2,
    emath::TSTransform,
    epaint::Vertex,
    pos2,
    text::{LayoutJob, TextFormat},
    vec2,
};
use std::{
    f32::consts::TAU,
    time::{Duration, Instant},
};

/// Paint interval while the intro plays. A late paint skips frames instead of stretching it.
pub const FRAME: Duration = Duration::from_millis(15);
/// The intro ends here with the app fully revealed.
pub const END_MS: f32 = 1800.;
/// A click, tap or key runs the ending over this time.
const DISMISS_MS: f32 = 340.;

// Stages in milliseconds of intro time.
/// Each device fades in, rises into place on a spring and settles; the tablet comes in later
/// from the right.
const ARRIVALS: [(f32, Vec2); 2] = [(40., vec2(0., 10.)), (150., vec2(18., 4.))];
/// The corner lights and the halo fade in over the window colour.
const LIGHTS: (f32, f32) = (0., 300.);
const ARRIVAL_FADE: f32 = 170.;
const ARRIVAL_SETTLE: f32 = 440.;
const LIFT: (f32, f32) = (360., 500.);
const GLIDE: (f32, f32) = (440., 820.);
/// The window lands by folding into a bright line across the tablet's glass...
const COLLAPSE: (f32, f32) = (790., 860.);
/// ...from which the picture opens like a tube coming on.
const POWER: (f32, f32) = (860., 960.);
const EXTEND: (f32, f32) = (900., 1180.);
const GLINT: (f32, f32) = (380., 1080.);
const CHARGE: [f32; 4] = [860., 970., 1050., 1230.];
/// The monitor's steel charges this much after the tablet's.
const CHARGE_STAGGER: f32 = 70.;
const PULSES: [(f32, f32); 2] = [(880., 1.), (1000., 0.7)];
const PULSE_MS: f32 = 420.;
const TITLE: (f32, f32) = (340., 600.);
const RULE: (f32, f32) = (400., 640.);
const ENDPOINTS: (f32, f32) = (540., 800.);
const CAPTION: (f32, f32) = (500., 760.);
const TEXT_FADE: (f32, f32) = (1290., 1460.);
const EXIT: (f32, f32) = (1400., 1720.);
const OPEN_START: f32 = 1460.;
/// The app is laid out under the solid backdrop this long before the iris opens.
const CONTENT_LEAD: f32 = 120.;
/// The share of the iris that is clear; the rest is its soft edge.
const IRIS_CLEAR: f32 = 0.68;
const FLIGHT: f32 = 0.32;
const CONTENT_DEPTH: f32 = 0.08;

// The mark in its own units: the devices stand on a desk at y = 144.
const MARK: Rect = Rect::from_min_max(pos2(0., 0.), pos2(284., 146.));
/// Everything the mark draws, the window's flight and the shadows included.
const BOUNDS: Rect = Rect::from_min_max(pos2(-14., -64.), pos2(298., 154.));
const DEVICE_BOUNDS: Rect = Rect::from_min_max(pos2(-14., -2.), pos2(298., 154.));
const MONITOR: RoundBox = RoundBox::new(92., 59., 92., 59., 9.);
const MONITOR_GLASS: RoundBox = RoundBox::new(92., 58., 85.5, 51.5, 3.);
const NECK: RoundBox = RoundBox::new(92., 127., 10., 12., 2.);
const FOOT: RoundBox = RoundBox::new(92., 140.6, 36., 3.4, 3.4);
const TASKBAR: f32 = 102.;
const TABLET: RoundBox = RoundBox::new(242., 85., 42., 59., 11.);
const TABLET_GLASS: RoundBox = RoundBox::new(242., 85., 36.5, 53.5, 6.);
const CAMERA: Pos2 = pos2(242., 28.8);
/// The centre of the tablet's screen: the window lands, the screen lights and the iris opens here.
const FOCUS: Pos2 = pos2(242., 85.);
const PIVOTS: [Pos2; 2] = [pos2(92., 144.), pos2(242., 144.)];
const CARD_START: (Pos2, Vec2) = (pos2(84., 50.), vec2(88., 56.));
const CARD_END: Vec2 = vec2(62., 39.5);
/// The control point of the window's arc from the monitor to the tablet.
const ARC: Pos2 = pos2(168., -62.);
const LINE_HALF: Vec2 = vec2(34.3, 0.7);
const TRAIL_POINTS: usize = 16;
/// The wallpaper spans the monitor's glass and then both screens.
const WALL_LEFT: f32 = 6.5;
const WALL_SPANS: (f32, f32) = (171., 272.);
const BEVEL: [(f32, f32); 5] = [(0., 1.), (0.38, 0.8), (0.57, 0.3), (0.72, 0.97), (1., 0.56)];

const TITLE_HEIGHT: f32 = 29.;
const CAPTION_HEIGHT: f32 = 17.;
const RULE_HALF: f32 = 96.;
const WARM: Color32 = Color32::from_rgb(0xe1, 0xc9, 0x92);

/// Colours of what the screens show; they glow the same in both appearances.
const WALL_TOP: [f32; 3] = rgb(0x0d1a33);
const WALL_BOTTOM: [f32; 3] = rgb(0x1f3a72);
const AURORA: [f32; 3] = rgb(0x6f9cff);
const TEAL: [f32; 3] = rgb(0x5fc7b7);
const CORE: [f32; 3] = rgb(0xe8f0ff);
const LINE: [f32; 3] = rgb(0xeef4ff);
const GLASS_DARK: [f32; 3] = rgb(0x070b13);
const GLASS_LIFT: [f32; 3] = rgb(0x1e2a3d);
const PAPER: [f32; 3] = rgb(0xe6eeff);
const HEADER: [f32; 3] = rgb(0xadc8fb);
const INK: [f32; 3] = rgb(0x3a5a9c);
const TILE: [f32; 3] = rgb(0xc3d6fb);
const SHADOW: [f32; 3] = [0., 0., 0.];

/// The intro's clock and its textures. Created when the intro starts and dropped when it ends.
#[derive(Default)]
pub struct Splash {
    started: Option<Instant>,
    dismissed: Option<Instant>,
    millis: f32,
    dismissal: f32,
    /// The backdrop is shaded once for each window size and appearance.
    backdrop: Option<(([usize; 2], bool), TextureHandle)>,
    mark: Option<TextureHandle>,
}

impl Splash {
    /// The intro held at `millis`, for previews.
    pub fn still(millis: f32) -> Self {
        Self {
            millis: millis.clamp(0., END_MS),
            ..Self::default()
        }
    }

    /// Moves the intro to `now` and answers whether it has ended. Intro time is wall-clock time
    /// since the first presented frame, so a late paint skips frames rather than stretching it.
    pub fn advance(&mut self, now: Instant) -> bool {
        let since = |at: Instant| (now.saturating_duration_since(at).as_secs_f64() * 1000.) as f32;
        self.millis = self.started.map_or(0., since).min(END_MS);
        self.dismissal = self
            .dismissed
            .map_or(0., |at| (since(at) / DISMISS_MS).min(1.));
        self.millis >= END_MS || self.dismissal >= 1.
    }

    /// Starts the clock with the first presented frame and answers when the next one is due.
    pub fn presented(&mut self, now: Instant) -> Instant {
        let started = *self.started.get_or_insert(now);
        let mut end = started + Duration::from_millis(END_MS as u64);
        if let Some(at) = self.dismissed {
            end = end.min(at + Duration::from_millis(DISMISS_MS as u64));
        }
        (now + FRAME).min(end)
    }

    /// Runs the ending at once: the mark flies off and the iris opens onto the app.
    pub fn dismiss(&mut self, now: Instant) {
        self.dismissed.get_or_insert(now);
    }

    /// How far the intro has played, 0..1.
    pub fn progress(&self) -> f32 {
        self.millis / END_MS
    }

    /// Whether the app must be laid out this frame: shortly before the iris opens it, hidden
    /// under the solid backdrop until then.
    pub fn shows_content(&self) -> bool {
        self.dismissed.is_some() || self.millis >= OPEN_START - CONTENT_LEAD
    }

    pub fn paint(&mut self, ctx: &Context, language: Language) {
        let scene = Scene::new(self.millis, self.dismissal);
        let viewport = ctx.content_rect();
        let layout = Layout::new(viewport);
        let palette = Palette::of(ctx);
        let focus = layout.point(FOCUS);
        ctx.set_transform_layer(
            LayerId::background(),
            scene.content().map_or(TSTransform::IDENTITY, |scale| {
                TSTransform::new(focus.to_vec2() * (1. - scale), scale)
            }),
        );
        let painter = ctx
            .layer_painter(LayerId::new(Order::Foreground, Id::new("startup-intro")))
            .with_clip_rect(viewport);
        let open = STANDARD.at(scene.open);
        self.paint_backdrop(ctx, &painter, &layout, &palette, focus, open);
        if scene.out <= 0. {
            return;
        }

        let t = scene.t;
        let out = scene.out;
        // The mark leaves by flying past the viewer from the tablet's screen.
        let flight = 1. + FLIGHT * ACCELERATE.at(scene.leave);
        let units = layout.scale * flight;
        // The tablet's screen lights the room once it is on, brightest at the charge.
        let charge_now = charge(t);
        let lit = charge_now.max(0.45 * ease(t, POWER.0, POWER.1));
        if lit > 0. {
            glow(
                &painter,
                focus,
                Vec2::splat(135. * units),
                &[
                    (0., palette.accent.gamma_multiply(0.42 * lit * out)),
                    (0.45, palette.accent.gamma_multiply(0.12 * lit * out)),
                    (1., Color32::TRANSPARENT),
                ],
            );
        }
        for (start, brightness) in PULSES {
            let pulse = span(t, start, start + PULSE_MS);
            if pulse > 0. && pulse < 1. {
                let grow = 150. * layout.scale * (0.04 + 0.5 * STANDARD.at(pulse));
                painter.add(Shape::closed_line(
                    rounded_outline(
                        focus,
                        TABLET_GLASS.half * units + Vec2::splat(grow),
                        TABLET_GLASS.radius * units + grow,
                    ),
                    Stroke::new(
                        1.5_f32,
                        palette
                            .accent
                            .gamma_multiply(0.5 * (1. - pulse).powi(2) * brightness * out),
                    ),
                ));
            }
        }
        self.paint_mark(ctx, &painter, &scene, &palette, focus, layout.scale, flight);

        let text = scene.text;
        if text <= 0. {
            return;
        }
        let center = layout.center_x;
        let title = ease(t, TITLE.0, TITLE.1);
        if title > 0. {
            bold_text(
                &painter,
                pos2(center, layout.title_top + 6. * (1. - title)),
                "SecondScreen",
                mix(palette.text, palette.accent, charge_now * 0.85).gamma_multiply(title * text),
            );
        }
        link_rule(&painter, pos2(center, layout.rule_y), t, &palette, text);
        let caption = ease(t, CAPTION.0, CAPTION.1);
        if caption > 0. {
            painter.text(
                pos2(center, layout.caption_top + 6. * (1. - caption)),
                Align2::CENTER_TOP,
                tr(language, "Room for another perspective.").trim_end_matches('.'),
                FontId::proportional(14.),
                palette.muted.gamma_multiply(caption * text),
            );
        }
    }

    fn paint_backdrop(
        &mut self,
        ctx: &Context,
        painter: &Painter,
        layout: &Layout,
        palette: &Palette,
        focus: Pos2,
        open: f32,
    ) {
        let area = painter.clip_rect();
        let ppp = ctx.pixels_per_point();
        let size = [
            (area.width() * ppp).round().max(1.) as usize,
            (area.height() * ppp).round().max(1.) as usize,
        ];
        // The first frame is only the window colour, so that the window shows at once; the lit
        // backdrop is shaded for the next one.
        if self.millis <= 0. && self.backdrop.is_none() {
            painter.rect_filled(area, 0, palette.window);
            return;
        }
        let key = (size, palette.light);
        let texture = match &self.backdrop {
            Some((shaded, texture)) if *shaded == key => texture.id(),
            _ => {
                let halo = (layout.point(MARK.center()), vec2(205., 150.) * layout.scale);
                let image = backdrop_image(size, area, ppp, halo, palette);
                let texture =
                    ctx.load_texture("startup-intro-backdrop", image, TextureOptions::LINEAR);
                let id = texture.id();
                self.backdrop = Some((key, texture));
                id
            }
        };
        let shown = Rect::from_min_size(area.min, vec2(size[0] as f32, size[1] as f32) / ppp);
        if open > 0. {
            iris(painter, texture, shown, focus, open);
            return;
        }
        // The lights fade in over the plain window colour.
        let reveal = ease(self.millis, LIGHTS.0, LIGHTS.1);
        if reveal < 1. {
            painter.rect_filled(area, 0, palette.window);
        }
        let mut mesh = Mesh::with_texture(texture);
        mesh.add_rect_with_uv(
            shown,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE.gamma_multiply(reveal),
        );
        painter.add(Shape::mesh(mesh));
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_mark(
        &mut self,
        ctx: &Context,
        painter: &Painter,
        scene: &Scene,
        palette: &Palette,
        focus: Pos2,
        scale: f32,
        flight: f32,
    ) {
        // Nothing of the mark shows before the monitor starts to arrive.
        if scene.t <= ARRIVALS[0].0 {
            return;
        }
        let ppp = ctx.pixels_per_point();
        let units = scale * flight;
        let place = |p: Pos2| focus + (p - FOCUS) * units;
        // Only the window's flight reaches above the devices.
        let bounds = if (LIFT.0..COLLAPSE.1).contains(&scene.t) {
            BOUNDS
        } else {
            DEVICE_BOUNDS
        };
        let shown =
            Rect::from_two_pos(place(bounds.min), place(bounds.max)).intersect(painter.clip_rect());
        let min = pos2((shown.min.x * ppp).floor(), (shown.min.y * ppp).floor());
        let max = pos2((shown.max.x * ppp).ceil(), (shown.max.y * ppp).ceil());
        if max.x <= min.x || max.y <= min.y {
            return;
        }
        let size = [(max.x - min.x) as usize, (max.y - min.y) as usize];
        let step = 1. / (units * ppp);
        let origin = FOCUS + (pos2(min.x / ppp, min.y / ppp) - focus) / units;
        let image = Mark::new(scene, palette).raster(size, origin, step);
        // A new texture for every frame: the CPU renderer reuses a primitive it has already
        // rasterized while its texture and geometry are the same, so updating one texture in
        // place would leave the first frame of the mark on screen.
        let texture =
            self.mark
                .insert(ctx.load_texture("startup-intro-mark", image, TextureOptions::LINEAR));
        let mut mesh = Mesh::with_texture(texture.id());
        mesh.add_rect_with_uv(
            Rect::from_min_max(
                pos2(min.x / ppp, min.y / ppp),
                pos2(max.x / ppp, max.y / ppp),
            ),
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        painter.add(Shape::mesh(mesh));
    }
}

/// Leaves the app at its own size once the intro is over.
pub fn release(ctx: &Context) {
    ctx.set_transform_layer(LayerId::background(), TSTransform::IDENTITY);
}

/// The name of a diagnostic capture taken at `progress` through the intro.
pub fn stage(progress: f32) -> Option<&'static str> {
    let t = progress * END_MS;
    if (GLIDE.0 + 120. ..GLIDE.0 + 240.).contains(&t) {
        Some("02-transfer")
    } else if (CHARGE[1]..CHARGE[2]).contains(&t) {
        Some("03-tablet")
    } else if t >= OPEN_START + 120. {
        Some("04-handoff")
    } else {
        None
    }
}

/// Where everything stands at one moment of the intro.
#[derive(Clone, Copy)]
struct Scene {
    t: f32,
    /// How far the iris has opened, 0..1 before easing.
    open: f32,
    /// How far the mark has flown past the viewer, 0..1 before easing.
    leave: f32,
    out: f32,
    text: f32,
}

impl Scene {
    fn new(millis: f32, dismissal: f32) -> Self {
        let leave = span(millis, EXIT.0, EXIT.1).max(dismissal);
        Self {
            t: millis,
            open: span(millis, OPEN_START, END_MS).max(dismissal),
            leave,
            out: 1. - STANDARD.at(leave),
            // The text clears before the app's own labels show through the iris.
            text: (1. - ease(millis, TEXT_FADE.0, TEXT_FADE.1))
                .min(1. - STANDARD.at((dismissal * 2.).min(1.))),
        }
    }

    /// The scale of the app around the tablet's screen while the iris opens, or None while the
    /// app stays hidden.
    fn content(&self) -> Option<f32> {
        (self.open > 0.).then(|| 1. - CONTENT_DEPTH * (1. - DECELERATE.at(self.open)))
    }
}

/// The mark and the text block centred in the window.
struct Layout {
    scale: f32,
    origin: Pos2,
    center_x: f32,
    title_top: f32,
    rule_y: f32,
    caption_top: f32,
}

impl Layout {
    fn new(viewport: Rect) -> Self {
        let scale = (viewport.width() * 0.46 / MARK.width())
            .min(viewport.height() * 0.26 / MARK.height())
            .clamp(0.5, 1.45);
        let height = MARK.height() * scale;
        let block = height + 24. + TITLE_HEIGHT + 14. + 12. + CAPTION_HEIGHT;
        // The window's arc rises above the devices, so the block sits a little low.
        let top = viewport.top() + ((viewport.height() - block) * 0.5 + 14. * scale).max(0.);
        let center_x = viewport.center().x;
        let title_top = top + height + 24.;
        let rule_y = title_top + TITLE_HEIGHT + 14.;
        Self {
            scale,
            origin: pos2(center_x - MARK.center().x * scale, top),
            center_x,
            title_top,
            rule_y,
            caption_top: rule_y + 12.,
        }
    }

    fn point(&self, p: Pos2) -> Pos2 {
        self.origin + p.to_vec2() * self.scale
    }
}

#[derive(Clone, Copy)]
struct Palette {
    window: Color32,
    text: Color32,
    muted: Color32,
    accent: Color32,
    outline: Color32,
    light: bool,
}

impl Palette {
    fn of(ctx: &Context) -> Self {
        let visuals = &ctx.style().visuals;
        let dark = visuals.dark_mode;
        Self {
            window: visuals.panel_fill,
            text: visuals.override_text_color.unwrap_or(visuals.text_color()),
            muted: ui::muted_color(dark),
            accent: ui::accent_color(dark),
            outline: if dark {
                Color32::from_rgb(0x2c, 0x3b, 0x51)
            } else {
                Color32::from_rgb(0xbd, 0xcc, 0xdf)
            },
            light: !dark,
        }
    }
}

/// The backdrop around the iris opening from the tablet's screen: rings textured with the
/// backdrop, clear inside, feathered to solid and solid out past the window's corners.
fn iris(painter: &Painter, texture: TextureId, area: Rect, focus: Pos2, open: f32) {
    const SEGMENTS: u32 = 128;
    let reach = [
        area.left_top(),
        area.right_top(),
        area.left_bottom(),
        area.right_bottom(),
    ]
    .into_iter()
    .map(|corner| corner.distance(focus))
    .fold(0., f32::max)
        + 2.;
    let radius = (reach * open / IRIS_CLEAR).max(1.);
    if radius * IRIS_CLEAR >= reach {
        return;
    }
    let mut mesh = Mesh::with_texture(texture);
    for (ring, alpha) in [
        (radius * IRIS_CLEAR, 0.),
        (radius, 1.),
        (radius.max(reach) + 1., 1.),
    ] {
        for k in 0..SEGMENTS {
            let angle = TAU * k as f32 / SEGMENTS as f32;
            let pos = focus + vec2(angle.cos(), angle.sin()) * ring;
            mesh.vertices.push(Vertex {
                pos,
                uv: ((pos - area.min) / area.size()).to_pos2(),
                color: Color32::WHITE.gamma_multiply(alpha),
            });
        }
    }
    for ring in 0..2 {
        let inner = ring * SEGMENTS;
        let outer = inner + SEGMENTS;
        for k in 0..SEGMENTS {
            let next = (k + 1) % SEGMENTS;
            mesh.add_triangle(inner + k, outer + k, outer + next);
            mesh.add_triangle(inner + k, outer + next, inner + next);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// Shades an image row by row on a few threads.
fn shade_rows(
    [width, height]: [usize; 2],
    shade: impl Fn(usize, usize) -> Color32 + Sync,
) -> ColorImage {
    let mut pixels = vec![Color32::TRANSPARENT; width * height];
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().clamp(1, 4));
    let rows = height.div_ceil(threads).max(1);
    let shade = &shade;
    std::thread::scope(|scope| {
        for (band, pixels) in pixels.chunks_mut(rows * width).enumerate() {
            scope.spawn(move || {
                for (row, line) in pixels.chunks_mut(width).enumerate() {
                    for (column, pixel) in line.iter_mut().enumerate() {
                        *pixel = shade(column, band * rows + row);
                    }
                }
            });
        }
    });
    ColorImage::new([width, height], pixels)
}

/// The window colour with a cool light at the top right, a warm one at the bottom left and a
/// halo of the accent behind the mark, with a little noise against banding.
fn backdrop_image(
    size: [usize; 2],
    area: Rect,
    ppp: f32,
    halo: (Pos2, Vec2),
    palette: &Palette,
) -> ColorImage {
    let window = color(palette.window);
    let accent = color(palette.accent);
    let warm = color(WARM);
    let core = color(mix(palette.window, palette.accent, 0.30));
    let rim = color(mix(palette.window, palette.accent, 0.13));
    let short = area.width().min(area.height());
    let cool_at = area.min + area.size() * vec2(0.94, 0.06);
    let warm_at = area.min + area.size() * vec2(0.03, 0.98);
    shade_rows(size, |column, row| {
        let p = area.min + vec2(column as f32 + 0.5, row as f32 + 0.5) / ppp;
        let cool = ramp(
            &[(0., 0.09), (0.5, 0.025), (1., 0.)],
            p.distance(cool_at) / (short * 1.1),
        );
        let mut c = lerp3(window, accent, cool);
        c = lerp3(
            c,
            warm,
            0.035 * (1. - p.distance(warm_at) / (short * 0.85)).max(0.),
        );
        let r = ((p - halo.0) / halo.1).length();
        if r < 1. {
            let (tone, alpha) = if r < 0.5 {
                (lerp3(core, rim, r * 2.), 1. - 0.36 * r * 2.)
            } else {
                (rim, 0.64 * (2. - r * 2.))
            };
            c = lerp3(c, tone, alpha);
        }
        Pixel::opaque(c).color(1., dither(column, row))
    })
}

/// Noise of half a step of 8-bit colour that breaks up bands in smooth gradients.
fn dither(column: usize, row: usize) -> f32 {
    let hash = (column as u32).wrapping_mul(0x9e37_79b1) ^ (row as u32).wrapping_mul(0x85eb_ca77);
    (hash.wrapping_mul(0x2c1b_3c6d) >> 24) as f32 / 255. - 0.5
}

/// A radial gradient through `stops`, which start at the centre, stretched to `radius`.
fn glow(painter: &Painter, center: Pos2, radius: Vec2, stops: &[(f32, Color32)]) {
    const SEGMENTS: u32 = 96;
    if radius.min_elem() <= 0. || stops.iter().all(|(_, color)| color.a() == 0) {
        return;
    }
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, stops[0].1);
    for &(at, color) in &stops[1..] {
        for k in 0..SEGMENTS {
            let angle = TAU * k as f32 / SEGMENTS as f32;
            mesh.colored_vertex(
                center + vec2(angle.cos() * radius.x, angle.sin() * radius.y) * at,
                color,
            );
        }
    }
    for k in 0..SEGMENTS {
        mesh.add_triangle(0, 1 + k, 1 + (k + 1) % SEGMENTS);
    }
    for ring in 1..stops.len() as u32 - 1 {
        let inner = 1 + (ring - 1) * SEGMENTS;
        let outer = inner + SEGMENTS;
        for k in 0..SEGMENTS {
            let next = (k + 1) % SEGMENTS;
            mesh.add_triangle(inner + k, outer + k, outer + next);
            mesh.add_triangle(inner + k, outer + next, inner + next);
        }
    }
    painter.add(Shape::mesh(mesh));
}

/// The outline of a rounded rectangle, for the pulse rings.
fn rounded_outline(center: Pos2, half: Vec2, radius: f32) -> Vec<Pos2> {
    const ARC: usize = 10;
    let radius = radius.min(half.min_elem());
    let corners = [
        (vec2(half.x, half.y), 0.),
        (vec2(-half.x, half.y), 0.25),
        (vec2(-half.x, -half.y), 0.5),
        (vec2(half.x, -half.y), 0.75),
    ];
    let mut points = Vec::with_capacity(4 * (ARC + 1));
    for (corner, turn) in corners {
        let pivot = center + corner - vec2(corner.x.signum(), corner.y.signum()) * radius;
        for k in 0..=ARC {
            let angle = TAU * (turn + 0.25 * k as f32 / ARC as f32);
            points.push(pivot + vec2(angle.cos(), angle.sin()) * radius);
        }
    }
    points
}

/// The name, drawn a little heavier than the interface font by three close passes.
fn bold_text(painter: &Painter, top: Pos2, text: &str, color: Color32) {
    let galley = painter.layout_job(LayoutJob::single_section(
        text.to_owned(),
        TextFormat {
            font_id: FontId::proportional(24.),
            color,
            extra_letter_spacing: 0.6,
            ..Default::default()
        },
    ));
    let at = Align2::CENTER_TOP.anchor_size(top, galley.size()).min;
    for dx in [-0.35, 0., 0.35] {
        painter.galley(at + vec2(dx, 0.), galley.clone(), color);
    }
}

/// The rule under the name: a link between two endpoints that draws out from the centre, with a
/// packet travelling along it while the window glides; the far end lights up as it arrives.
fn link_rule(painter: &Painter, center: Pos2, t: f32, palette: &Palette, out: f32) {
    let drawn = ease(t, RULE.0, RULE.1);
    if drawn <= 0. {
        return;
    }
    let charge_now = charge(t);
    let accent = palette.accent;
    let half = RULE_HALF * drawn;
    let strength = (0.5 + 0.4 * charge_now) * out;
    let mut mesh = Mesh::default();
    // A two-pixel band brightest in the middle, with feathered edges.
    for (x, level) in [(-1., 0.45), (-0.5, 0.85), (0., 1.), (0.5, 0.85), (1., 0.45)] {
        let color = accent.gamma_multiply(level * strength);
        for (dy, alpha) in [(-1.6, 0.), (-0.6, 1.), (0.6, 1.), (1.6, 0.)] {
            mesh.colored_vertex(center + vec2(x * half, dy), color.gamma_multiply(alpha));
        }
    }
    for column in 0..4u32 {
        for row in 0..3u32 {
            let a = column * 4 + row;
            mesh.add_triangle(a, a + 4, a + 5);
            mesh.add_triangle(a, a + 5, a + 1);
        }
    }
    painter.add(Shape::mesh(mesh));

    let pop = BACK.at(span(t, ENDPOINTS.0, ENDPOINTS.1));
    let visible = ease(t, ENDPOINTS.0, ENDPOINTS.0 + 160.) * out;
    if visible > 0. {
        let lit = ease(t, GLIDE.1 - 40., GLIDE.1 + 80.);
        for (side, fill) in [(-1., 0.35), (1., 0.35 + 0.65 * lit)] {
            let at = center + vec2(side * RULE_HALF, 0.);
            if side > 0. && lit > 0. {
                glow(
                    painter,
                    at,
                    Vec2::splat(16.),
                    &[
                        (
                            0.,
                            accent.gamma_multiply(0.45 * (0.4 + 0.6 * charge_now) * lit * out),
                        ),
                        (1., Color32::TRANSPARENT),
                    ],
                );
            }
            painter.circle(
                at,
                3.4 * pop,
                accent.gamma_multiply(fill * visible),
                Stroke::new(1.3_f32, accent.gamma_multiply(0.9 * visible)),
            );
        }
    }

    let moving = span(t, GLIDE.0, GLIDE.1);
    let packet =
        ease(t, GLIDE.0 - 40., GLIDE.0 + 80.) * (1. - ease(t, GLIDE.1 - 30., GLIDE.1 + 60.)) * out;
    if packet <= 0. {
        return;
    }
    let along = STANDARD.at(moving);
    let x = center.x - RULE_HALF + 2. * RULE_HALF * along;
    // A short comet tail, longer while the packet moves fastest.
    let speed = (STANDARD.at((moving + 0.02).min(1.)) - along).max(0.) / 0.02;
    let tail = 10. + 22. * speed.min(1.5);
    let mut comet = Mesh::default();
    let head = accent.gamma_multiply(0.7 * packet);
    for (px, color) in [(x - tail, Color32::TRANSPARENT), (x, head)] {
        comet.colored_vertex(pos2(px, center.y - 1.4), color);
        comet.colored_vertex(pos2(px, center.y + 1.4), color);
    }
    comet.add_triangle(0, 1, 3);
    comet.add_triangle(0, 3, 2);
    painter.add(Shape::mesh(comet));
    glow(
        painter,
        pos2(x, center.y),
        Vec2::splat(15.),
        &[
            (0., accent.gamma_multiply(0.5 * packet)),
            (1., Color32::TRANSPARENT),
        ],
    );
    painter.circle_filled(
        pos2(x, center.y),
        2.7,
        mix(Color32::WHITE, accent, 0.45).gamma_multiply(packet),
    );
}

/// The steel devices, the screens and the flying window at one moment, shaded per pixel.
struct Mark {
    devices: [Device; 2],
    metal: Metal,
    /// The steel's charge on the monitor and on the tablet.
    charge: [f32; 2],
    /// The window on the monitor's desktop, before it lifts off.
    docked: Option<Card>,
    flying: Option<Card>,
    trail: Option<Trail>,
    /// The tablet's picture: how far it has opened, the bright line it opens from and the
    /// extra light of the charge.
    tall: f32,
    line: f32,
    picture: bool,
    flash: f32,
    /// The width the wallpaper spans, from the monitor alone to both screens, and a sheen that
    /// runs along it as it extends.
    wall_span: f32,
    sheen: Option<(f32, f32)>,
    out: f32,
}

#[derive(Clone, Copy)]
struct Device {
    opacity: f32,
    scale: f32,
    offset: Vec2,
    pivot: Pos2,
}

impl Device {
    fn arrive(t: f32, (start, from): (f32, Vec2), pivot: Pos2) -> Self {
        let spring = SPRING.at(span(t, start, start + ARRIVAL_SETTLE));
        Self {
            opacity: ease(t, start, start + ARRIVAL_FADE),
            scale: 0.9 + 0.1 * spring,
            offset: from * (1. - spring),
            pivot,
        }
    }

    fn local(&self, p: Pos2) -> Pos2 {
        self.pivot + (p - self.pivot - self.offset) / self.scale
    }

    fn place(&self, p: Pos2) -> Pos2 {
        self.pivot + (p - self.pivot) * self.scale + self.offset
    }
}

#[derive(Clone, Copy)]
struct Card {
    center: Pos2,
    size: Vec2,
    /// 0 on the desktop, 1 high above it with a deep shadow.
    lift: f32,
    /// How far the window has turned into the tablet's bright line.
    white: f32,
}

struct Trail {
    points: [Pos2; TRAIL_POINTS],
    width: f32,
    alpha: f32,
    bounds: Rect,
}

struct Metal {
    dark: [f32; 3],
    body: [f32; 3],
    light: [f32; 3],
    accent: [f32; 3],
    shine: [f32; 3],
    glint: Option<(f32, f32)>,
}

impl Metal {
    fn new(p: &Palette, t: f32) -> Self {
        let steel = mix(p.muted, p.outline, 0.30);
        let (dark, body, light) = if p.light {
            (
                mix(p.text, p.accent, 0.25),
                mix(p.muted, p.accent, 0.30),
                mix(p.accent, p.window, 0.48),
            )
        } else {
            (
                mix(mix(steel, p.window, 0.78), p.accent, 0.12),
                mix(steel, p.window, 0.32),
                mix(steel, Color32::WHITE, 0.86),
            )
        };
        let charge_now = charge(t);
        Self {
            dark: color(dark),
            body: color(body),
            light: color(light),
            accent: color(p.accent),
            shine: color(mix(Color32::WHITE, p.accent, 0.10)),
            // One diagonal stripe of light sweeps across all the steel.
            glint: (GLINT.0..=GLINT.1).contains(&t).then(|| {
                (
                    -50. + 390. * span(t, GLINT.0, GLINT.1),
                    0.66 - 0.30 * charge_now,
                )
            }),
        }
    }

    /// The steel ramp: 0 is the deepest shadow and 1 the brightest edge.
    fn tone(&self, level: f32) -> [f32; 3] {
        let level = level.clamp(0., 1.);
        if level < 0.5 {
            lerp3(self.dark, self.body, level * 2.)
        } else {
            lerp3(self.body, self.light, (level - 0.5) * 2.)
        }
    }

    /// Steel at `level`, multiplied toward the accent by the charge and lit by the glint.
    fn finish(&self, level: f32, p: Pos2, charge: f32) -> [f32; 3] {
        let tone = self.tone(level);
        let tinted = lerp3(tone, mul3(tone, self.accent), charge * 0.82);
        self.glint(tinted, p, 1.)
    }

    fn glint(&self, color: [f32; 3], p: Pos2, strength: f32) -> [f32; 3] {
        let Some((x, alpha)) = self.glint else {
            return color;
        };
        let across = ((p.x - x) + (p.y - 72.) * 0.55).abs() / 11.;
        if across >= 1. {
            return color;
        }
        let k = (1. - across) * (1. - across);
        lerp3(color, self.shine, k * alpha * strength)
    }

    /// A steel body with the gradient bevel across it, a rounded edge lit from the top left and
    /// a thin bright line along its rim.
    fn body(&self, shape: &RoundBox, p: Pos2, aa: f32, charge: f32) -> Option<([f32; 3], f32)> {
        let d = shape.sdf(p);
        let cover = coverage(d, aa);
        if cover <= 0. {
            return None;
        }
        let from = shape.center - shape.half;
        let axis = shape.half * 2.;
        let along = ((p - from).dot(axis) / axis.length_sq()).clamp(0., 1.);
        let mut level = ramp(&BEVEL, along);
        let inside = -d;
        let rim = (1. - inside / 1.9).max(0.);
        if rim > 0. {
            let normal = shape.normal(p);
            level += 0.42 * rim * rim * normal.dot(vec2(-0.5, -0.866));
        }
        let mut color = self.finish(level, p, charge);
        let edge = (1. - inside / 0.5).clamp(0., 1.);
        color = lerp3(color, self.tone(0.98), 0.5 * edge);
        Some((color, cover))
    }
}

impl Mark {
    fn new(scene: &Scene, palette: &Palette) -> Self {
        let t = scene.t;
        let devices = [
            Device::arrive(t, ARRIVALS[0], PIVOTS[0]),
            Device::arrive(t, ARRIVALS[1], PIVOTS[1]),
        ];
        let lift = BACK.at(span(t, LIFT.0, LIFT.1));
        let glide = STANDARD.at(span(t, GLIDE.0, GLIDE.1));
        let start = devices[0].place(CARD_START.0) - vec2(0., 4. * lift);
        let start_size = CARD_START.1 * (1. + 0.08 * lift);
        let collapse = span(t, COLLAPSE.0, COLLAPSE.1);
        let flying = (t >= LIFT.0 && t < COLLAPSE.1).then(|| {
            let size = start_size + (CARD_END - start_size) * glide;
            let fold = vec2(
                DECELERATE.at(collapse) * (LINE_HALF.x * 2. - size.x),
                ACCELERATE.at(collapse) * (LINE_HALF.y * 2. - size.y),
            );
            Card {
                center: bezier(start, ARC, FOCUS, glide),
                size: size + fold,
                lift: lift * (1. - glide * 0.6) * (1. - collapse),
                white: ACCELERATE.at(collapse),
            }
        });
        let trail_alpha =
            ease(t, GLIDE.0, GLIDE.0 + 120.) * (1. - ease(t, GLIDE.1 - 120., GLIDE.1));
        let trail = (trail_alpha > 0. && glide > 0.).then(|| {
            let tail = (glide - 0.4).max(0.);
            let points: [Pos2; TRAIL_POINTS] = std::array::from_fn(|i| {
                let s = tail + (glide - tail) * i as f32 / (TRAIL_POINTS - 1) as f32;
                bezier(start, ARC, FOCUS, s)
            });
            let width = flying.map_or(10., |card| card.size.y * 0.42);
            let bounds = Rect::from_points(&points).expand(width + 2.);
            Trail {
                points,
                width,
                alpha: trail_alpha,
                bounds,
            }
        });
        let power = span(t, POWER.0, POWER.1);
        let extend = span(t, EXTEND.0, EXTEND.1);
        let tablet_charge = charge(t);
        Self {
            devices,
            metal: Metal::new(palette, t),
            charge: [charge(t - CHARGE_STAGGER), tablet_charge],
            docked: (t < LIFT.0).then_some(Card {
                center: CARD_START.0,
                size: CARD_START.1,
                lift: 0.,
                white: 0.,
            }),
            flying,
            trail,
            tall: DECELERATE.at(power),
            line: if t >= POWER.0 {
                1. - DECELERATE.at(power)
            } else {
                0.
            },
            picture: t >= POWER.0,
            flash: 0.18 * tablet_charge,
            wall_span: WALL_SPANS.0 + (WALL_SPANS.1 - WALL_SPANS.0) * STANDARD.at(extend),
            sheen: (extend > 0. && extend < 1.)
                .then(|| (-0.15 + 1.3 * extend, (TAU * 0.5 * extend).sin())),
            out: scene.out,
        }
    }

    /// Shades the mark into an image `step` mark units per pixel, in bands of rows on a few
    /// threads so that a frame stays within the display's refresh interval.
    fn raster(&self, size: [usize; 2], origin: Pos2, step: f32) -> ColorImage {
        shade_rows(size, |column, row| {
            let p = origin + vec2(column as f32 + 0.5, row as f32 + 0.5) * step;
            self.shade(p, step).color(self.out, dither(column, row))
        })
    }

    fn shade(&self, p: Pos2, aa: f32) -> Pixel {
        let mut pixel = Pixel::default();
        // Soft ground shadows under both devices.
        for (device, radius) in self.devices.iter().zip([vec2(54., 3.4), vec2(46., 3.6)]) {
            if device.opacity <= 0. {
                continue;
            }
            let center = device.place(device.pivot + vec2(0., 1.));
            let q = (p - center) / (radius * device.scale);
            let reach = q.length_sq();
            if reach < 4. {
                pixel.over(SHADOW, 0.55 * device.opacity * (-2.2 * reach).exp());
            }
        }
        let parts: [fn(&Self, Pos2, f32) -> Pixel; 2] = [Self::monitor, Self::tablet];
        for (index, device) in self.devices.iter().enumerate() {
            if device.opacity <= 0. {
                continue;
            }
            let q = device.local(p);
            let bounds = if index == 0 {
                MONITOR_BOUNDS
            } else {
                TABLET.rect()
            };
            if bounds.expand(1.).contains(q) {
                pixel.layer(parts[index](self, q, aa / device.scale), device.opacity);
            }
        }
        if let Some(trail) = &self.trail
            && trail.bounds.contains(p)
        {
            pixel.over(lerp3(CORE, self.metal.accent, 0.35), trail.cover(p));
        }
        if let Some(card) = &self.flying {
            self.card(&mut pixel, card, p, aa);
        }
        pixel
    }

    fn monitor(&self, p: Pos2, aa: f32) -> Pixel {
        let metal = &self.metal;
        let charge = self.charge[0];
        let mut pixel = Pixel::default();
        let neck = if p.y > NECK.top() {
            coverage(NECK.sdf(p), aa)
        } else {
            0.
        };
        if neck > 0. {
            let across = (p.x - (NECK.center.x - NECK.half.x)) / (2. * NECK.half.x);
            let level = ramp(&[(0., 0.3), (0.28, 0.92), (0.5, 0.7), (1., 0.22)], across)
                * (0.5 + 0.5 * smoothstep(NECK.top(), NECK.top() + 9., p.y));
            pixel.over(metal.finish(level, p, charge), neck);
        }
        let foot = if p.y > FOOT.top() - 1. {
            coverage(FOOT.sdf(p), aa)
        } else {
            0.
        };
        if foot > 0. {
            let down = (p.y - FOOT.top()) / (2. * FOOT.half.y);
            let across = (p.x - FOOT.center.x) / FOOT.half.x;
            let level = ramp(&[(0., 1.), (0.3, 0.78), (1., 0.25)], down)
                * (1. - 0.3 * across * across)
                + 0.12 * (1. - (p.x - 70.).abs() / 30.).max(0.);
            let mut color = metal.finish(level, p, charge);
            color = lerp3(
                color,
                metal.tone(1.),
                0.5 * (1. - (p.y - FOOT.top()) / 0.6).clamp(0., 1.),
            );
            pixel.over(color, foot);
        }
        // Steel that the glass covers entirely is not shaded.
        let glass = MONITOR_GLASS.sdf(p);
        if glass > -aa
            && let Some((color, cover)) = metal.body(&MONITOR, p, aa, charge)
        {
            pixel.over(color, cover);
        }
        let cover = coverage(glass, aa);
        if cover > 0. {
            let mut color = self.wallpaper(p);
            color = self.taskbar(color, p, aa);
            if let Some(card) = &self.docked {
                let mut on = Pixel::opaque(color);
                self.card(&mut on, card, p, aa);
                color = on.rgb();
            }
            color = self.glass(color, &MONITOR_GLASS, p, glass, 0.35);
            pixel.over(color, cover);
        }
        pixel
    }

    fn tablet(&self, p: Pos2, aa: f32) -> Pixel {
        let metal = &self.metal;
        let mut pixel = Pixel::default();
        let glass = TABLET_GLASS.sdf(p);
        if glass > -aa
            && let Some((color, cover)) = metal.body(&TABLET, p, aa, self.charge[1])
        {
            pixel.over(color, cover);
        }
        let camera = p.distance(CAMERA);
        if camera < 2. {
            pixel.over(GLASS_DARK, 0.9 * coverage(camera - 0.95, aa));
            pixel.over(
                lerp3(GLASS_LIFT, self.metal.accent, 0.4),
                0.7 * coverage(p.distance(CAMERA - vec2(0.3, 0.3)) - 0.35, aa),
            );
        }
        let cover = coverage(glass, aa);
        if cover > 0. {
            // Dark glass until the picture opens from the line across its middle.
            let lift = (1. - p.distance(FOCUS - vec2(8., 30.)) / 90.).clamp(0., 1.);
            let mut color = lerp3(GLASS_DARK, GLASS_LIFT, 0.55 * lift * lift);
            if self.picture {
                let half_open = (TABLET_GLASS.half.y * self.tall).max(LINE_HALF.y);
                let opening = RoundBox {
                    center: FOCUS,
                    half: vec2(TABLET_GLASS.half.x, half_open),
                    radius: TABLET_GLASS.radius.min(half_open),
                };
                let shown = coverage(opening.sdf(p), aa);
                if shown > 0. {
                    let mut picture = Pixel::opaque(self.wallpaper(p));
                    self.card(
                        &mut picture,
                        &Card {
                            center: FOCUS,
                            size: CARD_END,
                            lift: 0.,
                            white: 0.,
                        },
                        p,
                        aa,
                    );
                    let mut lit = picture.rgb().map(|c| (c * (1. + self.flash)).min(1.));
                    lit = lerp3(lit, LINE, 0.65 * (1. - self.tall).powi(2));
                    color = lerp3(color, lit, shown);
                }
                if self.line > 0. {
                    let beam = RoundBox {
                        center: FOCUS,
                        half: LINE_HALF,
                        radius: LINE_HALF.y,
                    };
                    color = lerp3(color, LINE, self.line * coverage(beam.sdf(p), aa));
                    let bloom = (-((p.y - FOCUS.y) / 3.5).powi(2)).exp()
                        * coverage((p.x - FOCUS.x).abs() - LINE_HALF.x, 4.);
                    color = add3(color, LINE, 0.45 * self.line * bloom);
                }
            } else {
                color = self.metal.glint(color, p, 0.33);
            }
            color = self.glass(color, &TABLET_GLASS, p, glass, 0.5);
            pixel.over(color, cover);
        }
        pixel
    }

    /// The reflection across a screen's glass, a shade under the bezel and the dark line where
    /// the glass meets the steel.
    fn glass(
        &self,
        color: [f32; 3],
        shape: &RoundBox,
        p: Pos2,
        d: f32,
        reflection: f32,
    ) -> [f32; 3] {
        let top = shape.center - shape.half;
        let u = (p.x - top.x) / (2. * shape.half.x) + 0.8 * (p.y - top.y) / (2. * shape.half.y);
        let mut color = add3(
            color,
            [1., 1., 1.],
            0.14 * reflection * (1. - smoothstep(0.1, 0.8, u)),
        );
        let depth = (1. - (p.y - top.y) / 3.).clamp(0., 1.);
        color = lerp3(color, GLASS_DARK, 0.35 * depth);
        let inside = -d;
        lerp3(
            color,
            self.metal.tone(0.08),
            0.85 * (1. - inside / 0.55).clamp(0., 1.),
        )
    }

    /// The desktop wallpaper: night blue with two bands of aurora, laid out over the monitor and,
    /// once the desktop extends, over both screens.
    fn wallpaper(&self, p: Pos2) -> [f32; 3] {
        let u = (p.x - WALL_LEFT) / self.wall_span;
        let v = (p.y - MONITOR_GLASS.top()) / (2. * MONITOR_GLASS.half.y);
        let mut color = lerp3(WALL_TOP, WALL_BOTTOM, (v / 1.25).clamp(0., 1.));
        let a = 0.60 - 0.12 * u + 0.10 * wave(0.9 * u + 0.15);
        let b = 0.97 - 0.10 * u + 0.06 * wave(0.7 * u + 0.55);
        let glow_a = gauss(v - a, 0.12);
        let core = gauss(v - a, 0.022);
        let glow_b = gauss(v - b, 0.18);
        color = add3(color, AURORA, 0.5 * glow_a);
        color = add3(color, TEAL, 0.32 * glow_b);
        color = add3(color, CORE, 0.6 * core);
        if let Some((at, strength)) = self.sheen {
            let near = gauss(u - at, 0.08) * strength;
            color = add3(color, CORE, near * (0.35 * glow_a + 0.6 * core));
        }
        color
    }

    fn taskbar(&self, color: [f32; 3], p: Pos2, aa: f32) -> [f32; 3] {
        let bar = coverage(TASKBAR - p.y, aa);
        if bar <= 0. {
            return color;
        }
        let mut color = lerp3(color, GLASS_DARK, 0.55 * bar);
        color = add3(
            color,
            CORE,
            0.12 * coverage((p.y - TASKBAR - 0.25).abs() - 0.25, aa),
        );
        let middle = (TASKBAR + MONITOR_GLASS.bottom()) * 0.5;
        for k in -2..=2 {
            let icon = RoundBox {
                center: pos2(MONITOR_GLASS.center.x + k as f32 * 6.4, middle),
                half: Vec2::splat(1.9),
                radius: 0.7,
            };
            let level = if k == 0 { 0.95 } else { 0.5 };
            let tint = if k == 0 {
                lerp3(CORE, AURORA, 0.5)
            } else {
                CORE
            };
            color = lerp3(color, tint, level * coverage(icon.sdf(p), aa));
        }
        color
    }

    /// The window: a light card with a title bar, a picture and lines of text. It casts a soft
    /// shadow that grows as it lifts, and turns into the tablet's bright line as it lands.
    fn card(&self, pixel: &mut Pixel, card: &Card, p: Pos2, aa: f32) {
        let radius = (3.2 * card.size.x / CARD_START.1.x).min(card.size.y * 0.5);
        let shape = RoundBox {
            center: card.center,
            half: card.size * 0.5,
            radius,
        };
        let blur = 1.5 + 6. * card.lift;
        let shadow = RoundBox {
            center: card.center + vec2(0.5 + 2. * card.lift, 1.2 + 5. * card.lift),
            ..shape
        };
        if !shadow.rect().expand(blur + 1.).contains(p) {
            return;
        }
        let fall = 1. - smoothstep(-blur, blur, shadow.sdf(p));
        if fall > 0. {
            pixel.over(SHADOW, (0.32 + 0.18 * card.lift) * (1. - card.white) * fall);
        }
        if !shape.rect().expand(aa).contains(p) {
            return;
        }
        let cover = coverage(shape.sdf(p), aa);
        if cover <= 0. {
            return;
        }
        // Work in the window's own 88 x 56 design units.
        let k = vec2(card.size.x / CARD_START.1.x, card.size.y / CARD_START.1.y);
        let q = pos2(
            (p.x - (card.center.x - card.size.x * 0.5)) / k.x,
            (p.y - (card.center.y - card.size.y * 0.5)) / k.y,
        );
        let qa = aa / k.x.min(k.y).max(0.05);
        let mut color = PAPER;
        color = lerp3(color, HEADER, coverage(q.y - 9., qa));
        for dot in 0..3 {
            let at = pos2(5.5 + dot as f32 * 4.4, 4.5);
            color = lerp3(color, INK, 0.8 * coverage(q.distance(at) - 1.25, qa));
        }
        let tile = RoundBox::new(21., 32., 15., 17., 2.);
        let in_tile = coverage(tile.sdf(q), qa);
        if in_tile > 0. {
            color = lerp3(color, TILE, in_tile);
            let chart = [
                pos2(10., 43.),
                pos2(17., 34.),
                pos2(24., 38.),
                pos2(32., 22.),
            ];
            let near = chart
                .windows(2)
                .map(|w| segment_distance(q, w[0], w[1]))
                .fold(f32::MAX, f32::min);
            color = lerp3(color, INK, in_tile * coverage(near - 1.1, qa));
        }
        for (row, length) in [36., 26., 31.].into_iter().enumerate() {
            let y = 19. + row as f32 * 8.;
            let d = segment_distance(q, pos2(43., y), pos2(43. + length, y));
            color = lerp3(color, INK, 0.55 * coverage(d - 1.2, qa));
        }
        let button = RoundBox::new(50., 45.5, 7., 2.6, 2.6);
        color = lerp3(color, lerp3(INK, AURORA, 0.35), coverage(button.sdf(q), qa));
        // A raised window catches more light along its rim.
        let rim = (1. - -shape.sdf(p) / 0.6).clamp(0., 1.);
        color = lerp3(color, [1., 1., 1.], (0.25 + 0.5 * card.lift) * rim);
        color = lerp3(color, LINE, card.white);
        pixel.over(color, cover);
    }
}

const MONITOR_BOUNDS: Rect = Rect::from_min_max(pos2(0., 0.), pos2(184., 144.5));

impl Trail {
    /// The streak behind the window: widest and brightest at the window, fading to nothing.
    fn cover(&self, p: Pos2) -> f32 {
        let reach = self.width + 0.6;
        let mut best = (f32::MAX, 0.);
        for (i, pair) in self.points.windows(2).enumerate() {
            if p.x < pair[0].x.min(pair[1].x) - reach
                || p.x > pair[0].x.max(pair[1].x) + reach
                || p.y < pair[0].y.min(pair[1].y) - reach
                || p.y > pair[0].y.max(pair[1].y) + reach
            {
                continue;
            }
            let ab = pair[1] - pair[0];
            let h = ((p - pair[0]).dot(ab) / ab.length_sq().max(1e-6)).clamp(0., 1.);
            let d = (p - pair[0] - ab * h).length();
            if d < best.0 {
                best = (d, (i as f32 + h) / (TRAIL_POINTS - 1) as f32);
            }
        }
        let (d, along) = best;
        let width = self.width * along.powf(0.7) + 0.6;
        if d >= width {
            return 0.;
        }
        let k = 1. - (d / width).powi(2);
        self.alpha * along.powf(1.2) * k * k
    }
}

/// A rectangle with rounded corners as a signed distance field.
#[derive(Clone, Copy)]
struct RoundBox {
    center: Pos2,
    half: Vec2,
    radius: f32,
}

impl RoundBox {
    const fn new(x: f32, y: f32, half_x: f32, half_y: f32, radius: f32) -> Self {
        Self {
            center: pos2(x, y),
            half: vec2(half_x, half_y),
            radius,
        }
    }

    fn sdf(&self, p: Pos2) -> f32 {
        let q = vec2(
            (p.x - self.center.x).abs() - self.half.x + self.radius,
            (p.y - self.center.y).abs() - self.half.y + self.radius,
        );
        vec2(q.x.max(0.), q.y.max(0.)).length() + q.x.max(q.y).min(0.) - self.radius
    }

    /// The outward direction of the nearest edge.
    fn normal(&self, p: Pos2) -> Vec2 {
        let d = p - self.center;
        let q = vec2(
            d.x.abs() - self.half.x + self.radius,
            d.y.abs() - self.half.y + self.radius,
        );
        let sign = vec2(d.x.signum(), d.y.signum());
        if q.x > 0. && q.y > 0. {
            let n = q.normalized();
            vec2(n.x * sign.x, n.y * sign.y)
        } else if q.x > q.y {
            vec2(sign.x, 0.)
        } else {
            vec2(0., sign.y)
        }
    }

    fn top(&self) -> f32 {
        self.center.y - self.half.y
    }

    fn bottom(&self) -> f32 {
        self.center.y + self.half.y
    }

    fn rect(&self) -> Rect {
        Rect::from_center_size(self.center, self.half * 2.)
    }
}

/// A premultiplied colour being composed from back to front.
#[derive(Clone, Copy, Default)]
struct Pixel([f32; 4]);

impl Pixel {
    fn opaque(color: [f32; 3]) -> Self {
        Self([color[0], color[1], color[2], 1.])
    }

    fn over(&mut self, color: [f32; 3], alpha: f32) {
        if alpha <= 0. {
            return;
        }
        let alpha = alpha.min(1.);
        let keep = 1. - alpha;
        let [r, g, b, a] = self.0;
        self.0 = [
            color[0] * alpha + r * keep,
            color[1] * alpha + g * keep,
            color[2] * alpha + b * keep,
            alpha + a * keep,
        ];
    }

    /// Puts a separately composed layer over this one at `opacity`.
    fn layer(&mut self, top: Pixel, opacity: f32) {
        let keep = 1. - top.0[3] * opacity;
        for (channel, value) in self.0.iter_mut().zip(top.0) {
            *channel = value * opacity + *channel * keep;
        }
    }

    fn rgb(&self) -> [f32; 3] {
        let a = self.0[3].max(1e-6);
        [self.0[0] / a, self.0[1] / a, self.0[2] / a]
    }

    /// The 8-bit colour at `opacity`, with `noise` of up to half a step against banding.
    fn color(&self, opacity: f32, noise: f32) -> Color32 {
        let a = (self.0[3] * opacity).clamp(0., 1.) * 255.;
        let [r, g, b] = [0, 1, 2]
            .map(|i| ((self.0[i] * opacity * 255. + noise * a / 255.).clamp(0., a) + 0.5) as u8);
        Color32::from_rgba_premultiplied(r, g, b, (a + 0.5) as u8)
    }
}

const STANDARD: Curve = Curve(0.4, 0., 0.2, 1.);
const DECELERATE: Curve = Curve(0., 0., 0.2, 1.);
const ACCELERATE: Curve = Curve(0.4, 0., 1., 1.);
const SPRING: Curve = Curve(0.22, 1.18, 0.36, 1.);
const BACK: Curve = Curve(0.34, 1.56, 0.64, 1.);

/// A cubic Bézier timing curve from (0, 0) to (1, 1), as in CSS.
#[derive(Clone, Copy)]
struct Curve(f32, f32, f32, f32);

impl Curve {
    fn at(self, x: f32) -> f32 {
        if x <= 0. || x >= 1. {
            return x.clamp(0., 1.);
        }
        let value = |t: f32, p: f32, q: f32| {
            let u = 1. - t;
            3. * u * u * t * p + 3. * u * t * t * q + t * t * t
        };
        let (mut lo, mut hi) = (0., 1.);
        for _ in 0..20 {
            let mid = (lo + hi) * 0.5;
            if value(mid, self.0, self.2) < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        value((lo + hi) * 0.5, self.1, self.3)
    }
}

fn span(t: f32, from: f32, to: f32) -> f32 {
    ((t - from) / (to - from)).clamp(0., 1.)
}

fn ease(t: f32, from: f32, to: f32) -> f32 {
    STANDARD.at(span(t, from, to))
}

fn charge(t: f32) -> f32 {
    ease(t, CHARGE[0], CHARGE[1]) * (1. - ease(t, CHARGE[2], CHARGE[3]))
}

/// exp(-(x / width)^2), skipped where it is too small to show.
///
/// A rational fit is close enough for light and much cheaper per pixel than `exp`.
fn gauss(x: f32, width: f32) -> f32 {
    let q = (x / width).powi(2);
    if q >= 9. {
        0.
    } else {
        1. / (1. + q * (1. + q * (0.5 + q / 6.)))
    }
}

/// sin(2π x) by a parabola per half turn, smooth enough for the wallpaper's bands.
fn wave(x: f32) -> f32 {
    let t = x - x.floor();
    let half = if t < 0.5 { t * 2. } else { t * 2. - 1. };
    let arch = 4. * half * (1. - half);
    if t < 0.5 { arch } else { -arch }
}

fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// How much of a pixel `aa` wide lies inside a shape at signed distance `d`.
fn coverage(d: f32, aa: f32) -> f32 {
    (0.5 - d / aa).clamp(0., 1.)
}

fn ramp(stops: &[(f32, f32)], x: f32) -> f32 {
    let mut previous = stops[0];
    for &stop in stops {
        if x <= stop.0 {
            let width = stop.0 - previous.0;
            return if width <= 0. {
                stop.1
            } else {
                previous.1 + (stop.1 - previous.1) * (x - previous.0) / width
            };
        }
        previous = stop;
    }
    previous.1
}

fn bezier(a: Pos2, control: Pos2, b: Pos2, t: f32) -> Pos2 {
    let u = 1. - t;
    pos2(
        u * u * a.x + 2. * u * t * control.x + t * t * b.x,
        u * u * a.y + 2. * u * t * control.y + t * t * b.y,
    )
}

fn segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let h = ((p - a).dot(ab) / ab.length_sq().max(1e-6)).clamp(0., 1.);
    (p - a - ab * h).length()
}

fn mix(from: Color32, to: Color32, fraction: f32) -> Color32 {
    from.lerp_to_gamma(to, fraction)
}

const fn rgb(hex: u32) -> [f32; 3] {
    [
        ((hex >> 16) & 255) as f32 / 255.,
        ((hex >> 8) & 255) as f32 / 255.,
        (hex & 255) as f32 / 255.,
    ]
}

fn color(c: Color32) -> [f32; 3] {
    [
        c.r() as f32 / 255.,
        c.g() as f32 / 255.,
        c.b() as f32 / 255.,
    ]
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn mul3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

fn add3(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [
        (a[0] + b[0] * k).min(1.),
        (a[1] + b[1] * k).min(1.),
        (a[2] + b[2] * k).min(1.),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_stays_hidden_until_the_iris_opens() {
        for millis in [0., 15., 400., 900., 1300., OPEN_START] {
            assert!(Scene::new(millis, 0.).content().is_none());
        }
        let scale = Scene::new(OPEN_START + 150., 0.).content().unwrap();
        assert!((1. - CONTENT_DEPTH..1.).contains(&scale));
        assert_eq!(Scene::new(END_MS, 0.).content(), Some(1.));
    }

    #[test]
    fn a_late_paint_does_not_extend_the_intro() {
        let start = Instant::now();
        let mut splash = Splash::default();
        assert!(!splash.advance(start));
        splash.presented(start);
        assert!(!splash.advance(start + Duration::from_millis(250)));
        assert_eq!(splash.millis, 250.);
        assert!(!splash.shows_content());
        assert!(!splash.advance(start + Duration::from_millis(1799)));
        assert!(splash.shows_content());
        assert!(splash.advance(start + Duration::from_millis(1800)));
        assert!(splash.advance(start + Duration::from_secs(3)));
        assert_eq!(splash.millis, END_MS);
        let next = splash.presented(start + Duration::from_millis(1795));
        assert_eq!(next, start + Duration::from_millis(1800));
    }

    #[test]
    fn a_skip_runs_the_ending_at_once() {
        let start = Instant::now();
        let mut splash = Splash::default();
        splash.presented(start);
        let skip = start + Duration::from_millis(300);
        splash.dismiss(skip);
        // A second click does not restart the ending.
        splash.dismiss(skip + Duration::from_millis(100));
        assert!(!splash.advance(skip));
        assert!(splash.shows_content());
        assert!(!splash.advance(skip + Duration::from_millis(170)));
        let scene = Scene::new(splash.millis, splash.dismissal);
        assert!((1. - CONTENT_DEPTH..1.).contains(&scene.content().unwrap()));
        assert!(scene.out < 1. && scene.text < 0.1);
        assert_eq!(
            splash.presented(skip + Duration::from_millis(330)),
            skip + Duration::from_millis(340)
        );
        assert!(splash.advance(skip + Duration::from_millis(340)));
    }

    #[test]
    fn the_scene_is_centred_and_fits_every_window_size() {
        for size in [vec2(820., 760.), vec2(640., 540.), vec2(1536., 864.)] {
            let viewport = Rect::from_min_size(Pos2::ZERO, size);
            let layout = Layout::new(viewport);
            let left = layout.point(BOUNDS.min);
            let right = layout.point(BOUNDS.max);
            assert!((left.x + right.x - size.x).abs() < 0.01);
            assert!(left.y >= 0. && layout.caption_top + CAPTION_HEIGHT <= size.y);
        }
    }

    #[test]
    fn the_mark_is_drawn_crisply_at_the_window_scale() {
        let palette = Palette {
            window: ui::BACKGROUND,
            text: Color32::WHITE,
            muted: ui::muted_color(true),
            accent: ui::accent_color(true),
            outline: Color32::from_rgb(0x2c, 0x3b, 0x51),
            light: false,
        };
        let mark = Mark::new(&Scene::new(1000., 0.), &palette);
        // A pixel deep inside the bezel is opaque steel; one in the gap between the devices
        // above the desk is empty.
        assert_eq!(mark.shade(pos2(3., 60.), 0.5).0[3], 1.);
        assert_eq!(mark.shade(pos2(192., 20.), 0.5).0[3], 0.);
        let image = mark.raster([40, 30], pos2(220., 70.), 0.5);
        assert_eq!(image.size, [40, 30]);
        assert!(image.pixels.iter().all(|p| p.a() == 255));
    }
}
