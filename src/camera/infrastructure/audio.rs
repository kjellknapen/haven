use cpal::{
    FromSample, SampleFormat, SizedSample, Stream,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Default)]
pub(in crate::camera) struct Buffer {
    samples: VecDeque<f32>,
    phase: f64,
}

impl Buffer {
    pub fn push(&mut self, pcm: &[i16]) {
        self.samples
            .extend(pcm.iter().map(|sample| *sample as f32 / 32768.0));
        if self.samples.len() > 2400 {
            self.samples.drain(..self.samples.len() - 1600);
            self.phase = 0.0;
        }
    }

    fn sample(&mut self, rate: f64) -> f32 {
        if self.samples.len() < 2 {
            self.phase = 0.0;
            return 0.0;
        }
        let value = self.samples[0] + (self.samples[1] - self.samples[0]) * self.phase as f32;
        self.phase += 8000.0 / rate;
        while self.phase >= 1.0 && !self.samples.is_empty() {
            self.samples.pop_front();
            self.phase -= 1.0;
        }
        value
    }

    fn clear(&mut self) {
        self.samples.clear();
        self.phase = 0.0;
    }
}

pub(in crate::camera) fn output(
    buffer: Arc<Mutex<Buffer>>,
    listening: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
) -> Result<Stream, String> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or("No audio output device.")?;
    let config = device
        .default_output_config()
        .map_err(|_| "Audio output configuration unavailable.")?;
    let stream = match config.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, &config.into(), buffer, listening, failed),
        SampleFormat::I16 => build::<i16>(&device, &config.into(), buffer, listening, failed),
        SampleFormat::U16 => build::<u16>(&device, &config.into(), buffer, listening, failed),
        _ => return Err("Unsupported audio output format.".into()),
    }
    .map_err(|_| "Cannot open audio output.")?;
    stream.play().map_err(|_| "Cannot start audio output.")?;
    Ok(stream)
}

fn build<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    buffer: Arc<Mutex<Buffer>>,
    listening: Arc<AtomicBool>,
    failed: Arc<AtomicBool>,
) -> Result<Stream, cpal::BuildStreamError> {
    let channels = config.channels as usize;
    let rate = config.sample_rate as f64;
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            let mut buffer = buffer.lock().unwrap();
            if !listening.load(Ordering::Relaxed) {
                buffer.clear();
                data.fill(T::EQUILIBRIUM);
                return;
            }
            for frame in data.chunks_mut(channels) {
                frame.fill(T::from_sample(buffer.sample(rate)));
            }
        },
        move |_| {
            failed.store(true, Ordering::Relaxed);
        },
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_pcm_silence_and_signed_extremes() {
        let mut buffer = Buffer::default();
        buffer.push(&[-32768, 0, 32767, 0]);
        assert_eq!(buffer.sample(8000.0), -1.0);
        assert_eq!(buffer.sample(8000.0), 0.0);
        assert_eq!(buffer.sample(8000.0), 32767.0 / 32768.0);
    }

    #[test]
    fn bounds_audio_latency_and_resamples_without_retaining_muted_audio() {
        let mut buffer = Buffer::default();
        buffer.push(&[32767; 4000]);
        assert_eq!(buffer.samples.len(), 1600);
        for _ in 0..480 {
            assert!(buffer.sample(48000.0) > 0.9);
        }
        assert!((1519..=1521).contains(&buffer.samples.len()));
        buffer.clear();
        assert_eq!(buffer.sample(48000.0), 0.0);
        assert!(buffer.samples.is_empty());
    }
}
