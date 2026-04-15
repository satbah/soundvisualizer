use super::backend::{AudioBackend, AudioBackendError};

#[cfg(target_os = "windows")]
mod windows;

pub struct SystemAudioBackend;

impl SystemAudioBackend {
    pub fn build() -> Result<Box<dyn AudioBackend>, AudioBackendError> {
        #[cfg(target_os = "windows")]
        {
            return windows::WasapiLoopbackBackend::build();
        }

        #[cfg(not(target_os = "windows"))]
        {
            Err(AudioBackendError::Unsupported(platform_message()))
        }
    }
}

#[cfg(target_os = "macos")]
const fn platform_message() -> &'static str {
    "macOS backend should use ScreenCaptureKit system audio capture"
}

#[cfg(target_os = "linux")]
const fn platform_message() -> &'static str {
    "Linux backend should use PipeWire monitor capture"
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
const fn platform_message() -> &'static str {
    "unsupported target platform"
}
