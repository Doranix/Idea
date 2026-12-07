mod renderer;

pub use renderer::IdeaSpaceCanvas;

use std::collections::HashMap;
use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use iced::{Color, Point, Size, Vector};
use uuid::Uuid;

use crate::layout_store::SpaceLayout;

/// Parses `#RRGGBB` into an Iced `Color`, falling back to cosmic violet.
pub fn parse_hex_color(hex: Option<&str>) -> Color {
    let fallback = Color::from_rgb(0.61, 0.52, 0.91);
    let Some(raw) = hex.map(str::trim) else {
        return fallback;
    };
    let clean = raw.strip_prefix('#').unwrap_or(raw);
    if clean.len() != 6 {
        return fallback;
    }
    let Ok(r) = u8::from_str_radix(&clean[0..2], 16) else {
        return fallback;
    };
    let Ok(g) = u8::from_str_radix(&clean[2..4], 16) else {
        return fallback;
    };
    let Ok(b) = u8::from_str_radix(&clean[4..6], 16) else {
        return fallback;
    };
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

/// Live physical bubble representing one independent Idea floating in space.
#[derive(Debug, Clone)]
pub struct BubbleBody {
    pub id: Uuid,
    pub title: String,
    pub primary_aspect_title: Option<String>,
    pub aspect_color: Color,
    pub active_turn_number: u32,
    pub completed_turns_count: u32,
    /// Domain richness driving organic "nerve" (dendrite) growth (`0..=14`).
    pub nerve_power: u32,
    /// Clarity progress ratio `0.0..=1.0` for subtle rim arc.
    pub clarity_ratio: f32,
    pub open_dilemmas_count: usize,
    pub status_caption: String,
    pub matches_filter: bool,

    // 2D world physics & smooth visual interpolation (UI-only; never stored in pm_core)
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub radius: f32,
    pub target_radius: f32,
    pub hover_t: f32,
    pub spawn_t: f32,
    pub phase: f32,
}

#[derive(Debug, Clone)]
pub struct SpawnRipple {
    pub x: f32,
    pub y: f32,
    pub progress: f32, // 0.0 -> 1.0
    pub color: Color,
}

#[derive(Debug)]
pub struct BubbleSpacePhysics {
    pub bubbles: Vec<BubbleBody>,
    pub ripples: Vec<SpawnRipple>,
    pub hovered_id: Option<Uuid>,
    pub dragging_id: Option<Uuid>,
    pub drag_offset_world: Vector,
    pub press_origin_screen: Option<Point>,
    pub drag_moved_dist: f32,

    // Smooth camera pan & zoom (UI-only projection)
    pub camera_offset: Vector,
    pub camera_zoom: f32,
    pub is_panning: bool,
    pub pan_start_screen: Point,
    pub pan_start_offset: Vector,

    pub last_empty_click: Option<(Point, Instant)>,
    pub next_spawn_world: Option<Point>,
    pub viewport_size: Size,
    pub elapsed_secs: f32,
    pub last_tick: Option<Instant>,
}

impl Default for BubbleSpacePhysics {
    fn default() -> Self {
        Self::new()
    }
}

impl BubbleSpacePhysics {
    pub fn new() -> Self {
        Self {
            bubbles: Vec::new(),
            ripples: Vec::new(),
            hovered_id: None,
            dragging_id: None,
            drag_offset_world: Vector::ZERO,
            press_origin_screen: None,
            drag_moved_dist: 0.0,
            camera_offset: Vector::ZERO,
            camera_zoom: 1.0,
            is_panning: false,
            pan_start_screen: Point::ORIGIN,
            pan_start_offset: Vector::ZERO,
            last_empty_click: None,
            next_spawn_world: None,
            viewport_size: Size::new(1280.0, 820.0),
            elapsed_secs: 0.0,
            last_tick: None,
        }
    }

    pub fn is_camera_transformed(&self) -> bool {
        (self.camera_zoom - 1.0).abs() > 0.02
            || self.camera_offset.x.abs() > 4.0
            || self.camera_offset.y.abs() > 4.0
    }

    pub fn reset_camera(&mut self) {
        self.camera_offset = Vector::ZERO;
        self.camera_zoom = 1.0;
    }

    pub fn screen_to_world(&self, screen: Point) -> Point {
        let cx = self.viewport_size.width * 0.5;
        let cy = self.viewport_size.height * 0.5;
        Point::new(
            (screen.x - cx - self.camera_offset.x) / self.camera_zoom + cx,
            (screen.y - cy - self.camera_offset.y) / self.camera_zoom + cy,
        )
    }

    pub fn world_to_screen(&self, world: Point) -> Point {
        let cx = self.viewport_size.width * 0.5;
        let cy = self.viewport_size.height * 0.5;
        Point::new(
            (world.x - cx) * self.camera_zoom + cx + self.camera_offset.x,
            (world.y - cy) * self.camera_zoom + cy + self.camera_offset.y,
        )
    }

    /// Zooms smoothly around the cursor position in screen coordinates.
    pub fn zoom_at(&mut self, screen_pt: Point, delta_lines: f32) {
        let old_zoom = self.camera_zoom;
        let factor = (1.0 + delta_lines * 0.10).clamp(0.75, 1.35);
        let new_zoom = (old_zoom * factor).clamp(0.45, 1.85);
        if (new_zoom - old_zoom).abs() < 1e-4 {
            return;
        }
        let world_before = self.screen_to_world(screen_pt);
        self.camera_zoom = new_zoom;
        let screen_after = self.world_to_screen(world_before);
        self.camera_offset.x += screen_pt.x - screen_after.x;
        self.camera_offset.y += screen_pt.y - screen_after.y;
    }

    /// World coordinates currently at the exact center of the visible viewport.
    pub fn visible_center_world(&self) -> Point {
        let screen_center = Point::new(
            self.viewport_size.width * 0.5,
            self.viewport_size.height * 0.48,
        );
        self.screen_to_world(screen_center)
    }

    /// Fits all matching (or all) bubbles comfortably inside the visible viewport.
    pub fn fit_all_bubbles(&mut self) {
        let matching: Vec<&BubbleBody> = self
            .bubbles
            .iter()
            .filter(|b| b.matches_filter)
            .collect();
        let target: Vec<&BubbleBody> = if matching.is_empty() {
            self.bubbles.iter().collect()
        } else {
            matching
        };
        if target.is_empty() {
            self.reset_camera();
            return;
        }

        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        for b in target {
            let pad = b.target_radius + nerve_clearance(b.nerve_power) + 34.0;
            min_x = min_x.min(b.x - pad);
            max_x = max_x.max(b.x + pad);
            min_y = min_y.min(b.y - pad);
            max_y = max_y.max(b.y + pad);
        }

        let box_w = (max_x - min_x).max(160.0);
        let box_h = (max_y - min_y).max(160.0);
        let avail_w = (self.viewport_size.width - 120.0).max(320.0);
        let avail_h = (self.viewport_size.height - 200.0).max(240.0);

        let zoom = (avail_w / box_w).min(avail_h / box_h).clamp(0.45, 1.25);
        let mid_x = (min_x + max_x) * 0.5;
        let mid_y = (min_y + max_y) * 0.5;
        let cx = self.viewport_size.width * 0.5;
        let cy = self.viewport_size.height * 0.5;

        self.camera_zoom = zoom;
        self.camera_offset = Vector::new((cx - mid_x) * zoom, (cy - mid_y) * zoom);
    }

    /// Applies saved per-profile bubble positions & camera transform from `layout_store.rs`.
    pub fn apply_saved_layout(&mut self, layout: &SpaceLayout) {
        self.camera_offset = Vector::new(layout.camera_offset_x, layout.camera_offset_y);
        self.camera_zoom = layout.camera_zoom.clamp(0.45, 1.85);
        for b in &mut self.bubbles {
            if let Some((x, y)) = layout.get_pos(b.id) {
                b.x = x;
                b.y = y;
                b.vx = 0.0;
                b.vy = 0.0;
            }
        }
    }

    /// Exports current world coordinates & camera transform for UI-only layout persistence.
    pub fn export_layout(&self) -> SpaceLayout {
        let mut positions = HashMap::with_capacity(self.bubbles.len());
        for b in &self.bubbles {
            positions.insert(b.id.to_string(), [b.x, b.y]);
        }
        SpaceLayout {
            camera_offset_x: self.camera_offset.x,
            camera_offset_y: self.camera_offset.y,
            camera_zoom: self.camera_zoom,
            positions,
        }
    }

    /// Synchronizes bubble metadata from `pm_core` while preserving live positions & velocities.
    pub fn sync_from_items(&mut self, incoming: Vec<BubbleMeta>) {
        let mut existing: HashMap<Uuid, BubbleBody> =
            self.bubbles.drain(..).map(|b| (b.id, b)).collect();

        let cx = (self.viewport_size.width * 0.5).max(320.0);
        let cy = (self.viewport_size.height * 0.48).max(240.0);

        for (idx, item) in incoming.into_iter().enumerate() {
            let target_r = radius_for_maturity(item.nerve_power, item.completed_turns_count);
            let aspect_color = parse_hex_color(item.primary_color_hex.as_deref());

            if let Some(mut body) = existing.remove(&item.id) {
                body.title = item.title;
                body.primary_aspect_title = item.primary_aspect_title;
                body.aspect_color = aspect_color;
                body.active_turn_number = item.active_turn_number;
                body.completed_turns_count = item.completed_turns_count;
                body.nerve_power = item.nerve_power;
                body.clarity_ratio = item.clarity_ratio;
                body.open_dilemmas_count = item.open_dilemmas_count;
                body.status_caption = item.status_caption;
                body.matches_filter = item.matches_filter;
                body.target_radius = target_r;
                self.bubbles.push(body);
            } else {
                let (x, y, from_user) = if let Some(pt) = self.next_spawn_world.take() {
                    (pt.x, pt.y, true)
                } else {
                    let angle = (idx as f32) * 2.399_963_2; // golden angle
                    let ring = 88.0 * ((idx as f32) + 0.6).sqrt();
                    (cx + angle.cos() * ring, cy + angle.sin() * ring * 0.78, false)
                };

                let phase = hash_uuid_phase(item.id);
                let body = BubbleBody {
                    id: item.id,
                    title: item.title,
                    primary_aspect_title: item.primary_aspect_title,
                    aspect_color,
                    active_turn_number: item.active_turn_number,
                    completed_turns_count: item.completed_turns_count,
                    nerve_power: item.nerve_power,
                    clarity_ratio: item.clarity_ratio,
                    open_dilemmas_count: item.open_dilemmas_count,
                    status_caption: item.status_caption,
                    matches_filter: item.matches_filter,
                    x,
                    y,
                    vx: if from_user { 0.0 } else { phase.cos() * 7.0 },
                    vy: if from_user { -10.0 } else { phase.sin() * 7.0 },
                    radius: if from_user { 14.0 } else { target_r * 0.85 },
                    target_radius: target_r,
                    hover_t: 0.0,
                    spawn_t: 0.0,
                    phase,
                };
                if from_user {
                    self.ripples.push(SpawnRipple {
                        x,
                        y,
                        progress: 0.0,
                        color: aspect_color,
                    });
                }
                self.bubbles.push(body);
            }
        }

        if let Some(hid) = self.hovered_id
            && !self.bubbles.iter().any(|b| b.id == hid)
        {
            self.hovered_id = None;
        }
        if let Some(did) = self.dragging_id
            && !self.bubbles.iter().any(|b| b.id == did)
        {
            self.dragging_id = None;
        }
    }

    /// Updates a single bubble's metadata in-place (used after debounced saves to avoid full reloads).
    pub fn update_single_meta(&mut self, item: BubbleMeta) {
        if let Some(body) = self.bubbles.iter_mut().find(|b| b.id == item.id) {
            body.title = item.title;
            body.primary_aspect_title = item.primary_aspect_title;
            body.aspect_color = parse_hex_color(item.primary_color_hex.as_deref());
            body.active_turn_number = item.active_turn_number;
            body.completed_turns_count = item.completed_turns_count;
            body.nerve_power = item.nerve_power;
            body.clarity_ratio = item.clarity_ratio;
            body.open_dilemmas_count = item.open_dilemmas_count;
            body.status_caption = item.status_caption;
            body.matches_filter = item.matches_filter;
            body.target_radius = radius_for_maturity(item.nerve_power, item.completed_turns_count);
        }
    }

    pub fn emit_ripple_world(&mut self, world_pt: Point, color: Color) {
        self.ripples.push(SpawnRipple {
            x: world_pt.x,
            y: world_pt.y,
            progress: 0.0,
            color,
        });
    }

    /// Advances zero-gravity drift, bubble-to-bubble repulsion (including nerve clearance),
    /// scalable room cushions (expands gently for 30+ bubbles), and spawn ripples.
    pub fn step(&mut self, now: Instant) {
        let dt = match self.last_tick {
            Some(prev) => now.duration_since(prev).as_secs_f32().clamp(0.001, 0.033),
            None => 1.0 / 60.0,
        };
        self.last_tick = Some(now);
        self.elapsed_secs += dt;

        for r in &mut self.ripples {
            r.progress += dt * 1.45;
        }
        self.ripples.retain(|r| r.progress < 1.0);

        let n = self.bubbles.len();
        if n == 0 {
            return;
        }

        // Pairwise soft repulsion with extra room for living dendrites
        let mut fx = vec![0.0f32; n];
        let mut fy = vec![0.0f32; n];

        for i in 0..n {
            let reach_i = self.bubbles[i].radius + nerve_clearance(self.bubbles[i].nerve_power);
            for j in (i + 1)..n {
                let reach_j =
                    self.bubbles[j].radius + nerve_clearance(self.bubbles[j].nerve_power);
                let dx = self.bubbles[j].x - self.bubbles[i].x;
                let dy = self.bubbles[j].y - self.bubbles[i].y;
                let dist_sq = dx * dx + dy * dy;
                let min_dist = reach_i + reach_j + 26.0;

                if dist_sq < min_dist * min_dist {
                    let dist = dist_sq.sqrt().max(1.0);
                    let overlap = min_dist - dist;
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let strength = overlap * 7.0;

                    fx[i] -= nx * strength;
                    fy[i] -= ny * strength;
                    fx[j] += nx * strength;
                    fy[j] += ny * strength;
                }
            }
        }

        let w = self.viewport_size.width.max(480.0);
        let h = self.viewport_size.height.max(360.0);
        let cx = w * 0.5;
        let cy = h * 0.48;
        // Room automatically expands smoothly as user accumulates 20..80+ ideas
        let room_scale = (1.0 + ((n as f32 - 12.0).max(0.0) / 24.0)).min(2.6);
        let half_w = (w * 0.44) * room_scale;
        let half_h = (h * 0.38) * room_scale;
        let t = self.elapsed_secs;

        for (i, b) in self.bubbles.iter_mut().enumerate() {
            b.radius += (b.target_radius - b.radius) * (dt * 7.0).min(1.0);
            b.spawn_t = (b.spawn_t + dt * 2.6).min(1.0);

            let want_hover = if self.hovered_id == Some(b.id) || self.dragging_id == Some(b.id) {
                1.0
            } else {
                0.0
            };
            b.hover_t += (want_hover - b.hover_t) * (dt * 10.0).min(1.0);

            if self.dragging_id == Some(b.id) {
                continue;
            }

            let drift_x = (t * 0.52 + b.phase).cos() * 6.5;
            let drift_y = (t * 0.41 + b.phase * 1.37).sin() * 6.5;

            let pull_x = (cx - b.x) * 0.05;
            let pull_y = (cy - b.y) * 0.05;

            let mut wall_x = 0.0;
            let mut wall_y = 0.0;
            let min_x = cx - half_w + b.radius;
            let max_x = cx + half_w - b.radius;
            let min_y = cy - half_h + b.radius;
            let max_y = cy + half_h - b.radius;

            if b.x < min_x {
                wall_x += (min_x - b.x) * 10.0;
            } else if b.x > max_x {
                wall_x -= (b.x - max_x) * 10.0;
            }
            if b.y < min_y {
                wall_y += (min_y - b.y) * 10.0;
            } else if b.y > max_y {
                wall_y -= (b.y - max_y) * 10.0;
            }

            let ax = fx[i] + drift_x + pull_x + wall_x;
            let ay = fy[i] + drift_y + pull_y + wall_y;

            let damping = (-2.6 * dt).exp();
            b.vx = (b.vx + ax * dt) * damping;
            b.vy = (b.vy + ay * dt) * damping;

            let speed = (b.vx * b.vx + b.vy * b.vy).sqrt();
            if speed > 420.0 {
                let s = 420.0 / speed;
                b.vx *= s;
                b.vy *= s;
            }

            b.x += b.vx * dt;
            b.y += b.vy * dt;
        }
    }

    pub fn hit_test_screen(&self, screen_pt: Point) -> Option<Uuid> {
        let world_pt = self.screen_to_world(screen_pt);
        for b in self.bubbles.iter().rev() {
            let dx = world_pt.x - b.x;
            let dy = world_pt.y - b.y;
            let r = b.radius * (1.0 + b.hover_t * 0.07) + 5.0;
            if dx * dx + dy * dy <= r * r {
                return Some(b.id);
            }
        }
        None
    }
}

#[derive(Debug, Clone)]
pub struct BubbleMeta {
    pub id: Uuid,
    pub title: String,
    pub primary_aspect_title: Option<String>,
    pub primary_color_hex: Option<String>,
    pub active_turn_number: u32,
    pub completed_turns_count: u32,
    pub nerve_power: u32,
    pub clarity_ratio: f32,
    pub open_dilemmas_count: usize,
    pub status_caption: String,
    pub matches_filter: bool,
}

pub(super) fn radius_for_maturity(nerve_power: u32, completed_turns: u32) -> f32 {
    (52.0 + (nerve_power as f32) * 2.1 + (completed_turns as f32) * 3.5).clamp(52.0, 86.0)
}

pub(super) fn nerve_clearance(nerve_power: u32) -> f32 {
    if nerve_power == 0 {
        0.0
    } else {
        12.0 + (nerve_power.min(12) as f32) * 1.8
    }
}

pub(super) fn hash_uuid_phase(id: Uuid) -> f32 {
    let bytes = id.as_bytes();
    let v = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
    (v as f32 / u32::MAX as f32) * TAU
}

pub(super) fn pseudo_rand(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    x = ((x >> ((x >> 28).wrapping_add(4))) ^ x).wrapping_mul(277_803_737);
    let y = (x >> 22) ^ x;
    (y as f32) / (u32::MAX as f32)
}

pub(super) fn ease_out_back(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

pub(super) fn truncate_title(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = chars[..max_chars - 1].iter().collect();
        out.push('…');
        out
    }
}

pub const DOUBLE_CLICK_MS: Duration = Duration::from_millis(360);
