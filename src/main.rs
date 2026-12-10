use cymatica::audio::{Excitation, write_wav};
use cymatica::grid::{Diffusion, Grid, ModalGrid};
use cymatica::inverse::{Search, Solution, hellinger_squared, solve};
use cymatica::output::{comparison_svg, read_pgm, write_pgm};
use cymatica::particles::Particles;
use cymatica::plate::{Plate, Source};
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

fn main() {
    if let Err(error) = run() {
        eprintln!("cymatica: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let plate = Plate::reference();
    let source = Source::reference();
    let diffusion = Diffusion::reference();
    match args.first().map(String::as_str) {
        None | Some("help" | "--help" | "-h") if args.len() <= 1 => {
            println!(
                "Cymatica reference engine\n\n  cymatica modes [order]\n  cymatica demo <new-output-directory>\n  cymatica forward <frequency-hz> <new-output-directory>\n  cymatica solve <target.pgm> <new-output-directory>\n\nP2 PGM targets: bright pixels mean desired particle density.\nOutputs are offline research artifacts, not a validated sand simulation."
            );
        }
        Some("modes") if args.len() <= 2 => {
            let order = args.get(1).map(|v| v.parse()).transpose()?.unwrap_or(8);
            println!("m,n,frequency_hz");
            for mode in plate.modes(order)? {
                println!("{},{},{:.9}", mode.m, mode.n, mode.frequency_hz());
            }
        }
        Some("demo") if args.len() == 2 => {
            let model = ModalGrid::new(plate, 8, 64, 64)?;
            let frequency = plate.mode(2, 3)?.frequency_hz();
            let target = model.field(frequency, &[source], diffusion)?.equilibrium;
            let solution = solve(&model, &target, &[source], diffusion, Search::reference())?;
            export(
                &args[1],
                &model,
                &target,
                solution.best.frequency_hz,
                Some(&solution),
                "synthetic_same_model",
            )?;
        }
        Some("forward") if args.len() == 3 => {
            let frequency = args[1].parse()?;
            let model = ModalGrid::new(plate, 8, 64, 64)?;
            let target = model.field(frequency, &[source], diffusion)?.equilibrium;
            export(
                &args[2],
                &model,
                &target,
                frequency,
                None,
                "forward_self_reference",
            )?;
        }
        Some("solve") if args.len() == 3 => {
            let metadata = fs::metadata(&args[1])?;
            if metadata.len() > 16 * 1024 * 1024 {
                return Err("Target file exceeds 16 MiB".into());
            }
            let target = read_pgm(&fs::read_to_string(&args[1])?)?;
            let model = ModalGrid::new(plate, 8, target.width(), target.height())?;
            let solution = solve(&model, &target, &[source], diffusion, Search::reference())?;
            export(
                &args[2],
                &model,
                &target,
                solution.best.frequency_hz,
                Some(&solution),
                "imported_density",
            )?;
        }
        _ => return Err("Invalid command or arguments; run cymatica --help".into()),
    }
    Ok(())
}

fn export(
    directory: &str,
    model: &ModalGrid,
    target: &Grid,
    frequency: f64,
    solution: Option<&Solution>,
    target_kind: &str,
) -> Result<(), Box<dyn Error>> {
    Excitation::new(frequency, 48000, 0.2)?;
    let path = Path::new(directory);
    if path.exists() {
        return Err("Output directory already exists; choose a new directory".into());
    }
    let source = Source::reference();
    let diffusion = Diffusion::reference();
    let field = model.field(frequency, &[source], diffusion)?;
    let mut particles = Particles::uniform(12000, 42)?;
    let dimensions = model.plate().dimensions();
    let domain = [dimensions[0], dimensions[1]];
    let dt = Particles::maximum_step_s(&field.diffusivity_m2_s, domain)?.min(1.0 / 240.0);
    let steps = 1200;
    for _ in 0..steps {
        particles.step(&field.diffusivity_m2_s, domain, dt)?;
    }
    let histogram = particles.histogram(target.width(), target.height())?;
    let loss = hellinger_squared(target, &field.equilibrium)?;
    let particle_loss = hellinger_squared(target, &histogram)?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    fs::create_dir(path)?;
    for (name, grid) in [
        ("target.pgm", target),
        ("equilibrium.pgm", &field.equilibrium),
        ("particles.pgm", &histogram),
    ] {
        let mut writer = BufWriter::new(File::create(path.join(name))?);
        write_pgm(&mut writer, grid)?;
        writer.flush()?;
    }
    let mut audio = BufWriter::new(File::create(path.join("excitation.wav"))?);
    write_wav(&mut audio, frequency, 48000, 3.0, 0.2)?;
    audio.flush()?;
    fs::write(
        path.join("comparison.svg"),
        comparison_svg(
            target,
            &field.equilibrium,
            particles.positions(),
            frequency,
            loss,
        ),
    )?;
    if let Some(solution) = solution {
        let mut writer = BufWriter::new(File::create(path.join("candidates.csv"))?);
        writeln!(writer, "frequency_hz,hellinger_squared")?;
        for candidate in &solution.ranking {
            writeln!(
                writer,
                "{:.12},{:.12}",
                candidate.frequency_hz, candidate.loss
            )?;
        }
        writer.flush()?;
    }
    let uniform = Grid::new(
        target.width(),
        target.height(),
        vec![1.0; target.values().len()],
    )?;
    let uniform_loss = hellinger_squared(target, &uniform)?;
    let peak_displacement = field
        .displacement_rms_m
        .values()
        .iter()
        .copied()
        .fold(0.0, f64::max)
        * 2.0_f64.sqrt();
    let candidates = solution.map_or(0, |s| s.ranking.len());
    let search_json = if solution.is_some() {
        "{\"minimum_hz\":40,\"maximum_hz\":2000,\"uniform_samples\":197,\"include_eigenfrequencies\":true}"
    } else {
        "null"
    };
    let plate = model.plate();
    let manifest = format!(
        r#"{{
  "schema_version": 1,
  "engine_version": "{}",
  "target_kind": "{target_kind}",
  "boundary": "simply_supported_all_edges",
  "plate": {{"width_m":{},"height_m":{},"thickness_m":{},"young_modulus_pa":{},"density_kg_m3":{},"poisson_ratio":{},"damping_ratio":{}}},
  "modal_order_per_axis": 8,
  "grid": [{},{}],
  "source": {{"normalized_position":[0.37,0.43],"peak_force_n":0.1,"phase_rad":0}},
  "drive_frequency_hz": {frequency:.12},
  "diffusion": {{"floor_m2_s":{},"velocity_scale_s":{},"calibrated":false}},
  "equilibrium_hellinger_squared": {loss:.12},
  "uniform_hellinger_squared": {uniform_loss:.12},
  "finite_time_particle_hellinger_squared": {particle_loss:.12},
  "maximum_peak_displacement_m": {peak_displacement:.12},
  "peak_displacement_over_thickness": {},
  "search": {search_json},
  "candidates_evaluated": {candidates},
  "particles": {{"count":12000,"seed":42,"steps":{steps},"dt_s":{dt:.15},"duration_s":{}}},
  "audio": {{"sample_rate_hz":48000,"duration_s":3,"monitor_gain":0.2,"fade_s":0.01,"meaning":"normalized_actuator_tone_not_radiated_sound"}},
  "limitations": ["uncalibrated_diffusion","no_grain_collisions_or_air","truncated_modes","no_hardware_validation","finite_candidate_search","finite_time_particles_are_not_equilibrium"]
}}
"#,
        env!("CARGO_PKG_VERSION"),
        dimensions[0],
        dimensions[1],
        dimensions[2],
        plate.young_modulus(),
        plate.density(),
        plate.poisson_ratio(),
        plate.damping_ratio(),
        target.width(),
        target.height(),
        diffusion.floor_m2_s(),
        diffusion.velocity_scale_s(),
        peak_displacement / dimensions[2],
        dt * steps as f64
    );
    fs::write(path.join("run.json"), manifest)?;
    println!(
        "Wrote {directory}/comparison.svg and excitation.wav\nDrive: {frequency:.6} Hz; equilibrium loss: {loss:.6}; uniform baseline: {uniform_loss:.6}\nParticle loss: {particle_loss:.6} after {:.6} simulated seconds ({steps} steps).\nUncalibrated diffusion approximation; see run.json and docs/model.md.",
        dt * steps as f64
    );
    Ok(())
}
