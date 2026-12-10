use cymatica::sand::{MAX_GRAINS, Pit, Program, Synth, Voice, write_world};

#[test]
fn amount_controls_density_and_volume_across_the_full_range() {
    let mut pit = Pit::new(42);
    assert_eq!(pit.voice().level, 0.0);
    let mut previous_level = 0.0;
    for amount in [0.1, 0.25, 0.5, 0.75, 1.0] {
        pit.set_amount(amount);
        assert_eq!(
            pit.grains.len(),
            (amount * MAX_GRAINS as f64).round() as usize
        );
        assert!(pit.voice().level > previous_level);
        previous_level = pit.voice().level;
    }
    let retained = pit.grains[..500].to_vec();
    pit.set_amount(0.1);
    assert_eq!(pit.grains, retained);
    pit.set_amount(0.0);
    assert_eq!(pit.voice().level, 0.0);
    assert!(pit.grains.is_empty());
    pit.set_amount(3.0);
    assert_eq!(pit.grains.len(), MAX_GRAINS);
    pit.set_amount(f64::NAN);
    assert_eq!(pit.grains.len(), MAX_GRAINS);
    pit.muted = true;
    assert_eq!(pit.voice().level, 0.0);
}

#[test]
fn tuning_changes_patterns_and_grains_stay_on_the_circular_plate() {
    let mut first = Pit::new(17);
    first.set_amount(0.5);
    let mut tuned = first.clone();
    tuned.frequency = 440.0;
    let initial = first.grains.clone();
    for _ in 0..120 {
        first.step(1.0 / 60.0);
        tuned.step(1.0 / 60.0);
    }
    assert_ne!(first.grains, initial);
    assert_ne!(first.grains, tuned.grains);
    assert!(
        tuned
            .grains
            .iter()
            .all(|p| (p[0] - 0.5).hypot(p[1] - 0.5) <= 0.480001)
    );
    assert_eq!(tuned.grains.len(), initial.len());
    let mut narrow = first.clone();
    for p in &mut narrow.grains {
        p[0] = 0.5 + (p[0] - 0.5) * 0.05;
        p[1] = 0.5 + (p[1] - 0.5) * 0.05;
    }
    assert!(first.voice().spread > narrow.voice().spread + 0.1);
}

#[test]
fn full_world_stays_bounded_and_exports_deterministically() {
    let mut program = Program::default();
    for (i, voice) in program.voices.iter_mut().enumerate() {
        *voice = Voice {
            frequency: 110.0 + i as f64 * 55.0,
            level: 1.0,
            pan: 0.0,
            spread: 1.0,
            motion: 1.0,
        };
    }
    for pattern in &mut program.patterns {
        pattern.density.fill(1.0);
        pattern.radius.fill(0.5);
    }
    let mut synth = Synth::new(48000).unwrap();
    synth.set_program(program).unwrap();
    for _ in 0..96000 {
        assert!(
            synth
                .next_frame(true, 0.3, true)
                .iter()
                .all(|s| s.is_finite() && s.abs() < 1.0)
        );
    }
    let mut first = Vec::new();
    let mut second = Vec::new();
    write_world(&mut first, program, 1.0, 0.2, true).unwrap();
    write_world(&mut second, program, 1.0, 0.2, true).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.len(), 44 + 48000 * 4);
    assert_eq!(&first[..4], b"RIFF");
    assert_eq!(&first[first.len() - 4..], &[0; 4]);
    program.voices[0].frequency = f64::NAN;
    let mut invalid = Vec::new();
    assert!(write_world(&mut invalid, program, 1.0, 0.2, true).is_err());
    assert!(invalid.is_empty());
}
