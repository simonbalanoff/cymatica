#[path = "live/audio_device.rs"]
mod audio_device;
#[path = "live/worker.rs"]
mod worker;
#[path = "live/workspace.rs"]
mod workspace;

fn main() -> eframe::Result {
    if std::env::args().nth(1).as_deref() == Some("--audio-check") {
        let controls = audio_device::Controls::new();
        let audio = audio_device::AudioDevice::start(std::sync::Arc::clone(&controls));
        match audio {
            Ok(audio) => {
                std::thread::sleep(std::time::Duration::from_millis(250));
                let callbacks = controls
                    .callbacks
                    .load(std::sync::atomic::Ordering::Relaxed);
                let errors = controls.errors.load(std::sync::atomic::Ordering::Relaxed);
                println!(
                    "Silent audio check: {} · {callbacks} callbacks · {errors} stream errors",
                    audio.description
                );
                if callbacks == 0 || errors > 0 {
                    std::process::exit(1);
                }
            }
            Err(error) => {
                eprintln!("Audio check failed: {error}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let smoke = std::env::args()
        .nth(1)
        .filter(|v| v == "--smoke-test")
        .map(|_| {
            std::env::args()
                .nth(2)
                .unwrap_or_else(|| "output/live-smoke.ppm".into())
        });
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1320.0, 880.0])
            .with_min_inner_size([1040.0, 760.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Cymatica · Draw sound. Hear geometry.",
        options,
        Box::new(move |creation| Ok(Box::new(workspace::Workspace::new(creation, smoke)))),
    )
}
