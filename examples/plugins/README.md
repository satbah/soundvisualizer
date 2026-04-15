# Plugin Examples

This directory contains source crates for sample visualizer plugins.

Purpose:

- keep plugin source separate from the host application source
- provide reference implementations for the plugin ABI
- allow each plugin to be built independently

Current sample crates:

- `basic_wave_plugin`
- `impact_monolith_plugin`
- `stereo_needles_plugin`

Build example:

```powershell
cargo build -p impact_monolith_plugin
```

After building, copy the generated dynamic library into the runtime plugin directory used by the host application.

Runtime plugin directory policy:

- the host scans the OS-specific user data directory for `soundvisualizer/plugins`
- do not place plugin source code in that runtime directory
- place only compiled plugin binaries there