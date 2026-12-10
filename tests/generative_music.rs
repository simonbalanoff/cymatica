use cymatica::music::{self, Mood, Pattern, SECTORS, Settings, Transport};
use cymatica::sand::{Pit, Program, Synth, Voice, write_world_at};

fn world() -> Program {
    let mut program = Program::default();
    for i in 0..3 {
        let mut pit = Pit::new(42 + i as u64);
        pit.frequency = 110.0 + i as f64 * 55.0;
        pit.set_amount(0.6);
        for _ in 0..100 {
            pit.step(0.04);
        }
        program.voices[i] = pit.voice();
        program.patterns[i] = Pattern::from_grains(&pit.grains, i as f64 * 21.0);
    }
    program
}

#[test]
fn rotated_sand_changes_the_phrase_at_the_same_playhead_position() {
    let mut pattern = Pattern::default();
    pattern.density[0] = 1.0;
    pattern.radius[0] = 0.8;
    let settings = Settings::default();
    let position = Transport::default();
    let note = music::event(pattern, 110.0, settings, position, 0, 0).unwrap();
    assert!(note.strength > 0.0);
    pattern.rotation = 90.0;
    assert!(music::event(pattern, 110.0, settings, position, 0, 0).is_none());
    assert!(music::event(pattern, 110.0, settings, position, 0, 8).is_some());
    let mut empty = pattern;
    empty.density.fill(0.0);
    assert!(music::event(empty, 110.0, settings, position, 0, 8).is_none());
}

#[test]
fn moods_share_a_scale_and_a_repeated_motif_evolves_over_long_phrases() {
    let pattern = Pattern {
        density: [1.0; SECTORS],
        radius: [0.65; SECTORS],
        rotation: 0.0,
    };
    for mood in [Mood::Floating, Mood::Warm, Mood::Dark] {
        let settings = Settings {
            mood,
            ..Settings::default()
        };
        let mut notes = Vec::new();
        for chapter in 0..20 {
            for step in 0..32 {
                let position = Transport {
                    beat: step as f64 / 2.0,
                    evolved: chapter as f64 * 32.0,
                };
                let note = music::event(pattern, 130.81, settings, position, 0, step).unwrap();
                assert!(mood.scale().contains(&(note.midi - 38).rem_euclid(12)));
                assert!(note.seconds > 0.0 && note.strength > 0.0 && note.strength <= 1.0);
                notes.push(note.midi);
            }
        }
        assert_ne!(&notes[..32], &notes[32..64]);
        let original = (0..32)
            .map(|s| music::event(pattern, 110.0, settings, Transport::default(), 0, s))
            .collect::<Vec<_>>();
        let repeated = (32..64)
            .map(|s| {
                music::event(
                    pattern,
                    110.0,
                    settings,
                    Transport {
                        beat: 16.0,
                        evolved: 0.0,
                    },
                    0,
                    s,
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(original, repeated);
    }
}

#[test]
fn zero_evolution_holds_harmony_and_rotation_while_the_playhead_keeps_moving() {
    let mut position = Transport {
        beat: 42.0,
        evolved: 53.0,
    };
    let settings = Settings {
        pace: 60.0,
        evolution: 0.0,
        ..Settings::default()
    };
    let angle = music::rotation(30.0, position, 1);
    position.advance(20.0, settings);
    assert_eq!(position.evolved, 53.0);
    assert_eq!(position.beat, 62.0);
    assert_eq!(angle, music::rotation(30.0, position, 1));
    assert_ne!(music::scan_turn(position, 0), music::scan_turn(position, 1));
    position.advance(
        20.0,
        Settings {
            evolution: 1.0,
            ..settings
        },
    );
    assert_ne!(angle, music::rotation(30.0, position, 1));
}

#[test]
fn audio_clock_respects_pace_changes_pause_and_live_program_updates() {
    let mut program = world();
    program.settings.pace = 60.0;
    let mut synth = Synth::new(8000).unwrap();
    synth.set_program(program).unwrap();
    for _ in 0..8000 {
        synth.next_frame(true, 0.2, true);
    }
    assert!((synth.transport().beat - 1.0).abs() < 1e-9);
    program.settings.pace = 120.0;
    synth.set_program(program).unwrap();
    assert!((synth.transport().beat - 1.0).abs() < 1e-9);
    for _ in 0..8000 {
        synth.next_frame(true, 0.2, true);
    }
    assert!((synth.transport().beat - 3.0).abs() < 1e-9);
    let position = synth.transport();
    for _ in 0..16000 {
        synth.next_frame(false, 0.2, true);
    }
    assert_eq!(position, synth.transport());
    assert!(
        synth
            .next_frame(false, 0.2, true)
            .iter()
            .all(|v| v.abs() < 1e-9)
    );
}

#[test]
fn generated_audio_changes_over_time_and_rotation_changes_the_render() {
    let mut program = world();
    program.settings.evolution = 0.0;
    let mut synth = Synth::new(8000).unwrap();
    synth.set_program(program).unwrap();
    let samples: Vec<_> = (0..64000)
        .map(|_| synth.next_frame(true, 0.3, true)[0])
        .collect();
    let energy =
        |slice: &[f32]| slice.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / slice.len() as f64;
    assert!(
        energy(&samples) > 1e-6,
        "The sparse opening should still be audible"
    );
    assert!((energy(&samples[8000..16000]) - energy(&samples[32000..40000])).abs() > 1e-6);
    assert!(samples.windows(2).all(|p| (p[1] - p[0]).abs() < 0.2));
    let mut first = Vec::new();
    let mut rotated = Vec::new();
    write_world_at(&mut first, program, 2.0, 0.2, true, Transport::default()).unwrap();
    for p in &mut program.patterns {
        p.rotation = (p.rotation + 67.0) % 360.0;
    }
    write_world_at(&mut rotated, program, 2.0, 0.2, true, Transport::default()).unwrap();
    assert_ne!(first, rotated);
    let mut later = Vec::new();
    write_world_at(
        &mut later,
        program,
        2.0,
        0.2,
        true,
        Transport {
            beat: 128.0,
            evolved: 128.0,
        },
    )
    .unwrap();
    assert_ne!(rotated, later);
}

#[test]
fn invalid_patterns_and_transport_are_rejected_before_rendering() {
    let mut program = world();
    program.patterns[0].density[2] = f64::NAN;
    let mut bytes = Vec::new();
    assert!(write_world_at(&mut bytes, program, 1.0, 0.2, false, Transport::default()).is_err());
    assert!(bytes.is_empty());
    program = world();
    assert!(
        write_world_at(
            &mut bytes,
            program,
            1.0,
            0.2,
            false,
            Transport {
                beat: -1.0,
                evolved: 0.0
            }
        )
        .is_err()
    );
    program.settings.pace = f64::INFINITY;
    assert!(program.validate().is_err());
    let mut synth = Synth::new(8000).unwrap();
    assert!(
        synth
            .seek(Transport {
                beat: 0.0,
                evolved: f64::NAN
            })
            .is_err()
    );
}

#[test]
fn active_layers_mix_and_muting_ramps_down_existing_notes() {
    let mut program = world();
    program.voices[0].pan = -1.0;
    program.voices[1] = Voice::default();
    program.voices[2] = Voice::default();
    let mut synth = Synth::new(48000).unwrap();
    synth.set_program(program).unwrap();
    let mut left = 0.0;
    for _ in 0..48000 {
        left += synth.next_frame(true, 0.2, false)[0].abs();
    }
    assert!(left > 10.0);
    program.voices[0].level = 0.0;
    synth.set_program(program).unwrap();
    for _ in 0..48000 {
        synth.next_frame(true, 0.2, false);
    }
    assert!(
        synth
            .next_frame(true, 0.2, false)
            .iter()
            .all(|v| v.abs() < 1e-9)
    );
}
