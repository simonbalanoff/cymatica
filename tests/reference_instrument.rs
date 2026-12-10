use cymatica::grid::{Diffusion, ModalGrid};
use cymatica::instrument::{Catalog, Drawing};
use cymatica::inverse::{Search, solve};
use cymatica::plate::{Plate, Source};
use cymatica::soundscape::{Program, Synth, write_soundscape};

#[test]
fn continuous_brush_handles_fast_strokes_erasing_and_empty_targets() {
    let mut drawing = Drawing::new(64).unwrap();
    assert!(drawing.grid().is_err());
    drawing
        .stroke([0.1, 0.1], [0.9, 0.9], 0.025, false)
        .unwrap();
    for index in 7..57 {
        assert!(drawing.values()[index * 64 + index] > 0.99);
    }
    assert!(drawing.values().iter().all(|v| (0.0..=1.0).contains(v)));
    drawing.stroke([0.0, 0.0], [1.0, 1.0], 0.08, true).unwrap();
    assert!(drawing.grid().is_err());
    assert!(
        drawing
            .stroke([f64::NAN, 0.1], [0.2, 0.3], 0.025, false)
            .is_err()
    );
}

#[test]
fn cached_live_search_matches_the_offline_physics_solver() {
    let model = ModalGrid::new(Plate::reference(), 4, 32, 32).unwrap();
    let source = Source::reference();
    let diffusion = Diffusion::reference();
    let search = Search::reference();
    let catalog = Catalog::new(&model, source, diffusion, search).unwrap();
    let mut drawing = Drawing::new(32).unwrap();
    drawing
        .stroke([0.1, 0.25], [0.9, 0.75], 0.03, false)
        .unwrap();
    let target = drawing.grid().unwrap();
    let live = catalog.match_target(&target).unwrap();
    let offline = solve(&model, &target, &[source], diffusion, search).unwrap();
    assert_eq!(live.best.frequency_hz, offline.best.frequency_hz);
    assert!((live.best.loss - offline.best.loss).abs() < 1e-14);
    assert_eq!(live.candidates, offline.ranking.len());
    assert!((live.uniform_loss - offline.uniform_loss).abs() < 1e-14);
}

fn spectral_amplitude(samples: &[f32], frequency: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (index, &sample) in samples.iter().enumerate() {
        let phase = std::f64::consts::TAU * frequency * index as f64 / 48000.0;
        re += sample as f64 * phase.cos();
        im += sample as f64 * phase.sin();
    }
    2.0 * re.hypot(im) / samples.len() as f64
}

#[test]
fn sequence_uses_the_sample_clock_and_transitions_without_steps() {
    let program = Program::new(&[110.0, 220.0], true, 1.0).unwrap();
    let mut synth = Synth::new(48000).unwrap();
    synth.set_program(program).unwrap();
    let samples: Vec<f32> = (0..96000)
        .map(|_| synth.next_frame(true, 0.2, false)[0])
        .collect();
    assert_eq!(synth.frame(), 96000);
    assert!((spectral_amplitude(&samples[12000..24000], 110.0) - 0.2).abs() < 0.001);
    assert!(spectral_amplitude(&samples[12000..24000], 220.0) < 0.003);
    assert!((spectral_amplitude(&samples[60000..72000], 220.0) - 0.2).abs() < 0.001);
    assert!(samples.windows(2).all(|w| (w[1] - w[0]).abs() < 0.02));
    assert!(samples.iter().all(|v| v.is_finite() && v.abs() < 0.29));
    for _ in 0..24000 {
        synth.next_frame(false, 0.2, false);
    }
    assert_eq!(synth.frame(), 96000);
    assert!(synth.next_frame(false, 0.2, false)[0].abs() < 1e-9);
}

#[test]
fn artistic_delay_is_separate_and_stereo() {
    let program = Program::new(&[173.0], false, 1.0).unwrap();
    let mut dry = Synth::new(48000).unwrap();
    let mut wet = Synth::new(48000).unwrap();
    dry.set_program(program).unwrap();
    wet.set_program(program).unwrap();
    let mut difference = 0.0;
    for _ in 0..48000 {
        let a = dry.next_frame(true, 0.12, false);
        let b = wet.next_frame(true, 0.12, true);
        assert_eq!(a[0], a[1]);
        difference += (b[0] - b[1]).abs() as f64;
        assert!(b.iter().all(|v| v.is_finite() && v.abs() < 0.3));
    }
    assert!(difference > 100.0);
}

#[test]
fn drawing_to_soundscape_roundtrip_exports_one_complete_cycle() {
    let model = ModalGrid::new(Plate::reference(), 4, 32, 32).unwrap();
    let catalog = Catalog::new(
        &model,
        Source::reference(),
        Diffusion::reference(),
        Search::reference(),
    )
    .unwrap();
    let mut drawing = Drawing::new(32).unwrap();
    drawing
        .stroke([0.5, 0.0], [0.5, 1.0], 0.025, false)
        .unwrap();
    let first = catalog.match_target(&drawing.grid().unwrap()).unwrap();
    drawing.clear();
    drawing
        .stroke([0.0, 0.5], [1.0, 0.5], 0.025, false)
        .unwrap();
    let second = catalog.match_target(&drawing.grid().unwrap()).unwrap();
    assert_ne!(first.best.frequency_hz, second.best.frequency_hz);
    let program = Program::new(
        &[first.best.frequency_hz, second.best.frequency_hz],
        true,
        1.0,
    )
    .unwrap();
    let mut bytes = Vec::new();
    write_soundscape(&mut bytes, program, 0.12, true).unwrap();
    assert_eq!(bytes.len(), 44 + 48000 * 2 * 4);
    assert_eq!(u16::from_le_bytes(bytes[22..24].try_into().unwrap()), 2);
    assert_eq!(&bytes[44..48], &[0, 0, 0, 0]);
    assert_eq!(&bytes[bytes.len() - 4..], &[0, 0, 0, 0]);
    let mut again = Vec::new();
    write_soundscape(&mut again, program, 0.12, true).unwrap();
    assert_eq!(bytes, again);
}

#[test]
fn invalid_programs_are_rejected_before_export() {
    assert!(Program::new(&[f64::NAN], false, 1.0).is_err());
    assert!(Program::new(&[220.0; 9], true, 1.0).is_err());
    assert!(Program::new(&[220.0], true, 0.0).is_err());
    let mut bytes = Vec::new();
    assert!(write_soundscape(&mut bytes, Program::silent(), 0.12, false).is_err());
    assert!(bytes.is_empty());
}
