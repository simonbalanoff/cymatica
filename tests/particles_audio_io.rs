use cymatica::audio::{Excitation, write_wav};
use cymatica::grid::Grid;
use cymatica::output::{read_pgm, write_pgm};
use cymatica::particles::Particles;
use std::f64::consts::TAU;

#[test]
fn grid_interpolation_respects_cell_centers_and_edges() {
    let grid = Grid::new(2, 2, vec![1.0, 3.0, 5.0, 7.0]).unwrap();
    assert_eq!(grid.sample([0.0, 0.0]), 1.0);
    assert_eq!(grid.sample([1.0, 1.0]), 7.0);
    assert_eq!(grid.sample([0.5, 0.5]), 4.0);
    assert_eq!(grid.sample([0.25, 0.25]), 1.0);
}

#[test]
fn particle_paths_are_seeded_bounded_and_mass_conserving() {
    let grid = Grid::new(8, 8, vec![0.001; 64]).unwrap();
    let mut a = Particles::uniform(4000, 42).unwrap();
    let mut b = Particles::uniform(4000, 42).unwrap();
    let dt = Particles::maximum_step_s(&grid, [0.3, 0.24]).unwrap();
    assert!(a.step(&grid, [0.3, 0.24], dt * 1.01).is_err());
    for _ in 0..50 {
        a.step(&grid, [0.3, 0.24], dt).unwrap();
        b.step(&grid, [0.3, 0.24], dt).unwrap();
    }
    assert_eq!(a.positions(), b.positions());
    assert!(
        a.positions()
            .iter()
            .flatten()
            .all(|v| (0.0..=1.0).contains(v))
    );
    let histogram = a.histogram(8, 8).unwrap();
    assert!((histogram.values().iter().sum::<f64>() - 1.0).abs() < 1e-12);
    let mean = a.positions().iter().map(|v| v[0]).sum::<f64>() / 4000.0;
    assert!((mean - 0.5).abs() < 0.02);
}

#[test]
fn variable_diffusion_accumulates_without_invented_drift() {
    let grid = Grid::new(2, 2, vec![1.0, 4.0, 1.0, 4.0]).unwrap();
    let mut particles = Particles::uniform(6000, 71).unwrap();
    let dt = 0.001;
    for _ in 0..2000 {
        particles.step(&grid, [1.0, 1.0], dt).unwrap();
    }
    let left_fraction = particles.positions().iter().filter(|p| p[0] < 0.5).count() as f64 / 6000.0;
    let expected = (0.25 + 2.5_f64.ln() / 6.0) / (0.25 + 4.0_f64.ln() / 6.0 + 0.0625);
    assert!(
        (left_fraction - expected).abs() < 0.04,
        "observed {left_fraction}, continuum equilibrium {expected}"
    );
}

#[test]
fn oscillator_is_block_continuous_with_correct_spectrum() {
    let mut oscillator = Excitation::new(1000.0, 48000, 0.2).unwrap();
    let mut samples = vec![0.0; 4800];
    oscillator.fill(&mut samples[..117]);
    oscillator.fill(&mut samples[117..]);
    for (i, &sample) in samples.iter().enumerate() {
        assert!((sample as f64 - 0.2 * (TAU * 1000.0 * i as f64 / 48000.0).sin()).abs() < 1e-7);
    }
    let amplitude = |frequency: f64| {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &sample) in samples.iter().enumerate() {
            let phase = TAU * frequency * i as f64 / 48000.0;
            re += sample as f64 * phase.cos();
            im += sample as f64 * phase.sin();
        }
        2.0 * re.hypot(im) / samples.len() as f64
    };
    assert!((amplitude(1000.0) - 0.2).abs() < 1e-7);
    assert!(amplitude(900.0) < 1e-7);
}

#[test]
fn wav_has_valid_pcm_header_length_and_fades() {
    let mut bytes = Vec::new();
    write_wav(&mut bytes, 1000.0, 48000, 0.1, 0.2).unwrap();
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..16], b"WAVEfmt ");
    assert_eq!(&bytes[36..40], b"data");
    assert_eq!(
        u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize + 8,
        bytes.len()
    );
    assert_eq!(bytes.len(), 44 + 4800 * 2);
    assert_eq!(&bytes[44..46], &[0, 0]);
    assert_eq!(&bytes[bytes.len() - 2..], &[0, 0]);
    for sample in bytes[44..].chunks_exact(2) {
        assert!(i16::from_le_bytes(sample.try_into().unwrap()).abs() <= 6554);
    }
}

#[test]
fn audio_rejects_aliasing_and_invalid_duration() {
    assert!(Excitation::new(24000.0, 48000, 0.2).is_err());
    assert!(Excitation::new(1000.0, 48000, 2.0).is_err());
    assert!(Excitation::new(1000.0, 0, 0.2).is_err());
    let mut bytes = Vec::new();
    assert!(write_wav(&mut bytes, 1000.0, 48000, f64::NAN, 0.2).is_err());
    assert!(bytes.is_empty());
}

#[test]
fn pgm_import_handles_comments_and_roundtrips_density() {
    let grid = read_pgm("P2 # density\n2 2\n255\n0 255 # bright means sand\n128 0\n").unwrap();
    let mut bytes = Vec::new();
    write_pgm(&mut bytes, &grid).unwrap();
    let roundtrip = read_pgm(std::str::from_utf8(&bytes).unwrap()).unwrap();
    for (a, b) in grid.values().iter().zip(roundtrip.values()) {
        assert!((a - b).abs() < 1e-5);
    }
    assert!(read_pgm("P2 2 2 255 0 0 0 0").is_err());
    assert!(read_pgm("P5 2 2 255 1 2 3 4").is_err());
    assert!(read_pgm("P2 2 2 255 1 2 3 256").is_err());
    assert!(read_pgm("P2 2 2 255 1 2 3").is_err());
}
