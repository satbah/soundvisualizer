use crate::audio::{AudioAnalysis, AudioFrame};
use directories::ProjectDirs;
use libloading::Library;
use macroquad::prelude::{clear_background, draw_circle, draw_circle_lines, draw_ellipse, draw_line, draw_rectangle, screen_height, screen_width, Color};
use std::ffi::{c_void, CStr};
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;
use svz_plugin_api::{
    SvzAudioFeaturesV0, SvzColorRgbaV0, SvzFrameDataV0, SvzHostApiV0, SvzPluginActivateFn,
    SvzPluginCreateFn, SvzPluginDeactivateFn, SvzPluginDestroyFn, SvzPluginGetApiVersionFn,
    SvzPluginGetFeatureLevelFn, SvzPluginGetStringFn, SvzPluginRenderFn, SvzPluginUpdateFn,
    SVZ_DYNAMIC_LIBRARY_EXTENSION, SVZ_PLUGIN_API_VERSION, SVZ_PLUGIN_FEATURE_LEVEL_V0,
};

const APP_QUALIFIER: &str = "";
const APP_ORGANIZATION: &str = "";
const APP_NAME: &str = "soundvisualizer";
const PLUGIN_ID_PREFIX: &str = "plugin:";

static HOST_API_V0: SvzHostApiV0 = SvzHostApiV0 {
    size: std::mem::size_of::<SvzHostApiV0>() as u32,
    api_version: SVZ_PLUGIN_API_VERSION,
    feature_level: SVZ_PLUGIN_FEATURE_LEVEL_V0,
    clear_background: host_clear_background,
    draw_line: host_draw_line,
    draw_rectangle: host_draw_rectangle,
    draw_circle: host_draw_circle,
    draw_circle_lines: host_draw_circle_lines,
    draw_ellipse: host_draw_ellipse,
};

#[derive(Clone, Debug)]
pub struct PluginCatalogEntry {
    pub id: String,
    pub label: String,
    pub description: String,
}

#[derive(Clone, Debug)]
struct PluginMetadata {
    id: String,
    label: String,
    description: String,
}

struct PluginDescriptor {
    metadata: PluginMetadata,
    _library: Library,
    create: SvzPluginCreateFn,
    destroy: SvzPluginDestroyFn,
    update: SvzPluginUpdateFn,
    render: SvzPluginRenderFn,
    on_activate: Option<SvzPluginActivateFn>,
    on_deactivate: Option<SvzPluginDeactivateFn>,
    instance: Option<*mut c_void>,
}

pub struct PluginManager {
    plugin_dir: PathBuf,
    plugins: Vec<PluginDescriptor>,
    warnings: Vec<String>,
    active_plugin_id: Option<String>,
}

impl PluginManager {
    pub fn discover() -> Self {
        let mut warnings = Vec::new();
        let plugin_dir = resolve_plugin_dir(&mut warnings);
        let mut plugins = Vec::new();

        if let Ok(entries) = fs::read_dir(&plugin_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !is_plugin_library_path(&path) {
                    continue;
                }

                match unsafe { PluginDescriptor::load(path.clone()) } {
                    Ok(plugin) => plugins.push(plugin),
                    Err(error) => warnings.push(format!("plugin load failed ({}): {error}", path.display())),
                }
            }
        }

        plugins.sort_by(|left, right| left.metadata.label.cmp(&right.metadata.label));

        Self {
            plugin_dir,
            plugins,
            warnings,
            active_plugin_id: None,
        }
    }

    pub fn plugin_dir(&self) -> &Path {
        &self.plugin_dir
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub fn catalog_entries(&self) -> Vec<PluginCatalogEntry> {
        self.plugins
            .iter()
            .map(|plugin| PluginCatalogEntry {
                id: plugin.metadata.id.clone(),
                label: plugin.metadata.label.clone(),
                description: plugin.metadata.description.clone(),
            })
            .collect()
    }

    pub fn has_plugin(&self, id: &str) -> bool {
        self.plugins.iter().any(|plugin| plugin.metadata.id == id)
    }

    pub fn is_plugin_mode(id: &str) -> bool {
        id.starts_with(PLUGIN_ID_PREFIX)
    }

    pub fn active_label(&self) -> Option<&str> {
        self.active_plugin_id.as_deref().and_then(|id| {
            self.plugins
                .iter()
                .find(|plugin| plugin.metadata.id == id)
                .map(|plugin| plugin.metadata.label.as_str())
        })
    }

    pub fn activate(&mut self, id: &str) -> Result<(), String> {
        if self.active_plugin_id.as_deref() == Some(id) {
            return Ok(());
        }

        self.deactivate_active();
        let plugin = self
            .plugins
            .iter_mut()
            .find(|plugin| plugin.metadata.id == id)
            .ok_or_else(|| format!("plugin not found: {id}"))?;

        let instance = unsafe { (plugin.create)(&HOST_API_V0) };
        if instance.is_null() {
            return Err(format!("plugin create returned null: {}", plugin.metadata.label));
        }

        plugin.instance = Some(instance);
        if let Some(on_activate) = plugin.on_activate {
            unsafe { on_activate(instance) };
        }
        self.active_plugin_id = Some(plugin.metadata.id.clone());
        Ok(())
    }

    pub fn deactivate_active(&mut self) {
        if let Some(active_id) = self.active_plugin_id.take() {
            if let Some(plugin) = self.plugins.iter_mut().find(|plugin| plugin.metadata.id == active_id) {
                if let Some(instance) = plugin.instance.take() {
                    if let Some(on_deactivate) = plugin.on_deactivate {
                        unsafe { on_deactivate(instance) };
                    }
                    unsafe { (plugin.destroy)(instance) };
                }
            }
        }
    }

    pub fn update_active(&mut self, frame: &AudioFrame, delta_seconds: f32, time_seconds: f32) {
        let frame_data = make_frame_data(frame, time_seconds);
        if let Some(plugin) = self.active_plugin_mut() {
            if let Some(instance) = plugin.instance {
                unsafe { (plugin.update)(instance, &frame_data, delta_seconds) };
            }
        }
    }

    pub fn render_active(&mut self, frame: &AudioFrame, time_seconds: f32) {
        let frame_data = make_frame_data(frame, time_seconds);
        if let Some(plugin) = self.active_plugin_mut() {
            if let Some(instance) = plugin.instance {
                unsafe { (plugin.render)(instance, &frame_data) };
            }
        }
    }

    fn active_plugin_mut(&mut self) -> Option<&mut PluginDescriptor> {
        let active_id = self.active_plugin_id.as_deref()?;
        self.plugins
            .iter_mut()
            .find(|plugin| plugin.metadata.id == active_id)
    }
}

impl Drop for PluginManager {
    fn drop(&mut self) {
        self.deactivate_active();
    }
}

impl PluginDescriptor {
    unsafe fn load(path: PathBuf) -> Result<Self, String> {
        let library = Library::new(&path).map_err(|error| error.to_string())?;

        let get_api_version: SvzPluginGetApiVersionFn = *library
            .get(b"svz_plugin_get_api_version\0")
            .map_err(|error| error.to_string())?;
        let get_feature_level: SvzPluginGetFeatureLevelFn = *library
            .get(b"svz_plugin_get_feature_level\0")
            .map_err(|error| error.to_string())?;
        let get_name: SvzPluginGetStringFn = *library
            .get(b"svz_plugin_get_name_utf8\0")
            .map_err(|error| error.to_string())?;
        let get_description: SvzPluginGetStringFn = *library
            .get(b"svz_plugin_get_description_utf8\0")
            .map_err(|error| error.to_string())?;
        let create: SvzPluginCreateFn = *library
            .get(b"svz_plugin_create\0")
            .map_err(|error| error.to_string())?;
        let destroy: SvzPluginDestroyFn = *library
            .get(b"svz_plugin_destroy\0")
            .map_err(|error| error.to_string())?;
        let update: SvzPluginUpdateFn = *library
            .get(b"svz_plugin_update\0")
            .map_err(|error| error.to_string())?;
        let render: SvzPluginRenderFn = *library
            .get(b"svz_plugin_render\0")
            .map_err(|error| error.to_string())?;

        let api_version = get_api_version();
        if api_version != SVZ_PLUGIN_API_VERSION {
            return Err(format!("unsupported api version {api_version}"));
        }

        let feature_level = get_feature_level();
        if feature_level != SVZ_PLUGIN_FEATURE_LEVEL_V0 {
            return Err(format!("unsupported feature level {feature_level}"));
        }

        let name = read_exported_utf8(get_name)?;
        let description = read_exported_utf8(get_description)?;
        let file_stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("plugin");

        let on_activate = library
            .get::<SvzPluginActivateFn>(b"svz_plugin_on_activate\0")
            .ok()
            .map(|symbol| *symbol);
        let on_deactivate = library
            .get::<SvzPluginDeactivateFn>(b"svz_plugin_on_deactivate\0")
            .ok()
            .map(|symbol| *symbol);

        Ok(Self {
            metadata: PluginMetadata {
                id: format!("{PLUGIN_ID_PREFIX}{file_stem}"),
                label: name,
                description,
            },
            _library: library,
            create,
            destroy,
            update,
            render,
            on_activate,
            on_deactivate,
            instance: None,
        })
    }
}

fn resolve_plugin_dir(warnings: &mut Vec<String>) -> PathBuf {
    let fallback = PathBuf::from("plugins");
    let Some(project_dirs) = ProjectDirs::from(APP_QUALIFIER, APP_ORGANIZATION, APP_NAME) else {
        warnings.push(String::from("project directory resolution failed, using ./plugins"));
        return fallback;
    };

    let plugin_dir = project_dirs.data_local_dir().join("plugins");
    if let Err(error) = fs::create_dir_all(&plugin_dir) {
        warnings.push(format!(
            "failed to create plugin directory {}: {error}",
            plugin_dir.display()
        ));
        return fallback;
    }

    plugin_dir
}

fn is_plugin_library_path(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(|extension| extension.eq_ignore_ascii_case(SVZ_DYNAMIC_LIBRARY_EXTENSION))
            .unwrap_or(false)
}

fn read_exported_utf8(function: SvzPluginGetStringFn) -> Result<String, String> {
    let ptr = unsafe { function() };
    if ptr.is_null() {
        return Err(String::from("utf-8 export returned null"));
    }

    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .map(str::to_owned)
        .map_err(|error| error.to_string())
}

fn make_frame_data(frame: &AudioFrame, time_seconds: f32) -> SvzFrameDataV0 {
    SvzFrameDataV0 {
        sample_rate: frame.sample_rate,
        spectrum_len: frame.spectrum.len() as u32,
        mono_spectrum: slice_ptr(&frame.spectrum),
        left_spectrum: slice_ptr(&frame.left_spectrum),
        right_spectrum: slice_ptr(&frame.right_spectrum),
        features: make_audio_features(&frame.features),
        screen_width: screen_width(),
        screen_height: screen_height(),
        time_seconds,
    }
}

fn slice_ptr(values: &[f32]) -> *const f32 {
    if values.is_empty() {
        ptr::null()
    } else {
        values.as_ptr()
    }
}

fn make_audio_features(features: &AudioAnalysis) -> SvzAudioFeaturesV0 {
    SvzAudioFeaturesV0 {
        bass: features.bass,
        mid: features.mid,
        treble: features.treble,
        energy: features.energy,
        centroid: features.centroid,
        left_energy: features.left_energy,
        right_energy: features.right_energy,
        stereo_balance: features.stereo_balance,
        transient: features.transient,
        impact: features.impact,
    }
}

fn to_macroquad_color(color: SvzColorRgbaV0) -> Color {
    Color::new(color.r, color.g, color.b, color.a)
}

unsafe extern "C" fn host_clear_background(color: SvzColorRgbaV0) {
    clear_background(to_macroquad_color(color));
}

unsafe extern "C" fn host_draw_line(
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    thickness: f32,
    color: SvzColorRgbaV0,
) {
    draw_line(x1, y1, x2, y2, thickness, to_macroquad_color(color));
}

unsafe extern "C" fn host_draw_rectangle(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    color: SvzColorRgbaV0,
) {
    draw_rectangle(x, y, width, height, to_macroquad_color(color));
}

unsafe extern "C" fn host_draw_circle(center_x: f32, center_y: f32, radius: f32, color: SvzColorRgbaV0) {
    draw_circle(center_x, center_y, radius, to_macroquad_color(color));
}

unsafe extern "C" fn host_draw_circle_lines(
    center_x: f32,
    center_y: f32,
    radius: f32,
    thickness: f32,
    color: SvzColorRgbaV0,
) {
    draw_circle_lines(center_x, center_y, radius, thickness, to_macroquad_color(color));
}

unsafe extern "C" fn host_draw_ellipse(
    center_x: f32,
    center_y: f32,
    width: f32,
    height: f32,
    rotation_radians: f32,
    color: SvzColorRgbaV0,
) {
    draw_ellipse(
        center_x,
        center_y,
        width,
        height,
        rotation_radians,
        to_macroquad_color(color),
    );
}