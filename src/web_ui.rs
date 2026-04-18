use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::thread;
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UiSettings {
    pub active_mode: String,
    pub auto_rotate: bool,
    pub rotation_interval: f32,
    pub low_band_on_top: bool,
    pub gravity_ball_count: usize,
    pub gravity_bar_impulse: f32,
    pub show_debug_overlay: bool,
    pub fullscreen: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct UiDebugSnapshot {
    pub backend: String,
    pub device: String,
    pub visualizer: String,
    pub display_mode: String,
    pub sample_rate: u32,
    pub fps: u32,
    pub energy: f32,
    pub left_energy: f32,
    pub right_energy: f32,
    pub impact: f32,
    pub transient: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub stereo_balance: f32,
    pub overlay_message: Option<String>,
    pub web_ui_url: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct UiModeOption {
  pub id: String,
  pub label: String,
  pub description: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
struct UiStateResponse {
    settings_version: u64,
    settings: UiSettings,
    debug: UiDebugSnapshot,
    modes: Vec<UiModeOption>,
    url: String,
}

struct SharedState {
    url: String,
    desired_settings_version: u64,
  plugin_reload_version: u64,
    desired_settings: UiSettings,
    current_settings: UiSettings,
    debug: UiDebugSnapshot,
    modes: Vec<UiModeOption>,
}

pub struct WebUiController {
    shared: Arc<Mutex<SharedState>>,
    url: String,
}

impl WebUiController {
  pub fn start(
    initial_settings: UiSettings,
    initial_debug: UiDebugSnapshot,
    initial_modes: Vec<UiModeOption>,
  ) -> Result<Self, String> {
        let (server, url) = bind_server()?;
        let shared = Arc::new(Mutex::new(SharedState {
            url: url.clone(),
            desired_settings_version: 0,
          plugin_reload_version: 0,
            desired_settings: initial_settings.clone(),
            current_settings: initial_settings,
            debug: initial_debug,
      modes: initial_modes,
        }));

        let server_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name(String::from("soundvisualizer-web-ui"))
            .spawn(move || {
                for request in server.incoming_requests() {
                    if let Err(error) = handle_request(request, &server_shared) {
                        eprintln!("web ui request failed: {error}");
                    }
                }
            })
            .map_err(|error| error.to_string())?;

        Ok(Self { shared, url })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn settings_version(&self) -> u64 {
        self.shared
            .lock()
            .map(|state| state.desired_settings_version)
            .unwrap_or(0)
    }

    pub fn pending_settings(&self, last_seen_version: u64) -> Option<(u64, UiSettings)> {
        let state = self.shared.lock().ok()?;
        if state.desired_settings_version == last_seen_version {
            return None;
        }

        Some((
            state.desired_settings_version,
            state.desired_settings.clone(),
        ))
    }

      pub fn pending_plugin_reload(&self, last_seen_version: u64) -> Option<u64> {
        let state = self.shared.lock().ok()?;
        if state.plugin_reload_version == last_seen_version {
          return None;
        }

        Some(state.plugin_reload_version)
      }

    pub fn update_settings(&self, settings: UiSettings) {
        if let Ok(mut state) = self.shared.lock() {
            state.current_settings = settings;
        }
    }

    pub fn update_debug(&self, debug: UiDebugSnapshot) {
        if let Ok(mut state) = self.shared.lock() {
            state.debug = debug;
        }
    }

    pub fn update_modes(&self, modes: Vec<UiModeOption>) {
      if let Ok(mut state) = self.shared.lock() {
        state.modes = modes;
      }
    }

    pub fn open_in_browser(&self) -> Result<(), String> {
        webbrowser::open(&self.url)
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

fn bind_server() -> Result<(Server, String), String> {
    for port in 38471..=38490 {
        let address = format!("127.0.0.1:{port}");
        if let Ok(server) = Server::http(&address) {
            return Ok((server, format!("http://{address}/settings")));
        }
    }

    Err(String::from("could not bind localhost web UI port in range 38471-38490"))
}

fn handle_request(mut request: Request, shared: &Arc<Mutex<SharedState>>) -> Result<(), String> {
    let method = request.method().clone();
    let path = request.url().split('?').next().unwrap_or("/");

    match (method, path) {
        (Method::Get, "/") | (Method::Get, "/settings") => {
            respond_html(request, settings_page_html())
        }
        (Method::Get, "/api/state") => {
            let state = shared.lock().map_err(|error| error.to_string())?;
            let body = serde_json::to_string(&UiStateResponse {
                settings_version: state.desired_settings_version,
                settings: state.current_settings.clone(),
                debug: state.debug.clone(),
                modes: state.modes.clone(),
                url: state.url.clone(),
            })
            .map_err(|error| error.to_string())?;
            respond_json(request, StatusCode(200), body)
        }
        (Method::Post, "/api/settings") => {
            let mut body = String::new();
            request
                .as_reader()
                .read_to_string(&mut body)
                .map_err(|error| error.to_string())?;
            let settings: UiSettings = serde_json::from_str(&body).map_err(|error| error.to_string())?;
            let mut state = shared.lock().map_err(|error| error.to_string())?;
            state.desired_settings = settings.clone();
            state.current_settings = settings;
            state.desired_settings_version = state.desired_settings_version.saturating_add(1);
            respond_json(request, StatusCode(200), String::from("{\"ok\":true}"))
        }
          (Method::Post, "/api/plugins/reload") => {
            let mut state = shared.lock().map_err(|error| error.to_string())?;
            state.plugin_reload_version = state.plugin_reload_version.saturating_add(1);
            respond_json(request, StatusCode(200), String::from("{\"ok\":true}"))
          }
        _ => respond_text(request, StatusCode(404), "not found", "text/plain; charset=UTF-8"),
    }
}

fn respond_html(request: Request, body: &'static str) -> Result<(), String> {
    respond_text(request, StatusCode(200), body, "text/html; charset=UTF-8")
}

fn respond_json(request: Request, status: StatusCode, body: String) -> Result<(), String> {
    let header = Header::from_bytes("Content-Type", "application/json; charset=UTF-8")
        .map_err(|_| String::from("failed to build json header"))?;
    request
        .respond(Response::from_string(body).with_status_code(status).with_header(header))
        .map_err(|error| error.to_string())
}

fn respond_text(
    request: Request,
    status: StatusCode,
    body: &str,
    content_type: &str,
) -> Result<(), String> {
    let header = Header::from_bytes("Content-Type", content_type)
        .map_err(|_| String::from("failed to build content-type header"))?;
    request
        .respond(
            Response::from_string(body.to_owned())
                .with_status_code(status)
                .with_header(header),
        )
        .map_err(|error| error.to_string())
}

fn settings_page_html() -> &'static str {
    r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Sound Visualizer Control Room</title>
  <style>
    :root {
      --bg: #0a1016;
      --panel: rgba(13, 24, 35, 0.78);
      --panel-strong: rgba(18, 34, 47, 0.92);
      --edge: rgba(145, 193, 223, 0.22);
      --accent: #7ed6c4;
      --accent-strong: #f4b860;
      --text: #ecf5f8;
      --muted: #90a8b4;
      --danger: #ffb183;
    }

    * { box-sizing: border-box; }

    body {
      margin: 0;
      min-height: 100vh;
      font-family: "IBM Plex Sans", "Segoe UI", "Hiragino Sans", sans-serif;
      color: var(--text);
      background:
        radial-gradient(circle at top left, rgba(126, 214, 196, 0.18), transparent 28%),
        radial-gradient(circle at top right, rgba(244, 184, 96, 0.15), transparent 24%),
        linear-gradient(160deg, #071017 0%, #0d1720 55%, #101923 100%);
    }

    .shell {
      width: min(1180px, calc(100vw - 32px));
      margin: 24px auto;
      display: grid;
      gap: 18px;
    }

    .hero,
    .panel {
      background: var(--panel);
      border: 1px solid var(--edge);
      border-radius: 22px;
      backdrop-filter: blur(12px);
      box-shadow: 0 18px 48px rgba(0, 0, 0, 0.22);
    }

    .hero {
      padding: 22px 24px;
      display: flex;
      align-items: end;
      justify-content: space-between;
      gap: 24px;
    }

    h1 {
      margin: 0;
      font-size: clamp(1.8rem, 3vw, 2.8rem);
      font-weight: 650;
      letter-spacing: 0.02em;
    }

    .subtitle {
      margin-top: 8px;
      color: var(--muted);
      max-width: 42rem;
      line-height: 1.45;
    }

    .hero-url {
      color: var(--accent);
      font-size: 0.95rem;
      text-align: right;
    }

    .grid {
      display: grid;
      grid-template-columns: minmax(320px, 420px) minmax(0, 1fr);
      gap: 18px;
    }

    .panel {
      padding: 20px;
    }

    .panel h2 {
      margin: 0 0 16px;
      font-size: 1.1rem;
      letter-spacing: 0.03em;
      text-transform: uppercase;
      color: var(--accent-strong);
    }

    .controls {
      display: grid;
      gap: 16px;
    }

    label {
      display: grid;
      gap: 8px;
      color: var(--muted);
      font-size: 0.92rem;
    }

    select,
    input[type="number"],
    input[type="range"] {
      width: 100%;
    }

    select,
    input[type="number"] {
      border: 1px solid rgba(255, 255, 255, 0.08);
      background: var(--panel-strong);
      color: var(--text);
      border-radius: 12px;
      padding: 10px 12px;
      font: inherit;
    }

    input[type="range"] {
      accent-color: var(--accent);
    }

    .switches {
      display: grid;
      gap: 10px;
      padding-top: 4px;
    }

    .check {
      display: flex;
      align-items: center;
      gap: 10px;
      color: var(--text);
      font-size: 0.96rem;
    }

    .check input {
      width: 18px;
      height: 18px;
      accent-color: var(--accent-strong);
    }

    .value {
      color: var(--accent);
      font-variant-numeric: tabular-nums;
    }

    .metrics {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(148px, 1fr));
      gap: 12px;
    }

    .metric {
      padding: 14px;
      border-radius: 16px;
      background: rgba(255, 255, 255, 0.035);
      border: 1px solid rgba(255, 255, 255, 0.06);
    }

    .metric .label {
      color: var(--muted);
      font-size: 0.82rem;
      text-transform: uppercase;
      letter-spacing: 0.08em;
    }

    .metric .number {
      margin-top: 6px;
      font-size: 1.45rem;
      font-weight: 620;
      font-variant-numeric: tabular-nums;
    }

    .details {
      margin-top: 16px;
      display: grid;
      gap: 10px;
      color: var(--text);
    }

    .details-row {
      display: flex;
      justify-content: space-between;
      gap: 12px;
      padding-bottom: 10px;
      border-bottom: 1px solid rgba(255, 255, 255, 0.06);
    }

    .details-row span:first-child {
      color: var(--muted);
    }

    .message {
      margin-top: 16px;
      padding: 14px;
      border-radius: 14px;
      background: rgba(255, 177, 131, 0.09);
      border: 1px solid rgba(255, 177, 131, 0.18);
      color: var(--danger);
      white-space: pre-wrap;
    }

    @media (max-width: 900px) {
      .hero {
        flex-direction: column;
        align-items: start;
      }

      .hero-url {
        text-align: left;
      }

      .grid {
        grid-template-columns: 1fr;
      }
    }
  </style>
</head>
<body>
  <div class="shell">
    <section class="hero">
      <div>
        <h1>Control Room</h1>
        <div class="subtitle">Tune the renderer from the browser and watch live audio/debug telemetry update without fighting the in-window font and layout limits.</div>
      </div>
      <div class="hero-url" id="hero-url">Connecting...</div>
    </section>

    <div class="grid">
      <section class="panel">
        <h2>Settings</h2>
        <div class="controls">
          <label>
            Visualizer
            <select id="active_mode"></select>
          </label>

          <label>
            Rotate Interval <span class="value" id="rotation_interval_value"></span>
            <input id="rotation_interval" type="range" min="5" max="120" step="1">
          </label>

          <label>
            Gravity Ball Count <span class="value" id="gravity_ball_count_value"></span>
            <input id="gravity_ball_count" type="range" min="8" max="96" step="1">
          </label>

          <label>
            Bar Impulse <span class="value" id="gravity_bar_impulse_value"></span>
            <input id="gravity_bar_impulse" type="range" min="0.2" max="6.0" step="0.1">
          </label>

          <div class="switches">
            <label class="check"><input id="auto_rotate" type="checkbox">Auto rotate visualizers</label>
            <label class="check"><input id="low_band_on_top" type="checkbox">Low frequencies at top</label>
            <label class="check"><input id="show_debug_overlay" type="checkbox">Show debug overlay in window</label>
            <label class="check"><input id="fullscreen" type="checkbox">Fullscreen output</label>
          </div>

          <button id="reload_plugins" type="button">Reload Plugins</button>

          <div class="message" id="mode_description" hidden></div>
        </div>
      </section>

      <section class="panel">
        <h2>Live Debug</h2>
        <div class="metrics">
          <div class="metric"><div class="label">FPS</div><div class="number" id="fps">0</div></div>
          <div class="metric"><div class="label">Energy</div><div class="number" id="energy">0.000</div></div>
          <div class="metric"><div class="label">Impact</div><div class="number" id="impact">0.000</div></div>
          <div class="metric"><div class="label">Transient</div><div class="number" id="transient">0.000</div></div>
          <div class="metric"><div class="label">Left</div><div class="number" id="left_energy">0.000</div></div>
          <div class="metric"><div class="label">Right</div><div class="number" id="right_energy">0.000</div></div>
          <div class="metric"><div class="label">Bass</div><div class="number" id="bass">0.000</div></div>
          <div class="metric"><div class="label">Treble</div><div class="number" id="treble">0.000</div></div>
        </div>

        <div class="details">
          <div class="details-row"><span>Backend</span><span id="backend">-</span></div>
          <div class="details-row"><span>Device</span><span id="device">-</span></div>
          <div class="details-row"><span>Visualizer</span><span id="visualizer">-</span></div>
          <div class="details-row"><span>Display Mode</span><span id="display_mode">-</span></div>
          <div class="details-row"><span>Sample Rate</span><span id="sample_rate">-</span></div>
          <div class="details-row"><span>Mid</span><span id="mid">0.000</span></div>
          <div class="details-row"><span>Stereo Balance</span><span id="stereo_balance">0.000</span></div>
        </div>

        <div class="message" id="overlay_message" hidden></div>
      </section>
    </div>
  </div>

  <script>
    const controls = {
      active_mode: document.getElementById('active_mode'),
      auto_rotate: document.getElementById('auto_rotate'),
      low_band_on_top: document.getElementById('low_band_on_top'),
      show_debug_overlay: document.getElementById('show_debug_overlay'),
      fullscreen: document.getElementById('fullscreen'),
      rotation_interval: document.getElementById('rotation_interval'),
      gravity_ball_count: document.getElementById('gravity_ball_count'),
      gravity_bar_impulse: document.getElementById('gravity_bar_impulse')
    };
    const reloadPluginsButton = document.getElementById('reload_plugins');
    const modeDescription = document.getElementById('mode_description');

    const valueLabels = {
      rotation_interval: document.getElementById('rotation_interval_value'),
      gravity_ball_count: document.getElementById('gravity_ball_count_value'),
      gravity_bar_impulse: document.getElementById('gravity_bar_impulse_value')
    };

    let pushing = false;
    let lastModeSignature = { value: '' };

    function setText(id, value) {
      document.getElementById(id).textContent = value;
    }

    function format3(value) {
      return Number(value || 0).toFixed(3);
    }

    function updateValueLabels() {
      valueLabels.rotation_interval.textContent = `${controls.rotation_interval.value}s`;
      valueLabels.gravity_ball_count.textContent = controls.gravity_ball_count.value;
      valueLabels.gravity_bar_impulse.textContent = Number(controls.gravity_bar_impulse.value).toFixed(1);
    }

    function modesSignature(modes) {
      return modes.map(mode => `${mode.id}\u0001${mode.label}\u0001${mode.description || ''}`).join('\u0002');
    }

    function ensureModeOptions(modes) {
      const signature = modesSignature(modes);
      if (signature === lastModeSignature.value) {
        return;
      }

      lastModeSignature.value = signature;
      controls.active_mode.innerHTML = '';
      for (const mode of modes) {
        const option = document.createElement('option');
        option.value = mode.id;
        option.textContent = mode.label;
        option.title = mode.description || '';
        controls.active_mode.appendChild(option);
      }
    }

    function render(state) {
      ensureModeOptions(state.modes);

      if (controls.active_mode.value !== state.settings.active_mode) {
        controls.active_mode.value = state.settings.active_mode;
      }
      if (controls.auto_rotate.checked !== state.settings.auto_rotate) {
        controls.auto_rotate.checked = state.settings.auto_rotate;
      }
      if (controls.low_band_on_top.checked !== state.settings.low_band_on_top) {
        controls.low_band_on_top.checked = state.settings.low_band_on_top;
      }
      if (controls.show_debug_overlay.checked !== state.settings.show_debug_overlay) {
        controls.show_debug_overlay.checked = state.settings.show_debug_overlay;
      }
      if (controls.fullscreen.checked !== state.settings.fullscreen) {
        controls.fullscreen.checked = state.settings.fullscreen;
      }
      if (Number(controls.rotation_interval.value) !== state.settings.rotation_interval) {
        controls.rotation_interval.value = state.settings.rotation_interval;
      }
      if (Number(controls.gravity_ball_count.value) !== state.settings.gravity_ball_count) {
        controls.gravity_ball_count.value = state.settings.gravity_ball_count;
      }
      if (Number(controls.gravity_bar_impulse.value) !== state.settings.gravity_bar_impulse) {
        controls.gravity_bar_impulse.value = state.settings.gravity_bar_impulse;
      }
      updateValueLabels();

      setText('hero-url', state.url);
      setText('fps', state.debug.fps);
      setText('energy', format3(state.debug.energy));
      setText('impact', format3(state.debug.impact));
      setText('transient', format3(state.debug.transient));
      setText('left_energy', format3(state.debug.left_energy));
      setText('right_energy', format3(state.debug.right_energy));
      setText('bass', format3(state.debug.bass));
      setText('treble', format3(state.debug.treble));
      setText('backend', state.debug.backend);
      setText('device', state.debug.device);
      setText('visualizer', state.debug.visualizer);
      setText('display_mode', state.debug.display_mode);
      setText('sample_rate', `${state.debug.sample_rate} Hz`);
      setText('mid', format3(state.debug.mid));
      setText('stereo_balance', format3(state.debug.stereo_balance));

      const selectedMode = state.modes.find(mode => mode.id === state.settings.active_mode);
      if (selectedMode && selectedMode.description) {
        modeDescription.hidden = false;
        modeDescription.textContent = selectedMode.description;
      } else {
        modeDescription.hidden = true;
        modeDescription.textContent = '';
      }

      const message = document.getElementById('overlay_message');
      if (state.debug.overlay_message) {
        message.hidden = false;
        message.textContent = state.debug.overlay_message;
      } else {
        message.hidden = true;
        message.textContent = '';
      }
    }

    async function pushSettings() {
      if (pushing) {
        return;
      }

      pushing = true;
      updateValueLabels();

      const payload = {
        active_mode: controls.active_mode.value,
        auto_rotate: controls.auto_rotate.checked,
        rotation_interval: Number(controls.rotation_interval.value),
        low_band_on_top: controls.low_band_on_top.checked,
        gravity_ball_count: Number(controls.gravity_ball_count.value),
        gravity_bar_impulse: Number(controls.gravity_bar_impulse.value),
        show_debug_overlay: controls.show_debug_overlay.checked,
        fullscreen: controls.fullscreen.checked
      };

      try {
        await fetch('/api/settings', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(payload)
        });
      } finally {
        pushing = false;
      }
    }

    async function pollState() {
      try {
        const response = await fetch('/api/state', { cache: 'no-store' });
        if (!response.ok) {
          return;
        }

        render(await response.json());
      } catch (_error) {
      }
    }

    async function reloadPlugins() {
      try {
        await fetch('/api/plugins/reload', { method: 'POST' });
      } catch (_error) {
      }
    }

    for (const control of Object.values(controls)) {
      control.addEventListener('change', pushSettings);
    }

    controls.rotation_interval.addEventListener('input', updateValueLabels);
    controls.gravity_ball_count.addEventListener('input', updateValueLabels);
    controls.gravity_bar_impulse.addEventListener('input', updateValueLabels);
    controls.rotation_interval.addEventListener('input', pushSettings);
    controls.gravity_ball_count.addEventListener('input', pushSettings);
    controls.gravity_bar_impulse.addEventListener('input', pushSettings);
    reloadPluginsButton.addEventListener('click', reloadPlugins);

    pollState();
    setInterval(pollState, 450);
  </script>
</body>
</html>
"#
}