use std::ffi::{c_char, c_void};
use std::slice;
use svz_plugin_api::{
    SvzColorRgbaV0, SvzFrameDataV0, SvzHostApiV0, SVZ_PLUGIN_API_VERSION,
    SVZ_PLUGIN_FEATURE_LEVEL_V0,
};

static PLUGIN_NAME: &[u8] = b"Stereo Needles Plugin\0";
static PLUGIN_DESCRIPTION: &[u8] =
    b"Plugin port of the built-in Stereo Needles visualizer with mirrored stereo line fields.\0";

struct StereoNeedlesState {
    host_api: *const SvzHostApiV0,
    phase: f32,
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_get_api_version() -> u32 {
    SVZ_PLUGIN_API_VERSION
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_get_feature_level() -> u32 {
    SVZ_PLUGIN_FEATURE_LEVEL_V0
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_get_name_utf8() -> *const c_char {
    PLUGIN_NAME.as_ptr().cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_get_description_utf8() -> *const c_char {
    PLUGIN_DESCRIPTION.as_ptr().cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_create(host_api: *const SvzHostApiV0) -> *mut c_void {
    if host_api.is_null() {
        return std::ptr::null_mut();
    }

    Box::into_raw(Box::new(StereoNeedlesState {
        host_api,
        phase: 0.0,
    }))
    .cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_destroy(plugin_instance: *mut c_void) {
    if plugin_instance.is_null() {
        return;
    }

    unsafe {
        drop(Box::from_raw(plugin_instance.cast::<StereoNeedlesState>()));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_update(
    plugin_instance: *mut c_void,
    frame: *const SvzFrameDataV0,
    delta_seconds: f32,
) {
    if plugin_instance.is_null() || frame.is_null() {
        return;
    }

    let state = unsafe { &mut *plugin_instance.cast::<StereoNeedlesState>() };
    let frame = unsafe { &*frame };
    state.phase = (state.phase + delta_seconds * (2.2 + frame.features.transient * 0.8)).fract();
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_render(plugin_instance: *mut c_void, frame: *const SvzFrameDataV0) {
    if plugin_instance.is_null() || frame.is_null() {
        return;
    }

    let state = unsafe { &mut *plugin_instance.cast::<StereoNeedlesState>() };
    let frame = unsafe { &*frame };
    let host_api = unsafe { &*state.host_api };
    let width = frame.screen_width;
    let height = frame.screen_height;
    let center_y = height * 0.5;
    let bar_count = 72usize;
    let spacing = width / bar_count as f32;
    let left_spectrum = spectrum_slice(frame.left_spectrum, frame.spectrum_len);
    let right_spectrum = spectrum_slice(frame.right_spectrum, frame.spectrum_len);
    let left_bins = left_spectrum.len().max(1);
    let right_bins = right_spectrum.len().max(1);
    let energy = frame.features.energy;
    let bass = frame.features.bass;
    let flash = frame.features.impact * 0.65 + frame.features.energy * 0.2;
    let wave_push = 50.0 + frame.features.impact * 210.0;

    unsafe {
        (host_api.clear_background)(color(
            0.03 + energy * 0.018 + flash * 0.045,
            0.035 + bass * 0.05 + flash * 0.015,
            0.07 + frame.features.treble * 0.05 + flash * 0.02,
            1.0,
        ));
        (host_api.draw_rectangle)(0.0, 0.0, width, height, color(0.01, 0.02, 0.04, 0.10));
    }

    for index in 0..bar_count {
        let t = index as f32 / (bar_count - 1) as f32;
        let x = spacing * index as f32 + spacing * 0.5;
        let left_mag = left_spectrum[index * left_bins / bar_count].powf(0.55);
        let right_mag = right_spectrum[index * right_bins / bar_count].powf(0.55);
        let top = center_y - (left_mag * 260.0 + wave_push * (1.0 - t));
        let bottom = center_y + (right_mag * 260.0 + wave_push * t);
        let wobble = (state.phase * std::f32::consts::TAU + t * 7.0).sin()
            * (14.0 + frame.features.transient * 24.0);
        let left_color = palette(0.08 + t * 0.18, 0.78);
        let right_color = palette(0.65 - t * 0.15, 0.78);

        unsafe {
            (host_api.draw_line)(x, center_y, x + wobble, top, 4.0 + left_mag * 11.0, left_color);
            (host_api.draw_line)(x, center_y, x - wobble, bottom, 4.0 + right_mag * 11.0, right_color);
        }
    }

    let ridge_y = center_y + frame.features.stereo_balance * height * 0.12;
    for step in 0..5 {
        let alpha = (0.08 + step as f32 * 0.04 + flash * 0.05).min(0.45);
        let offset = step as f32 * 9.0;
        unsafe {
            (host_api.draw_line)(
                0.0,
                ridge_y - offset,
                width,
                ridge_y + offset,
                2.0 + frame.features.energy * 4.0,
                color(0.85, 0.9, 0.96, alpha),
            );
        }
    }
}

fn spectrum_slice<'a>(ptr: *const f32, len: u32) -> &'a [f32] {
    if ptr.is_null() || len == 0 {
        &[]
    } else {
        unsafe { slice::from_raw_parts(ptr, len as usize) }
    }
}

fn color(r: f32, g: f32, b: f32, a: f32) -> SvzColorRgbaV0 {
    SvzColorRgbaV0 { r, g, b, a }
}

fn palette(hue: f32, alpha: f32) -> SvzColorRgbaV0 {
    let hue = hue.fract();
    let red = (hue * std::f32::consts::TAU).sin() * 0.5 + 0.5;
    let green = ((hue + 0.33) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
    let blue = ((hue + 0.66) * std::f32::consts::TAU).sin() * 0.5 + 0.5;
    color(red, green, blue, alpha)
}