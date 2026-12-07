use std::f32::consts::{FRAC_PI_2, TAU};

use iced::alignment;
use iced::mouse;
use iced::widget::canvas::{self, Action, Event, Frame, Geometry, Path, Stroke, Text, gradient};
use iced::widget::text;
use iced::{Color, Font, Pixels, Point, Radians, Rectangle, Renderer, Size, Theme};

use crate::design::theme::CodexPalette;
use crate::i18n::Tr;
use crate::message::Message;
use crate::space::{
    BubbleBody, BubbleSpacePhysics, ease_out_back, pseudo_rand, truncate_title,
};

/// idea bubbles with growing dendrites, smooth pan/zoom camera, and spawn ripples.
pub struct IdeaSpaceCanvas<'a> {
    pub physics: &'a BubbleSpacePhysics,
    pub pal: &'a CodexPalette,
    pub tr: &'static Tr,
    pub bg_cache: &'a canvas::Cache,
    pub grid_cache: &'a canvas::Cache,
    pub ui_font: Font,
    pub ui_semibold: Font,
    pub mono_font: Font,
    pub interactive: bool,
}

impl<'a> canvas::Program<Message> for IdeaSpaceCanvas<'a> {
    type State = ();

    fn update(
        &self,
        _state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        if !self.interactive {
            return None;
        }

        if (self.physics.viewport_size.width - bounds.width).abs() > 1.0
            || (self.physics.viewport_size.height - bounds.height).abs() > 1.0
        {
            return Some(Action::publish(Message::SpaceResized(bounds.size())));
        }

        let pos = cursor.position_in(bounds);

        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(p) = pos {
                    if self.physics.dragging_id.is_some() || self.physics.is_panning {
                        return Some(Action::publish(Message::SpaceCursorMove(p)).and_capture());
                    }
                    let hit = self.physics.hit_test_screen(p);
                    if hit != self.physics.hovered_id {
                        return Some(Action::publish(Message::SpaceHoverChanged(hit)));
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(p) = pos {
                    return Some(Action::publish(Message::SpaceLeftPress(p)).and_capture());
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if self.physics.dragging_id.is_some()
                    || self.physics.press_origin_screen.is_some() =>
            {
                let release_pt = pos.unwrap_or(Point::ORIGIN);
                return Some(Action::publish(Message::SpaceLeftRelease(release_pt)).and_capture());
            }
            Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Right | mouse::Button::Middle,
            )) => {
                if let Some(p) = pos {
                    return Some(Action::publish(Message::SpacePanPress(p)).and_capture());
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Right | mouse::Button::Middle,
            )) if self.physics.is_panning => {
                return Some(Action::publish(Message::SpacePanRelease).and_capture());
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                if let Some(p) = pos {
                    let dy = match delta {
                        mouse::ScrollDelta::Lines { y, .. } => *y,
                        mouse::ScrollDelta::Pixels { y, .. } => *y / 48.0,
                    };
                    if dy.abs() > 0.01 {
                        return Some(Action::publish(Message::SpaceZoom(p, dy)).and_capture());
                    }
                }
            }
            _ => {}
        }

        None
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if !self.interactive {
            return mouse::Interaction::default();
        }
        if self.physics.dragging_id.is_some() || self.physics.is_panning {
            return mouse::Interaction::Grabbing;
        }
        if let Some(p) = cursor.position_in(bounds)
            && self.physics.hit_test_screen(p).is_some()
        {
            return mouse::Interaction::Pointer;
        }
        mouse::Interaction::default()
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        // Layer 1: Cached cosmic void + distant nebula + soft starfield
        let bg_geo = self.bg_cache.draw(renderer, bounds.size(), |frame| {
            draw_cosmic_backdrop(frame, bounds.size());
        });

        // Layer 1b: Cached parallax dotted grid (recomputed only on pan/zoom/resize)
        let grid_geo = self.grid_cache.draw(renderer, bounds.size(), |frame| {
            draw_subtle_space_dots(frame, bounds.size(), self.physics);
        });

        // Layer 2: Dynamic 60 FPS world-projected ripples & living bubbles with growing nerves
        let mut fg = Frame::new(renderer, bounds.size());
        let zoom = self.physics.camera_zoom;

        // Spawn ripples
        for r in &self.physics.ripples {
            let center = self.physics.world_to_screen(Point::new(r.x, r.y));
            let alpha = (1.0 - r.progress).powi(2) * 0.55;
            let rad = (16.0 + r.progress * 105.0) * zoom;
            let ring = Path::circle(center, rad);
            fg.stroke(
                &ring,
                Stroke::default()
                    .with_width((2.0 * (1.0 - r.progress) + 0.6) * zoom.clamp(0.7, 1.3))
                    .with_color(Color { a: alpha, ..r.color }),
            );
        }

        // Empty-space invitation when user hasn't dropped any bubbles yet
        if self.physics.bubbles.is_empty() {
            draw_empty_space_invitation(
                &mut fg,
                bounds.size(),
                self.physics.elapsed_secs,
                self.ui_semibold,
                self.ui_font,
                self.pal,
                self.tr,
            );
        }

        // Bubbles with organic living nerves
        for b in &self.physics.bubbles {
            draw_bubble(
                &mut fg,
                b,
                self.physics,
                self.tr,
                self.ui_font,
                self.ui_semibold,
                self.mono_font,
            );
        }

        vec![bg_geo, grid_geo, fg.into_geometry()]
    }
}

fn draw_cosmic_backdrop(frame: &mut Frame, size: Size) {
    let w = size.width;
    let h = size.height;

    let bg_grad = gradient::Linear::new(Point::new(0.0, 0.0), Point::new(w * 0.2, h))
        .add_stop(0.0, Color::from_rgb(0.025, 0.030, 0.048))
        .add_stop(0.5, Color::from_rgb(0.040, 0.048, 0.075))
        .add_stop(1.0, Color::from_rgb(0.055, 0.048, 0.078));
    frame.fill_rectangle(Point::ORIGIN, size, bg_grad);

    fill_soft_radial_glow(
        frame,
        Point::new(w * 0.24, h * 0.24),
        w.max(h) * 0.42,
        Color::from_rgb(0.32, 0.26, 0.62),
        0.095,
        16,
    );
    fill_soft_radial_glow(
        frame,
        Point::new(w * 0.78, h * 0.72),
        w.max(h) * 0.38,
        Color::from_rgb(0.84, 0.65, 0.28),
        0.075,
        16,
    );
    fill_soft_radial_glow(
        frame,
        Point::new(w * 0.55, h * 0.36),
        w.max(h) * 0.28,
        Color::from_rgb(0.24, 0.58, 0.54),
        0.055,
        14,
    );

    for i in 0..95u32 {
        let sx = pseudo_rand(i * 19 + 7) * w;
        let sy = pseudo_rand(i * 31 + 13) * h;
        let sr = 0.55 + pseudo_rand(i * 47 + 3) * 1.15;
        let sa = 0.08 + pseudo_rand(i * 59 + 11) * 0.24;
        let tint = if i % 7 == 0 {
            Color::from_rgba(0.95, 0.82, 0.52, sa)
        } else if i % 5 == 0 {
            Color::from_rgba(0.70, 0.64, 0.96, sa)
        } else {
            Color::from_rgba(0.84, 0.88, 0.96, sa)
        };
        let star = Path::circle(Point::new(sx, sy), sr);
        frame.fill(&star, tint);
    }
}

fn draw_subtle_space_dots(frame: &mut Frame, size: Size, physics: &BubbleSpacePhysics) {
    let spacing = (96.0 * physics.camera_zoom).clamp(44.0, 150.0);
    let ox = physics.camera_offset.x.rem_euclid(spacing);
    let oy = physics.camera_offset.y.rem_euclid(spacing);
    let dot_color = Color::from_rgba(0.85, 0.88, 0.98, 0.045);

    let mut x = ox;
    while x < size.width {
        let mut y = oy;
        while y < size.height {
            frame.fill(&Path::circle(Point::new(x, y), 1.0), dot_color);
            y += spacing;
        }
        x += spacing;
    }
}

fn draw_empty_space_invitation(
    frame: &mut Frame,
    size: Size,
    t: f32,
    ui_semibold: Font,
    ui_font: Font,
    pal: &CodexPalette,
    tr: &Tr,
) {
    let center = Point::new(size.width * 0.5, size.height * 0.45);
    let pulse = (t * 1.25).sin() * 6.0;

    let ring_outer = Path::circle(center, 92.0 + pulse);
    frame.stroke(
        &ring_outer,
        Stroke::default()
            .with_width(1.0)
            .with_color(Color::from_rgba(0.84, 0.67, 0.34, 0.14)),
    );
    let ring_inner = Path::circle(center, 60.0 - pulse * 0.4);
    frame.fill(&ring_inner, Color::from_rgba(0.55, 0.48, 0.84, 0.08));
    frame.stroke(
        &ring_inner,
        Stroke::default()
            .with_width(1.2)
            .with_color(Color::from_rgba(0.84, 0.67, 0.34, 0.28)),
    );

    frame.fill_text(Text {
        content: tr.empty_space_title.to_string(),
        position: Point::new(center.x, center.y - 8.0),
        color: pal.txt_primary,
        size: Pixels(18.0),
        font: ui_semibold,
        align_x: text::Alignment::Center,
        align_y: alignment::Vertical::Center,
        ..Text::default()
    });
    frame.fill_text(Text {
        content: tr.empty_space_sub.to_string(),
        position: Point::new(center.x, center.y + 18.0),
        color: pal.txt_secondary,
        size: Pixels(12.5),
        font: ui_font,
        align_x: text::Alignment::Center,
        align_y: alignment::Vertical::Center,
        ..Text::default()
    });
}

fn draw_bubble(
    frame: &mut Frame,
    b: &BubbleBody,
    physics: &BubbleSpacePhysics,
    tr: &Tr,
    ui_font: Font,
    ui_semibold: Font,
    mono_font: Font,
) {
    let t = physics.elapsed_secs;
    let zoom = physics.camera_zoom;
    let dim_mul = if b.matches_filter { 1.0 } else { 0.16 };
    let scale = ease_out_back(b.spawn_t) * (1.0 + b.hover_t * 0.075);
    let r = (b.radius * scale * zoom).max(8.0);
    let center = physics.world_to_screen(Point::new(b.x, b.y));
    let accent = b.aspect_color;

    // 1. Living organic "nerves" (dendrites) growing out of the bubble with maturity!
    draw_living_nerves(frame, center, r, b, accent, t, zoom, dim_mul);

    // 2. Soft diffuse bioluminescent outer aura (smooth falloff, zero hard ring edge)
    let breath = (t * 1.4 + b.phase).sin() * 0.05 + 1.0;
    let peak_alpha = (0.14 + (b.nerve_power as f32 * 0.012) + b.hover_t * 0.16) * dim_mul;
    fill_soft_radial_glow(
        frame,
        center,
        r * (1.58 + b.hover_t * 0.22) * breath,
        accent,
        peak_alpha,
        8,
    );

    // 3. Translucent glassy sphere body
    let body_top = Color {
        r: (0.075 + accent.r * 0.16).min(1.0),
        g: (0.085 + accent.g * 0.15).min(1.0),
        b: (0.125 + accent.b * 0.17).min(1.0),
        a: (0.88 + b.hover_t * 0.08) * dim_mul,
    };
    let body_bot = Color {
        r: 0.045,
        g: 0.052,
        b: 0.082,
        a: 0.94 * dim_mul,
    };
    let body_grad = gradient::Linear::new(
        Point::new(center.x - r * 0.4, center.y - r),
        Point::new(center.x + r * 0.4, center.y + r),
    )
    .add_stop(0.0, body_top)
    .add_stop(1.0, body_bot);

    let circle = Path::circle(center, r);
    frame.fill(&circle, body_grad);

    // Subtle glass specular highlight
    let highlight = Path::circle(
        Point::new(center.x - r * 0.28, center.y - r * 0.34),
        r * 0.34,
    );
    frame.fill(
        &highlight,
        Color::from_rgba(1.0, 1.0, 1.0, (0.045 + b.hover_t * 0.03) * dim_mul),
    );

    // 4. Outer rim + subtle completed-turn halo ring(s)
    frame.stroke(
        &circle,
        Stroke::default()
            .with_width((1.25 + b.hover_t * 0.85) * zoom.clamp(0.7, 1.35))
            .with_color(Color {
                a: (0.40 + b.hover_t * 0.45) * dim_mul,
                ..accent
            }),
    );

    if b.clarity_ratio > 0.01 {
        let arc_r = r + 4.0 * zoom;
        let sweep = b.clarity_ratio.clamp(0.05, 1.0) * TAU;
        let progress_arc = Path::new(|builder| {
            builder.arc(canvas::path::Arc {
                center,
                radius: arc_r,
                start_angle: Radians(-FRAC_PI_2),
                end_angle: Radians(-FRAC_PI_2 + sweep),
            });
        });
        frame.stroke(
            &progress_arc,
            Stroke::default()
                .with_width((2.2 + b.hover_t * 0.7) * zoom.clamp(0.7, 1.35))
                .with_color(Color {
                    a: (0.78 + b.hover_t * 0.20) * dim_mul,
                    ..accent
                }),
        );
    }

    // 5. Open dilemma tiny amber beacon on top-right rim
    if b.open_dilemmas_count > 0 {
        let bx = center.x + r * 0.72;
        let by = center.y - r * 0.72;
        let pulse = 0.75 + 0.25 * (t * 3.0 + b.phase).sin();
        frame.fill(
            &Path::circle(Point::new(bx, by), 4.5 * zoom * pulse),
            Color::from_rgba(0.93, 0.72, 0.28, 0.90 * dim_mul),
        );
    }

    // 6. Hover corner reticle arcs
    if b.hover_t > 0.04 {
        let ret_r = r + (9.5 + (1.0 - b.hover_t) * 6.0) * zoom;
        let ret_alpha = b.hover_t * 0.78 * dim_mul;
        for corner in 0..4 {
            let base = (corner as f32) * FRAC_PI_2 + 0.42;
            let arc = Path::new(|builder| {
                builder.arc(canvas::path::Arc {
                    center,
                    radius: ret_r,
                    start_angle: Radians(base),
                    end_angle: Radians(base + 0.46),
                });
            });
            frame.stroke(
                &arc,
                Stroke::default()
                    .with_width(1.6 * zoom.clamp(0.7, 1.3))
                    .with_color(Color {
                        a: ret_alpha,
                        ..accent
                    }),
            );
        }
    }

    // 7. Bubble text (scales with zoom; hides tiny caption if zoomed very far out)
    let title_text = truncate_title(&b.title, 34);
    let title_size = (if b.radius > 68.0 { 14.0 } else { 12.5 }) * zoom.clamp(0.65, 1.35);
    frame.fill_text(Text {
        content: title_text,
        position: Point::new(center.x, center.y - 7.0 * zoom),
        color: Color::from_rgba(0.95, 0.96, 0.99, 0.96 * dim_mul),
        size: Pixels(title_size),
        font: ui_semibold,
        max_width: r * 1.66,
        align_x: text::Alignment::Center,
        align_y: alignment::Vertical::Center,
        ..Text::default()
    });

    if zoom >= 0.62 {
        let aspect_badge = match &b.primary_aspect_title {
            Some(a) => format!("{}{} · {a}", tr.turn_short, b.active_turn_number),
            None => format!("{}{} · {}", tr.turn_short, b.active_turn_number, tr.spark_word),
        };
        frame.fill_text(Text {
            content: aspect_badge,
            position: Point::new(center.x, center.y + r * 0.44),
            color: Color {
                a: (0.78 + b.hover_t * 0.2) * dim_mul,
                ..accent
            },
            size: Pixels(10.0 * zoom.clamp(0.7, 1.25)),
            font: mono_font,
            align_x: text::Alignment::Center,
            align_y: alignment::Vertical::Center,
            ..Text::default()
        });
    }

    // Floating hover caption right underneath the sphere
    if b.hover_t > 0.15 && !b.status_caption.is_empty() {
        frame.fill_text(Text {
            content: b.status_caption.clone(),
            position: Point::new(center.x, center.y + r + 20.0 * zoom),
            color: Color::from_rgba(0.84, 0.87, 0.95, b.hover_t * 0.90 * dim_mul),
            size: Pixels(11.0 * zoom.clamp(0.8, 1.2)),
            font: ui_font,
            align_x: text::Alignment::Center,
            align_y: alignment::Vertical::Center,
            ..Text::default()
        });
    }
}

/// Renders organic swaying neural dendrites ("нерви") radiating from a mature bubble.
/// Completely sovereign per bubble (no inter-bubble graph edges).
#[allow(clippy::too_many_arguments)]
fn draw_living_nerves(
    frame: &mut Frame,
    center: Point,
    r: f32,
    b: &BubbleBody,
    accent: Color,
    t: f32,
    zoom: f32,
    dim_mul: f32,
) {
    let nerve_count = b.nerve_power.min(12) as usize;
    if nerve_count == 0 {
        return;
    }

    let seed = (b.phase * 1000.0) as u32;
    let base_alpha = (0.28 + b.hover_t * 0.34) * dim_mul;

    for i in 0..nerve_count {
        let idx = i as u32;
        // Distribute organically using golden angle + slight per-branch sway
        let sway = (t * (0.85 + pseudo_rand(seed + idx * 7) * 0.55) + b.phase + i as f32).sin()
            * (0.09 + b.hover_t * 0.05);
        let angle = b.phase + (i as f32) * 2.399_963_2 + sway;

        let len_factor = 0.24 + pseudo_rand(seed + idx * 17 + 3) * 0.32 + (b.nerve_power as f32 * 0.015);
        let nerve_len = r * len_factor * (1.0 + b.hover_t * 0.22);

        let start = Point::new(center.x + angle.cos() * (r * 0.96), center.y + angle.sin() * (r * 0.96));
        let bend = (if i % 2 == 0 { 1.0 } else { -1.0 }) * 0.34 + sway * 1.4;
        let ctrl_angle = angle + bend;
        let ctrl = Point::new(
            center.x + ctrl_angle.cos() * (r + nerve_len * 0.55),
            center.y + ctrl_angle.sin() * (r + nerve_len * 0.55),
        );
        let tip = Point::new(
            center.x + angle.cos() * (r + nerve_len),
            center.y + angle.sin() * (r + nerve_len),
        );

        let main_path = Path::new(|builder| {
            builder.move_to(start);
            builder.quadratic_curve_to(ctrl, tip);
        });
        frame.stroke(
            &main_path,
            Stroke::default()
                .with_width((1.25 + b.hover_t * 0.45) * zoom.clamp(0.7, 1.3))
                .with_color(Color {
                    a: base_alpha,
                    ..accent
                }),
        );

        // Glowing synaptic tip node
        let tip_r = (2.1 + b.hover_t * 0.9) * zoom.clamp(0.7, 1.3);
        frame.fill(
            &Path::circle(tip, tip_r),
            Color {
                a: (base_alpha * 1.45).min(0.95),
                ..accent
            },
        );

        // Secondary delicate fork on deeper evolution (nerve_power >= 5)
        if b.nerve_power >= 5 && i % 2 == 0 {
            let mid = Point::new(
                (start.x + tip.x) * 0.5 + (ctrl.x - (start.x + tip.x) * 0.5) * 0.5,
                (start.y + tip.y) * 0.5 + (ctrl.y - (start.y + tip.y) * 0.5) * 0.5,
            );
            let fork_angle = angle + if i % 4 == 0 { 0.48 } else { -0.48 } + sway;
            let fork_tip = Point::new(
                mid.x + fork_angle.cos() * (nerve_len * 0.46),
                mid.y + fork_angle.sin() * (nerve_len * 0.46),
            );
            let fork_path = Path::new(|builder| {
                builder.move_to(mid);
                builder.line_to(fork_tip);
            });
            frame.stroke(
                &fork_path,
                Stroke::default()
                    .with_width(0.9 * zoom.clamp(0.7, 1.25))
                    .with_color(Color {
                        a: base_alpha * 0.72,
                        ..accent
                    }),
            );
            frame.fill(
                &Path::circle(fork_tip, tip_r * 0.68),
                Color {
                    a: base_alpha * 0.95,
                    ..accent
                },
            );
        }
    }
}

/// Renders a smooth soft radial glow using layered concentric circles with quadratic falloff,
/// eliminating hard circular edges on cosmic nebulae and bubble auras.
fn fill_soft_radial_glow(
    frame: &mut Frame,
    center: Point,
    max_radius: f32,
    color: Color,
    peak_alpha: f32,
    steps: u32,
) {
    if steps == 0 || peak_alpha <= 0.001 || max_radius <= 1.0 {
        return;
    }
    let layer_alpha = peak_alpha / (steps as f32 * 0.55);
    for i in 0..steps {
        let frac = 1.0 - (i as f32 / steps as f32);
        let rad = max_radius * (0.28 + 0.72 * frac);
        let alpha = (layer_alpha * (1.0 - frac * 0.65)).clamp(0.0, 0.45);
        frame.fill(&Path::circle(center, rad), Color { a: alpha, ..color });
    }
}

