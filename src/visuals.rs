use crate::audio::AudioFrame;
use macroquad::prelude::*;
use macroquad::ui::{hash, root_ui, widgets};

const MAX_DRAW_FREQUENCY_HZ: f32 = 10_000.0;
const STEREO_CROWN_SWEEP: f32 = std::f32::consts::PI;
const GRAVITY_BAR_COUNT: usize = 64;
const DEFAULT_GRAVITY_BALL_COUNT: usize = 32;
const DEFAULT_GRAVITY_LAUNCH_STRENGTH: f32 = 3.0;
const VISUALIZER_MODE_OPTIONS: [(&str, &str); 4] = [
    ("halo-bloom", "Halo Bloom"),
    ("stereo-needles", "Stereo Needles"),
    ("impact-monolith", "Impact Monolith"),
    ("gravity-chamber", "Gravity Chamber"),
];

#[derive(Clone, Debug)]
pub struct VisualizerSceneSettings {
    pub active_mode: String,
    pub auto_rotate: bool,
    pub rotation_interval: f32,
    pub low_band_on_top: bool,
    pub gravity_ball_count: usize,
    pub gravity_bar_impulse: f32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum VisualizerMode {
    HaloBloom,
    StereoNeedles,
    ImpactMonolith,
    GravityChamber,
}

impl VisualizerMode {
    const ALL: [Self; 4] = [
        Self::HaloBloom,
        Self::StereoNeedles,
        Self::ImpactMonolith,
        Self::GravityChamber,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::HaloBloom => "Halo Bloom",
            Self::StereoNeedles => "Stereo Needles",
            Self::ImpactMonolith => "Impact Monolith",
            Self::GravityChamber => "Gravity Chamber",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::HaloBloom => "halo-bloom",
            Self::StereoNeedles => "stereo-needles",
            Self::ImpactMonolith => "impact-monolith",
            Self::GravityChamber => "gravity-chamber",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        match id {
            "halo-bloom" => Some(Self::HaloBloom),
            "stereo-needles" => Some(Self::StereoNeedles),
            "impact-monolith" => Some(Self::ImpactMonolith),
            "gravity-chamber" => Some(Self::GravityChamber),
            _ => None,
        }
    }
}

pub fn visualizer_mode_options() -> &'static [(&'static str, &'static str)] {
    &VISUALIZER_MODE_OPTIONS
}

#[derive(Clone, Debug)]
struct GravityBall {
    position: Vec2,
    velocity: Vec2,
    radius: f32,
    hue: f32,
}

#[derive(Default)]
struct GravityChamberState {
    balls: Vec<GravityBall>,
    bar_heights: Vec<f32>,
    previous_bar_heights: Vec<f32>,
    viewport: Vec2,
    last_bar_dt: f32,
    target_ball_count: usize,
    launch_strength: f32,
}

pub struct VisualizerScene {
    time: f32,
    hue_offset: f32,
    flash: f32,
    active_mode: VisualizerMode,
    time_in_mode: f32,
    settings_open: bool,
    auto_rotate: bool,
    rotation_interval: f32,
    low_band_on_top: bool,
    gravity: GravityChamberState,
}

impl Default for VisualizerScene {
    fn default() -> Self {
        Self {
            time: 0.0,
            hue_offset: 0.0,
            flash: 0.0,
            active_mode: VisualizerMode::HaloBloom,
            time_in_mode: 0.0,
            settings_open: false,
            auto_rotate: false,
            rotation_interval: 24.0,
            low_band_on_top: true,
            gravity: GravityChamberState::default(),
        }
    }
}

impl VisualizerScene {
    pub fn active_name(&self) -> &'static str {
        self.active_mode.label()
    }

    pub fn settings_open(&self) -> bool {
        self.settings_open
    }

    pub fn close_settings(&mut self) {
        self.settings_open = false;
    }

    pub fn export_settings(&self) -> VisualizerSceneSettings {
        VisualizerSceneSettings {
            active_mode: self.active_mode.id().to_owned(),
            auto_rotate: self.auto_rotate,
            rotation_interval: self.rotation_interval,
            low_band_on_top: self.low_band_on_top,
            gravity_ball_count: self.gravity.target_ball_count().clamp(8, 96),
            gravity_bar_impulse: self.gravity.launch_strength().clamp(0.2, 6.0),
        }
    }

    pub fn apply_settings(&mut self, settings: &VisualizerSceneSettings) {
        if let Some(mode) = VisualizerMode::from_id(&settings.active_mode) {
            if self.active_mode != mode {
                self.set_mode(mode);
            }
        }

        self.auto_rotate = settings.auto_rotate;
        self.rotation_interval = settings.rotation_interval.clamp(5.0, 120.0);
        self.low_band_on_top = settings.low_band_on_top;
        self.gravity
            .set_target_ball_count(settings.gravity_ball_count.clamp(8, 96));
        self.gravity.launch_strength = settings.gravity_bar_impulse.clamp(0.2, 6.0);
    }

    pub fn update(&mut self, delta_seconds: f32, frame: &AudioFrame) {
        self.time += delta_seconds;
        self.time_in_mode += delta_seconds;
        self.hue_offset = (self.hue_offset + delta_seconds * (0.05 + frame.features.treble * 0.25))
            .fract();
        self.flash = (self.flash * 0.9).max(frame.features.impact * 0.85 + frame.features.energy * 0.15);

        if is_key_pressed(KeyCode::F2) {
            self.settings_open = !self.settings_open;
        }

        if is_key_pressed(KeyCode::Tab) || is_key_pressed(KeyCode::Right) {
            self.next_mode();
        }

        if is_key_pressed(KeyCode::Left) {
            self.previous_mode();
        }

        if self.active_mode == VisualizerMode::GravityChamber {
            self.gravity.update(delta_seconds, frame);
        }

        if self.auto_rotate && self.time_in_mode >= self.rotation_interval.max(3.0) {
            self.next_mode();
        }
    }

    pub fn draw(&mut self, frame: &AudioFrame) {
        let width = screen_width();
        let height = screen_height();
        let energy = frame.features.energy;
        let bass = frame.features.bass;
        let treble = frame.features.treble;
        let background = 0.03 + energy * 0.018 + self.flash * 0.045;

        clear_background(Color::new(
            background,
            0.035 + bass * 0.05 + self.flash * 0.015,
            0.07 + treble * 0.05 + self.flash * 0.02,
            1.0,
        ));

        draw_rectangle(0.0, 0.0, width, height, Color::new(0.01, 0.02, 0.04, 0.10));

        match self.active_mode {
            VisualizerMode::HaloBloom => self.draw_halo_bloom(frame),
            VisualizerMode::StereoNeedles => self.draw_stereo_needles(frame),
            VisualizerMode::ImpactMonolith => self.draw_impact_monolith(frame),
            VisualizerMode::GravityChamber => self.draw_gravity_chamber(frame),
        }

        self.draw_vignette(width, height, energy);

        if self.settings_open {
            self.draw_settings_window();
        }
    }

    fn draw_halo_bloom(&self, frame: &AudioFrame) {
        let energy = frame.features.energy;
        let bass = frame.features.bass;
        let mid = frame.features.mid;
        let treble = frame.features.treble;
        let centroid = frame.features.centroid;
        let center = vec2(screen_width() * 0.5, screen_height() * 0.5);
        let radius = screen_width().min(screen_height())
            * (0.18 + bass * 0.22 + frame.features.impact * 0.07);

        for layer in 0..7 {
            let t = layer as f32 / 6.0;
            let spread = radius * (1.8 + t * 3.3 + bass * 0.8 + self.flash * 0.8);
            let angle = self.time * (0.11 + t * 0.17) + t * std::f32::consts::TAU;
            let offset = vec2(angle.cos(), angle.sin()) * spread * 0.14;
            let color = palette(self.hue_offset + t * 0.18 + treble * 0.15, 0.06 + 0.04 * t);
            draw_circle(center.x + offset.x, center.y + offset.y, spread, color);
        }

        self.draw_stereo_crown(frame, center, radius);

        for orbiter in 0..18 {
            let t = orbiter as f32 / 18.0;
            let angle = self.time * (0.2 + t * 0.9) + t * std::f32::consts::TAU * 3.0;
            let distance = radius * (1.0 + t * 2.2 + centroid * 1.4 + self.flash * 0.3);
            let balance_shift = frame.features.stereo_balance * (40.0 + t * 55.0);
            let position = center
                + vec2(angle.cos(), angle.sin()) * distance
                + vec2(balance_shift, 0.0);
            let size = 4.0 + energy * 22.0 * (1.0 - t * 0.55) + frame.features.impact * 10.0;
            let color = palette(self.hue_offset + t * 0.25 + centroid * 0.3, 0.72 - t * 0.03);
            draw_circle(position.x, position.y, size, color);
        }

        for ring in 0..5 {
            let t = ring as f32 / 4.0;
            let ring_radius = radius * (0.28 + t * 1.0 + bass * 0.22 + frame.features.impact * 0.12);
            let thickness = 3.0 + mid * 14.0 * (1.0 - t * 0.45);
            let color = palette(
                self.hue_offset + t * 0.2 + bass * 0.25,
                0.5 - t * 0.08 + self.flash * 0.1,
            );
            draw_circle_lines(center.x, center.y, ring_radius, thickness, color);
        }

        let core_color = palette(self.hue_offset + 0.4 + treble * 0.3, 0.86);
        draw_circle(
            center.x,
            center.y,
            radius * (0.14 + bass * 0.12 + frame.features.impact * 0.08),
            core_color,
        );
    }

    fn draw_stereo_needles(&self, frame: &AudioFrame) {
        let width = screen_width();
        let height = screen_height();
        let center_y = height * 0.5;
        let bar_count = 72;
        let spacing = width / bar_count as f32;
        let left_bins = frame.left_spectrum.len().max(1);
        let right_bins = frame.right_spectrum.len().max(1);
        let wave_push = 50.0 + frame.features.impact * 210.0;

        for index in 0..bar_count {
            let t = index as f32 / (bar_count - 1) as f32;
            let x = spacing * index as f32 + spacing * 0.5;
            let left_mag = frame.left_spectrum[index * left_bins / bar_count].powf(0.55);
            let right_mag = frame.right_spectrum[index * right_bins / bar_count].powf(0.55);
            let top = center_y - (left_mag * 260.0 + wave_push * (1.0 - t));
            let bottom = center_y + (right_mag * 260.0 + wave_push * t);
            let wobble = (self.time * 2.2 + t * 7.0).sin() * (14.0 + frame.features.transient * 24.0);
            let left_color = palette(self.hue_offset + t * 0.18 + 0.08, 0.78);
            let right_color = palette(self.hue_offset + 0.65 - t * 0.15, 0.78);

            draw_line(x, center_y, x + wobble, top, 4.0 + left_mag * 11.0, left_color);
            draw_line(x, center_y, x - wobble, bottom, 4.0 + right_mag * 11.0, right_color);
        }

        let ridge_y = center_y + frame.features.stereo_balance * height * 0.12;
        for step in 0..5 {
            let alpha = 0.08 + step as f32 * 0.04 + self.flash * 0.05;
            let offset = step as f32 * 9.0;
            draw_line(
                0.0,
                ridge_y - offset,
                width,
                ridge_y + offset,
                2.0 + frame.features.energy * 4.0,
                Color::new(0.85, 0.9, 0.96, alpha.min(0.45)),
            );
        }
    }

    fn draw_impact_monolith(&self, frame: &AudioFrame) {
        let width = screen_width();
        let height = screen_height();
        let center = vec2(width * 0.5, height * 0.55);
        let tower_width = width * (0.16 + frame.features.mid * 0.22 + frame.features.impact * 0.12);
        let tower_height = height * (0.36 + frame.features.energy * 0.28 + frame.features.impact * 0.18);
        let left_color = palette(
            self.hue_offset + 0.08 + frame.features.stereo_balance.abs() * 0.08,
            0.82,
        );
        let right_color = palette(self.hue_offset + 0.56, 0.82);
        let flash_band = frame.features.impact * 0.65 + frame.features.transient * 0.35;

        draw_rectangle(
            center.x - tower_width * 0.5,
            center.y - tower_height * 0.5,
            tower_width * 0.5,
            tower_height,
            left_color,
        );
        draw_rectangle(
            center.x,
            center.y - tower_height * 0.5,
            tower_width * 0.5,
            tower_height,
            right_color,
        );

        for pulse in 0..6 {
            let t = pulse as f32 / 5.0;
            let radius = tower_width * (0.55 + t * 2.0 + self.flash * 0.9);
            let thickness = 2.0 + frame.features.impact * 16.0 * (1.0 - t * 0.6);
            let alpha = (0.48 - t * 0.07 + flash_band * 0.12).clamp(0.0, 0.7);
            draw_circle_lines(
                center.x,
                center.y,
                radius,
                thickness,
                palette(self.hue_offset + t * 0.18 + 0.2, alpha),
            );
        }

        let columns = 44;
        for index in 0..columns {
            let t = index as f32 / (columns - 1) as f32;
            let x = width * 0.15 + t * width * 0.7;
            let spec = frame.spectrum[index * frame.spectrum.len().max(1) / columns].powf(0.6);
            let line_height = 40.0 + spec * 180.0 + frame.features.impact * 70.0;
            let color = palette(self.hue_offset + t * 0.3, 0.45 + spec * 0.25);
            draw_line(x, height * 0.86, x, height * 0.86 - line_height, 3.0 + spec * 5.0, color);
        }
    }

    fn draw_gravity_chamber(&self, frame: &AudioFrame) {
        let width = screen_width();
        let height = screen_height();
        let chamber_top = height * 0.10;
        let master_hue = (self.hue_offset + frame.features.centroid * 0.08).fract();

        draw_rectangle(
            0.0,
            0.0,
            width,
            height,
            tonal_color(master_hue, 0.18 + frame.features.energy * 0.08, 0.18),
        );

        for layer in 0..6 {
            let t = layer as f32 / 5.0;
            let glow_radius = width.min(height) * (0.16 + t * 0.18 + frame.features.energy * 0.08);
            let offset = vec2(
                (self.time * (0.18 + t * 0.22)).cos() * width * 0.08,
                (self.time * (0.11 + t * 0.16)).sin() * height * 0.05,
            );
            let color = tonal_color(master_hue, 0.24 + t * 0.14, 0.035 + t * 0.025);
            draw_circle(width * 0.5 + offset.x, chamber_top + height * 0.12 + offset.y, glow_radius, color);
        }

        self.gravity.draw(width, height, master_hue, frame);
    }

    fn draw_settings_window(&mut self) {
        let modes = VisualizerMode::ALL;
        widgets::Window::new(hash!("visualizer_settings"), vec2(22.0, 120.0), vec2(360.0, 340.0))
            .label("Visualizer Settings")
            .ui(&mut *root_ui(), |ui| {
                ui.label(None, &format!("Active: {}", self.active_mode.label()));
                ui.separator();
                for mode in modes {
                    if ui.button(None, mode.label()) {
                        self.set_mode(mode);
                    }
                }
                ui.separator();
                ui.checkbox(hash!("auto_rotate"), "Auto rotate visualizers", &mut self.auto_rotate);
                ui.slider(
                    hash!("rotate_interval"),
                    "Rotate sec",
                    5.0..120.0,
                    &mut self.rotation_interval,
                );
                ui.separator();
                ui.label(None, "Spectrum direction:");
                if ui.button(
                    None,
                    if self.low_band_on_top {
                        "Low frequencies at top"
                    } else {
                        "High frequencies at top"
                    },
                ) {
                    self.low_band_on_top = !self.low_band_on_top;
                }
                if self.active_mode == VisualizerMode::GravityChamber {
                    ui.separator();
                    ui.label(None, "Gravity Chamber:");

                    let mut ball_count = self.gravity.target_ball_count() as f32;
                    ui.slider(hash!("gravity_ball_count"), "Ball count", 8.0..96.0, &mut ball_count);
                    self.gravity.set_target_ball_count(ball_count.round() as usize);

                    ui.slider(
                        hash!("gravity_launch_strength"),
                        "Bar impulse",
                        0.2..6.0,
                        &mut self.gravity.launch_strength,
                    );
                }
                ui.label(None, &format!("Time in mode: {:.1}s", self.time_in_mode));
                ui.label(None, "Hotkeys: F2 panel, S browser, Tab/Left/Right switch");
            });
    }

    fn draw_vignette(&self, width: f32, height: f32, energy: f32) {
        let edge_alpha = 0.12 + energy * 0.06;
        let side_width = width * 0.12;
        let top_height = height * 0.10;

        draw_rectangle(0.0, 0.0, width, top_height, Color::new(0.0, 0.0, 0.0, edge_alpha));
        draw_rectangle(
            0.0,
            height - top_height,
            width,
            top_height,
            Color::new(0.0, 0.0, 0.0, edge_alpha),
        );
        draw_rectangle(0.0, 0.0, side_width, height, Color::new(0.0, 0.0, 0.0, edge_alpha));
        draw_rectangle(
            width - side_width,
            0.0,
            side_width,
            height,
            Color::new(0.0, 0.0, 0.0, edge_alpha),
        );
    }

    fn draw_stereo_crown(&self, frame: &AudioFrame, center: Vec2, radius: f32) {
        self.draw_channel_arc(frame, center, radius, true);
        self.draw_channel_arc(frame, center, radius, false);

        let crown_radius = radius * (1.06 + frame.features.impact * 0.16);
        draw_circle_lines(
            center.x,
            center.y,
            crown_radius,
            2.0 + frame.features.transient * 4.0,
            Color::new(0.95, 0.97, 1.0, 0.22 + frame.features.impact * 0.12),
        );
    }

    fn draw_channel_arc(&self, frame: &AudioFrame, center: Vec2, radius: f32, left_side: bool) {
        let spectrum = if left_side {
            &frame.left_spectrum
        } else {
            &frame.right_spectrum
        };
        let available_bins = draw_bin_count(frame, spectrum.len());
        if available_bins == 0 {
            return;
        }

        let bars = available_bins.min(56);
        let base_angle = -std::f32::consts::FRAC_PI_2;

        for index in 0..bars {
            let t = if bars > 1 {
                index as f32 / (bars - 1) as f32
            } else {
                0.0
            };
            let direction = if left_side { -1.0 } else { 1.0 };
            let angle = base_angle + direction * t * STEREO_CROWN_SWEEP;
            let sample_index = spectrum_index_for_bar(
                frame,
                spectrum.len(),
                available_bins,
                index,
                bars,
                self.low_band_on_top,
            );
            let magnitude = spectrum[sample_index].powf(0.62);
            let inner_radius = radius * (0.92 + magnitude * 0.20);
            let outer_radius = radius * (1.04 + magnitude * 10.75 + frame.features.impact * 1.20);
            let thickness = 3.0 + magnitude * 11.0;
            let color = if left_side {
                palette(self.hue_offset + 0.06 + t * 0.19 + magnitude * 0.08, 0.72)
            } else {
                palette(self.hue_offset + 0.56 - t * 0.17 + magnitude * 0.08, 0.72)
            };
            let wobble = (self.time * 1.6 + t * 5.5).sin() * (2.0 + frame.features.transient * 8.0);
            let normal = vec2(angle.cos(), angle.sin());
            let tangent = vec2(-normal.y, normal.x) * wobble;
            let inner = center + normal * inner_radius + tangent;
            let outer = center + normal * outer_radius + tangent;

            draw_line(inner.x, inner.y, outer.x, outer.y, thickness, color);
            draw_circle(outer.x, outer.y, thickness * 0.38, color);
        }
    }

    fn set_mode(&mut self, mode: VisualizerMode) {
        self.active_mode = mode;
        self.time_in_mode = 0.0;
    }

    fn next_mode(&mut self) {
        let index = VisualizerMode::ALL
            .iter()
            .position(|mode| *mode == self.active_mode)
            .unwrap_or(0);
        let next_index = (index + 1) % VisualizerMode::ALL.len();
        self.set_mode(VisualizerMode::ALL[next_index]);
    }

    fn previous_mode(&mut self) {
        let index = VisualizerMode::ALL
            .iter()
            .position(|mode| *mode == self.active_mode)
            .unwrap_or(0);
        let next_index = if index == 0 {
            VisualizerMode::ALL.len() - 1
        } else {
            index - 1
        };
        self.set_mode(VisualizerMode::ALL[next_index]);
    }
}

impl GravityChamberState {
    fn update(&mut self, delta_seconds: f32, frame: &AudioFrame) {
        let width = screen_width();
        let height = screen_height();
        self.ensure_initialized(width, height);
        self.refresh_bars(frame);

        let dt = delta_seconds.clamp(1.0 / 240.0, 1.0 / 24.0);
        let steps = if dt > 1.0 / 80.0 { 2 } else { 1 };
        let step_dt = dt / steps as f32;

        for _ in 0..steps {
            self.integrate(step_dt, frame);
            self.resolve_ball_collisions(frame.features.impact);
        }
    }

    fn target_ball_count(&self) -> usize {
        if self.target_ball_count == 0 {
            DEFAULT_GRAVITY_BALL_COUNT
        } else {
            self.target_ball_count
        }
    }

    fn set_target_ball_count(&mut self, count: usize) {
        self.target_ball_count = count.clamp(1, 256);
        if self.viewport.x > 0.0 && self.viewport.y > 0.0 {
            self.sync_ball_count();
        }
    }

    fn launch_strength(&self) -> f32 {
        if self.launch_strength == 0.0 {
            DEFAULT_GRAVITY_LAUNCH_STRENGTH
        } else {
            self.launch_strength
        }
    }

    fn draw(&self, width: f32, height: f32, master_hue: f32, frame: &AudioFrame) {
        let bar_count = self.bar_heights.len().max(1);
        let bar_width = width / bar_count as f32;

        for (index, bar_height) in self.bar_heights.iter().enumerate() {
            let x = index as f32 * bar_width;
            let left_side = index < bar_count / 2;
            let local_t = if left_side {
                index as f32 / (bar_count / 2 - 1).max(1) as f32
            } else {
                (index - bar_count / 2) as f32 / (bar_count / 2 - 1).max(1) as f32
            };
            let color = if left_side {
                tonal_color(
                    master_hue,
                    0.52 + local_t * 0.20 + frame.features.left_energy * 0.10,
                    0.34 + frame.features.left_energy * 0.16,
                )
            } else {
                tonal_color(
                    master_hue,
                    0.52 + (1.0 - local_t) * 0.20 + frame.features.right_energy * 0.10,
                    0.34 + frame.features.right_energy * 0.16,
                )
            };
            draw_rectangle(x, height - *bar_height, bar_width + 1.5, *bar_height, color);
        }

        draw_line(
            0.0,
            height - self.average_bar_height(),
            width,
            height - self.average_bar_height(),
            1.0,
            tonal_color(master_hue, 0.90, 0.10),
        );

        for ball in &self.balls {
            let speed = (ball.velocity.length() / 420.0).clamp(0.0, 1.0);
            let shadow_y = height - 8.0;
            let shadow_alpha = (0.10 + (height - ball.position.y) / height * 0.12).clamp(0.06, 0.22);
            draw_ellipse(
                ball.position.x,
                shadow_y,
                ball.radius * (1.2 + speed * 0.3),
                ball.radius * 0.32,
                0.0,
                Color::new(0.0, 0.0, 0.0, shadow_alpha),
            );

            let glow = tonal_color(
                master_hue,
                0.38 + ball.hue * 0.18 + speed * 0.10,
                0.10 + frame.features.impact * 0.10,
            );
            draw_circle(ball.position.x, ball.position.y, ball.radius * (1.7 + speed * 0.15), glow);

            let fill = tonal_color(master_hue, 0.66 + ball.hue * 0.18 + speed * 0.08, 0.90);
            draw_circle(ball.position.x, ball.position.y, ball.radius, fill);
            draw_circle_lines(
                ball.position.x,
                ball.position.y,
                ball.radius,
                1.5 + speed * 1.5,
                tonal_color(master_hue, 0.96, 0.54),
            );
        }
    }

    fn ensure_initialized(&mut self, width: f32, height: f32) {
        let resized = (self.viewport - vec2(width, height)).length_squared() > 4.0;
        if self.target_ball_count == 0 {
            self.target_ball_count = DEFAULT_GRAVITY_BALL_COUNT;
        }
        if self.launch_strength == 0.0 {
            self.launch_strength = DEFAULT_GRAVITY_LAUNCH_STRENGTH;
        }

        if !resized
            && self.balls.len() == self.target_ball_count()
            && self.bar_heights.len() == GRAVITY_BAR_COUNT
        {
            return;
        }

        self.viewport = vec2(width, height);
        self.last_bar_dt = 1.0 / 60.0;
        self.bar_heights = vec![20.0; GRAVITY_BAR_COUNT];
        self.previous_bar_heights = self.bar_heights.clone();
        self.balls.clear();
        self.sync_ball_count();
    }

    fn refresh_bars(&mut self, frame: &AudioFrame) {
        if self.bar_heights.len() != GRAVITY_BAR_COUNT {
            self.bar_heights = vec![20.0; GRAVITY_BAR_COUNT];
            self.previous_bar_heights = self.bar_heights.clone();
        }

        self.previous_bar_heights.clone_from(&self.bar_heights);
        let half_count = GRAVITY_BAR_COUNT / 2;
        let left_bins = draw_bin_count(frame, frame.left_spectrum.len());
        let right_bins = draw_bin_count(frame, frame.right_spectrum.len());

        for index in 0..GRAVITY_BAR_COUNT {
            let (spectrum, available_bins, local_index) = if index < half_count {
                (&frame.left_spectrum, left_bins, half_count - 1 - index)
            } else {
                (&frame.right_spectrum, right_bins, index - half_count)
            };
            let sample_index = spectrum_index_for_bar(
                frame,
                spectrum.len(),
                available_bins,
                local_index,
                half_count,
                true,
            );
            let magnitude = spectrum.get(sample_index).copied().unwrap_or_default().powf(0.58);
            let low_bias = 1.0 - local_index as f32 / (half_count - 1) as f32;
            self.bar_heights[index] = 16.0
                + magnitude * (110.0 + low_bias * 210.0)
                + frame.features.impact * (45.0 + low_bias * 55.0)
                + frame.features.energy * 26.0;
        }
    }

    fn integrate(&mut self, dt: f32, frame: &AudioFrame) {
        self.last_bar_dt = dt.max(1.0 / 240.0);
        let width = self.viewport.x;
        let height = self.viewport.y;
        let gravity = 780.0 + frame.features.bass * 420.0;
        let lateral_wind = frame.features.stereo_balance * (35.0 + frame.features.impact * 160.0);
        let launch_strength = self.launch_strength();

        for index in 0..self.balls.len() {
            let ball = &mut self.balls[index];
            ball.velocity.x += lateral_wind * dt;
            ball.velocity.y += gravity * dt;
            ball.velocity *= 1.0 - 0.06 * dt;
            ball.position += ball.velocity * dt;

            if ball.position.x - ball.radius < 0.0 {
                ball.position.x = ball.radius;
                ball.velocity.x = ball.velocity.x.abs() * 0.82;
            }
            if ball.position.x + ball.radius > width {
                ball.position.x = width - ball.radius;
                ball.velocity.x = -ball.velocity.x.abs() * 0.82;
            }

            let (floor_y, bar_upward_velocity, slope) = sample_floor(
                self.viewport,
                &self.bar_heights,
                &self.previous_bar_heights,
                self.last_bar_dt,
                ball.position.x,
            );
            let penetration = ball.position.y + ball.radius - floor_y;
            if penetration > 0.0 {
                ball.position.y -= penetration;
                if ball.velocity.y > 0.0 {
                    let bounce = 0.38 + frame.features.impact * 0.34;
                    let launch =
                        (bar_upward_velocity * 0.58 + frame.features.impact * 220.0) * launch_strength;
                    ball.velocity.y = -ball.velocity.y * bounce - launch;
                }
                ball.velocity.x += slope * 34.0 + frame.features.stereo_balance * 28.0;
                ball.velocity.x *= 0.995;
            }

            if ball.position.y - ball.radius > height + 100.0 {
                self.reset_ball(index);
            }
        }
    }

    fn resolve_ball_collisions(&mut self, impact: f32) {
        let restitution = 0.72 + impact * 0.14;
        for index in 0..self.balls.len() {
            let (left, right) = self.balls.split_at_mut(index + 1);
            let ball_a = &mut left[index];
            for ball_b in right {
                let delta = ball_b.position - ball_a.position;
                let distance_sq = delta.length_squared();
                let min_distance = ball_a.radius + ball_b.radius;
                if distance_sq <= 0.0001 || distance_sq >= min_distance * min_distance {
                    continue;
                }

                let distance = distance_sq.sqrt();
                let normal = delta / distance;
                let overlap = min_distance - distance;
                ball_a.position -= normal * (overlap * 0.5);
                ball_b.position += normal * (overlap * 0.5);

                let relative_velocity = ball_b.velocity - ball_a.velocity;
                let separating_speed = relative_velocity.dot(normal);
                if separating_speed >= 0.0 {
                    continue;
                }

                let impulse = -(1.0 + restitution) * separating_speed * 0.5;
                ball_a.velocity -= normal * impulse;
                ball_b.velocity += normal * impulse;
            }
        }
    }

    fn average_bar_height(&self) -> f32 {
        if self.bar_heights.is_empty() {
            return 0.0;
        }
        self.bar_heights.iter().sum::<f32>() / self.bar_heights.len() as f32
    }

    fn reset_ball(&mut self, index: usize) {
        if let Some(ball) = self.balls.get_mut(index) {
            ball.position = vec2(
                macroquad::rand::gen_range(ball.radius + 12.0, self.viewport.x - ball.radius - 12.0),
                macroquad::rand::gen_range(ball.radius + 12.0, self.viewport.y * 0.30),
            );
            ball.velocity = vec2(
                macroquad::rand::gen_range(-80.0, 80.0),
                macroquad::rand::gen_range(-40.0, 20.0),
            );
        }
    }

    fn sync_ball_count(&mut self) {
        let target = self.target_ball_count();
        if self.balls.len() > target {
            self.balls.truncate(target);
        }

        while self.balls.len() < target {
            let index = self.balls.len();
            self.balls.push(self.make_ball(index, target));
        }

        let denom = target.max(1) as f32;
        for (index, ball) in self.balls.iter_mut().enumerate() {
            ball.hue = index as f32 / denom;
        }
    }

    fn make_ball(&self, index: usize, total: usize) -> GravityBall {
        let radius = macroquad::rand::gen_range(8.0, 16.0);
        let x = macroquad::rand::gen_range(radius + 8.0, self.viewport.x - radius - 8.0);
        let y = macroquad::rand::gen_range(radius + 8.0, self.viewport.y * 0.58);
        let velocity = vec2(
            macroquad::rand::gen_range(-90.0, 90.0),
            macroquad::rand::gen_range(-40.0, 40.0),
        );
        GravityBall {
            position: vec2(x, y),
            velocity,
            radius,
            hue: index as f32 / total.max(1) as f32,
        }
    }
}

fn palette(hue: f32, alpha: f32) -> Color {
    let hue = hue.fract();
    let red = (hue * std::f32::consts::TAU).sin() * 0.5 + 0.5;
    let green = ((hue + 0.33) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
    let blue = ((hue + 0.66) * std::f32::consts::TAU).sin() * 0.5 + 0.5;

    Color::new(
        red.powf(1.15).clamp(0.0, 1.0),
        green.powf(1.15).clamp(0.0, 1.0),
        blue.powf(1.15).clamp(0.0, 1.0),
        alpha.clamp(0.0, 0.96),
    )
}

fn tonal_color(hue: f32, brightness: f32, alpha: f32) -> Color {
    let base = palette(hue, 1.0);
    let brightness = brightness.clamp(0.0, 1.2);
    let white_mix = (brightness - 0.72).max(0.0) * 0.55;
    let dark_mix = (0.72 - brightness).max(0.0);

    let red = (base.r * (1.0 - dark_mix * 0.72) + white_mix).clamp(0.0, 1.0);
    let green = (base.g * (1.0 - dark_mix * 0.72) + white_mix).clamp(0.0, 1.0);
    let blue = (base.b * (1.0 - dark_mix * 0.72) + white_mix).clamp(0.0, 1.0);

    Color::new(red, green, blue, alpha.clamp(0.0, 0.96))
}

fn draw_bin_count(frame: &AudioFrame, spectrum_len: usize) -> usize {
    if spectrum_len == 0 {
        return 0;
    }

    if frame.sample_rate == 0 {
        return spectrum_len;
    }

    let nyquist = frame.sample_rate as f32 * 0.5;
    let ratio = (MAX_DRAW_FREQUENCY_HZ / nyquist).clamp(0.0, 1.0);
    ((spectrum_len as f32 * ratio).round() as usize).clamp(1, spectrum_len)
}

fn spectrum_index_for_bar(
    frame: &AudioFrame,
    spectrum_len: usize,
    available_bins: usize,
    bar_index: usize,
    bar_count: usize,
    low_band_on_top: bool,
) -> usize {
    if spectrum_len == 0 || available_bins == 0 || bar_count <= 1 {
        return 0;
    }

    if bar_index == 0 || frame.sample_rate == 0 {
        let linear_index = (bar_index * available_bins / bar_count).min(available_bins.saturating_sub(1));
        return if low_band_on_top {
            linear_index
        } else {
            available_bins.saturating_sub(1).saturating_sub(linear_index)
        };
    }

    let nyquist = frame.sample_rate as f32 * 0.5;
    let max_frequency = MAX_DRAW_FREQUENCY_HZ.min(nyquist).max(1.0);
    let bin_width = (nyquist / spectrum_len as f32).max(1.0);
    let min_frequency = bin_width.max(20.0).min(max_frequency);
    let t = bar_index as f32 / (bar_count - 1) as f32;
    let mapped_frequency = min_frequency * (max_frequency / min_frequency).powf(t);
    let mapped_index = (mapped_frequency / bin_width).round() as usize;

    let clamped_index = mapped_index.min(available_bins.saturating_sub(1));
    if low_band_on_top {
        clamped_index
    } else {
        available_bins.saturating_sub(1).saturating_sub(clamped_index)
    }
}

fn sample_floor(
    viewport: Vec2,
    bar_heights: &[f32],
    previous_bar_heights: &[f32],
    last_bar_dt: f32,
    x: f32,
) -> (f32, f32, f32) {
    let bar_count = bar_heights.len().max(1);
    let bar_width = viewport.x / bar_count as f32;
    let clamped_x = x.clamp(0.0, viewport.x.max(1.0) - 1.0);
    let left_index = (clamped_x / bar_width).floor() as usize;
    let right_index = (left_index + 1).min(bar_count - 1);
    let left_x = left_index as f32 * bar_width;
    let blend = ((clamped_x - left_x) / bar_width).clamp(0.0, 1.0);
    let current_height = bar_heights[left_index] + (bar_heights[right_index] - bar_heights[left_index]) * blend;
    let previous_height = previous_bar_heights[left_index]
        + (previous_bar_heights[right_index] - previous_bar_heights[left_index]) * blend;
    let slope = (bar_heights[right_index] - bar_heights[left_index]) / bar_width.max(1.0);
    let upward_velocity = (current_height - previous_height) / last_bar_dt.max(1.0 / 240.0);
    (viewport.y - current_height, upward_velocity, slope)
}
