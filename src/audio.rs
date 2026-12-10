use crate::{Result, positive, require};
use std::f64::consts::TAU;
use std::io::{self, Write};

pub struct Excitation {
    phase: f64,
    increment: f64,
    gain: f64,
}

impl Excitation {
    pub fn new(frequency_hz: f64, sample_rate: u32, gain: f64) -> Result<Self> {
        require(
            (8000..=192000).contains(&sample_rate),
            "Sample rate must be in 8000..=192000 Hz",
        )?;
        require(
            positive(frequency_hz) && frequency_hz < sample_rate as f64 * 0.5,
            "Excitation frequency must be positive and strictly below Nyquist",
        )?;
        require(
            gain.is_finite() && (0.0..=1.0).contains(&gain),
            "Monitor gain must be in 0..=1",
        )?;
        Ok(Self {
            phase: 0.0,
            increment: TAU * frequency_hz / sample_rate as f64,
            gain,
        })
    }

    pub fn fill(&mut self, output: &mut [f32]) {
        for sample in output {
            *sample = (self.phase.sin() * self.gain) as f32;
            self.phase = (self.phase + self.increment) % TAU;
        }
    }
}

pub fn write_wav(
    mut writer: impl Write,
    frequency_hz: f64,
    sample_rate: u32,
    duration_s: f64,
    gain: f64,
) -> io::Result<()> {
    let invalid = |e| io::Error::new(io::ErrorKind::InvalidInput, e);
    require(
        positive(duration_s) && duration_s <= 600.0,
        "WAV duration must be in (0, 600] seconds",
    )
    .map_err(invalid)?;
    let mut oscillator = Excitation::new(frequency_hz, sample_rate, gain).map_err(invalid)?;
    let sample_count = (duration_s * sample_rate as f64).round() as u32;
    require(
        sample_count >= 2,
        "WAV duration must produce at least two samples",
    )
    .map_err(invalid)?;
    let bytes = sample_count * 2;
    writer.write_all(b"RIFF")?;
    writer.write_all(&(36 + bytes).to_le_bytes())?;
    writer.write_all(b"WAVEfmt ")?;
    writer.write_all(&16_u32.to_le_bytes())?;
    writer.write_all(&1_u16.to_le_bytes())?;
    writer.write_all(&1_u16.to_le_bytes())?;
    writer.write_all(&sample_rate.to_le_bytes())?;
    writer.write_all(&(sample_rate * 2).to_le_bytes())?;
    writer.write_all(&2_u16.to_le_bytes())?;
    writer.write_all(&16_u16.to_le_bytes())?;
    writer.write_all(b"data")?;
    writer.write_all(&bytes.to_le_bytes())?;
    let fade_samples = (sample_rate as f64 * 0.01)
        .round()
        .min((sample_count - 1) as f64 / 2.0)
        .max(1.0);
    let mut block = [0.0; 256];
    let mut offset = 0_u32;
    while offset < sample_count {
        let count = ((sample_count - offset) as usize).min(block.len());
        oscillator.fill(&mut block[..count]);
        for (index, sample) in block[..count].iter().enumerate() {
            let frame = offset + index as u32;
            let ramp = (frame.min(sample_count - 1 - frame) as f64 / fade_samples).min(1.0);
            let envelope = 0.5 - 0.5 * (std::f64::consts::PI * ramp).cos();
            let pcm = (*sample as f64 * envelope * i16::MAX as f64).round() as i16;
            writer.write_all(&pcm.to_le_bytes())?;
        }
        offset += count as u32;
    }
    Ok(())
}
