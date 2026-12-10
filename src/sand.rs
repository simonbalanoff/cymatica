use crate::music::{self, Instrument, Mood, Pattern, SECTORS, Settings, Transport};
use crate::{Result, require};
use std::f64::consts::TAU;
use std::io::{self, Write};

pub const MAX_LAYERS: usize = 6;
pub const MAX_GRAINS: usize = 5000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Voice {
    pub frequency: f64,
    pub level: f64,
    pub pan: f64,
    pub spread: f64,
    pub motion: f64,
}

#[derive(Clone)]
pub struct Pit {
    pub grains: Vec<[f64; 2]>,
    pub frequency: f64,
    pub volume: f64,
    pub muted: bool,
    motion: f64,
    seed: u64,
}

#[derive(Clone)]
pub struct PitState {
    pub grains: Vec<[f64; 2]>,
    pub frequency: f64,
    pub volume: f64,
    pub muted: bool,
    pub motion: f64,
    pub seed: u64,
}

impl Pit {
    pub fn state(&self) -> PitState {
        PitState {
            grains: self.grains.clone(),
            frequency: self.frequency,
            volume: self.volume,
            muted: self.muted,
            motion: self.motion,
            seed: self.seed,
        }
    }

    pub fn restore(state: PitState) -> Result<Self> {
        require(
            state.grains.len() <= MAX_GRAINS
                && state.grains.iter().all(|p| {
                    p.iter().all(|v| v.is_finite()) && (p[0] - 0.5).hypot(p[1] - 0.5) <= 0.480001
                })
                && state.frequency.is_finite()
                && (40.0..=880.0).contains(&state.frequency)
                && state.volume.is_finite()
                && (0.0..=1.0).contains(&state.volume)
                && state.motion.is_finite()
                && (0.0..=100.0).contains(&state.motion)
                && state.seed != 0,
            "Invalid saved plate",
        )?;
        Ok(Self {
            grains: state.grains,
            frequency: state.frequency,
            volume: state.volume,
            muted: state.muted,
            motion: state.motion,
            seed: state.seed,
        })
    }

    pub fn new(seed: u64) -> Self {
        Self {
            grains: Vec::new(),
            frequency: 110.0,
            volume: 0.7,
            muted: false,
            motion: 0.0,
            seed: seed.max(1),
        }
    }

    fn random(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as f64 / (1_u64 << 53) as f64
    }

    pub fn set_amount(&mut self, amount: f64) {
        if !amount.is_finite() {
            return;
        }
        let count = (amount.clamp(0.0, 1.0) * MAX_GRAINS as f64).round() as usize;
        self.grains.truncate(count);
        while self.grains.len() < count {
            let angle = self.random() * TAU;
            let radius = self.random().sqrt() * 0.475;
            self.grains
                .push([0.5 + radius * angle.cos(), 0.5 + radius * angle.sin()]);
        }
    }

    pub fn amount(&self) -> f64 {
        self.grains.len() as f64 / MAX_GRAINS as f64
    }

    pub fn clear(&mut self) {
        self.grains.clear();
        self.motion = 0.0;
    }

    pub fn step(&mut self, dt: f64) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.05);
        let mode = (self.frequency.clamp(40.0, 880.0) / 55.0).sqrt();
        let k = std::f64::consts::PI * mode;
        let mut distance = 0.0;
        for grain in &mut self.grains {
            let x = (grain[0] - 0.5) * 2.0;
            let y = (grain[1] - 0.5) * 2.0;
            let l = k + std::f64::consts::PI;
            let field = (k * x).cos() * (l * y).cos() - (l * x).cos() * (k * y).cos();
            let gx = -k * (k * x).sin() * (l * y).cos() + l * (l * x).sin() * (k * y).cos();
            let gy = -l * (k * x).cos() * (l * y).sin() + k * (l * x).cos() * (k * y).sin();
            let dx = (-field * gx * 0.018 * dt).clamp(-0.006, 0.006);
            let dy = (-field * gy * 0.018 * dt).clamp(-0.006, 0.006);
            grain[0] += dx;
            grain[1] += dy;
            let radius = (grain[0] - 0.5).hypot(grain[1] - 0.5);
            if radius > 0.48 {
                grain[0] = 0.5 + (grain[0] - 0.5) * 0.48 / radius;
                grain[1] = 0.5 + (grain[1] - 0.5) * 0.48 / radius;
            }
            distance += dx.hypot(dy);
        }
        let speed = distance / self.grains.len().max(1) as f64 / dt;
        self.motion += (1.0 - (-dt * 5.0).exp()) * (speed - self.motion);
    }

    pub fn voice(&self) -> Voice {
        let n = self.grains.len().max(1) as f64;
        let center = self
            .grains
            .iter()
            .fold([0.0; 2], |a, p| [a[0] + p[0] / n, a[1] + p[1] / n]);
        let spread = self
            .grains
            .iter()
            .map(|p| (p[0] - center[0]).powi(2) + (p[1] - center[1]).powi(2))
            .sum::<f64>()
            / n;
        Voice {
            frequency: self.frequency,
            level: if self.muted {
                0.0
            } else {
                self.amount().sqrt() * self.volume
            },
            pan: (center[0] * 2.0 - 1.0).clamp(-1.0, 1.0),
            spread: (spread * 8.0).clamp(0.0, 1.0),
            motion: (self.motion * 8.0 + center[1] * 0.25).clamp(0.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Program {
    pub voices: [Voice; MAX_LAYERS],
    pub patterns: [Pattern; MAX_LAYERS],
    pub settings: Settings,
    pub instruments: [Instrument; MAX_LAYERS],
    pub solo: Option<usize>,
}

impl Program {
    pub fn validate(&self) -> Result<()> {
        self.settings.validate()?;
        require(
            self.solo.is_none_or(|i| i < MAX_LAYERS),
            "Invalid solo layer",
        )?;
        for pattern in self.patterns {
            pattern.validate()?;
        }
        for v in self.voices {
            require(
                v.frequency.is_finite()
                    && (0.0..=880.0).contains(&v.frequency)
                    && v.level.is_finite()
                    && (0.0..=1.0).contains(&v.level)
                    && (v.level == 0.0 || v.frequency >= 40.0)
                    && v.pan.is_finite()
                    && (-1.0..=1.0).contains(&v.pan)
                    && v.spread.is_finite()
                    && (0.0..=1.0).contains(&v.spread)
                    && v.motion.is_finite()
                    && (0.0..=1.0).contains(&v.motion),
                "Invalid sand voice",
            )?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Default)]
struct Note {
    phase: f64,
    frequency: f64,
    age: f64,
    duration: f64,
    strength: f64,
    pan: f64,
    attack: f64,
    instrument: Instrument,
    turn: f64,
}

pub const NOTES_PER_LAYER: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pulse {
    pub frequency: f64,
    pub age: f64,
    pub duration: f64,
    pub turn: f64,
    pub strength: f64,
    pub instrument: Instrument,
}

pub struct Synth {
    program: Program,
    current: [Voice; MAX_LAYERS],
    notes: [[Note; NOTES_PER_LAYER]; MAX_LAYERS],
    next_note: [usize; MAX_LAYERS],
    last_step: [u64; MAX_LAYERS],
    last_trigger: [f64; MAX_LAYERS],
    transport: Transport,
    rate: f64,
    frame: u64,
    gain: f64,
    wet: f64,
    smoothing: f64,
    delay: Vec<[f64; 2]>,
    cursor: usize,
}

impl Synth {
    pub fn new(sample_rate: u32) -> Result<Self> {
        require(
            (8000..=192000).contains(&sample_rate),
            "Invalid sample rate",
        )?;
        Ok(Self {
            program: Program::default(),
            current: [Voice::default(); MAX_LAYERS],
            notes: [[Note::default(); NOTES_PER_LAYER]; MAX_LAYERS],
            next_note: [0; MAX_LAYERS],
            last_step: [u64::MAX; MAX_LAYERS],
            last_trigger: [-1e9; MAX_LAYERS],
            transport: Transport::default(),
            rate: sample_rate as f64,
            frame: 0,
            gain: 0.0,
            wet: 0.0,
            smoothing: 1.0 - (-1.0 / (0.04 * sample_rate as f64)).exp(),
            delay: vec![[0.0; 2]; (sample_rate as f64 * 0.413) as usize],
            cursor: 0,
        })
    }

    pub fn set_program(&mut self, program: Program) -> Result<()> {
        program.validate()?;
        self.program = program;
        Ok(())
    }

    pub fn seek(&mut self, transport: Transport) -> Result<()> {
        transport.validate()?;
        self.transport = transport;
        self.last_step = [u64::MAX; MAX_LAYERS];
        self.last_trigger = [-1e9; MAX_LAYERS];
        self.notes = [[Note::default(); NOTES_PER_LAYER]; MAX_LAYERS];
        self.delay.fill([0.0; 2]);
        self.gain = 0.0;
        Ok(())
    }

    pub fn frame(&self) -> u64 {
        self.frame
    }
    pub fn transport(&self) -> Transport {
        self.transport
    }

    pub fn pulses(&self) -> [[Pulse; NOTES_PER_LAYER]; MAX_LAYERS] {
        std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                let note = self.notes[i][j];
                if note.duration <= 0.0 || note.age > note.duration * 3.0 {
                    return Pulse::default();
                }
                let envelope = (1.0 - (-note.age / note.attack).exp())
                    * (-note.age * 3.2 / note.duration).exp();
                Pulse {
                    frequency: note.frequency,
                    age: note.age,
                    duration: note.duration,
                    turn: note.turn,
                    strength: (envelope * note.strength * self.current[i].level * self.gain / 0.3)
                        .clamp(0.0, 1.0),
                    instrument: note.instrument,
                }
            })
        })
    }

    pub fn next_frame(&mut self, playing: bool, gain: f64, space: bool) -> [f32; 2] {
        let smoothing = self.smoothing;
        let target_gain = if playing && gain.is_finite() {
            gain.clamp(0.0, 0.3)
        } else {
            0.0
        };
        self.gain += smoothing * (target_gain - self.gain);
        self.wet += smoothing * (if space { 0.55 } else { 0.0 } - self.wet);
        let mut signal = [0.0; 2];
        for i in 0..MAX_LAYERS {
            let layer_gain = match self.program.solo {
                Some(solo) => {
                    if solo == i {
                        1.0
                    } else {
                        0.0
                    }
                }
                None => music::arrangement(self.transport, i),
            };
            let step =
                (self.transport.beat / music::cycle_beats(i) * SECTORS as f64).floor() as u64;
            if playing && step != self.last_step[i] {
                self.last_step[i] = step;
                if self.program.voices[i].level > 0.0
                    && self.transport.beat - self.last_trigger[i] + 1e-7
                        >= music::note_spacing(self.program.instruments[i])
                    && layer_gain > 0.001
                {
                    if let Some(event) = music::event(
                        self.program.patterns[i],
                        self.program.voices[i].frequency,
                        self.program.settings,
                        self.transport,
                        i,
                        step,
                    )
                    .map(|event| music::instrument_event(event, self.program.instruments[i]))
                    {
                        self.last_trigger[i] = self.transport.beat;
                        let slot = self.next_note[i];
                        self.notes[i][slot] = Note {
                            frequency: 440.0 * 2.0_f64.powf((event.midi as f64 - 69.0) / 12.0),
                            duration: event.seconds,
                            strength: event.strength,
                            pan: event.pan_offset,
                            attack: match self.program.instruments[i] {
                                Instrument::Drone => 1.2,
                                Instrument::Pad => 0.65,
                                Instrument::Bell => 0.008,
                                Instrument::Pluck => 0.003,
                            } * if self.program.settings.mood == Mood::Dark {
                                1.4
                            } else {
                                1.0
                            },
                            instrument: self.program.instruments[i],
                            turn: music::scan_turn(self.transport, i),
                            ..Note::default()
                        };
                        self.next_note[i] = (slot + 1) % NOTES_PER_LAYER;
                    }
                }
            }
            let target = self.program.voices[i];
            let voice = &mut self.current[i];
            voice.level += smoothing * (target.level * layer_gain - voice.level);
            voice.pan += smoothing * (target.pan - voice.pan);
            voice.spread += smoothing * (target.spread - voice.spread);
            voice.motion += smoothing * (target.motion - voice.motion);
            for note in &mut self.notes[i] {
                if note.duration <= 0.0 || note.age > note.duration * 3.0 {
                    continue;
                }
                let envelope = (1.0 - (-note.age / note.attack).exp())
                    * (-note.age * 3.2 / note.duration).exp();
                let partial = |ratio: f64| {
                    if note.frequency * ratio < self.rate * 0.45 {
                        (note.phase * ratio).sin()
                    } else {
                        0.0
                    }
                };
                let tone = match note.instrument {
                    Instrument::Drone => {
                        partial(1.0) * 0.75 + partial(2.0) * 0.12 + partial(0.5) * 0.08
                    }
                    Instrument::Pad => {
                        partial(1.0) * 0.62
                            + partial(1.003) * 0.15
                            + partial(2.0) * (0.05 + voice.spread * 0.1)
                    }
                    Instrument::Bell => {
                        partial(1.0) * 0.6
                            + partial(2.756) * 0.24 * (-note.age * 2.0).exp()
                            + partial(4.07) * 0.12 * (-note.age * 3.5).exp()
                    }
                    Instrument::Pluck => {
                        partial(1.0) * 0.6
                            + partial(2.0) * 0.2 * (-note.age * 5.0).exp()
                            + partial(3.0) * 0.1 * (-note.age * 8.0).exp()
                    }
                };
                let sample = tone * envelope * note.strength * voice.level / 2.0;
                let pan =
                    ((voice.pan + note.pan).clamp(-1.0, 1.0) + 1.0) * std::f64::consts::FRAC_PI_4;
                signal[0] += sample * pan.cos();
                signal[1] += sample * pan.sin();
                note.phase += TAU * note.frequency / self.rate;
                if playing {
                    note.age += 1.0 / self.rate;
                }
            }
        }
        let echo = self.delay[self.cursor];
        self.delay[self.cursor] = [signal[0] + echo[1] * 0.62, signal[1] + echo[0] * 0.62];
        self.cursor = (self.cursor + 1) % self.delay.len();
        if playing {
            self.frame = self.frame.wrapping_add(1);
            self.transport
                .advance(1.0 / self.rate, self.program.settings);
        }
        std::array::from_fn(|i| ((signal[i] + self.wet * echo[1 - i]) * self.gain).tanh() as f32)
    }
}

pub fn write_world(
    writer: impl Write,
    program: Program,
    seconds: f64,
    gain: f64,
    space: bool,
) -> io::Result<()> {
    write_world_at(writer, program, seconds, gain, space, Transport::default())
}

pub fn write_world_at(
    mut writer: impl Write,
    program: Program,
    seconds: f64,
    gain: f64,
    space: bool,
    transport: Transport,
) -> io::Result<()> {
    let invalid = |e| io::Error::new(io::ErrorKind::InvalidInput, e);
    program.validate().map_err(invalid)?;
    transport.validate().map_err(invalid)?;
    require(
        seconds.is_finite()
            && (1.0..=120.0).contains(&seconds)
            && gain.is_finite()
            && (0.0..=0.3).contains(&gain),
        "Invalid render duration or gain",
    )
    .map_err(invalid)?;
    let mut synth = Synth::new(48000).map_err(invalid)?;
    synth.set_program(program).map_err(invalid)?;
    synth.seek(transport).map_err(invalid)?;
    let frames = (seconds * 48000.0).round() as u32;
    let bytes = frames * 4;
    writer.write_all(b"RIFF")?;
    writer.write_all(&(36 + bytes).to_le_bytes())?;
    writer.write_all(b"WAVEfmt ")?;
    writer.write_all(&16_u32.to_le_bytes())?;
    writer.write_all(&1_u16.to_le_bytes())?;
    writer.write_all(&2_u16.to_le_bytes())?;
    writer.write_all(&48000_u32.to_le_bytes())?;
    writer.write_all(&192000_u32.to_le_bytes())?;
    writer.write_all(&4_u16.to_le_bytes())?;
    writer.write_all(&16_u16.to_le_bytes())?;
    writer.write_all(b"data")?;
    writer.write_all(&bytes.to_le_bytes())?;
    for frame in 0..frames {
        let fade = ((frames - 1 - frame) as f64 / 2400.0).min(1.0);
        for sample in synth.next_frame(true, gain, space) {
            writer.write_all(
                &((sample as f64 * fade * i16::MAX as f64).round() as i16).to_le_bytes(),
            )?;
        }
    }
    Ok(())
}
