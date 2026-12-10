use cymatica::audio::Excitation;
use cymatica::grid::{Diffusion, ModalGrid};
use cymatica::inverse::{Search, solve};
use cymatica::particles::Particles;
use cymatica::plate::{Plate, Source};
use std::hint::black_box;
use std::time::Instant;

fn measure(name: &str, mut workload: impl FnMut()) {
    workload();
    let mut times = Vec::new();
    for _ in 0..11 {
        let start = Instant::now();
        workload();
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    println!(
        "{{\"workload\":\"{name}\",\"median_ms\":{:.6},\"p95_ms\":{:.6},\"samples\":11,\"warmups\":1}}",
        times[5], times[10]
    );
}

fn main() {
    println!(
        "{{\"version\":\"{}\",\"os\":\"{}\",\"arch\":\"{}\",\"profile\":\"bench\",\"modal_order\":8,\"grid\":[64,64],\"seed\":42}}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let model = ModalGrid::new(Plate::reference(), 8, 64, 64).unwrap();
    let diffusion = Diffusion::reference();
    let sources = [Source::reference()];
    let frequency = model.plate().mode(2, 3).unwrap().frequency_hz();
    let field = model.field(frequency, &sources, diffusion).unwrap();
    measure("field_64_modes_4096_cells", || {
        black_box(
            model
                .field(black_box(frequency), &sources, diffusion)
                .unwrap(),
        );
    });
    let search = Search::reference();
    println!(
        "{{\"search_candidates\":{}}}",
        search.candidates(&model).unwrap().len()
    );
    measure("inverse_default_candidate_sweep", || {
        black_box(solve(&model, &field.equilibrium, &sources, diffusion, search).unwrap());
    });
    let mut particles = Particles::uniform(12000, 42).unwrap();
    let dt = Particles::maximum_step_s(&field.diffusivity_m2_s, [0.3, 0.24])
        .unwrap()
        .min(1.0 / 240.0);
    measure("particles_12000_one_step", || {
        particles
            .step(black_box(&field.diffusivity_m2_s), [0.3, 0.24], dt)
            .unwrap();
    });
    let mut oscillator = Excitation::new(frequency, 48000, 0.2).unwrap();
    let mut block = [0.0; 256];
    measure("audio_256_frames", || {
        oscillator.fill(black_box(&mut block));
        black_box(&block);
    });
}
