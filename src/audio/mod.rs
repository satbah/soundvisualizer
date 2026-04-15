mod analyzer;
mod backend;
mod synthetic;
mod system;

pub use analyzer::{AudioAnalysis, AudioAnalyzer};
pub use backend::{AudioBackend, AudioBackendError};

use self::synthetic::SyntheticBackend;
use self::system::SystemAudioBackend;

const FFT_SIZE: usize = 1024;

#[derive(Clone, Debug, Default)]
pub struct AudioFrame {
    pub sample_rate: u32,
    pub features: AudioAnalysis,
    pub spectrum: Vec<f32>,
    pub left_spectrum: Vec<f32>,
    pub right_spectrum: Vec<f32>,
}

pub struct AudioEngine {
    backend: Box<dyn AudioBackend>,
    analyzer: AudioAnalyzer,
    mono_buffer: Vec<f32>,
    left_buffer: Vec<f32>,
    right_buffer: Vec<f32>,
}

impl AudioEngine {
    pub fn new() -> Result<Self, AudioBackendError> {
        let backend = SystemAudioBackend::build()?;
        Ok(Self::with_backend(backend))
    }

    pub fn synthetic() -> Self {
        Self::with_backend(Box::new(SyntheticBackend::default()))
    }

    pub fn backend_name(&self) -> &'static str {
        self.backend.name()
    }

    pub fn sample_rate(&self) -> u32 {
        self.backend.sample_rate()
    }

    pub fn device_name(&self) -> Option<&str> {
        self.backend.device_name()
    }

    pub fn next_frame(&mut self, delta_seconds: f32) -> AudioFrame {
        self.backend
            .fill_samples(delta_seconds, &mut self.left_buffer, &mut self.right_buffer);

        for index in 0..self.mono_buffer.len() {
            self.mono_buffer[index] = (self.left_buffer[index] + self.right_buffer[index]) * 0.5;
        }

        let features = self
            .analyzer
            .analyze(&self.mono_buffer, &self.left_buffer, &self.right_buffer);
        AudioFrame {
            sample_rate: self.backend.sample_rate(),
            spectrum: features.spectrum.clone(),
            left_spectrum: features.left_spectrum.clone(),
            right_spectrum: features.right_spectrum.clone(),
            features,
        }
    }

    fn with_backend(backend: Box<dyn AudioBackend>) -> Self {
        let sample_rate = backend.sample_rate();
        Self {
            backend,
            analyzer: AudioAnalyzer::new(FFT_SIZE, sample_rate),
            mono_buffer: vec![0.0; FFT_SIZE],
            left_buffer: vec![0.0; FFT_SIZE],
            right_buffer: vec![0.0; FFT_SIZE],
        }
    }
}
