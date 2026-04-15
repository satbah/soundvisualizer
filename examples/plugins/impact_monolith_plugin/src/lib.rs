use std::ffi::{c_char, c_void};
use std::slice;
use svz_plugin_api::{
    SvzColorRgbaV0, SvzFrameDataV0, SvzHostApiV0, SVZ_PLUGIN_API_VERSION,
    SVZ_PLUGIN_FEATURE_LEVEL_V0,
};

static PLUGIN_NAME: &[u8] = b"Impact Monolith Plugin\0";
static PLUGIN_DESCRIPTION: &[u8] =
    b"Plugin port of the built-in Impact Monolith visualizer with dual towers and impact rings.\0";

struct ImpactMonolithState {
    host_api: *const SvzHostApiV0,
    hue_offset: f32,
    flash: f32,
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

    Box::into_raw(Box::new(ImpactMonolithState {
        host_api,
        hue_offset: 0.0,
        flash: 0.0,
    }))
    .cast()
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_destroy(plugin_instance: *mut c_void) {
    if plugin_instance.is_null() {
        return;
    }

    unsafe {
        drop(Box::from_raw(plugin_instance.cast::<ImpactMonolithState>()));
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

    let state = unsafe { &mut *plugin_instance.cast::<ImpactMonolithState>() };
    let frame = unsafe { &*frame };
    state.hue_offset = (state.hue_offset + delta_seconds * (0.05 + frame.features.treble * 0.25)).fract();
    state.flash = (state.flash * 0.9).max(frame.features.impact * 0.85 + frame.features.energy * 0.15);
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_render(plugin_instance: *mut c_void, frame: *const SvzFrameDataV0) {
    if plugin_instance.is_null() || frame.is_null() {
        return;
    }

    let state = unsafe { &mut *plugin_instance.cast::<ImpactMonolithState>() };
    let frame = unsafe { &*frame };
    let host_api = unsafe { &*state.host_api };
    let width = frame.screen_width;
    let height = frame.screen_height;
    let center_x = width * 0.5;
    let center_y = height * 0.55;
    let tower_width = width * (0.16 + frame.features.mid * 0.22 + frame.features.impact * 0.12);
    let tower_height = height * (0.36 + frame.features.energy * 0.28 + frame.features.impact * 0.18);
    let left_color = palette(state.hue_offset + 0.08 + frame.features.stereo_balance.abs() * 0.08, 0.82);
    let right_color = palette(state.hue_offset + 0.56, 0.82);
    let flash_band = frame.features.impact * 0.65 + frame.features.transient * 0.35;
    let spectrum = spectrum_slice(frame.mono_spectrum, frame.spectrum_len);

    unsafe {
        (host_api.clear_background)(color(
            0.03 + frame.features.energy * 0.018 + state.flash * 0.045,
            0.035 + frame.features.bass * 0.05 + state.flash * 0.015,
            0.07 + frame.features.treble * 0.05 + state.flash * 0.02,
            1.0,
        ));
        (host_api.draw_rectangle)(0.0, 0.0, width, height, color(0.01, 0.02, 0.04, 0.10));
        (host_api.draw_rectangle)(
            center_x - tower_width * 0.5,
            center_y - tower_height * 0.5,
            tower_width * 0.5,
            tower_height,
            left_color,
        );
        (host_api.draw_rectangle)(
            center_x,
            center_y - tower_height * 0.5,
            tower_width * 0.5,
            tower_height,
            right_color,
        );
    }

    for pulse in 0..6 {
        let t = pulse as f32 / 5.0;
        let radius = tower_width * (0.55 + t * 2.0 + state.flash * 0.9);
        let thickness = 2.0 + frame.features.impact * 16.0 * (1.0 - t * 0.6);
        let alpha = (0.48 - t * 0.07 + flash_band * 0.12).clamp(0.0, 0.7);
        unsafe {
            (host_api.draw_circle_lines)(
                center_x,
                center_y,
                radius,
                thickness,
                palette(state.hue_offset + t * 0.18 + 0.2, alpha),
            );
        }
    }

    let columns = 44usize;
    for index in 0..columns {
        let t = index as f32 / (columns - 1) as f32;
        let x = width * 0.15 + t * width * 0.7;
        let spec = spectrum[index * spectrum.len().max(1) / columns].powf(0.6);
        let line_height = 40.0 + spec * 180.0 + frame.features.impact * 70.0;
        let line_color = palette(state.hue_offset + t * 0.3, 0.45 + spec * 0.25);
        unsafe {
            (host_api.draw_line)(
                x,
                height * 0.86,
                x,
                height * 0.86 - line_height,
                3.0 + spec * 5.0,
                line_color,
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
    color(
        red.powf(1.15).clamp(0.0, 1.0),
        green.powf(1.15).clamp(0.0, 1.0),
        blue.powf(1.15).clamp(0.0, 1.0),
        alpha.clamp(0.0, 0.96),
    )
}