use crate::music::{Instrument, Mood, Settings, Transport};
use crate::sand::{MAX_GRAINS, MAX_LAYERS, Pit, PitState};
use crate::{Result, require};
use std::io::{self, Read, Write};

#[derive(Clone)]
pub struct Plate {
    pub name: String,
    pub pit: Pit,
    pub color: [u8; 3],
    pub rotation: f64,
    pub pan: f64,
    pub visible: bool,
    pub instrument: Instrument,
}

#[derive(Clone)]
pub struct World {
    pub name: String,
    pub plates: Vec<Plate>,
    pub settings: Settings,
    pub transport: Transport,
    pub gain: f64,
    pub glow: f64,
    pub echo: bool,
    pub selected: usize,
    pub solo: Option<usize>,
}

impl World {
    pub fn validate(&self) -> Result<()> {
        self.settings.validate()?;
        self.transport.validate()?;
        require(
            self.name.len() <= 256
                && !self.name.trim().is_empty()
                && (1..=MAX_LAYERS).contains(&self.plates.len())
                && self.selected < self.plates.len()
                && self.solo.is_none_or(|i| i < self.plates.len())
                && self.gain.is_finite()
                && (0.0..=0.3).contains(&self.gain)
                && self.glow.is_finite()
                && (0.0..=1.0).contains(&self.glow),
            "Invalid saved world",
        )?;
        for plate in &self.plates {
            Pit::restore(plate.pit.state())?;
            require(
                plate.name.len() <= 256
                    && plate.rotation.is_finite()
                    && (0.0..=360.0).contains(&plate.rotation)
                    && plate.pan.is_finite()
                    && (-1.0..=1.0).contains(&plate.pan),
                "Invalid saved plate controls",
            )?;
        }
        Ok(())
    }

    pub fn write(&self, mut writer: impl Write) -> io::Result<()> {
        self.validate().map_err(invalid)?;
        writer.write_all(b"CYMATICA\x01")?;
        string(&mut writer, &self.name)?;
        writer.write_all(&[
            self.plates.len() as u8,
            self.selected as u8,
            self.solo.map_or(255, |i| i as u8),
            self.echo as u8,
            self.settings.mood as u8,
        ])?;
        for v in [
            self.settings.pace,
            self.settings.evolution,
            self.transport.beat,
            self.transport.evolved,
            self.gain,
            self.glow,
        ] {
            number(&mut writer, v)?;
        }
        for plate in &self.plates {
            string(&mut writer, &plate.name)?;
            writer.write_all(&plate.color)?;
            writer.write_all(&[
                plate.visible as u8,
                plate.instrument as u8,
                plate.pit.muted as u8,
            ])?;
            for v in [
                plate.rotation,
                plate.pan,
                plate.pit.frequency,
                plate.pit.volume,
            ] {
                number(&mut writer, v)?;
            }
            let state = plate.pit.state();
            number(&mut writer, state.motion)?;
            writer.write_all(&state.seed.to_le_bytes())?;
            writer.write_all(&(state.grains.len() as u32).to_le_bytes())?;
            for grain in state.grains {
                number(&mut writer, grain[0])?;
                number(&mut writer, grain[1])?;
            }
        }
        Ok(())
    }

    pub fn read(mut reader: impl Read) -> io::Result<Self> {
        let mut magic = [0; 9];
        reader.read_exact(&mut magic)?;
        if &magic != b"CYMATICA\x01" {
            return Err(invalid("Unsupported world file"));
        }
        let name = read_string(&mut reader)?;
        let count = byte(&mut reader)? as usize;
        if !(1..=MAX_LAYERS).contains(&count) {
            return Err(invalid("Invalid plate count"));
        }
        let selected = byte(&mut reader)? as usize;
        let solo = match byte(&mut reader)? {
            255 => None,
            i => Some(i as usize),
        };
        let echo = boolean(&mut reader)?;
        let mood_index = byte(&mut reader)?;
        if mood_index > 2 {
            return Err(invalid("Invalid mood"));
        }
        let settings = Settings {
            mood: Mood::from_index(mood_index as u64),
            pace: read_number(&mut reader)?,
            evolution: read_number(&mut reader)?,
        };
        let transport = Transport {
            beat: read_number(&mut reader)?,
            evolved: read_number(&mut reader)?,
        };
        let gain = read_number(&mut reader)?;
        let glow = read_number(&mut reader)?;
        let mut plates = Vec::with_capacity(count);
        for _ in 0..count {
            let name = read_string(&mut reader)?;
            let mut color = [0; 3];
            reader.read_exact(&mut color)?;
            let visible = boolean(&mut reader)?;
            let kind = byte(&mut reader)?;
            if kind > 3 {
                return Err(invalid("Invalid instrument"));
            }
            let instrument = Instrument::from_index(kind as u64);
            let muted = boolean(&mut reader)?;
            let rotation = read_number(&mut reader)?;
            let pan = read_number(&mut reader)?;
            let frequency = read_number(&mut reader)?;
            let volume = read_number(&mut reader)?;
            let motion = read_number(&mut reader)?;
            let mut seed = [0; 8];
            reader.read_exact(&mut seed)?;
            let mut length = [0; 4];
            reader.read_exact(&mut length)?;
            let length = u32::from_le_bytes(length) as usize;
            if length > MAX_GRAINS {
                return Err(invalid("Too many grains"));
            }
            let mut grains = Vec::with_capacity(length);
            for _ in 0..length {
                grains.push([read_number(&mut reader)?, read_number(&mut reader)?]);
            }
            let pit = Pit::restore(PitState {
                grains,
                frequency,
                volume,
                muted,
                motion,
                seed: u64::from_le_bytes(seed),
            })
            .map_err(invalid)?;
            plates.push(Plate {
                name,
                pit,
                color,
                rotation,
                pan,
                visible,
                instrument,
            });
        }
        let world = Self {
            name,
            plates,
            settings,
            transport,
            gain,
            glow,
            echo,
            selected,
            solo,
        };
        world.validate().map_err(invalid)?;
        if reader.read(&mut [0; 1])? != 0 {
            return Err(invalid("Unexpected data after world"));
        }
        Ok(world)
    }
}

fn invalid(error: impl ToString) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}
fn number(writer: &mut impl Write, value: f64) -> io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}
fn read_number(reader: &mut impl Read) -> io::Result<f64> {
    let mut bytes = [0; 8];
    reader.read_exact(&mut bytes)?;
    Ok(f64::from_le_bytes(bytes))
}
fn byte(reader: &mut impl Read) -> io::Result<u8> {
    let mut b = [0];
    reader.read_exact(&mut b)?;
    Ok(b[0])
}
fn boolean(reader: &mut impl Read) -> io::Result<bool> {
    match byte(reader)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(invalid("Invalid boolean")),
    }
}
fn string(writer: &mut impl Write, value: &str) -> io::Result<()> {
    writer.write_all(&(value.len() as u16).to_le_bytes())?;
    writer.write_all(value.as_bytes())
}
fn read_string(reader: &mut impl Read) -> io::Result<String> {
    let mut bytes = [0; 2];
    reader.read_exact(&mut bytes)?;
    let length = u16::from_le_bytes(bytes) as usize;
    if length > 256 {
        return Err(invalid("World name is too long"));
    }
    let mut string = vec![0; length];
    reader.read_exact(&mut string)?;
    String::from_utf8(string).map_err(invalid)
}
