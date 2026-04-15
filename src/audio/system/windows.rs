use super::super::backend::{AudioBackend, AudioBackendError};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

const QUEUE_SECONDS: usize = 4;

pub struct WasapiLoopbackBackend {
    queue: Arc<Mutex<SampleQueue>>,
    device_name: String,
    sample_rate: u32,
    _stream: Stream,
}

impl WasapiLoopbackBackend {
    pub fn build() -> Result<Box<dyn AudioBackend>, AudioBackendError> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or_else(|| {
            AudioBackendError::Initialization(String::from(
                "no default output device available for loopback capture",
            ))
        })?;
        let device_name = device.name().map_err(|error| {
            AudioBackendError::Initialization(format!("failed to query output device name: {error}"))
        })?;

        let supported_config = device.default_output_config().map_err(|error| {
            AudioBackendError::Initialization(format!(
                "failed to query default output config: {error}"
            ))
        })?;

        let config: StreamConfig = supported_config.config();
        let sample_rate = config.sample_rate.0;
        let channels = config.channels as usize;
        let capacity = sample_rate as usize * QUEUE_SECONDS;
        let queue = Arc::new(Mutex::new(SampleQueue::new(capacity)));
        let stream = build_stream(&device, &supported_config.sample_format(), &config, channels, queue.clone())?;

        stream.play().map_err(|error| {
            AudioBackendError::Initialization(format!("failed to start audio stream: {error}"))
        })?;

        Ok(Box::new(Self {
            queue,
            device_name,
            sample_rate,
            _stream: stream,
        }))
    }
}

impl AudioBackend for WasapiLoopbackBackend {
    fn name(&self) -> &'static str {
        "wasapi-loopback"
    }

    fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn device_name(&self) -> Option<&str> {
        Some(&self.device_name)
    }

    fn fill_samples(
        &mut self,
        _delta_seconds: f32,
        left_output: &mut [f32],
        right_output: &mut [f32],
    ) {
        let mut queue = self.queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

        queue.trim_latency(left_output.len());

        for (left_sample, right_sample) in left_output.iter_mut().zip(right_output.iter_mut()) {
            if let Some(sample) = queue.samples.pop_front() {
                *left_sample = sample.left;
                *right_sample = sample.right;
            } else {
                *left_sample = 0.0;
                *right_sample = 0.0;
            }
        }
    }
}

fn build_stream(
    device: &cpal::Device,
    sample_format: &SampleFormat,
    config: &StreamConfig,
    channels: usize,
    queue: Arc<Mutex<SampleQueue>>,
) -> Result<Stream, AudioBackendError> {
    match sample_format {
        SampleFormat::F32 => build_input_stream::<f32>(device, config, channels, queue),
        SampleFormat::I8 => build_input_stream::<i8>(device, config, channels, queue),
        SampleFormat::I16 => build_input_stream::<i16>(device, config, channels, queue),
        SampleFormat::I32 => build_input_stream::<i32>(device, config, channels, queue),
        SampleFormat::I64 => build_input_stream::<i64>(device, config, channels, queue),
        SampleFormat::U8 => build_input_stream::<u8>(device, config, channels, queue),
        SampleFormat::U16 => build_input_stream::<u16>(device, config, channels, queue),
        SampleFormat::U32 => build_input_stream::<u32>(device, config, channels, queue),
        SampleFormat::U64 => build_input_stream::<u64>(device, config, channels, queue),
        SampleFormat::F64 => build_input_stream::<f64>(device, config, channels, queue),
        other => Err(AudioBackendError::Initialization(format!(
            "unsupported sample format for loopback capture: {other:?}"
        ))),
    }
}

fn build_input_stream<T>(
    device: &cpal::Device,
    config: &StreamConfig,
    channels: usize,
    queue: Arc<Mutex<SampleQueue>>,
) -> Result<Stream, AudioBackendError>
where
    T: Sample + SizedSample + Send + 'static,
    f32: FromSample<T>,
{
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                handle_input_data::<T>(data, channels, &queue);
            },
            move |error| {
                eprintln!("soundvisualizer audio stream error: {error}");
            },
            None,
        )
        .map_err(|error| {
            AudioBackendError::Initialization(format!("failed to build loopback stream: {error}"))
        })
}

fn handle_input_data<T>(data: &[T], channels: usize, queue: &Arc<Mutex<SampleQueue>>)
where
    T: Sample,
    f32: FromSample<T>,
{
    let Ok(mut queue) = queue.try_lock() else {
        return;
    };

    for frame in data.chunks(channels.max(1)) {
        let left = frame.first().copied().map(f32::from_sample).unwrap_or(0.0);
        let right = frame.get(1).copied().map(f32::from_sample).unwrap_or(left);
        queue.push(left, right);
    }
}

#[derive(Clone, Copy)]
struct StereoSample {
    left: f32,
    right: f32,
}

struct SampleQueue {
    samples: VecDeque<StereoSample>,
    capacity: usize,
}

impl SampleQueue {
    fn new(capacity: usize) -> Self {
        Self {
            samples: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    fn push(&mut self, left: f32, right: f32) {
        if self.samples.len() == self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(StereoSample { left, right });
    }

    fn trim_latency(&mut self, frame_size: usize) {
        let desired = frame_size.saturating_mul(2);
        if self.samples.len() > desired {
            let to_drop = self.samples.len() - desired;
            self.samples.drain(..to_drop);
        }
    }
}