use thiserror::Error;

#[derive(Debug, Error)]
pub enum AudioBackendError {
    #[cfg(not(target_os = "windows"))]
    #[error("unsupported platform backend: {0}")]
    Unsupported(&'static str),

    #[error("audio backend initialization failed: {0}")]
    Initialization(String),
}

pub trait AudioBackend: Send {
    fn name(&self) -> &'static str;
    fn sample_rate(&self) -> u32;
    fn fill_samples(
        &mut self,
        delta_seconds: f32,
        left_output: &mut [f32],
        right_output: &mut [f32],
    );

    fn device_name(&self) -> Option<&str> {
        None
    }
}
