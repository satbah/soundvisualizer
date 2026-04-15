# soundvisualizer Plugin Specification

This document defines the planned visualizer plugin ABI for soundvisualizer.

Status:

- This is the specification for plugin ABI v0.
- The ABI is designed so that Rust, C, and C++ plugins can be loaded in the same way.
- The host owns audio capture, audio analysis, window creation, fullscreen switching, input handling, and frame presentation.
- Plugins are responsible only for visualizer-specific state update and drawing.

## Design Goals

- Keep plugins OS-independent as much as possible.
- Keep the ABI stable across Rust and non-Rust implementations.
- Avoid exposing Rust-specific memory layout or language-level abstractions across the boundary.
- Let the host control the application lifecycle and graphics backend.

## Binary Format

Supported binary types depend on the platform:

- Windows: `.dll`
- Linux: `.so`
- macOS: `.dylib`

The host loads plugins dynamically from a designated plugin directory.

Source layout in this repository:

- plugin source crates: `examples/plugins`
- shared Rust ABI crate: `crates/svz_plugin_api`

Runtime plugin directory:

- resolved by the host with `directories::ProjectDirs::data_local_dir().join("plugins")`
- intended to contain compiled `.dll`, `.so`, or `.dylib` files only

## ABI Policy

- Calling convention: C ABI
- String encoding: UTF-8
- Struct layout: C layout
- Ownership rule: memory allocated by the plugin must be released by the plugin; memory allocated by the host must be released by the host
- Versioning rule: host and plugin must negotiate ABI version and feature level before any instance is created

## Versioning Model

Two numbers are used:

- API version: binary compatibility version of the ABI
- Feature level: capability tier within a compatible ABI version

Current valid values:

- API version: `0`
- Feature level: `0`

Any other value is unsupported in the current design.

## Required Exported Functions

Every plugin binary must export the following functions.

### `svz_plugin_get_api_version`

Returns the ABI version supported by the plugin.

Signature:

```c
uint32_t svz_plugin_get_api_version(void);
```

Semantics:

- Returns the plugin ABI version.
- The host must reject the plugin if the returned version is not supported.

Current valid return values:

- `0`: plugin ABI v0

### `svz_plugin_get_feature_level`

Returns the feature level implemented by the plugin.

Signature:

```c
uint32_t svz_plugin_get_feature_level(void);
```

Semantics:

- Returns the capability tier of the plugin.
- The host may use this to enable or disable optional behavior.
- In the current revision, only feature level `0` is valid.

Current valid return values:

- `0`: base visualizer plugin

### `svz_plugin_get_name_utf8`

Returns the display name of the plugin as a UTF-8 string.

Signature:

```c
const char* svz_plugin_get_name_utf8(void);
```

Semantics:

- Returns a pointer to a null-terminated UTF-8 string.
- The returned pointer must remain valid for the lifetime of the loaded plugin.
- The host must treat the string as read-only.

Examples:

- `"Halo Bloom"`
- `"Particle Cathedral"`

### `svz_plugin_get_description_utf8`

Returns a UTF-8 description of the plugin's behavior or intended effect.

Signature:

```c
const char* svz_plugin_get_description_utf8(void);
```

Semantics:

- Returns a pointer to a null-terminated UTF-8 string.
- The returned pointer must remain valid for the lifetime of the loaded plugin.
- The host may display this text in a plugin browser, settings UI, or debug UI.
- The host must treat the string as read-only.

Examples:

- `"Stereo arc visualizer with logarithmic frequency mapping."`
- `"Physics-driven chamber where FFT bars launch particles upward."`

### `svz_plugin_create`

Creates one plugin instance.

Signature:

```c
void* svz_plugin_create(const struct SvzHostApiV0* host_api);
```

Semantics:

- Creates plugin-owned instance state.
- Returns an opaque pointer controlled by the plugin.
- Returns `NULL` on failure.
- The plugin may store the `host_api` pointer for later use, but must not modify host memory.

### `svz_plugin_destroy`

Destroys one plugin instance.

Signature:

```c
void svz_plugin_destroy(void* plugin_instance);
```

Semantics:

- Destroys the opaque instance returned by `svz_plugin_create`.
- Must accept `NULL` safely.

### `svz_plugin_update`

Updates one plugin instance for the current frame.

Signature:

```c
void svz_plugin_update(
    void* plugin_instance,
    const struct SvzFrameDataV0* frame,
    float delta_seconds
);
```

Semantics:

- Updates plugin-owned state using the current analyzed audio frame.
- `delta_seconds` is the frame delta in seconds.
- The plugin must treat `frame` as read-only.

### `svz_plugin_render`

Renders one plugin instance using host-provided drawing functions.

Signature:

```c
void svz_plugin_render(
    void* plugin_instance,
    const struct SvzFrameDataV0* frame
);
```

Semantics:

- Issues draw calls through the host API.
- The plugin must not present the frame, create windows, or swap buffers.
- The plugin must treat `frame` as read-only.

## Optional Exported Functions

The following functions are optional in ABI v0.

### `svz_plugin_on_activate`

Called when the host switches to this plugin.

Signature:

```c
void svz_plugin_on_activate(void* plugin_instance);
```

### `svz_plugin_on_deactivate`

Called when the host switches away from this plugin.

Signature:

```c
void svz_plugin_on_deactivate(void* plugin_instance);
```

## Core Data Types

These definitions are the logical ABI contract for plugin API v0.

### `SvzColorRgbaV0`

```c
typedef struct SvzColorRgbaV0 {
    float r;
    float g;
    float b;
    float a;
} SvzColorRgbaV0;
```

Represents a linear or host-defined RGBA color value in the range `[0.0, 1.0]`.

### `SvzAudioFeaturesV0`

```c
typedef struct SvzAudioFeaturesV0 {
    float bass;
    float mid;
    float treble;
    float energy;
    float centroid;
    float left_energy;
    float right_energy;
    float stereo_balance;
    float transient;
    float impact;
} SvzAudioFeaturesV0;
```

Represents analyzed audio features for the current frame.

### `SvzFrameDataV0`

```c
typedef struct SvzFrameDataV0 {
    uint32_t sample_rate;
    uint32_t spectrum_len;
    const float* mono_spectrum;
    const float* left_spectrum;
    const float* right_spectrum;
    SvzAudioFeaturesV0 features;
    float screen_width;
    float screen_height;
    float time_seconds;
} SvzFrameDataV0;
```

Field reference:

- `sample_rate`: sample rate used when producing the FFT and derived features
- `spectrum_len`: element count of all three spectrum arrays
- `mono_spectrum`: pointer to the mono spectrum array
- `left_spectrum`: pointer to the left-channel spectrum array
- `right_spectrum`: pointer to the right-channel spectrum array
- `features`: packed scalar features
- `screen_width`: current drawable width in pixels
- `screen_height`: current drawable height in pixels
- `time_seconds`: host monotonic scene time in seconds

Array validity rules:

- All spectrum arrays are read-only.
- All spectrum arrays are valid only for the duration of the current host callback.
- The plugin must not store these pointers beyond the callback.

## Host API v0

The host supplies a function table to the plugin via `svz_plugin_create`.

### `SvzHostApiV0`

```c
typedef struct SvzHostApiV0 {
    uint32_t size;
    uint32_t api_version;
    uint32_t feature_level;

    void (*clear_background)(SvzColorRgbaV0 color);
    void (*draw_line)(
        float x1,
        float y1,
        float x2,
        float y2,
        float thickness,
        SvzColorRgbaV0 color
    );
    void (*draw_rectangle)(
        float x,
        float y,
        float width,
        float height,
        SvzColorRgbaV0 color
    );
    void (*draw_circle)(
        float center_x,
        float center_y,
        float radius,
        SvzColorRgbaV0 color
    );
    void (*draw_circle_lines)(
        float center_x,
        float center_y,
        float radius,
        float thickness,
        SvzColorRgbaV0 color
    );
    void (*draw_ellipse)(
        float center_x,
        float center_y,
        float width,
        float height,
        float rotation_radians,
        SvzColorRgbaV0 color
    );
} SvzHostApiV0;
```

Field reference:

- `size`: byte size of the struct instance supplied by the host
- `api_version`: host plugin API version
- `feature_level`: host feature level

The remaining fields are function pointers made available to the plugin.

## Host-Provided Drawing Function Reference

Plugins must perform all drawing through the host API. The following functions are available in feature level 0.

### `clear_background`

Signature:

```c
void clear_background(SvzColorRgbaV0 color);
```

Description:

- Clears the current frame buffer to the specified color.
- Intended to be called at most once near the start of `svz_plugin_render`.

Parameters:

- `color`: fill color

### `draw_line`

Signature:

```c
void draw_line(
    float x1,
    float y1,
    float x2,
    float y2,
    float thickness,
    SvzColorRgbaV0 color
);
```

Description:

- Draws a 2D line segment.

Parameters:

- `x1`, `y1`: start point
- `x2`, `y2`: end point
- `thickness`: line thickness in pixels
- `color`: line color

### `draw_rectangle`

Signature:

```c
void draw_rectangle(
    float x,
    float y,
    float width,
    float height,
    SvzColorRgbaV0 color
);
```

Description:

- Draws a filled axis-aligned rectangle.

Parameters:

- `x`, `y`: top-left corner
- `width`, `height`: size in pixels
- `color`: fill color

### `draw_circle`

Signature:

```c
void draw_circle(
    float center_x,
    float center_y,
    float radius,
    SvzColorRgbaV0 color
);
```

Description:

- Draws a filled circle.

Parameters:

- `center_x`, `center_y`: center point
- `radius`: radius in pixels
- `color`: fill color

### `draw_circle_lines`

Signature:

```c
void draw_circle_lines(
    float center_x,
    float center_y,
    float radius,
    float thickness,
    SvzColorRgbaV0 color
);
```

Description:

- Draws a circle outline.

Parameters:

- `center_x`, `center_y`: center point
- `radius`: radius in pixels
- `thickness`: outline thickness in pixels
- `color`: outline color

### `draw_ellipse`

Signature:

```c
void draw_ellipse(
    float center_x,
    float center_y,
    float width,
    float height,
    float rotation_radians,
    SvzColorRgbaV0 color
);
```

Description:

- Draws a filled ellipse.

Parameters:

- `center_x`, `center_y`: center point
- `width`, `height`: ellipse radii or host-defined ellipse extents
- `rotation_radians`: rotation in radians
- `color`: fill color

## Plugin Discovery

The host scans a predefined plugin directory and collects metadata using the exported functions listed above.

In the current repository layout, source code is not scanned directly. Only compiled plugin binaries placed into the runtime plugin directory are scanned.

The host should display at least:

- plugin file name
- plugin display name
- API version
- feature level
- UTF-8 description string

The host should reject plugins when:

- required exported functions are missing
- API version is unsupported
- feature level is unsupported
- `svz_plugin_create` returns `NULL`

## Threading Rules

- ABI v0 assumes all plugin callbacks are made from the host render thread.
- Plugins must assume no internal synchronization is provided by the host.
- Plugins must not block for long periods inside `update` or `render`.

## Error Handling Rules

- Exported functions should not throw exceptions across the ABI boundary.
- Plugin-side failures should be reported by returning `NULL`, returning safe default values, or by using host-defined logging in future ABI revisions.
- The host may unload a plugin that violates the ABI contract.

## Rust Example Shape

This is a schematic example only.

```rust
#[repr(C)]
pub struct SvzColorRgbaV0 {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_get_api_version() -> u32 {
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_get_feature_level() -> u32 {
    0
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_get_name_utf8() -> *const core::ffi::c_char {
    c"Example Plugin".as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn svz_plugin_get_description_utf8() -> *const core::ffi::c_char {
    c"Minimal ABI v0 visualizer plugin.".as_ptr()
}
```

For a concrete Rust sample plugin crate, see:

- `examples/plugins/basic_wave_plugin`

## C/C++ Example Shape

This is a schematic example only.

```c
uint32_t svz_plugin_get_api_version(void) {
    return 0;
}

uint32_t svz_plugin_get_feature_level(void) {
    return 0;
}

const char* svz_plugin_get_name_utf8(void) {
    return "Example Plugin";
}

const char* svz_plugin_get_description_utf8(void) {
    return "Minimal ABI v0 visualizer plugin.";
}
```

## Future Expansion Points

Feature levels above `0` may add:

- text rendering
- polygon or mesh drawing
- texture upload and sampling
- offscreen surfaces
- host logging callbacks
- plugin-defined settings schema
- activation and deactivation hooks as required, not optional

These additions must preserve binary compatibility rules for supported API versions.