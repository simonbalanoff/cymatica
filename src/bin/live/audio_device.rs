use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cymatica::music::{Instrument, Mood, Pattern, SECTORS, Settings, Transport};
use cymatica::sand::{MAX_LAYERS, NOTES_PER_LAYER, Program, Pulse, Synth, Voice};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

pub struct Controls {
    version: AtomicU64,
    voices: [[AtomicU64; 5]; MAX_LAYERS],
    patterns: [[[AtomicU64; 2]; SECTORS]; MAX_LAYERS],
    rotations: [AtomicU64; MAX_LAYERS],
    settings: [AtomicU64; 3],
    instruments: [AtomicU64; MAX_LAYERS],
    solo: AtomicU64,
    pulses: [[[AtomicU64; 6]; NOTES_PER_LAYER]; MAX_LAYERS],
    position_version: AtomicU64,
    position: [AtomicU64; 2],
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
            voices: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU64::new(0))),
            patterns: std::array::from_fn(|_| {
                std::array::from_fn(|_| std::array::from_fn(|_| AtomicU64::new(0)))
            }),
            rotations: std::array::from_fn(|_| AtomicU64::new(0)),
            settings: [
                AtomicU64::new(0),
                AtomicU64::new(64.0_f64.to_bits()),
                AtomicU64::new(0.55_f64.to_bits()),
            ],
            instruments: std::array::from_fn(|_| AtomicU64::new(Instrument::Pad as u64)),
            solo: AtomicU64::new(u64::MAX),
            pulses: std::array::from_fn(|_| {
                std::array::from_fn(|_| std::array::from_fn(|_| AtomicU64::new(0)))
            }),
            position_version: AtomicU64::new(0),
            position: std::array::from_fn(|_| AtomicU64::new(0)),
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
        for (fields, voice) in self.voices.iter().zip(program.voices) {
            for (field, value) in fields.iter().zip([
                voice.frequency,
                voice.level,
                voice.pan,
                voice.spread,
                voice.motion,
            ]) {
                field.store(value.to_bits(), Ordering::SeqCst);
            }
        }
        for (i, pattern) in program.patterns.iter().enumerate() {
            self.rotations[i].store(pattern.rotation.to_bits(), Ordering::SeqCst);
            for j in 0..SECTORS {
                self.patterns[i][j][0].store(pattern.density[j].to_bits(), Ordering::SeqCst);
                self.patterns[i][j][1].store(pattern.radius[j].to_bits(), Ordering::SeqCst);
            }
        }
        for (field, instrument) in self.instruments.iter().zip(program.instruments) {
            field.store(instrument as u64, Ordering::SeqCst);
        }
        self.solo.store(
            program.solo.map_or(u64::MAX, |i| i as u64),
            Ordering::SeqCst,
        );
        self.settings[0].store(program.settings.mood as u64, Ordering::SeqCst);
        self.settings[1].store(program.settings.pace.to_bits(), Ordering::SeqCst);
        self.settings[2].store(program.settings.evolution.to_bits(), Ordering::SeqCst);
        self.version.fetch_add(1, Ordering::SeqCst);
    }

    pub fn prepare_transport(&self, position: Transport) {
        self.publish_feedback(position, [[Pulse::default(); NOTES_PER_LAYER]; MAX_LAYERS]);
    }

    pub fn transport(&self) -> Option<Transport> {
        let version = self.position_version.load(Ordering::SeqCst);
        if version % 2 == 1 {
            return None;
        }
        let position = Transport {
            beat: f64::from_bits(self.position[0].load(Ordering::SeqCst)),
            evolved: f64::from_bits(self.position[1].load(Ordering::SeqCst)),
        };
        (self.position_version.load(Ordering::SeqCst) == version).then_some(position)
    }

    pub fn feedback(&self) -> Option<(Transport, [[Pulse; NOTES_PER_LAYER]; MAX_LAYERS])> {
        let version = self.position_version.load(Ordering::SeqCst);
        if version % 2 == 1 {
            return None;
        }
        let position = Transport {
            beat: f64::from_bits(self.position[0].load(Ordering::SeqCst)),
            evolved: f64::from_bits(self.position[1].load(Ordering::SeqCst)),
        };
        let pulses = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let fields = self.pulses[i][j]
                    .each_ref()
                    .map(|v| v.load(Ordering::SeqCst));
                Pulse {
                    frequency: f64::from_bits(fields[0]),
                    age: f64::from_bits(fields[1]),
                    duration: f64::from_bits(fields[2]),
                    turn: f64::from_bits(fields[3]),
                    strength: f64::from_bits(fields[4]),
                    instrument: Instrument::from_index(fields[5]),
                }
            })
        });
        (self.position_version.load(Ordering::SeqCst) == version).then_some((position, pulses))
    }

    fn publish_feedback(
        &self,
        position: Transport,
        pulses: [[Pulse; NOTES_PER_LAYER]; MAX_LAYERS],
    ) {
        self.position_version.fetch_add(1, Ordering::SeqCst);
        self.position[0].store(position.beat.to_bits(), Ordering::SeqCst);
        self.position[1].store(position.evolved.to_bits(), Ordering::SeqCst);
        for (fields, layer) in self.pulses.iter().zip(pulses) {
            for (fields, pulse) in fields.iter().zip(layer) {
                let values = [
                    pulse.frequency.to_bits(),
                    pulse.age.to_bits(),
                    pulse.duration.to_bits(),
                    pulse.turn.to_bits(),
                    pulse.strength.to_bits(),
                    pulse.instrument as u64,
                ];
                for (field, value) in fields.iter().zip(values) {
                    field.store(value, Ordering::SeqCst);
                }
            }
        }
        self.position_version.fetch_add(1, Ordering::SeqCst);
    }

    fn snapshot(&self, previous_version: u64) -> Option<(u64, Program)> {
        let version = self.version.load(Ordering::SeqCst);
        if version == previous_version || version % 2 == 1 {
            return None;
        }
        let program = Program {
            instruments: std::array::from_fn(|i| {
                Instrument::from_index(self.instruments[i].load(Ordering::SeqCst))
            }),
            solo: match self.solo.load(Ordering::SeqCst) {
                u64::MAX => None,
                i => Some(i as usize),
            },
            patterns: std::array::from_fn(|i| Pattern {
                rotation: f64::from_bits(self.rotations[i].load(Ordering::SeqCst)),
                density: std::array::from_fn(|j| {
                    f64::from_bits(self.patterns[i][j][0].load(Ordering::SeqCst))
                }),
                radius: std::array::from_fn(|j| {
                    f64::from_bits(self.patterns[i][j][1].load(Ordering::SeqCst))
                }),
            }),
            settings: Settings {
                mood: Mood::from_index(self.settings[0].load(Ordering::SeqCst)),
                pace: f64::from_bits(self.settings[1].load(Ordering::SeqCst)),
                evolution: f64::from_bits(self.settings[2].load(Ordering::SeqCst)),
            },
            voices: std::array::from_fn(|i| {
                let fields = self.voices[i]
                    .each_ref()
                    .map(|v| f64::from_bits(v.load(Ordering::SeqCst)));
                Voice {
                    frequency: fields[0],
                    level: fields[1],
                    pan: fields[2],
                    spread: fields[3],
                    motion: fields[4],
                }
            }),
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
    synth
        .seek(controls.transport().unwrap_or_default())
        .map_err(|e| e.to_string())?;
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
                controls.publish_feedback(synth.transport(), synth.pulses());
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
    fn audio_feedback_is_coherent_and_cleared_before_a_new_stream() {
        let controls = Controls::new();
        let position = Transport {
            beat: 38.5,
            evolved: 71.0,
        };
        let mut pulses = [[Pulse::default(); NOTES_PER_LAYER]; MAX_LAYERS];
        pulses[2][1] = Pulse {
            frequency: 440.0,
            age: 0.5,
            duration: 2.0,
            turn: 0.7,
            strength: 0.25,
            instrument: Instrument::Bell,
        };
        controls.publish_feedback(position, pulses);
        assert_eq!(controls.feedback(), Some((position, pulses)));
        controls.position_version.fetch_add(1, Ordering::SeqCst);
        assert!(controls.feedback().is_none());
        controls.position_version.fetch_add(1, Ordering::SeqCst);
        controls.prepare_transport(Transport::default());
        let (position, pulses) = controls.feedback().unwrap();
        assert_eq!(position, Transport::default());
        assert!(pulses.iter().flatten().all(|p| p.strength == 0.0));
    }

    #[test]
    fn publication_is_coherent_and_detects_no_change() {
        let controls = Controls::new();
        let mut program = Program::default();
        program.voices[0] = Voice {
            frequency: 110.0,
            level: 0.7,
            pan: -0.5,
            spread: 0.2,
            motion: 0.3,
        };
        program.settings = Settings {
            mood: Mood::Dark,
            pace: 87.0,
            evolution: 0.75,
        };
        program.patterns[0].density[3] = 0.8;
        program.patterns[0].radius[3] = 0.4;
        program.patterns[0].rotation = 75.0;
        program.instruments[0] = Instrument::Bell;
        program.solo = Some(0);
        controls.publish(program);
        let (version, received) = controls.snapshot(0).unwrap();
        assert_eq!(received.voices, program.voices);
        assert_eq!(received.settings, program.settings);
        assert_eq!(received.patterns, program.patterns);
        assert_eq!(received.instruments, program.instruments);
        assert_eq!(received.solo, program.solo);
        assert!(controls.snapshot(version).is_none());
        let position = Transport {
            beat: 37.0,
            evolved: 12.5,
        };
        controls.prepare_transport(position);
        assert_eq!(controls.transport(), Some(position));
        controls.version.fetch_add(1, Ordering::SeqCst);
        assert!(controls.snapshot(version).is_none());
    }
}
