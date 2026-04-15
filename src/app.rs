use crate::audio::{AudioEngine, AudioFrame};
use crate::visuals::{VisualizerScene, VisualizerSceneSettings};
use crate::web_ui::{UiDebugSnapshot, UiSettings, WebUiController};
use macroquad::prelude::*;

pub struct VisualizerApp {
    audio: AudioEngine,
    frame: AudioFrame,
    scene: VisualizerScene,
    overlay_message: Option<String>,
    fullscreen: bool,
    show_debug: bool,
    web_ui: Option<WebUiController>,
    applied_settings_version: u64,
}

impl VisualizerApp {
    pub fn bootstrap() -> Self {
        prevent_quit();

        let (audio, overlay_message) = match AudioEngine::new() {
            Ok(audio) => (audio, None),
            Err(error) => {
                let message = format!(
                    "system audio backend is not ready yet: {error}. Falling back to synthetic signal."
                );
                (AudioEngine::synthetic(), Some(message))
            }
        };

        let mut app = Self {
            audio,
            frame: AudioFrame::default(),
            scene: VisualizerScene::default(),
            overlay_message,
            fullscreen: false,
            show_debug: true,
            web_ui: None,
            applied_settings_version: 0,
        };

        match WebUiController::start(app.current_ui_settings(), app.current_debug_snapshot(None)) {
            Ok(web_ui) => {
                app.applied_settings_version = web_ui.settings_version();
                app.web_ui = Some(web_ui);
                app.sync_web_ui_state();
            }
            Err(error) => app.append_overlay_message(format!("web UI server error: {error}")),
        }

        app
    }

    pub fn update(&mut self, delta_seconds: f32) -> bool {
        if is_key_pressed(KeyCode::Escape) {
            if self.scene.settings_open() {
                self.scene.close_settings();
                return true;
            }
            return false;
        }

        if is_quit_requested() {
            return false;
        }

        if is_key_pressed(KeyCode::F1) {
            self.show_debug = !self.show_debug;
        }

        if is_key_pressed(KeyCode::F11) {
            self.fullscreen = !self.fullscreen;
            set_fullscreen(self.fullscreen);
        }

        if is_key_pressed(KeyCode::S) {
            self.open_web_ui();
        }

        self.frame = self.audio.next_frame(delta_seconds);

        if let Some(web_ui) = &self.web_ui {
            if let Some((version, settings)) = web_ui.pending_settings(self.applied_settings_version) {
                self.apply_ui_settings(&settings);
                self.applied_settings_version = version;
            }
        }

        self.scene.update(delta_seconds, &self.frame);
        self.sync_web_ui_state();

        true
    }

    pub fn draw(&mut self) {
        self.scene.draw(&self.frame);

        if self.show_debug {
            self.draw_overlay();
        }
    }

    fn draw_overlay(&self) {
        let mut y = 24.0;
        let device_line = self
            .audio
            .device_name()
            .map(|name| format!("device: {}", ascii_overlay_text(name)))
            .unwrap_or_else(|| String::from("device: synthetic/internal"));
        let lines = [
            format!("backend: {}", self.audio.backend_name()),
            device_line,
            format!("visualizer: {}", self.scene.active_name()),
            format!(
                "display mode: {}",
                if self.fullscreen { "fullscreen" } else { "windowed" }
            ),
            format!("sample rate: {} Hz", self.audio.sample_rate()),
            format!("energy: {:.3}", self.frame.features.energy),
            format!(
                "channel energy: L {:.3} / R {:.3}",
                self.frame.features.left_energy, self.frame.features.right_energy
            ),
            format!(
                "impact: {:.3} transient: {:.3}",
                self.frame.features.impact, self.frame.features.transient
            ),
            format!(
                "bands: bass {:.3} mid {:.3} treble {:.3} bal {:+.2}",
                self.frame.features.bass,
                self.frame.features.mid,
                self.frame.features.treble,
                self.frame.features.stereo_balance
            ),
            self.web_ui
                .as_ref()
                .map(|web_ui| format!("web ui: {}", web_ui.url()))
                .unwrap_or_else(|| String::from("web ui: unavailable")),
            String::from("keys: Esc quit / F1 debug / S browser / F2 panel / Tab next / F11 fullscreen"),
        ];

        for line in lines {
            let line = ascii_overlay_text(&line);
            draw_text(&line, 24.0, y, 24.0, Color::new(0.93, 0.96, 0.98, 0.9));
            y += 28.0;
        }

        if let Some(message) = &self.overlay_message {
            let params = TextParams {
                font_size: 24,
                color: Color::new(1.0, 0.84, 0.38, 0.95),
                ..Default::default()
            };
            let message = ascii_overlay_text(message);
            draw_text_ex(&message, 24.0, screen_height() - 28.0, params);
        }

        #[cfg(target_os = "windows")]
        {
            let caveat =
                "HDR note: if brightness shifts, check Display > HDR > SDR content brightness";
            let params = TextParams {
                font_size: 22,
                color: Color::new(0.98, 0.76, 0.42, 0.92),
                ..Default::default()
            };
            let caveat_y = screen_height() - if self.overlay_message.is_some() { 58.0 } else { 28.0 };
            draw_text_ex(caveat, 24.0, caveat_y, params);
        }
    }

    fn open_web_ui(&mut self) {
        if let Some(web_ui) = &self.web_ui {
            if let Err(error) = web_ui.open_in_browser() {
                self.append_overlay_message(format!(
                    "failed to open browser: {error}. Open {} manually.",
                    web_ui.url()
                ));
            }
        } else {
            self.append_overlay_message(String::from("web UI server is not running"));
        }
    }

    fn current_ui_settings(&self) -> UiSettings {
        let scene = self.scene.export_settings();
        UiSettings {
            active_mode: scene.active_mode,
            auto_rotate: scene.auto_rotate,
            rotation_interval: scene.rotation_interval,
            low_band_on_top: scene.low_band_on_top,
            gravity_ball_count: scene.gravity_ball_count,
            gravity_bar_impulse: scene.gravity_bar_impulse,
            show_debug_overlay: self.show_debug,
            fullscreen: self.fullscreen,
        }
    }

    fn apply_ui_settings(&mut self, settings: &UiSettings) {
        let scene_settings = VisualizerSceneSettings {
            active_mode: settings.active_mode.clone(),
            auto_rotate: settings.auto_rotate,
            rotation_interval: settings.rotation_interval,
            low_band_on_top: settings.low_band_on_top,
            gravity_ball_count: settings.gravity_ball_count,
            gravity_bar_impulse: settings.gravity_bar_impulse,
        };

        self.scene.apply_settings(&scene_settings);
        self.show_debug = settings.show_debug_overlay;
        if self.fullscreen != settings.fullscreen {
            self.fullscreen = settings.fullscreen;
            set_fullscreen(self.fullscreen);
        }
    }

    fn current_debug_snapshot(&self, url_override: Option<&str>) -> UiDebugSnapshot {
        UiDebugSnapshot {
            backend: self.audio.backend_name().to_owned(),
            device: self
                .audio
                .device_name()
                .map(str::to_owned)
                .unwrap_or_else(|| String::from("synthetic/internal")),
            visualizer: self.scene.active_name().to_owned(),
            display_mode: if self.fullscreen {
                String::from("fullscreen")
            } else {
                String::from("windowed")
            },
            sample_rate: self.audio.sample_rate(),
            fps: get_fps() as u32,
            energy: self.frame.features.energy,
            left_energy: self.frame.features.left_energy,
            right_energy: self.frame.features.right_energy,
            impact: self.frame.features.impact,
            transient: self.frame.features.transient,
            bass: self.frame.features.bass,
            mid: self.frame.features.mid,
            treble: self.frame.features.treble,
            stereo_balance: self.frame.features.stereo_balance,
            overlay_message: self.overlay_message.clone(),
            web_ui_url: url_override
                .map(str::to_owned)
                .or_else(|| self.web_ui.as_ref().map(|web_ui| web_ui.url().to_owned())),
        }
    }

    fn sync_web_ui_state(&self) {
        if let Some(web_ui) = &self.web_ui {
            web_ui.update_settings(self.current_ui_settings());
            web_ui.update_debug(self.current_debug_snapshot(Some(web_ui.url())));
        }
    }

    fn append_overlay_message(&mut self, message: String) {
        match &mut self.overlay_message {
            Some(existing) => {
                if !existing.contains(&message) {
                    existing.push_str(" | ");
                    existing.push_str(&message);
                }
            }
            None => self.overlay_message = Some(message),
        }
    }
}

fn ascii_overlay_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for ch in text.chars() {
        if ch.is_ascii() {
            escaped.push(ch);
        } else {
            escaped.push_str(&format!("\\u{{{:x}}}", ch as u32));
        }
    }

    escaped
}
