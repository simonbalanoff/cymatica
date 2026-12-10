use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cymatica::soundscape::{MAX_CLIPS, Program, Synth};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

pub struct Controls {
    version: AtomicU64,
    frequencies: [AtomicU64; MAX_CLIPS],
    count: AtomicUsize,
    looping: AtomicBool,
    seconds: AtomicU64,
    pub playing: AtomicBool,
    pub gain: AtomicU32,
    pub space: AtomicBool,
    pub frame: AtomicU64,
    pub sample_rate: AtomicU32,
    pub errors: AtomicU64,
    pub callbacks: AtomicU64,
}

impl Controls {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            version: AtomicU64::new(0),
            frequencies: std::array::from_fn(|_| AtomicU64::new(0)),
            count: AtomicUsize::new(0),
            looping: AtomicBool::new(false),
            seconds: AtomicU64::new(3.0_f64.to_bits()),
            playing: AtomicBool::new(false),
            gain: AtomicU32::new(0.12_f32.to_bits()),
            space: AtomicBool::new(false),
            frame: AtomicU64::new(0),
            sample_rate: AtomicU32::new(48000),
            errors: AtomicU64::new(0),
            callbacks: AtomicU64::new(0),
        })
    }

    pub fn publish(&self, program: Program) {
        self.version.fetch_add(1, Ordering::SeqCst);
        for (frequency, &value) in self.frequencies.iter().zip(&program.frequencies) {
            frequency.store(value.to_bits(), Ordering::SeqCst);
        }
        self.count.store(program.count, Ordering::SeqCst);
        self.looping.store(program.looping, Ordering::SeqCst);
        self.seconds
            .store(program.seconds_per_clip.to_bits(), Ordering::SeqCst);
        self.version.fetch_add(1, Ordering::SeqCst);
    }

    fn snapshot(&self, previous_version: u64) -> Option<(u64, Program)> {
        let version = self.version.load(Ordering::SeqCst);
        if version == previous_version || version % 2 == 1 {
            return None;
        }
        let program = Program {
            frequencies: std::array::from_fn(|i| {
                f64::from_bits(self.frequencies[i].load(Ordering::SeqCst))
            }),
            count: self.count.load(Ordering::SeqCst),
            looping: self.looping.load(Ordering::SeqCst),
            seconds_per_clip: f64::from_bits(self.seconds.load(Ordering::SeqCst)),
        };
        if self.version.load(Ordering::SeqCst) == version {
            Some((version, program))
        } else {
            None
        }
    }
}

pub struct AudioDevice {
    _stream: cpal::Stream,
    pub description: String,
}

impl AudioDevice {
    pub fn start(controls: Arc<Controls>) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or("No default audio output device")?;
        let supported = device.default_output_config().map_err(|e| e.to_string())?;
        let format = supported.sample_format();
        let config = supported.config();
        let rate = config.sample_rate;
        controls.sample_rate.store(rate, Ordering::Relaxed);
        let description = format!("{} Hz · {} channels", rate, config.channels);
        let stream = match format {
            cpal::SampleFormat::F32 => build::<f32>(&device, &config, controls),
            cpal::SampleFormat::F64 => build::<f64>(&device, &config, controls),
            cpal::SampleFormat::I16 => build::<i16>(&device, &config, controls),
            cpal::SampleFormat::U16 => build::<u16>(&device, &config, controls),
            cpal::SampleFormat::I32 => build::<i32>(&device, &config, controls),
            _ => return Err(format!("Unsupported audio format: {format}")),
        }?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self {
            _stream: stream,
            description,
        })
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    controls: Arc<Controls>,
) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let mut synth = Synth::new(config.sample_rate).map_err(|e| e.to_string())?;
    let channels = config.channels as usize;
    if channels == 0 {
        return Err("Audio device has zero channels".into());
    }
    let errors = Arc::clone(&controls);
    let mut version = u64::MAX;
    device
        .build_output_stream(
            *config,
            move |output: &mut [T], _| {
                if let Some((next, program)) = controls.snapshot(version) {
                    if synth.set_program(program).is_ok() {
                        version = next;
                    }
                }
                let playing = controls.playing.load(Ordering::Relaxed);
                let gain = f32::from_bits(controls.gain.load(Ordering::Relaxed)) as f64;
                let space = controls.space.load(Ordering::Relaxed);
                for frame in output.chunks_mut(channels) {
                    let signal = synth.next_frame(playing, gain, space);
                    for (channel, sample) in frame.iter_mut().enumerate() {
                        let value = if channels == 1 {
                            (signal[0] + signal[1]) * 0.5
                        } else {
                            signal[channel % 2]
                        };
                        *sample = T::from_sample(value);
                    }
                }
                controls.frame.store(synth.frame(), Ordering::Relaxed);
                controls.callbacks.fetch_add(1, Ordering::Relaxed);
            },
            move |_| {
                errors.errors.fetch_add(1, Ordering::Relaxed);
            },
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn publication_is_coherent_and_detects_no_change() {
        let controls = Controls::new();
        let program = Program::new(&[110.0, 220.0], true, 4.0).unwrap();
        controls.publish(program);
        let (version, received) = controls.snapshot(0).unwrap();
        assert_eq!(received.count, 2);
        assert_eq!(received.frequencies[..2], [110.0, 220.0]);
        assert!(received.looping);
        assert_eq!(received.seconds_per_clip, 4.0);
        assert!(controls.snapshot(version).is_none());
        controls.version.fetch_add(1, Ordering::SeqCst);
        assert!(controls.snapshot(version).is_none());
    }
}
