use core::ffi::{c_char, c_void};

pub const SVZ_PLUGIN_API_VERSION: u32 = 0;
pub const SVZ_PLUGIN_FEATURE_LEVEL_V0: u32 = 0;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SvzColorRgbaV0 {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct SvzAudioFeaturesV0 {
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub energy: f32,
    pub centroid: f32,
    pub left_energy: f32,
    pub right_energy: f32,
    pub stereo_balance: f32,
    pub transient: f32,
    pub impact: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SvzFrameDataV0 {
    pub sample_rate: u32,
    pub spectrum_len: u32,
    pub mono_spectrum: *const f32,
    pub left_spectrum: *const f32,
    pub right_spectrum: *const f32,
    pub features: SvzAudioFeaturesV0,
    pub screen_width: f32,
    pub screen_height: f32,
    pub time_seconds: f32,
}

pub type SvzClearBackgroundFn = unsafe extern "C" fn(color: SvzColorRgbaV0);
pub type SvzDrawLineFn = unsafe extern "C" fn(
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    thickness: f32,
    color: SvzColorRgbaV0,
);
pub type SvzDrawRectangleFn = unsafe extern "C" fn(
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    color: SvzColorRgbaV0,
);
pub type SvzDrawCircleFn = unsafe extern "C" fn(
    center_x: f32,
    center_y: f32,
    radius: f32,
    color: SvzColorRgbaV0,
);
pub type SvzDrawCircleLinesFn = unsafe extern "C" fn(
    center_x: f32,
    center_y: f32,
    radius: f32,
    thickness: f32,
    color: SvzColorRgbaV0,
);
pub type SvzDrawEllipseFn = unsafe extern "C" fn(
    center_x: f32,
    center_y: f32,
    width: f32,
    height: f32,
    rotation_radians: f32,
    color: SvzColorRgbaV0,
);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SvzHostApiV0 {
    pub size: u32,
    pub api_version: u32,
    pub feature_level: u32,
    pub clear_background: SvzClearBackgroundFn,
    pub draw_line: SvzDrawLineFn,
    pub draw_rectangle: SvzDrawRectangleFn,
    pub draw_circle: SvzDrawCircleFn,
    pub draw_circle_lines: SvzDrawCircleLinesFn,
    pub draw_ellipse: SvzDrawEllipseFn,
}

pub type SvzPluginGetApiVersionFn = unsafe extern "C" fn() -> u32;
pub type SvzPluginGetFeatureLevelFn = unsafe extern "C" fn() -> u32;
pub type SvzPluginGetStringFn = unsafe extern "C" fn() -> *const c_char;
pub type SvzPluginCreateFn = unsafe extern "C" fn(host_api: *const SvzHostApiV0) -> *mut c_void;
pub type SvzPluginDestroyFn = unsafe extern "C" fn(plugin_instance: *mut c_void);
pub type SvzPluginUpdateFn =
    unsafe extern "C" fn(plugin_instance: *mut c_void, frame: *const SvzFrameDataV0, delta_seconds: f32);
pub type SvzPluginRenderFn =
    unsafe extern "C" fn(plugin_instance: *mut c_void, frame: *const SvzFrameDataV0);
pub type SvzPluginActivateFn = unsafe extern "C" fn(plugin_instance: *mut c_void);
pub type SvzPluginDeactivateFn = unsafe extern "C" fn(plugin_instance: *mut c_void);

#[cfg(target_os = "windows")]
pub const SVZ_DYNAMIC_LIBRARY_EXTENSION: &str = "dll";
#[cfg(target_os = "linux")]
pub const SVZ_DYNAMIC_LIBRARY_EXTENSION: &str = "so";
#[cfg(target_os = "macos")]
pub const SVZ_DYNAMIC_LIBRARY_EXTENSION: &str = "dylib";