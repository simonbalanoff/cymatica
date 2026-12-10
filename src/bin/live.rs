#[path = "live/audio_device.rs"]
mod audio_device;
#[path = "live/skin.rs"]
mod skin;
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
    let size = if smoke.is_some() {
        std::env::args()
            .find_map(|arg| {
                arg.strip_prefix("--smoke-size=")
                    .and_then(|value| value.split_once('x'))
                    .and_then(|(w, h)| Some([w.parse::<f32>().ok()?, h.parse::<f32>().ok()?]))
            })
            .filter(|size| {
                (1040.0..=2400.0).contains(&size[0]) && (760.0..=1600.0).contains(&size[1])
            })
            .unwrap_or([1320.0, 880.0])
    } else {
        [1320.0, 880.0]
    };
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_min_inner_size([1040.0, 760.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Cymatica · Worlds from sand",
        options,
        Box::new(move |creation| Ok(Box::new(workspace::Workspace::new(creation, smoke)))),
    )
}
