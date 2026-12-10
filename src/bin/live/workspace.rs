use super::audio_device::{AudioDevice, Controls};
use super::worker::{self, Event, Request, Snapshot};
use cymatica::instrument::Drawing;
use cymatica::output::write_pgm;
use cymatica::soundscape::{MAX_CLIPS, Program, write_soundscape};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, TextureHandle, Vec2};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const PAPER: Color32 = Color32::from_rgb(231, 231, 215);
const MUTED: Color32 = Color32::from_rgb(139, 157, 157);
const GOLD: Color32 = Color32::from_rgb(231, 189, 115);
const MINT: Color32 = Color32::from_rgb(126, 215, 185);
const INK: Color32 = Color32::from_rgb(9, 17, 20);

struct Clip {
    drawing: Drawing,
    frequency: f64,
    loss: f64,
    thumbnail: TextureHandle,
}

pub struct Workspace {
    drawing: Drawing,
    texture: TextureHandle,
    equilibrium_texture: Option<TextureHandle>,
    previous_pointer: Option<[f64; 2]>,
    brush: f64,
    erase: bool,
    show_equilibrium: bool,
    revision: u64,
    pending: bool,
    reset: bool,
    last_sent: Instant,
    ready: bool,
    requests: SyncSender<Request>,
    events: Receiver<Event>,
    snapshot: Option<Snapshot>,
    controls: Arc<Controls>,
    audio: Option<AudioDevice>,
    listening: bool,
    gain: f32,
    space: bool,
    looping: bool,
    clips: Vec<Clip>,
    seconds: f64,
    active_clip: Option<usize>,
    error: Option<String>,
    export_message: String,
    export_receiver: Option<Receiver<Result<String, String>>>,
    smoke_path: Option<String>,
    smoke_start: Instant,
    smoke_requested: bool,
}

impl Workspace {
    pub fn new(creation: &eframe::CreationContext<'_>, smoke_path: Option<String>) -> Self {
        Self::with_context(&creation.egui_ctx, smoke_path)
    }

    fn with_context(context: &egui::Context, smoke_path: Option<String>) -> Self {
        let mut style = (*context.style_of(egui::Theme::Dark)).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = Color32::from_rgb(14, 23, 26);
        style.visuals.window_fill = style.visuals.panel_fill;
        style.visuals.override_text_color = Some(PAPER);
        style.visuals.selection.bg_fill = Color32::from_rgb(39, 78, 68);
        style.visuals.widgets.inactive.bg_fill = Color32::from_rgb(25, 39, 42);
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(37, 59, 60);
        style.spacing.item_spacing = Vec2::new(12.0, 10.0);
        style.spacing.button_padding = Vec2::new(14.0, 8.0);
        context.set_theme(egui::Theme::Dark);
        context.set_style_of(egui::Theme::Dark, style);
        let drawing = Drawing::new(64).unwrap();
        let texture = texture(context, "drawing", drawing.values(), GOLD);
        let (requests, events) = worker::spawn(context.clone());
        let mut app = Self {
            drawing,
            texture,
            equilibrium_texture: None,
            previous_pointer: None,
            brush: 0.025,
            erase: false,
            show_equilibrium: false,
            revision: 1,
            pending: true,
            reset: true,
            last_sent: Instant::now() - Duration::from_secs(1),
            ready: false,
            requests,
            events,
            snapshot: None,
            controls: Controls::new(),
            audio: None,
            listening: false,
            gain: 0.12,
            space: false,
            looping: false,
            clips: Vec::new(),
            seconds: 3.0,
            active_clip: None,
            error: None,
            export_message: String::new(),
            export_receiver: None,
            smoke_path,
            smoke_start: Instant::now(),
            smoke_requested: false,
        };
        if app.smoke_path.is_some() {
            app.preset(context, 0);
        }
        app
    }

    fn changed(&mut self, context: &egui::Context) {
        self.revision += 1;
        self.pending = true;
        self.texture = texture(context, "drawing", self.drawing.values(), GOLD);
        if self.drawing.grid().is_err() {
            self.controls.publish(Program::silent());
            self.snapshot = None;
            self.equilibrium_texture = None;
        }
    }

    fn preset(&mut self, context: &egui::Context, kind: usize) {
        self.looping = false;
        self.drawing.clear();
        if kind == 0 {
            for i in 0..180 {
                let a = std::f64::consts::TAU * i as f64 / 180.0;
                let b = std::f64::consts::TAU * (i + 1) as f64 / 180.0;
                let _ = self.drawing.stroke(
                    [0.5 + 0.3 * a.cos(), 0.5 + 0.3 * a.sin()],
                    [0.5 + 0.3 * b.cos(), 0.5 + 0.3 * b.sin()],
                    0.018,
                    false,
                );
            }
        } else {
            for x in [1.0 / 3.0, 2.0 / 3.0] {
                let _ = self.drawing.stroke([x, 0.0], [x, 1.0], 0.018, false);
            }
            let _ = self.drawing.stroke([0.0, 0.5], [1.0, 0.5], 0.018, false);
        }
        self.reset = true;
        self.changed(context);
    }

    fn program(&self) -> Program {
        let frequencies: Vec<f64> = if self.looping {
            self.clips.iter().map(|clip| clip.frequency).collect()
        } else {
            self.snapshot
                .as_ref()
                .filter(|s| s.revision == self.revision)
                .and_then(|s| s.matched.as_ref())
                .map(|m| vec![m.best.frequency_hz])
                .unwrap_or_default()
        };
        Program::new(&frequencies, self.looping, self.seconds).unwrap_or_else(|_| Program::silent())
    }

    fn start_audio(&mut self) -> bool {
        if self.audio.is_none() || self.controls.errors.load(Ordering::Relaxed) > 0 {
            self.audio = None;
            self.controls.errors.store(0, Ordering::Relaxed);
            match AudioDevice::start(Arc::clone(&self.controls)) {
                Ok(audio) => {
                    self.audio = Some(audio);
                    self.error = None;
                }
                Err(error) => {
                    self.error = Some(format!(
                        "Audio unavailable: {error}. Drawing and WAV export still work."
                    ));
                    return false;
                }
            }
        }
        true
    }

    fn poll(&mut self, context: &egui::Context) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Ready => self.ready = true,
                Event::Error(error) => self.error = Some(error),
                Event::Frame(snapshot) if snapshot.revision == self.revision => {
                    self.equilibrium_texture = snapshot
                        .equilibrium
                        .as_ref()
                        .map(|grid| texture(context, "equilibrium", grid.values(), MINT));
                    let changed = self
                        .snapshot
                        .as_ref()
                        .is_none_or(|old| old.revision != snapshot.revision);
                    self.snapshot = Some(snapshot);
                    if changed && !self.looping {
                        self.controls.publish(self.program());
                    }
                }
                Event::Frame(_) => {}
            }
        }
        if self.pending && self.ready && self.last_sent.elapsed() >= Duration::from_millis(75) {
            let request = Request {
                revision: self.revision,
                target: self.drawing.grid().ok(),
                reset: self.reset,
            };
            match self.requests.try_send(request) {
                Ok(()) => {
                    self.pending = false;
                    self.reset = false;
                    self.last_sent = Instant::now();
                }
                Err(TrySendError::Disconnected(_)) => {
                    self.error = Some("Simulation worker stopped".into());
                    self.ready = false;
                }
                Err(TrySendError::Full(_)) => {}
            }
        }
        if self.controls.errors.load(Ordering::Relaxed) > 0 {
            self.listening = false;
            self.error = Some("Audio device reported an error. Press Listen to retry.".into());
        }
        if self.looping && !self.clips.is_empty() {
            let frame = self.controls.frame.load(Ordering::Relaxed);
            let rate = self.controls.sample_rate.load(Ordering::Relaxed) as f64;
            let clip_frames = (self.seconds * rate).round() as u64;
            let index = (frame / clip_frames % self.clips.len() as u64) as usize;
            if self.active_clip != Some(index) {
                self.active_clip = Some(index);
                self.drawing = self.clips[index].drawing.clone();
                self.changed(context);
            }
        }
        if let Some(receiver) = &self.export_receiver {
            if let Ok(result) = receiver.try_recv() {
                match result {
                    Ok(message) => self.export_message = message,
                    Err(error) => self.error = Some(error),
                }
                self.export_receiver = None;
            }
        }
        self.controls
            .playing
            .store(self.listening, Ordering::Relaxed);
        self.controls
            .gain
            .store(self.gain.to_bits(), Ordering::Relaxed);
        self.controls.space.store(self.space, Ordering::Relaxed);
    }

    fn export(&mut self, context: &egui::Context) {
        let program = self.program();
        if program.count == 0 {
            return;
        }
        let gain = self.gain as f64;
        let space = self.space;
        let scenes = if self.looping {
            self.clips
                .iter()
                .map(|clip| (clip.drawing.grid().unwrap(), clip.loss))
                .collect::<Vec<_>>()
        } else {
            vec![(
                self.drawing.grid().unwrap(),
                self.snapshot
                    .as_ref()
                    .unwrap()
                    .matched
                    .as_ref()
                    .unwrap()
                    .best
                    .loss,
            )]
        };
        let context = context.clone();
        let (sender, receiver) = std::sync::mpsc::channel();
        self.export_receiver = Some(receiver);
        self.export_message = "Rendering WAV…".into();
        std::thread::spawn(move || {
            let result = (|| -> Result<String, Box<dyn std::error::Error>> {
                let unique = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
                let directory = format!("output/soundscape-{unique}");
                fs::create_dir_all(&directory)?;
                let mut writer = BufWriter::new(File::create(format!("{directory}/soundscape.wav"))?);
                write_soundscape(&mut writer, program, gain, space)?;
                writer.flush()?;
                let mut clips = Vec::new();
                for (index, (target, loss)) in scenes.iter().enumerate() {
                    let name = format!("target-{:02}.pgm", index + 1);
                    let mut image = BufWriter::new(File::create(format!("{directory}/{name}"))?);
                    write_pgm(&mut image, target)?;
                    image.flush()?;
                    clips.push(format!("{{\"frequency_hz\":{},\"equilibrium_hellinger_squared\":{loss},\"target\":\"{name}\"}}", program.frequencies[index]));
                }
                let frequencies = program.frequencies[..program.count].iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
                let manifest = format!("{{\"schema_version\":1,\"engine_version\":\"{}\",\"instrument\":\"reference_plate_and_source_v0.1\",\"grid\":[64,64],\"modal_order_per_axis\":8,\"frequencies_hz\":[{frequencies}],\"clips\":[{}],\"looping\":{},\"seconds_per_clip\":{},\"gain\":{gain},\"artistic_delay\":{space},\"sample_rate_hz\":48000,\"transition\":\"0.35s_equal_power_crossfade_not_transient_physics\"}}\n", env!("CARGO_PKG_VERSION"), clips.join(","), program.looping, program.seconds_per_clip);
                fs::write(format!("{directory}/soundscape.json"), manifest)?;
                Ok(format!("Saved {directory}/soundscape.wav"))
            })().map_err(|e| e.to_string());
            let _ = sender.send(result);
            context.request_repaint();
        });
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("C Y M A T I C A").size(25.0).color(PAPER));
                ui.label(
                    RichText::new("Draw sound. Hear geometry.")
                        .size(13.0)
                        .color(MUTED),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if self.listening {
                    "Pause sound"
                } else {
                    "Listen"
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(label).color(INK))
                            .fill(MINT)
                            .min_size(Vec2::new(120.0, 38.0)),
                    )
                    .clicked()
                {
                    if self.listening {
                        self.listening = false;
                    } else if self.start_audio() {
                        self.listening = true;
                    }
                }
                ui.label(
                    RichText::new(if self.ready {
                        "LIVE INSTRUMENT"
                    } else {
                        "BUILDING MODAL CATALOG…"
                    })
                    .small()
                    .color(MINT),
                );
            });
        });
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!self.looping, |ui| {
                ui.selectable_value(&mut self.erase, false, "Draw");
                ui.selectable_value(&mut self.erase, true, "Erase");
                ui.add(
                    egui::Slider::new(&mut self.brush, 0.01..=0.08)
                        .text("Brush")
                        .fixed_decimals(3),
                );
                if ui.button("Clear").clicked() {
                    self.drawing.clear();
                    self.reset = true;
                    self.changed(ui.ctx());
                }
                if ui.button("Ring").clicked() {
                    self.preset(ui.ctx(), 0);
                }
                if ui.button("Lattice").clicked() {
                    self.preset(ui.ctx(), 1);
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.checkbox(&mut self.space, "Space · artistic delay");
                ui.add(
                    egui::Slider::new(&mut self.gain, 0.0..=0.3)
                        .text("Volume")
                        .fixed_decimals(2),
                );
            });
        });
    }

    fn canvases(&mut self, ui: &mut egui::Ui) {
        let maximum_height = (ui.available_height() - 330.0).clamp(180.0, 470.0);
        ui.columns(2, |columns| {
            columns[0].horizontal(|ui| {
                ui.set_min_height(32.0);
                ui.label(RichText::new("01  /  YOUR GEOMETRY").size(12.0).color(GOLD));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("bright = desired sand").small().color(MUTED));
                });
            });
            columns[1].horizontal(|ui| {
                ui.set_min_height(32.0);
                ui.label(
                    RichText::new("02  /  PHYSICAL APPROXIMATION")
                        .size(12.0)
                        .color(MINT),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.selectable_value(&mut self.show_equilibrium, true, "Equilibrium");
                    ui.selectable_value(&mut self.show_equilibrium, false, "Grains");
                });
            });
            let width = columns[0].available_width();
            let height = (width * 0.8).min(maximum_height);
            let size = Vec2::new(height / 0.8, height);
            let (rect, response) = columns[0].allocate_exact_size(size, Sense::click_and_drag());
            let painter = columns[0].painter_at(rect);
            canvas_background(&painter, rect);
            painter.image(
                self.texture.id(),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            if self.drawing.grid().is_err() {
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Draw a shape to find its closest resonance",
                    egui::FontId::proportional(16.0),
                    MUTED,
                );
            }
            let (pointer, down, erase) = columns[0].input(|i| {
                (
                    i.pointer.interact_pos(),
                    i.pointer.any_down(),
                    i.pointer.secondary_down(),
                )
            });
            if !self.looping {
                if let Some(pointer) = pointer {
                    if down && (response.hovered() || self.previous_pointer.is_some()) {
                        let position = [
                            ((pointer.x - rect.min.x) / rect.width()).clamp(0.0, 1.0) as f64,
                            ((pointer.y - rect.min.y) / rect.height()).clamp(0.0, 1.0) as f64,
                        ];
                        let previous = self.previous_pointer.unwrap_or(position);
                        if let Ok(changed) =
                            self.drawing
                                .stroke(previous, position, self.brush, self.erase || erase)
                        {
                            self.previous_pointer = Some(position);
                            if changed {
                                self.changed(columns[0].ctx());
                            }
                        }
                    }
                    if response.hovered() {
                        painter.circle_stroke(
                            pointer,
                            self.brush as f32 * rect.width(),
                            Stroke::new(1.0, GOLD),
                        );
                        columns[0]
                            .ctx()
                            .set_cursor_icon(egui::CursorIcon::Crosshair);
                    }
                }
                if !down {
                    self.previous_pointer = None;
                }
            }
            columns[0].label(
                RichText::new(if self.looping {
                    "Loop playback · canvas follows stored geometry"
                } else {
                    "Drag to draw · right-drag to erase · updates while you draw"
                })
                .small()
                .color(MUTED),
            );
            let (rect, _) = columns[1].allocate_exact_size(size, Sense::hover());
            let painter = columns[1].painter_at(rect);
            canvas_background(&painter, rect);
            if self.show_equilibrium {
                if let Some(texture) = &self.equilibrium_texture {
                    painter.image(
                        texture.id(),
                        rect,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            } else if let Some(snapshot) = &self.snapshot {
                for position in &snapshot.positions {
                    painter.circle_filled(
                        Pos2::new(
                            rect.min.x + position[0] as f32 * rect.width(),
                            rect.min.y + position[1] as f32 * rect.height(),
                        ),
                        0.72,
                        Color32::from_rgba_unmultiplied(224, 218, 187, 170),
                    );
                }
            }
            if self.snapshot.is_none() {
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "A plate has limits. Explore the nearest pattern.",
                    egui::FontId::proportional(16.0),
                    MUTED,
                );
            }
            columns[1].horizontal(|ui| {
                ui.label(
                    RichText::new("30 × 24 cm · simply supported · 64 modes")
                        .small()
                        .color(MUTED),
                );
                if ui.small_button("Reseed grains").clicked() {
                    self.reset = true;
                    self.pending = true;
                }
            });
        });
    }

    fn diagnostics(&self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        let current = self
            .snapshot
            .as_ref()
            .filter(|s| s.revision == self.revision);
        if let Some((snapshot, matched)) = current.and_then(|s| s.matched.as_ref().map(|m| (s, m)))
        {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{:.2} Hz", matched.best.frequency_hz)).size(30.0).color(MINT));
                ui.separator();
                ui.vertical(|ui| {
                    ui.label(format!("Equilibrium loss  {:.4}     Uniform baseline  {:.4}", matched.best.loss, matched.uniform_loss));
                    ui.label(RichText::new(format!("Grain loss  {:.4}  ·  {:.2}s simulated  ·  {:.1}ms lag  ·  search {:.2}ms / {} candidates", snapshot.particle_loss.unwrap_or(0.0), snapshot.simulated_s, snapshot.lag_s * 1000.0, snapshot.solve_ms, matched.candidates)).small().color(MUTED));
                });
                if matched.best.loss >= matched.uniform_loss { ui.label(RichText::new("No improvement over uniform density").color(GOLD)); }
            });
        } else {
            ui.label(
                RichText::new(if !self.ready {
                    "Preparing plate responses…"
                } else if self.drawing.grid().is_err() {
                    "Your first mark starts the inverse search."
                } else {
                    "Finding the closest response…"
                })
                .size(22.0)
                .color(MUTED),
            );
            ui.label(
                RichText::new(
                    "Residual is squared Hellinger distance: 0 = equal density, 1 = disjoint.",
                )
                .small()
                .color(MUTED),
            );
        }
    }

    fn timeline(&mut self, ui: &mut egui::Ui) {
        ui.add_space(12.0);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("SOUNDSCAPE  /  GEOMETRY SEQUENCE")
                    .size(12.0)
                    .color(PAPER),
            );
            let can_capture = !self.looping
                && self.clips.len() < MAX_CLIPS
                && self
                    .snapshot
                    .as_ref()
                    .is_some_and(|s| s.revision == self.revision && s.matched.is_some());
            if ui
                .add_enabled(can_capture, egui::Button::new("+ Capture"))
                .clicked()
            {
                let matched = self.snapshot.as_ref().unwrap().matched.as_ref().unwrap();
                self.clips.push(Clip {
                    drawing: self.drawing.clone(),
                    frequency: matched.best.frequency_hz,
                    loss: matched.best.loss,
                    thumbnail: texture(
                        ui.ctx(),
                        &format!("clip-{}-{}", self.clips.len(), self.revision),
                        self.drawing.values(),
                        GOLD,
                    ),
                });
            }
            if ui
                .add_enabled(
                    !self.clips.is_empty(),
                    egui::Button::new(if self.looping {
                        "Stop loop"
                    } else {
                        "Play loop"
                    }),
                )
                .clicked()
            {
                if self.looping {
                    self.looping = false;
                    self.controls.publish(self.program());
                } else if self.start_audio() {
                    self.looping = true;
                    self.listening = true;
                    self.active_clip = None;
                    self.controls.publish(self.program());
                }
            }
            if ui
                .add_enabled(
                    !self.looping && !self.clips.is_empty(),
                    egui::Button::new("Undo clip"),
                )
                .clicked()
            {
                self.clips.pop();
            }
            if ui
                .add(
                    egui::Slider::new(&mut self.seconds, 1.0..=12.0)
                        .text("seconds / clip")
                        .step_by(0.5),
                )
                .changed()
                && self.looping
            {
                self.controls.publish(self.program());
                self.active_clip = None;
            }
            if ui
                .add_enabled(
                    self.export_receiver.is_none() && self.program().count > 0,
                    egui::Button::new("Export WAV"),
                )
                .clicked()
            {
                self.export(ui.ctx());
            }
        });
        ui.horizontal(|ui| {
            if self.clips.is_empty() { ui.add_space(4.0); ui.label(RichText::new("Capture a drawing, change it, capture another. Loop up to eight geometries.").color(MUTED)); ui.allocate_space(Vec2::new(1.0, 72.0)); }
            let mut selected = None;
            for (index, clip) in self.clips.iter().enumerate() {
                let selected_color = if self.looping && self.active_clip == Some(index) { MINT } else { Color32::from_rgb(42, 58, 59) };
                egui::Frame::new().fill(INK).stroke(Stroke::new(1.0, selected_color)).inner_margin(8.0).show(ui, |ui| {
                    ui.vertical(|ui| {
                        if ui.add(egui::Image::new((clip.thumbnail.id(), Vec2::new(84.0, 48.0))).sense(Sense::click())).clicked() { selected = Some(index); }
                        ui.label(RichText::new(format!("{:02}  {:.1} Hz", index + 1, clip.frequency)).small().color(PAPER));
                        ui.label(RichText::new(format!("loss {:.3}", clip.loss)).small().color(MUTED));
                    });
                });
            }
            if let Some(index) = selected { self.looping = false; self.drawing = self.clips[index].drawing.clone(); self.changed(ui.ctx()); }
        });
        if !self.export_message.is_empty() {
            ui.label(RichText::new(&self.export_message).small().color(MINT));
        }
    }

    fn smoke(&mut self, context: &egui::Context) {
        if let Some(path) = &self.smoke_path {
            if self.smoke_start.elapsed() > Duration::from_secs(20) {
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if self
                .snapshot
                .as_ref()
                .is_some_and(|s| s.revision == self.revision && s.simulated_s > 0.3)
                && !self.smoke_requested
            {
                self.smoke_requested = true;
                let path = path.clone();
                let callback_context = context.clone();
                context.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::ScreenshotCallback::new(move |image| {
                        let result = (|| -> std::io::Result<()> {
                            if let Some(parent) = std::path::Path::new(&path).parent() {
                                fs::create_dir_all(parent)?;
                            }
                            let mut writer = BufWriter::new(File::create(&path)?);
                            writeln!(
                                writer,
                                "P6\n{} {}\n255",
                                image.resolution()[0],
                                image.resolution()[1]
                            )?;
                            for color in image.pixels() {
                                writer.write_all(&[color.r(), color.g(), color.b()])?;
                            }
                            writer.flush()
                        })();
                        match result {
                            Ok(()) => println!("Live UI smoke screenshot saved to {path}"),
                            Err(error) => eprintln!("Screenshot failed: {error}"),
                        }
                        callback_context.send_viewport_cmd(egui::ViewportCommand::Close);
                    }),
                ));
            }
        }
    }
}

impl eframe::App for Workspace {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let context = ui.ctx().clone();
        self.poll(&context);
        if context.input(|i| i.key_pressed(egui::Key::Space) && !i.modifiers.any()) {
            if self.listening {
                self.listening = false;
            } else if self.start_audio() {
                self.listening = true;
            }
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_rgb(14, 23, 26)).inner_margin(24.0)).show(ui, |ui| {
            self.header(ui);
            ui.add_space(14.0);
            self.canvases(ui);
            self.diagnostics(ui);
            self.timeline(ui);
            ui.add_space(8.0);
            ui.label(RichText::new("Uncalibrated independent-grain diffusion. Arbitrary drawings may be unreachable. Audio is the normalized actuator signal.").size(11.0).color(MUTED));
            ui.label(RichText::new("Loop: 350 ms equal-power tone crossfades; the canvas shows each steady response. Transient plate and grain dynamics are not modeled for the crossfade.").size(11.0).color(MUTED));
            if let Some(audio) = &self.audio { ui.label(RichText::new(format!("Audio {} · stream errors {}", audio.description, self.controls.errors.load(Ordering::Relaxed))).size(10.0).color(MUTED)); }
            if let Some(error) = &self.error { ui.colored_label(GOLD, error); }
        });
        self.smoke(&context);
        context.request_repaint_after(Duration::from_millis(16));
    }
}

fn canvas_background(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, 0.0, INK);
    for i in 1..8 {
        let x = rect.left() + rect.width() * i as f32 / 8.0;
        let y = rect.top() + rect.height() * i as f32 / 8.0;
        let stroke = Stroke::new(0.5, Color32::from_rgb(22, 34, 37));
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            stroke,
        );
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            stroke,
        );
    }
}

fn texture(context: &egui::Context, name: &str, values: &[f64], tint: Color32) -> TextureHandle {
    let maximum = values
        .iter()
        .copied()
        .fold(0.0, f64::max)
        .max(f64::MIN_POSITIVE);
    let pixels = values
        .iter()
        .map(|value| {
            let amount = (value / maximum).sqrt() as f32;
            let mix = |a: u8, b: u8| (a as f32 + amount * (b as f32 - a as f32)).round() as u8;
            Color32::from_rgb(
                mix(INK.r(), tint.r()),
                mix(INK.g(), tint.g()),
                mix(INK.b(), tint.b()),
            )
        })
        .collect();
    context.load_texture(
        name,
        egui::ColorImage::new([64, 64], pixels),
        egui::TextureOptions::LINEAR,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_pointer_input_draws_and_stale_solver_results_are_rejected() {
        let context = egui::Context::default();
        let mut app = Workspace::with_context(&context, None);
        let input = |events| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1320.0, 880.0))),
            events,
            ..Default::default()
        };
        let mut output = context.run_ui(input(vec![]), |ui| {
            app.canvases(ui);
        });
        output.textures_delta.clear();
        let pointer = Pos2::new(140.0, 150.0);
        let mut output = context.run_ui(
            input(vec![
                egui::Event::PointerMoved(pointer),
                egui::Event::PointerButton {
                    pos: pointer,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ]),
            |ui| {
                app.canvases(ui);
            },
        );
        output.textures_delta.clear();
        assert!(app.drawing.grid().is_ok());
        let revision = app.revision;
        let mut output = context.run_ui(input(vec![]), |ui| {
            app.canvases(ui);
        });
        output.textures_delta.clear();
        assert_eq!(app.revision, revision);
        let (sender, events) = std::sync::mpsc::sync_channel(1);
        app.events = events;
        sender
            .send(Event::Frame(Snapshot {
                revision: revision - 1,
                positions: vec![],
                equilibrium: None,
                matched: None,
                particle_loss: None,
                simulated_s: 0.0,
                lag_s: 0.0,
                solve_ms: 0.0,
            }))
            .unwrap();
        app.poll(&context);
        assert!(app.snapshot.is_none());
    }
}
