use cymatica::grid::{Diffusion, Field, Grid, ModalGrid};
use cymatica::instrument::{Catalog, Match};
use cymatica::inverse::{Search, hellinger_squared};
use cymatica::particles::Particles;
use cymatica::plate::{Plate, Source};
use eframe::egui;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

pub struct Request {
    pub revision: u64,
    pub target: Option<Grid>,
    pub reset: bool,
}

pub struct Snapshot {
    pub revision: u64,
    pub positions: Vec<[f64; 2]>,
    pub equilibrium: Option<Grid>,
    pub matched: Option<Match>,
    pub particle_loss: Option<f64>,
    pub simulated_s: f64,
    pub lag_s: f64,
    pub solve_ms: f64,
}

pub enum Event {
    Ready,
    Frame(Snapshot),
    Error(String),
}

pub fn spawn(context: egui::Context) -> (SyncSender<Request>, Receiver<Event>) {
    let (requests, receiver) = sync_channel(1);
    let (sender, events) = sync_channel(1);
    thread::spawn(move || {
        if let Err(error) = run(receiver, &sender, &context) {
            let _ = sender.try_send(Event::Error(error.to_string()));
            context.request_repaint();
        }
    });
    (requests, events)
}

fn run(
    receiver: Receiver<Request>,
    sender: &SyncSender<Event>,
    context: &egui::Context,
) -> cymatica::Result<()> {
    let model = ModalGrid::new(Plate::reference(), 8, 64, 64)?;
    let diffusion = Diffusion::reference();
    let source = Source::reference();
    let catalog = Catalog::new(&model, source, diffusion, Search::reference())?;
    if sender.send(Event::Ready).is_err() {
        return Ok(());
    }
    context.request_repaint();
    let mut particles = Particles::uniform(8000, 42)?;
    let mut active: Option<(Grid, Match, Field)> = None;
    let mut revision = 0;
    let mut simulated_s = 0.0;
    let mut lag_s = 0.0;
    let mut solve_ms = 0.0;
    let mut last = Instant::now();
    let mut published = Instant::now();
    loop {
        let request = match receiver.recv_timeout(Duration::from_millis(4)) {
            Ok(request) => Some(request),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
        };
        if let Some(mut request) = request {
            while let Ok(newer) = receiver.try_recv() {
                request = newer;
            }
            revision = request.revision;
            let start = Instant::now();
            active = if let Some(target) = request.target {
                let matched = catalog.match_target(&target)?;
                let field = model.field(matched.best.frequency_hz, &[source], diffusion)?;
                Some((target, matched, field))
            } else {
                None
            };
            solve_ms = start.elapsed().as_secs_f64() * 1000.0;
            if request.reset || active.is_none() {
                particles = Particles::uniform(8000, 42)?;
                simulated_s = 0.0;
            }
            lag_s = 0.0;
            last = Instant::now();
            published = Instant::now() - Duration::from_secs(1);
        }
        let now = Instant::now();
        if let Some((_, _, field)) = &active {
            lag_s += (now - last).as_secs_f64();
            let dt =
                Particles::maximum_step_s(&field.diffusivity_m2_s, [0.3, 0.24])?.min(1.0 / 240.0);
            for _ in 0..16 {
                if lag_s < dt {
                    break;
                }
                particles.step(&field.diffusivity_m2_s, [0.3, 0.24], dt)?;
                lag_s -= dt;
                simulated_s += dt;
            }
        }
        last = now;
        if published.elapsed() >= Duration::from_millis(30) {
            let histogram = particles.histogram(64, 64)?;
            let particle_loss = active
                .as_ref()
                .map(|(target, _, _)| hellinger_squared(target, &histogram))
                .transpose()?;
            let snapshot = Snapshot {
                revision,
                positions: particles.positions().to_vec(),
                equilibrium: active.as_ref().map(|(_, _, f)| f.equilibrium.clone()),
                matched: active.as_ref().map(|(_, m, _)| Match {
                    best: m.best,
                    uniform_loss: m.uniform_loss,
                    candidates: m.candidates,
                }),
                particle_loss,
                simulated_s,
                lag_s,
                solve_ms,
            };
            match sender.try_send(Event::Frame(snapshot)) {
                Ok(()) => {
                    published = Instant::now();
                    context.request_repaint();
                }
                Err(TrySendError::Disconnected(_)) => return Ok(()),
                Err(TrySendError::Full(_)) => {}
            }
        }
    }
}
