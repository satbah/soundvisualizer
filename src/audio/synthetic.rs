use super::backend::AudioBackend;

pub struct SyntheticBackend {
    left_phase: f32,
    right_phase: f32,
    time: f32,
    sample_rate: u32,
}

impl Default for SyntheticBackend {
    fn default() -> Self {
        Self {
            left_phase: 0.0,
            right_phase: 0.37,
            time: 0.0,
            sample_rate: 48_000,
        }
    }
}

impl AudioBackend for SyntheticBackend {
    fn name(&self) -> &'static str {
        "synthetic-preview"
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn fill_samples(
        &mut self,
        delta_seconds: f32,
        left_output: &mut [f32],
        right_output: &mut [f32],
    ) {
        self.time += delta_seconds.max(1.0 / 240.0);
        let kick = (self.time * 1.8).sin().max(0.0).powf(8.0);
        let wobble = 0.5 + 0.5 * (self.time * 0.23).sin();
        let base = 90.0 + 80.0 * wobble;

        for (left_sample, right_sample) in left_output.iter_mut().zip(right_output.iter_mut()) {
            let dt = 1.0 / self.sample_rate as f32;
            let left_sub = (self.left_phase * std::f32::consts::TAU).sin();
            let right_sub = (self.right_phase * std::f32::consts::TAU).sin();
            let left_body =
                ((self.left_phase * 2.0 + self.time * 0.4) * std::f32::consts::TAU).sin();
            let right_body =
                ((self.right_phase * 2.0 + self.time * 0.47) * std::f32::consts::TAU).sin();
            let shimmer =
                ((self.left_phase * 19.0 + self.time * 0.2) * std::f32::consts::TAU).sin();
            let envelope = 0.16 + kick * 0.84;
            let stereo_sway = (self.time * 0.71).sin() * 0.18;

            *left_sample =
                left_sub * 0.55 * envelope + left_body * 0.22 + shimmer * 0.06 + stereo_sway;
            *right_sample =
                right_sub * 0.55 * envelope + right_body * 0.22 - shimmer * 0.06 - stereo_sway;

            self.left_phase += base * dt;
            self.right_phase += (base * 1.04 + 2.0 * wobble) * dt;
            self.left_phase = self.left_phase.fract();
            self.right_phase = self.right_phase.fract();
        }
    }
}
