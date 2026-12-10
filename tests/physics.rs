use cymatica::grid::{Diffusion, Grid, ModalGrid};
use cymatica::inverse::{Search, hellinger_squared, solve};
use cymatica::plate::{Plate, Source, modal_response};
use std::f64::consts::{PI, TAU};

fn close(a: f64, b: f64, tolerance: f64) {
    assert!((a - b).abs() <= tolerance, "{a} != {b} within {tolerance}");
}

#[test]
fn dimensionless_plate_has_independently_known_frequency() {
    let plate = Plate::new([1.0, 1.0, 0.01], 12.0, 1.0, 0.0, 0.01).unwrap();
    close(plate.mode(1, 1).unwrap().frequency_hz(), PI * 0.01, 1e-14);
    close(plate.mode(2, 1).unwrap().frequency_hz(), PI * 0.025, 1e-14);
    close(plate.modal_mass(), 0.0025, 1e-15);
}

#[test]
fn material_geometry_and_thickness_follow_plate_scaling() {
    let frequency = |dimensions, e, rho| {
        Plate::new(dimensions, e, rho, 0.33, 0.01)
            .unwrap()
            .mode(2, 3)
            .unwrap()
            .frequency_hz()
    };
    let baseline = frequency([0.3, 0.24, 0.001], 69e9, 2700.0);
    close(
        frequency([0.6, 0.48, 0.001], 69e9, 2700.0) / baseline,
        0.25,
        1e-14,
    );
    close(
        frequency([0.3, 0.24, 0.002], 69e9, 2700.0) / baseline,
        2.0,
        1e-14,
    );
    close(
        frequency([0.3, 0.24, 0.001], 276e9, 2700.0) / baseline,
        2.0,
        1e-14,
    );
    close(
        frequency([0.3, 0.24, 0.001], 69e9, 10800.0) / baseline,
        0.5,
        1e-14,
    );
}

#[test]
fn sine_modes_satisfy_edges_nodes_and_discrete_orthogonality() {
    let plate = Plate::reference();
    let mode = plate.mode(3, 2).unwrap();
    for t in [0.0, 0.13, 0.5, 0.89, 1.0] {
        for p in [
            [0.0, t],
            [1.0, t],
            [t, 0.0],
            [t, 1.0],
            [1.0 / 3.0, t],
            [t, 0.5],
        ] {
            close(mode.shape(p), 0.0, 2e-15);
        }
    }
    let other = plate.mode(2, 3).unwrap();
    let mut product = 0.0;
    let mut square = 0.0;
    for y in 0..64 {
        for x in 0..64 {
            let p = [(x as f64 + 0.5) / 64.0, (y as f64 + 0.5) / 64.0];
            product += mode.shape(p) * other.shape(p);
            square += mode.shape(p).powi(2);
        }
    }
    close(product / 4096.0, 0.0, 1e-15);
    close(square / 4096.0, 0.25, 1e-14);
}

#[test]
fn finite_difference_biharmonic_eigenvalue_converges_quadratically() {
    let plate = Plate::reference();
    let mode = plate.mode(2, 3).unwrap();
    let [a, b, h] = plate.dimensions();
    let exact = plate.density() * h * mode.omega.powi(2) / plate.rigidity();
    let error = |cells: f64| {
        let dx = a / cells;
        let dy = b / cells;
        let lambda = 4.0 * (PI * 2.0 / (2.0 * cells)).sin().powi(2) / dx.powi(2)
            + 4.0 * (PI * 3.0 / (2.0 * cells)).sin().powi(2) / dy.powi(2);
        (lambda.powi(2) - exact).abs() / exact
    };
    assert!(error(128.0) < 0.001);
    assert!(error(64.0) / error(128.0) > 3.9);
}

#[test]
fn resonance_amplitude_and_phase_match_single_oscillator() {
    let plate = Plate::reference();
    let mode = plate.mode(1, 1).unwrap();
    let source = Source::new([0.5, 0.5], 0.1, 0.0).unwrap();
    let response = modal_response(&plate, &[mode], mode.frequency_hz(), &[source]).unwrap()[0];
    close(response.re, 0.0, 1e-18);
    let expected = -0.1 / (2.0 * plate.modal_mass() * plate.damping_ratio() * mode.omega.powi(2));
    close(response.im, expected, expected.abs() * 1e-12);
}

#[test]
fn modal_response_satisfies_complex_force_balance_off_resonance() {
    let plate = Plate::reference();
    let modes = plate.modes(4).unwrap();
    let source = Source::new([0.29, 0.61], 0.2, 0.7).unwrap();
    let omega = TAU * 323.7;
    let response = modal_response(&plate, &modes, 323.7, &[source]).unwrap();
    for (mode, q) in modes.iter().zip(response) {
        let real = plate.modal_mass() * (mode.omega.powi(2) - omega.powi(2));
        let imag = 2.0 * plate.modal_mass() * plate.damping_ratio() * mode.omega * omega;
        close(
            real * q.re - imag * q.im,
            0.2 * mode.shape(source.position()) * 0.7_f64.cos(),
            1e-14,
        );
        close(
            real * q.im + imag * q.re,
            0.2 * mode.shape(source.position()) * 0.7_f64.sin(),
            1e-14,
        );
    }
}

#[test]
fn coherent_sources_cancel_and_nodal_actuation_cannot_excite_mode() {
    let plate = Plate::reference();
    let modes = plate.modes(4).unwrap();
    let a = Source::new([0.37, 0.43], 0.1, 0.0).unwrap();
    let b = Source::new([0.37, 0.43], 0.1, PI).unwrap();
    for q in modal_response(&plate, &modes, 300.0, &[a, b]).unwrap() {
        assert!(q.norm_squared() < 1e-35);
    }
    let mode = plate.mode(2, 1).unwrap();
    let node = Source::new([0.5, 0.4], 1.0, 0.0).unwrap();
    assert!(
        modal_response(&plate, &[mode], mode.frequency_hz(), &[node]).unwrap()[0].norm_squared()
            < 1e-32
    );
}

#[test]
fn displacement_is_linear_and_diffusivity_quadratic_in_force() {
    let model = ModalGrid::new(Plate::reference(), 4, 32, 32).unwrap();
    let diffusion = Diffusion::reference();
    let a = model
        .field(
            200.0,
            &[Source::new([0.37, 0.43], 0.1, 0.0).unwrap()],
            diffusion,
        )
        .unwrap();
    let b = model
        .field(
            200.0,
            &[Source::new([0.37, 0.43], 0.2, 0.0).unwrap()],
            diffusion,
        )
        .unwrap();
    for (x, y) in a
        .displacement_rms_m
        .values()
        .iter()
        .zip(b.displacement_rms_m.values())
    {
        close(*y, 2.0 * x, 1e-16);
    }
    for (x, y) in a
        .diffusivity_m2_s
        .values()
        .iter()
        .zip(b.diffusivity_m2_s.values())
    {
        close(
            y - diffusion.floor_m2_s(),
            4.0 * (x - diffusion.floor_m2_s()),
            1e-16,
        );
    }
    close(a.equilibrium.values().iter().sum(), 1.0, 1e-13);
}

#[test]
fn no_drive_predicts_uniform_density() {
    let model = ModalGrid::new(Plate::reference(), 4, 32, 32).unwrap();
    let field = model
        .field(
            300.0,
            &[Source::new([0.5, 0.5], 0.0, 0.0).unwrap()],
            Diffusion::reference(),
        )
        .unwrap();
    for &value in field.equilibrium.values() {
        close(value, 1.0 / 1024.0, 1e-15);
    }
}

#[test]
fn adding_high_modes_converges_for_low_frequency_response() {
    let plate = Plate::reference();
    let a = ModalGrid::new(plate, 8, 64, 64)
        .unwrap()
        .field(200.0, &[Source::reference()], Diffusion::reference())
        .unwrap();
    let b = ModalGrid::new(plate, 12, 64, 64)
        .unwrap()
        .field(200.0, &[Source::reference()], Diffusion::reference())
        .unwrap();
    let error: f64 = a
        .displacement_rms_m
        .values()
        .iter()
        .zip(b.displacement_rms_m.values())
        .map(|(x, y)| (x - y).powi(2))
        .sum();
    let energy: f64 = b.displacement_rms_m.values().iter().map(|v| v * v).sum();
    assert!((error / energy).sqrt() < 0.01);
}

#[test]
fn hellinger_loss_checks_coverage_and_spurious_density() {
    let a = Grid::new(2, 2, vec![1.0, 0.0, 0.0, 0.0]).unwrap();
    let b = Grid::new(2, 2, vec![0.0, 1.0, 0.0, 0.0]).unwrap();
    let c = Grid::new(2, 2, vec![1.0, 1.0, 0.0, 0.0]).unwrap();
    close(hellinger_squared(&a, &a).unwrap(), 0.0, 1e-15);
    close(hellinger_squared(&a, &b).unwrap(), 1.0, 1e-15);
    close(
        hellinger_squared(&a, &c).unwrap(),
        1.0 - 0.5_f64.sqrt(),
        1e-15,
    );
    assert!(Grid::new(2, 2, vec![0.0; 4]).unwrap().normalized().is_err());
}

#[test]
fn inverse_recovers_synthetic_excitation_and_reports_all_candidates() {
    let model = ModalGrid::new(Plate::reference(), 4, 32, 32).unwrap();
    let frequency = model.plate().mode(2, 3).unwrap().frequency_hz();
    let diffusion = Diffusion::reference();
    let sources = [Source::reference()];
    let target = model
        .field(frequency, &sources, diffusion)
        .unwrap()
        .equilibrium;
    let search = Search::reference();
    let solution = solve(&model, &target, &sources, diffusion, search).unwrap();
    close(solution.best.frequency_hz, frequency, 1e-10);
    assert!(solution.best.loss < 1e-20);
    assert!(solution.uniform_loss > 0.01);
    assert_eq!(
        solution.ranking.len(),
        search.candidates(&model).unwrap().len()
    );
    assert!(solution.ranking.windows(2).all(|w| w[0].loss <= w[1].loss));
}

#[test]
fn unreachable_asymmetric_target_retains_residual() {
    let model = ModalGrid::new(Plate::reference(), 4, 32, 32).unwrap();
    let target = Grid::new(
        32,
        32,
        (0..1024).map(|i| if i < 8 { 1.0 } else { 0.0 }).collect(),
    )
    .unwrap();
    let solution = solve(
        &model,
        &target,
        &[Source::reference()],
        Diffusion::reference(),
        Search::reference(),
    )
    .unwrap();
    assert!(solution.best.loss > 0.5);
}

#[test]
fn reject_nonphysical_and_underresolved_inputs() {
    assert!(Plate::new([0.3, 0.3, 0.1], 69e9, 2700.0, 0.33, 0.01).is_err());
    assert!(Plate::new([0.3, 0.3, 0.001], f64::NAN, 2700.0, 0.33, 0.01).is_err());
    assert!(Plate::new([0.3, 0.3, 0.001], 69e9, 2700.0, 0.5, 0.01).is_err());
    assert!(Plate::reference().mode(0, 1).is_err());
    assert!(ModalGrid::new(Plate::reference(), 8, 16, 16).is_err());
    assert!(Source::new([-0.1, 0.5], 1.0, 0.0).is_err());
    assert!(Diffusion::new(0.0, 1.0).is_err());
    let model = ModalGrid::new(Plate::reference(), 2, 8, 8).unwrap();
    assert!(
        model
            .field(
                f64::INFINITY,
                &[Source::reference()],
                Diffusion::reference()
            )
            .is_err()
    );
    assert!(
        Search {
            minimum_hz: 100.0,
            maximum_hz: 40.0,
            uniform_samples: 10
        }
        .candidates(&model)
        .is_err()
    );
}
