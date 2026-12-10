use cymatica::music::{self, Instrument, Mood, Pattern, Settings, Transport};
use cymatica::sand::{Pit, Program, Synth, Voice};
use cymatica::world::{Plate, World};

fn world() -> World {
    let plates = Instrument::ALL
        .iter()
        .enumerate()
        .map(|(i, &instrument)| {
            let mut pit = Pit::new(42 + i as u64);
            pit.frequency = 110.0 + i as f64 * 55.0;
            pit.set_amount(0.15);
            for _ in 0..30 {
                pit.step(0.04);
            }
            Plate {
                name: format!("Plate {i} · 雨"),
                pit,
                color: [120, 180, 230],
                rotation: i as f64 * 31.0,
                pan: i as f64 * 0.3 - 0.5,
                visible: i != 2,
                instrument,
            }
        })
        .collect();
    World {
        name: "Tidal garden 🌙".into(),
        plates,
        settings: Settings {
            mood: Mood::Dark,
            pace: 73.0,
            evolution: 0.6,
        },
        transport: Transport {
            beat: 123.5,
            evolved: 81.75,
        },
        gain: 0.2,
        glow: 0.8,
        echo: true,
        selected: 2,
        solo: Some(1),
    }
}

#[test]
fn world_roundtrip_preserves_exact_grains_controls_and_future_randomness() {
    let original = world();
    let mut bytes = Vec::new();
    original.write(&mut bytes).unwrap();
    let mut restored = World::read(bytes.as_slice()).unwrap();
    let mut again = Vec::new();
    restored.write(&mut again).unwrap();
    assert_eq!(bytes, again);
    assert_eq!(original.transport, restored.transport);
    assert_eq!(original.name, restored.name);
    for (mut first, second) in original.plates.into_iter().zip(&mut restored.plates) {
        assert_eq!(first.instrument, second.instrument);
        assert_eq!(first.pit.grains, second.pit.grains);
        assert_eq!(first.pit.voice(), second.pit.voice());
        first.pit.set_amount(0.4);
        second.pit.set_amount(0.4);
        assert_eq!(first.pit.grains, second.pit.grains);
    }
}

#[test]
fn corrupted_worlds_are_rejected_and_invalid_worlds_write_no_bytes() {
    let mut world = world();
    let mut bytes = Vec::new();
    world.write(&mut bytes).unwrap();
    for cut in [0, 8, 12, bytes.len() / 2, bytes.len() - 1] {
        assert!(World::read(&bytes[..cut]).is_err());
    }
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(World::read(extra.as_slice()).is_err());
    let mut broken = bytes.clone();
    broken[8] = 99;
    assert!(World::read(broken.as_slice()).is_err());
    let count_offset = 9 + 2 + world.name.len();
    let mut broken = bytes.clone();
    broken[count_offset] = 255;
    assert!(World::read(broken.as_slice()).is_err());
    world.plates[0].pit.grains[0] = [f64::NAN, 0.5];
    let mut invalid = Vec::new();
    assert!(world.write(&mut invalid).is_err());
    assert!(invalid.is_empty());
    world = self::world();
    world.selected = 99;
    assert!(world.validate().is_err());
    world = self::world();
    world.plates[0].rotation = f64::INFINITY;
    assert!(world.validate().is_err());
}

#[test]
fn arrangement_gives_layers_real_rests_and_returns_them_smoothly() {
    let position = |evolved| Transport {
        beat: evolved,
        evolved,
    };
    assert_eq!(music::section(position(12.0)), "Opening");
    assert_eq!(music::section(position(40.0)), "Gathering");
    assert_eq!(music::section(position(80.0)), "Bloom");
    assert_eq!(music::section(position(110.0)), "Retreat");
    assert_eq!(music::section(position(132.0)), "Stillness");
    assert_eq!(music::arrangement(position(12.0), 2), 0.0);
    assert!(music::arrangement(position(80.0), 2) > 0.7);
    assert_eq!(music::arrangement(position(132.0), 2), 0.0);
    for boundary in [24.0, 56.0, 96.0, 120.0, 144.0] {
        for layer in 0..6 {
            assert!(
                (music::arrangement(position(boundary - 1e-5), layer)
                    - music::arrangement(position(boundary + 1e-5), layer))
                .abs()
                    < 1e-4
            );
        }
    }
    let mut held = position(80.0);
    held.advance(
        300.0,
        Settings {
            evolution: 0.0,
            ..Settings::default()
        },
    );
    assert_eq!(music::section(held), "Bloom");
    assert_eq!(
        music::arrangement(held, 2),
        music::arrangement(position(80.0), 2)
    );
}

fn program(instrument: Instrument) -> Program {
    let mut program = Program {
        settings: Settings {
            pace: 30.0,
            evolution: 0.0,
            ..Settings::default()
        },
        solo: Some(0),
        ..Program::default()
    };
    program.voices[0] = Voice {
        frequency: 220.0,
        level: 1.0,
        ..Voice::default()
    };
    program.patterns[0] = Pattern {
        density: [1.0; 32],
        radius: [0.5; 32],
        rotation: 0.0,
    };
    program.instruments[0] = instrument;
    program
}

fn energy(samples: &[f32]) -> f64 {
    samples.iter().map(|&s| (s as f64).powi(2)).sum::<f64>() / samples.len() as f64
}

#[test]
fn voices_have_distinct_registers_attacks_decays_and_spectra() {
    let mut renders = Vec::new();
    for instrument in Instrument::ALL {
        let mut synth = Synth::new(8000).unwrap();
        synth.set_program(program(instrument)).unwrap();
        let samples: Vec<_> = (0..7800)
            .map(|_| synth.next_frame(true, 0.3, false)[0])
            .collect();
        assert!(samples.iter().all(|v| v.is_finite() && v.abs() < 1.0));
        assert!(
            energy(&samples) > 1e-6,
            "{} must be audible",
            instrument.label()
        );
        let pulse = synth.pulses()[0][0];
        assert_eq!(pulse.instrument, instrument);
        assert!(
            (pulse.frequency
                - match instrument {
                    Instrument::Drone => 110.0,
                    Instrument::Bell => 440.0,
                    _ => 220.0,
                })
            .abs()
                < 0.01
        );
        renders.push(samples);
    }
    assert!(energy(&renders[0][5000..7000]) > energy(&renders[0][500..1500]) * 2.0);
    assert!(energy(&renders[3][500..1500]) > energy(&renders[3][5000..7000]) * 5.0);
    for first in 0..4 {
        for second in first + 1..4 {
            assert_ne!(renders[first], renders[second]);
        }
    }
    let spectral = |samples: &[f32], frequency: f64| {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &sample) in samples.iter().enumerate() {
            let angle = std::f64::consts::TAU * frequency * i as f64 / 8000.0;
            re += sample as f64 * angle.cos();
            im += sample as f64 * angle.sin();
        }
        re.hypot(im) / samples.len() as f64
    };
    assert!(
        spectral(&renders[2][500..3500], 440.0 * 2.756)
            > spectral(&renders[1][500..3500], 440.0 * 2.756) * 5.0
    );
}

#[test]
fn feedback_comes_from_sounding_notes_and_fades_with_mute_and_output() {
    let mut synth = Synth::new(8000).unwrap();
    let mut program = program(Instrument::Bell);
    synth.set_program(program).unwrap();
    for _ in 0..2400 {
        synth.next_frame(true, 0.3, false);
    }
    let pulse = synth.pulses()[0][0];
    assert!(pulse.strength > 0.01 && pulse.age > 0.0 && pulse.duration > 0.0);
    assert!(synth.pulses()[1].iter().all(|p| p.strength == 0.0));
    program.voices[0].level = 0.0;
    synth.set_program(program).unwrap();
    for _ in 0..8000 {
        synth.next_frame(true, 0.3, false);
    }
    assert!(synth.pulses()[0].iter().all(|p| p.strength < 1e-9));
    synth.set_program(self::program(Instrument::Bell)).unwrap();
    for _ in 0..16000 {
        synth.next_frame(true, 0.3, false);
    }
    for _ in 0..8000 {
        synth.next_frame(false, 0.3, false);
    }
    assert!(synth.pulses()[0].iter().all(|p| p.strength < 1e-9));
}

#[test]
fn solo_auditions_a_layer_even_during_its_arrangement_rest() {
    let mut program = program(Instrument::Bell);
    program.voices[2] = program.voices[0];
    program.voices[0] = Voice::default();
    program.patterns[2] = program.patterns[0];
    program.solo = Some(2);
    program.instruments[2] = Instrument::Bell;
    let mut synth = Synth::new(8000).unwrap();
    synth.set_program(program).unwrap();
    for _ in 0..2400 {
        synth.next_frame(true, 0.3, false);
    }
    assert!(synth.pulses()[2].iter().any(|p| p.strength > 0.01));
    program.solo = None;
    synth.set_program(program).unwrap();
    for _ in 0..8000 {
        synth.next_frame(true, 0.3, false);
    }
    assert!(synth.pulses()[2].iter().all(|p| p.strength < 1e-9));
}
