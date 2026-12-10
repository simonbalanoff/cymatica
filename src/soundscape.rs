use crate::{Result, positive, require};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::io::{self, Write};

pub const MAX_CLIPS: usize = 8;

#[derive(Clone, Copy, Debug)]
pub struct Program {
    pub frequencies: [f64; MAX_CLIPS],
    pub count: usize,
    pub looping: bool,
    pub seconds_per_clip: f64,
}

impl Program {
    pub fn new(frequencies: &[f64], looping: bool, seconds_per_clip: f64) -> Result<Self> {
        require(
            frequencies.len() <= MAX_CLIPS
                && frequencies.iter().all(|&f| positive(f) && f <= 2000.0),
            "Supply up to eight frequencies in (0, 2000] Hz",
        )?;
        require(
            seconds_per_clip.is_finite() && (1.0..=12.0).contains(&seconds_per_clip),
            "Clip duration must be in 1..=12 seconds",
        )?;
        let mut values = [0.0; MAX_CLIPS];
        values[..frequencies.len()].copy_from_slice(frequencies);
        Ok(Self {
            frequencies: values,
            count: frequencies.len(),
            looping,
            seconds_per_clip,
        })
    }

    pub fn silent() -> Self {
        Self::new(&[], false, 3.0).unwrap()
    }
}

pub struct Synth {
    program: Program,
    sample_rate: u32,
    phases: [f64; MAX_CLIPS],
    increments: [f64; MAX_CLIPS],
    frame: u64,
    master: f64,
    space: f64,
    smoothing: f64,
    delay_left: Vec<f64>,
    delay_right: Vec<f64>,
    cursor_left: usize,
    cursor_right: usize,
}

impl Synth {
    pub fn new(sample_rate: u32) -> Result<Self> {
        require(
            (8000..=192000).contains(&sample_rate),
            "Soundscape sample rate must be in 8000..=192000",
        )?;
        Ok(Self {
            program: Program::silent(),
            sample_rate,
            phases: [0.0; MAX_CLIPS],
            increments: [0.0; MAX_CLIPS],
            frame: 0,
            master: 0.0,
            space: 0.0,
            smoothing: 1.0 - (-1.0 / (0.02 * sample_rate as f64)).exp(),
            delay_left: vec![0.0; (sample_rate as f64 * 0.271) as usize],
            delay_right: vec![0.0; (sample_rate as f64 * 0.389) as usize],
            cursor_left: 0,
            cursor_right: 0,
        })
    }

    pub fn set_program(&mut self, program: Program) -> Result<()> {
        let validated = Program::new(
            &program.frequencies[..program.count.min(MAX_CLIPS)],
            program.looping,
            program.seconds_per_clip,
        )?;
        require(program.count <= MAX_CLIPS, "Program exceeds clip capacity")?;
        self.program = validated;
        for (increment, &frequency) in self.increments.iter_mut().zip(&self.program.frequencies) {
            *increment = TAU * frequency / self.sample_rate as f64;
        }
        self.frame = 0;
        Ok(())
    }

    pub fn frame(&self) -> u64 {
        self.frame
    }

    pub fn next_frame(&mut self, playing: bool, gain: f64, space: bool) -> [f32; 2] {
        let target_gain = if playing && self.program.count > 0 {
            gain.clamp(0.0, 0.3)
        } else {
            0.0
        };
        self.master += self.smoothing * (target_gain - self.master);
        self.space += self.smoothing * (if space { 0.5 } else { 0.0 } - self.space);
        let count = self.program.count;
        let mut dry = 0.0;
        if count > 0 {
            if self.program.looping && count > 1 {
                let clip_frames =
                    (self.program.seconds_per_clip * self.sample_rate as f64).round() as u64;
                let index = (self.frame / clip_frames % count as u64) as usize;
                let fraction = (self.frame % clip_frames) as f64 / clip_frames as f64;
                let fade_fraction = 0.35 / self.program.seconds_per_clip;
                let blend = ((fraction - (1.0 - fade_fraction)) / fade_fraction).clamp(0.0, 1.0);
                dry = self.phases[index].sin() * (blend * FRAC_PI_2).cos()
                    + self.phases[(index + 1) % count].sin() * (blend * FRAC_PI_2).sin();
            } else {
                dry = self.phases[0].sin();
            }
        }
        for (phase, increment) in self.phases.iter_mut().zip(self.increments) {
            *phase = (*phase + increment) % TAU;
        }
        let left = self.delay_left[self.cursor_left];
        let right = self.delay_right[self.cursor_right];
        self.delay_left[self.cursor_left] = dry + 0.3 * right;
        self.delay_right[self.cursor_right] = dry + 0.3 * left;
        self.cursor_left = (self.cursor_left + 1) % self.delay_left.len();
        self.cursor_right = (self.cursor_right + 1) % self.delay_right.len();
        if playing {
            self.frame = self.frame.wrapping_add(1);
        }
        [
            (self.master * (dry + self.space * left)) as f32,
            (self.master * (dry + self.space * right)) as f32,
        ]
    }
}

pub fn write_soundscape(
    mut writer: impl Write,
    program: Program,
    gain: f64,
    space: bool,
) -> io::Result<()> {
    let invalid = |e| io::Error::new(io::ErrorKind::InvalidInput, e);
    require(
        program.count > 0 && gain.is_finite() && (0.0..=0.3).contains(&gain),
        "Export needs a nonempty program and gain in 0..=0.3",
    )
    .map_err(invalid)?;
    let sample_rate = 48000_u32;
    let mut synth = Synth::new(sample_rate).map_err(invalid)?;
    synth.set_program(program).map_err(invalid)?;
    let clips = if program.looping { program.count } else { 1 };
    let frames = (program.seconds_per_clip * sample_rate as f64).round() as u32 * clips as u32;
    let bytes = frames * 4;
    writer.write_all(b"RIFF")?;
    writer.write_all(&(36 + bytes).to_le_bytes())?;
    writer.write_all(b"WAVEfmt ")?;
    writer.write_all(&16_u32.to_le_bytes())?;
    writer.write_all(&1_u16.to_le_bytes())?;
    writer.write_all(&2_u16.to_le_bytes())?;
    writer.write_all(&sample_rate.to_le_bytes())?;
    writer.write_all(&(sample_rate * 4).to_le_bytes())?;
    writer.write_all(&4_u16.to_le_bytes())?;
    writer.write_all(&16_u16.to_le_bytes())?;
    writer.write_all(b"data")?;
    writer.write_all(&bytes.to_le_bytes())?;
    for frame in 0..frames {
        let signal = synth.next_frame(true, gain, space);
        let ramp = ((frames - 1 - frame) as f64 / (0.02 * sample_rate as f64)).min(1.0);
        let envelope = 0.5 - 0.5 * (std::f64::consts::PI * ramp).cos();
        for sample in signal {
            let pcm = (sample as f64 * envelope * i16::MAX as f64).round() as i16;
            writer.write_all(&pcm.to_le_bytes())?;
        }
    }
    Ok(())
}
