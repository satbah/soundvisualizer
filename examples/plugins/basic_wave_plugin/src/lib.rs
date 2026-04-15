use std::ffi::{c_char, c_void};
use std::slice;
use svz_plugin_api::{
    SvzColorRgbaV0, SvzFrameDataV0, SvzHostApiV0, SVZ_PLUGIN_API_VERSION,
    SVZ_PLUGIN_FEATURE_LEVEL_V0,
};

static PLUGIN_NAME: &[u8] = b"Basic Wave Plugin\0";
static PLUGIN_DESCRIPTION: &[u8] =
    b"Sample ABI v0 plugin that draws a radial stereo wave using host draw calls.\0";

struct BasicWaveState {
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

    Box::into_raw(Box::new(BasicWaveState {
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
        drop(Box::from_raw(plugin_instance.cast::<BasicWaveState>()));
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

    let state = unsafe { &mut *plugin_instance.cast::<BasicWaveState>() };
    let frame = unsafe { &*frame };
    state.phase = (state.phase + delta_seconds * (0.7 + frame.features.treble * 0.8)).fract();
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_render(plugin_instance: *mut c_void, frame: *const SvzFrameDataV0) {
    if plugin_instance.is_null() || frame.is_null() {
        return;
    }

    let state = unsafe { &mut *plugin_instance.cast::<BasicWaveState>() };
    let frame = unsafe { &*frame };
    let host_api = unsafe { &*state.host_api };
    let spectrum = spectrum_slice(frame);
    let center_x = frame.screen_width * 0.5;
    let center_y = frame.screen_height * 0.5;
    let radius = frame.screen_width.min(frame.screen_height) * (0.18 + frame.features.bass * 0.22);

    unsafe {
        (host_api.clear_background)(color(0.03, 0.05, 0.09, 1.0));
        (host_api.draw_circle)(
            center_x,
            center_y,
            radius * (0.34 + frame.features.impact * 0.14),
            color(0.88, 0.96, 0.98, 0.92),
        );
        (host_api.draw_circle_lines)(
            center_x,
            center_y,
            radius * (1.02 + frame.features.transient * 0.20),
            2.0 + frame.features.energy * 4.0,
            color(0.56, 0.88, 0.82, 0.50),
        );
    }

    let bar_count = spectrum.len().min(56).max(8);
    for index in 0..bar_count {
        let t = if bar_count > 1 {
            index as f32 / (bar_count - 1) as f32
        } else {
            0.0
        };
        let angle = state.phase * std::f32::consts::TAU + t * std::f32::consts::TAU;
        let sample_index = index * spectrum.len().max(1) / bar_count;
        let magnitude = spectrum.get(sample_index).copied().unwrap_or_default().powf(0.58);
        let inner = radius * (0.82 + frame.features.mid * 0.18);
        let outer = radius * (1.10 + magnitude * 8.4 + frame.features.impact * 0.9);
        let x1 = center_x + angle.cos() * inner;
        let y1 = center_y + angle.sin() * inner;
        let x2 = center_x + angle.cos() * outer;
        let y2 = center_y + angle.sin() * outer;
        let hue = 0.30 + t * 0.55 + frame.features.centroid * 0.12;
        let line_color = palette(hue, 0.76);

        unsafe {
            (host_api.draw_line)(x1, y1, x2, y2, 2.0 + magnitude * 8.0, line_color);
            (host_api.draw_circle)(x2, y2, 2.0 + magnitude * 4.2, line_color);
        }
    }

    let orbit_radius = radius * (1.35 + frame.features.centroid * 1.4);
    for orbiter in 0..12 {
        let t = orbiter as f32 / 12.0;
        let angle = -state.phase * std::f32::consts::TAU * 1.7 + t * std::f32::consts::TAU;
        let x = center_x + angle.cos() * orbit_radius + frame.features.stereo_balance * 48.0;
        let y = center_y + angle.sin() * orbit_radius * 0.68;
        let size = 4.0 + frame.features.energy * 18.0 * (1.0 - t * 0.45);

        unsafe {
            (host_api.draw_circle)(x, y, size, palette(0.08 + t * 0.22, 0.58));
        }
    }
}

fn spectrum_slice(frame: &SvzFrameDataV0) -> &[f32] {
    if frame.spectrum_len == 0 || frame.mono_spectrum.is_null() {
        &[]
    } else {
        unsafe { slice::from_raw_parts(frame.mono_spectrum, frame.spectrum_len as usize) }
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