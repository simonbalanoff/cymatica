use crate::{Result, require};
use std::f64::consts::TAU;

pub const SECTORS: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mood {
    #[default]
    Floating,
    Warm,
    Dark,
}

impl Mood {
    pub fn scale(self) -> &'static [i32] {
        match self {
            Self::Floating => &[0, 2, 4, 7, 9],
            Self::Warm => &[0, 2, 4, 5, 7, 9, 11],
            Self::Dark => &[0, 2, 3, 5, 7, 8, 10],
        }
    }

    pub fn from_index(index: u64) -> Self {
        match index {
            1 => Self::Warm,
            2 => Self::Dark,
            _ => Self::Floating,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Instrument {
    Drone,
    #[default]
    Pad,
    Bell,
    Pluck,
}

impl Instrument {
    pub const ALL: [Self; 4] = [Self::Drone, Self::Pad, Self::Bell, Self::Pluck];
    pub fn from_index(index: u64) -> Self {
        match index {
            0 => Self::Drone,
            2 => Self::Bell,
            3 => Self::Pluck,
            _ => Self::Pad,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Drone => "Deep drone",
            Self::Pad => "Soft pad",
            Self::Bell => "Glass bell",
            Self::Pluck => "Pluck",
        }
    }
}

pub fn section(position: Transport) -> &'static str {
    match position.evolved.rem_euclid(144.0) {
        t if t < 24.0 => "Opening",
        t if t < 56.0 => "Gathering",
        t if t < 96.0 => "Bloom",
        t if t < 120.0 => "Retreat",
        _ => "Stillness",
    }
}

pub fn arrangement(position: Transport, layer: usize) -> f64 {
    let t = position.evolved.rem_euclid(144.0);
    let starts = [0.0, 24.0, 56.0, 96.0, 120.0];
    let gains = [
        [0.85, 0.65, 0.0, 0.0, 0.0, 0.0],
        [1.0, 0.85, 0.6, 0.3, 0.0, 0.15],
        [1.0, 0.85, 0.8, 0.7, 0.6, 0.5],
        [0.8, 0.55, 0.2, 0.0, 0.15, 0.0],
        [0.65, 0.12, 0.0, 0.0, 0.0, 0.0],
    ];
    let index = starts.iter().rposition(|&start| t >= start).unwrap_or(0);
    let u = ((t - starts[index]) / 6.0).clamp(0.0, 1.0);
    let blend = u * u * (3.0 - 2.0 * u);
    let previous = gains[(index + 4) % 5][layer % 6];
    previous + (gains[index][layer % 6] - previous) * blend
}

pub fn note_spacing(instrument: Instrument) -> f64 {
    match instrument {
        Instrument::Drone => 4.0,
        Instrument::Pad => 2.0,
        Instrument::Bell => 1.0,
        Instrument::Pluck => 0.5,
    }
}

pub fn instrument_event(mut event: NoteEvent, instrument: Instrument) -> NoteEvent {
    let (transpose, length, strength) = match instrument {
        Instrument::Drone => (-12, 3.8, 0.8),
        Instrument::Pad => (0, 2.0, 0.8),
        Instrument::Bell => (12, 0.85, 0.9),
        Instrument::Pluck => (0, 0.3, 1.0),
    };
    event.midi = (event.midi + transpose).clamp(26, 98);
    event.seconds *= length;
    event.strength *= strength;
    event
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub mood: Mood,
    pub pace: f64,
    pub evolution: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            mood: Mood::Floating,
            pace: 64.0,
            evolution: 0.55,
        }
    }
}

impl Settings {
    pub fn validate(self) -> Result<()> {
        require(
            self.pace.is_finite()
                && (30.0..=120.0).contains(&self.pace)
                && self.evolution.is_finite()
                && (0.0..=1.0).contains(&self.evolution),
            "Invalid musical settings",
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transport {
    pub beat: f64,
    pub evolved: f64,
}

impl Transport {
    pub fn advance(&mut self, seconds: f64, settings: Settings) {
        let beats = seconds * settings.pace / 60.0;
        self.beat += beats;
        self.evolved += beats * settings.evolution;
    }

    pub fn validate(self) -> Result<()> {
        require(
            self.beat.is_finite()
                && self.beat >= 0.0
                && self.evolved.is_finite()
                && self.evolved >= 0.0,
            "Invalid musical position",
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pattern {
    pub density: [f64; SECTORS],
    pub radius: [f64; SECTORS],
    pub rotation: f64,
}

impl Default for Pattern {
    fn default() -> Self {
        Self {
            density: [0.0; SECTORS],
            radius: [0.0; SECTORS],
            rotation: 0.0,
        }
    }
}

impl Pattern {
    pub fn from_grains(grains: &[[f64; 2]], rotation: f64) -> Self {
        let mut pattern = Self {
            rotation,
            ..Self::default()
        };
        for grain in grains {
            let x = grain[0] - 0.5;
            let y = grain[1] - 0.5;
            let turn = (y.atan2(x) / TAU + 0.25).rem_euclid(1.0);
            let bin = turn * SECTORS as f64;
            let first = bin.floor() as usize;
            let fraction = bin.fract();
            for (offset, weight) in [(0, 1.0 - fraction), (1, fraction)] {
                let index = (first + offset) % SECTORS;
                pattern.density[index] += weight;
                pattern.radius[index] += x.hypot(y) / 0.48 * weight;
            }
        }
        let average = grains.len().max(1) as f64 / SECTORS as f64;
        for i in 0..SECTORS {
            pattern.radius[i] = (pattern.radius[i] / pattern.density[i].max(1e-12)).clamp(0.0, 1.0);
            pattern.density[i] = (pattern.density[i] / (average * 1.8)).min(1.0);
        }
        pattern
    }

    pub fn sample(self, turn: f64, rotation: f64) -> (f64, f64) {
        let bin = (turn - rotation / 360.0).rem_euclid(1.0) * SECTORS as f64;
        let i = bin.floor() as usize % SECTORS;
        let j = (i + 1) % SECTORS;
        let t = bin.fract();
        (
            self.density[i] * (1.0 - t) + self.density[j] * t,
            self.radius[i] * (1.0 - t) + self.radius[j] * t,
        )
    }

    pub fn validate(self) -> Result<()> {
        require(
            self.rotation.is_finite()
                && (0.0..=360.0).contains(&self.rotation)
                && self
                    .density
                    .iter()
                    .chain(&self.radius)
                    .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
            "Invalid sand pattern",
        )
    }
}

pub fn cycle_beats(layer: usize) -> f64 {
    [16.0, 24.0, 32.0, 20.0, 28.0, 40.0][layer % 6]
}

pub fn scan_turn(position: Transport, layer: usize) -> f64 {
    (position.beat / cycle_beats(layer)).rem_euclid(1.0)
}

pub fn rotation(base: f64, position: Transport, layer: usize) -> f64 {
    let direction = if layer % 2 == 0 { 1.0 } else { -1.0 };
    (base + position.evolved * direction * (0.37 + layer as f64 * 0.11)).rem_euclid(360.0)
}

pub fn scale_midi(mood: Mood, degree: i32) -> i32 {
    let scale = mood.scale();
    38 + degree.div_euclid(scale.len() as i32) * 12
        + scale[degree.rem_euclid(scale.len() as i32) as usize]
}

fn nearest_degree(frequency: f64, mood: Mood) -> i32 {
    let midi = 69.0 + 12.0 * (frequency.max(40.0) / 440.0).log2();
    (-8..35)
        .min_by(|&a, &b| {
            (scale_midi(mood, a) as f64 - midi)
                .abs()
                .total_cmp(&(scale_midi(mood, b) as f64 - midi).abs())
        })
        .unwrap_or(0)
}

fn hash(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e3779b97f4a7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d049bb133111eb);
    value ^ (value >> 31)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteEvent {
    pub midi: i32,
    pub strength: f64,
    pub seconds: f64,
    pub pan_offset: f64,
}

pub fn event(
    pattern: Pattern,
    frequency: f64,
    settings: Settings,
    position: Transport,
    layer: usize,
    step: u64,
) -> Option<NoteEvent> {
    let turn = (step % SECTORS as u64) as f64 / SECTORS as f64;
    let (density, radius) = pattern.sample(turn, rotation(pattern.rotation, position, layer));
    if density < 0.13 {
        return None;
    }
    let motif_index = (step % 8) as usize;
    let chapter = (position.evolved / 32.0).floor() as u64;
    let variation = hash(chapter ^ (layer as u64 * 971));
    let changed = chapter > 0 && motif_index == (variation % 8) as usize;
    let rhythm = [true, false, true, false, true, true, false, true];
    if !rhythm[motif_index] && !(density > 0.8 || changed) {
        return None;
    }
    let motif = [0, 2, 1, 4, 2, 0, -1, 1];
    let harmony = [0, 3, 4, 0, 5, 3, 1, 0][chapter as usize % 8];
    let octave = if chapter > 0 && variation % 5 == 0 {
        settings.mood.scale().len() as i32
    } else {
        0
    };
    let degree = nearest_degree(frequency, settings.mood)
        + motif[motif_index]
        + (radius * 4.0).round() as i32
        - 2
        + harmony
        + octave
        + if changed {
            (variation % 3) as i32 - 1
        } else {
            0
        };
    let bloom = 0.5 + 0.5 * (position.evolved * 0.045 + layer as f64 * 1.7).cos();
    Some(NoteEvent {
        midi: scale_midi(settings.mood, degree).clamp(26, 98),
        strength: (0.3 + density * 0.7) * (0.35 + bloom * 0.65),
        seconds: (60.0 / settings.pace)
            * match settings.mood {
                Mood::Floating => 3.5,
                Mood::Warm => 2.4,
                Mood::Dark => 4.5,
            },
        pan_offset: (turn * TAU).sin() * 0.22,
    })
}
