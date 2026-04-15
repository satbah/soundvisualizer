use rustfft::num_complex::Complex32;
use rustfft::FftPlanner;
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct AudioAnalysis {
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub energy: f32,
    pub centroid: f32,
    pub spectrum: Vec<f32>,
    pub left_spectrum: Vec<f32>,
    pub right_spectrum: Vec<f32>,
    pub left_energy: f32,
    pub right_energy: f32,
    pub stereo_balance: f32,
    pub transient: f32,
    pub impact: f32,
}

pub struct AudioAnalyzer {
    mono: ChannelAnalyzer,
    left: ChannelAnalyzer,
    right: ChannelAnalyzer,
    previous_spectrum: Vec<f32>,
    previous_energy: f32,
    smoothed_transient: f32,
    smoothed_impact: f32,
}

struct ChannelAnalyzer {
    fft_size: usize,
    sample_rate: u32,
    fft: Arc<dyn rustfft::Fft<f32>>,
    input: Vec<Complex32>,
    spectrum: Vec<f32>,
    window: Vec<f32>,
    smoothed_energy: f32,
}

#[derive(Clone, Debug, Default)]
struct ChannelAnalysis {
    bass: f32,
    mid: f32,
    treble: f32,
    energy: f32,
    centroid: f32,
    spectrum: Vec<f32>,
}

impl AudioAnalyzer {
    pub fn new(fft_size: usize, sample_rate: u32) -> Self {
        Self {
            mono: ChannelAnalyzer::new(fft_size, sample_rate),
            left: ChannelAnalyzer::new(fft_size, sample_rate),
            right: ChannelAnalyzer::new(fft_size, sample_rate),
            previous_spectrum: vec![0.0; fft_size / 2],
            previous_energy: 0.0,
            smoothed_transient: 0.0,
            smoothed_impact: 0.0,
        }
    }

    pub fn analyze(
        &mut self,
        mono_samples: &[f32],
        left_samples: &[f32],
        right_samples: &[f32],
    ) -> AudioAnalysis {
        let mono = self.mono.analyze(mono_samples);
        let left = self.left.analyze(left_samples);
        let right = self.right.analyze(right_samples);

        let mut spectral_flux = 0.0;
        for (current, previous) in mono.spectrum.iter().zip(self.previous_spectrum.iter()) {
            spectral_flux += (current - previous).max(0.0);
        }
        spectral_flux /= mono.spectrum.len().max(1) as f32;

        let low_peak = mono
            .spectrum
            .iter()
            .take((mono.spectrum.len() / 18).max(1))
            .copied()
            .fold(0.0, f32::max);
        let energy_rise = (mono.energy - self.previous_energy).max(0.0);
        let transient_raw = (spectral_flux * 8.0 + energy_rise * 3.5).clamp(0.0, 1.0);
        let impact_raw = (transient_raw * 0.7 + low_peak * 1.25 + mono.bass * 0.35).clamp(0.0, 1.0);

        self.smoothed_transient = self.smoothed_transient * 0.55 + transient_raw * 0.45;
        self.smoothed_impact = (self.smoothed_impact * 0.86).max(impact_raw);
        self.previous_spectrum.clone_from(&mono.spectrum);
        self.previous_energy = mono.energy;

        let stereo_balance = ((right.energy - left.energy) / (left.energy + right.energy + 0.0001))
            .clamp(-1.0, 1.0);

        AudioAnalysis {
            bass: mono.bass,
            mid: mono.mid,
            treble: mono.treble,
            energy: mono.energy,
            centroid: mono.centroid,
            spectrum: mono.spectrum,
            left_spectrum: left.spectrum,
            right_spectrum: right.spectrum,
            left_energy: left.energy,
            right_energy: right.energy,
            stereo_balance,
            transient: self.smoothed_transient,
            impact: self.smoothed_impact,
        }
    }
}

impl ChannelAnalyzer {
    fn new(fft_size: usize, sample_rate: u32) -> Self {
        let mut planner = FftPlanner::new();
        let fft = planner.plan_fft_forward(fft_size);
        let window = (0..fft_size)
            .map(|index| {
                let phase = index as f32 / (fft_size.saturating_sub(1)) as f32;
                0.5 - 0.5 * (std::f32::consts::TAU * phase).cos()
            })
            .collect();

        Self {
            fft_size,
            sample_rate,
            fft,
            input: vec![Complex32::new(0.0, 0.0); fft_size],
            spectrum: vec![0.0; fft_size / 2],
            window,
            smoothed_energy: 0.0,
        }
    }

    fn analyze(&mut self, samples: &[f32]) -> ChannelAnalysis {
        let usable = samples.len().min(self.fft_size);
        for index in 0..self.fft_size {
            let sample = if index < usable { samples[index] } else { 0.0 };
            self.input[index] = Complex32::new(sample * self.window[index], 0.0);
        }

        self.fft.process(&mut self.input);

        let nyquist = self.sample_rate as f32 * 0.5;
        let mut bass = 0.0;
        let mut mid = 0.0;
        let mut treble = 0.0;
        let mut total = 0.0;
        let mut weighted_frequency = 0.0;

        for (index, bin) in self.input.iter().take(self.fft_size / 2).enumerate() {
            let magnitude = (bin.norm() / self.fft_size as f32).min(1.0);
            self.spectrum[index] = magnitude;

            let frequency = index as f32 * nyquist / self.spectrum.len().max(1) as f32;
            total += magnitude;
            weighted_frequency += frequency * magnitude;

            if frequency < 180.0 {
                bass += magnitude;
            } else if frequency < 2_000.0 {
                mid += magnitude;
            } else {
                treble += magnitude;
            }
        }

        let rms = (samples.iter().map(|sample| sample * sample).sum::<f32>()
            / samples.len().max(1) as f32)
            .sqrt();

        self.smoothed_energy = self.smoothed_energy * 0.82 + rms * 0.18;

        let bass_norm = (bass / 12.0).min(1.0);
        let mid_norm = (mid / 96.0).min(1.0);
        let treble_norm = (treble / 256.0).min(1.0);
        let centroid = if total > 0.0 {
            (weighted_frequency / total / nyquist).clamp(0.0, 1.0)
        } else {
            0.0
        };

        ChannelAnalysis {
            bass: bass_norm,
            mid: mid_norm,
            treble: treble_norm,
            energy: self.smoothed_energy.min(1.0),
            centroid,
            spectrum: self.spectrum.clone(),
        }
    }
}
